//! Tests write-once storage under racing writers, delete and list, and the text body delete.
//! Test design: TD-SEC-39, TD-PRIV-19.
//! Requirements: PRIV-009, PRIV-027, SEC-018, TXT-020.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use laftly_core::api::Settings;
use secrecy::SecretString;

use super::adapter_config::stand_in;
use crate::api::{
    AdapterError, IdempotencyKey, LocalStorage, SmsAdapter, SmsBodyDelete, StorageAdapter,
    StorageDelete, TwilioConfig, twilio_clients,
};
use crate::storage::{
    COMPARE_CHUNK, MAX_PART, Step, holds_exactly, remove_once, write_once, write_once_observed,
};

/// Large enough that a partly written object would be seen by the reader.
const SIZE: usize = 1 << 20;
const SID: &str = "AC00000000000000000000000000000000";

/// How long a lockstep attempt waits for the other before the case fails.
const PATIENCE: Duration = Duration::from_secs(30);

type Outcome = Result<(), AdapterError>;
type Temporaries = Arc<Mutex<[Option<PathBuf>; 2]>>;

fn key(action: &str, id: &str) -> IdempotencyKey {
    IdempotencyKey::derive(&SecretString::from("fake-id-secret"), action, &[id])
}

/// A fresh directory for one case.
fn fresh_dir(case: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("laftly-t275-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A failed fill leaves only the creation and cleanup steps for the observer.
#[test]
fn failed_fill_skips_publication_and_cleans_up() {
    let dir = fresh_dir("failed-fill");
    let path = dir.join("object.bin");
    let mut steps = Vec::new();
    let result = crate::storage::write_with_fill(
        &path,
        b"data",
        true,
        &mut |step, _| steps.push(step),
        |_, _| Err(std::io::Error::other("write failed")),
    );
    assert_eq!(result, Err(AdapterError::NotSent));
    assert_eq!(steps, [Step::Created, Step::Removed]);
    std::fs::remove_dir(dir).expect("no temporary or published file left");
}

/// Reads `path` continuously until `stop`; returns each distinct content seen,
/// in order. Once an object was seen it must never vanish.
fn watch(path: PathBuf, stop: Arc<AtomicBool>) -> JoinHandle<Vec<Vec<u8>>> {
    std::thread::spawn(move || {
        let mut seen: Vec<Vec<u8>> = Vec::new();
        loop {
            let done = stop.load(Ordering::SeqCst);
            match std::fs::read(&path) {
                Ok(bytes) if seen.last() != Some(&bytes) => seen.push(bytes),
                Ok(_) => {}
                Err(error) => {
                    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
                    assert!(seen.is_empty(), "a published object vanished");
                }
            }
            if done {
                return seen;
            }
        }
    })
}

/// The names left in `dir`, sorted.
fn left_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A two-party barrier whose wait panics after [`PATIENCE`], so an assertion
/// that panics in one attempt fails the case instead of leaving the other
/// attempt waiting forever (a `std::sync::Barrier` never times out).
#[derive(Default)]
struct Lockstep {
    /// Arrivals at the current step and the step's generation.
    state: Mutex<(usize, u64)>,
    turn: Condvar,
}

impl Lockstep {
    fn wait(&self) {
        let mut state = self.state.lock().unwrap();
        let generation = state.1;
        state.0 += 1;
        if state.0 == 2 {
            *state = (0, generation + 1);
            self.turn.notify_all();
            return;
        }
        let (_state, waited) = self
            .turn
            .wait_timeout_while(state, PATIENCE, |s| s.1 == generation)
            .unwrap();
        assert!(
            !waited.timed_out(),
            "the other attempt never reached this step"
        );
    }
}

/// One lockstep attempt `me` (0 or 1): both stop after creating and after
/// writing, both try the link before either removes; attempt 1 removes only
/// after attempt 0 checked that removing its own file left attempt 1's.
fn lockstep(
    me: usize,
    bytes: Vec<u8>,
    path: PathBuf,
    barrier: Arc<Lockstep>,
    temporaries: Temporaries,
    (done, go): (Option<Sender<()>>, Option<Receiver<()>>),
) -> JoinHandle<Outcome> {
    std::thread::spawn(move || {
        let observe = &mut |step: Step, temporary: &Path| match step {
            Step::Created => {
                temporaries.lock().unwrap()[me] = Some(temporary.to_owned());
                barrier.wait();
            }
            Step::Written => {
                assert_eq!(std::fs::read(temporary).unwrap(), bytes);
                barrier.wait();
            }
            Step::Linked => {
                barrier.wait();
                if let Some(go) = &go {
                    go.recv().unwrap();
                }
            }
            Step::Removed => {
                assert!(!temporary.exists(), "an attempt left its own file");
                if let Some(done) = &done {
                    let other = temporaries.lock().unwrap()[1 - me].clone().unwrap();
                    assert!(other.exists(), "an attempt removed another's file");
                    done.send(()).unwrap();
                }
            }
        };
        write_once_observed(&path, &bytes, true, observe)
    })
}

/// Races two attempts in lockstep while a reader watches the final path;
/// returns both outcomes and what the reader saw.
fn race(case: &str, first: Vec<u8>, second: Vec<u8>) -> ([Outcome; 2], Vec<Vec<u8>>) {
    let dir = fresh_dir(case);
    let path = dir.join("object.bin");
    let stop = Arc::new(AtomicBool::new(false));
    let reader = watch(path.clone(), Arc::clone(&stop));
    let barrier = Arc::new(Lockstep::default());
    let temporaries: Temporaries = Arc::default();
    let (done, go) = mpsc::channel();
    let shared = |me, bytes, signal| {
        let parts = (Arc::clone(&barrier), Arc::clone(&temporaries));
        lockstep(me, bytes, path.clone(), parts.0, parts.1, signal)
    };
    let a = shared(0, first, (Some(done), None));
    let b = shared(1, second, (None, Some(go)));
    let outcomes = [a.join().unwrap(), b.join().unwrap()];
    stop.store(true, Ordering::SeqCst);
    let seen = reader.join().unwrap();
    assert_eq!(left_in(&dir), ["object.bin"], "only the object remains");
    let _ = std::fs::remove_dir_all(dir);
    (outcomes, seen)
}

/// TD-SEC-39; SEC-018, D-1841: two attempts with the same bytes in lockstep both
/// succeed; the reader sees nothing or the whole object, which never changes.
#[test]
fn same_bytes_writers_in_lockstep_publish_one_complete_object() {
    let (outcomes, seen) = race("same", vec![b'a'; SIZE], vec![b'a'; SIZE]);
    assert_eq!(outcomes, [Ok(()), Ok(())]);
    assert!(seen.len() <= 1 && seen.iter().all(|bytes| *bytes == vec![b'a'; SIZE]));
}

/// TD-SEC-39; SEC-018, D-1841: with different bytes one attempt wins, the loser
/// gets `ObjectExists`, and the published object is the winner's, never partial
/// and never changed.
#[test]
fn different_bytes_writers_in_lockstep_leave_the_winner_untouched() {
    let (first, second) = (vec![b'a'; SIZE], vec![b'b'; SIZE]);
    let (outcomes, seen) = race("different", first.clone(), second.clone());
    let winner = match outcomes {
        [Ok(()), Err(AdapterError::ObjectExists)] => first,
        [Err(AdapterError::ObjectExists), Ok(())] => second,
        other => panic!("one winner and one ObjectExists expected: {other:?}"),
    };
    assert!(seen.len() <= 1 && seen.iter().all(|bytes| *bytes == winner));
}

/// A late attempt that passed the existence check before `first` was
/// published, then wrote its own file only after: the published object
/// must not change (the B05 race, D-1841).
fn late_writer(case: &str, first: &[u8], late: Vec<u8>) -> Outcome {
    let dir = fresh_dir(case);
    let path = dir.join("object.bin");
    let stop = Arc::new(AtomicBool::new(false));
    let reader = watch(path.clone(), Arc::clone(&stop));
    let (created, at_created) = mpsc::channel();
    let (go, wait_go) = mpsc::channel::<()>();
    let late_path = path.clone();
    let published = first.to_vec();
    let attempt = std::thread::spawn(move || {
        let observe = &mut |step: Step, _: &Path| match step {
            Step::Created => {
                created.send(()).unwrap();
                wait_go.recv().unwrap();
            }
            Step::Written => assert_eq!(std::fs::read(&late_path).unwrap(), published),
            Step::Linked | Step::Removed => {}
        };
        write_once_observed(&late_path, &late, true, observe)
    });
    at_created.recv().unwrap();
    write_once_observed(&path, first, true, &mut |_, _| {}).unwrap();
    go.send(()).unwrap();
    let outcome = attempt.join().unwrap();
    stop.store(true, Ordering::SeqCst);
    let seen = reader.join().unwrap();
    assert!(seen.len() <= 1 && seen.iter().all(|bytes| bytes == first));
    assert_eq!(std::fs::read(&path).unwrap(), first);
    assert_eq!(left_in(&dir), ["object.bin"]);
    let _ = std::fs::remove_dir_all(dir);
    outcome
}

/// TD-SEC-39; SEC-018, D-1841: a retry that loses the race to a published
/// object never empties or changes it: other bytes are `ObjectExists`, the
/// same bytes a successful retry.
#[test]
fn a_late_writer_never_changes_a_published_object() {
    let first = vec![b'a'; SIZE];
    assert_eq!(
        late_writer("late-other", &first, vec![b'b'; 16]),
        Err(AdapterError::ObjectExists)
    );
    assert_eq!(late_writer("late-same", &first, first.clone()), Ok(()));
}

/// TD-PRIV-19; PRIV-009: delete removes an object and an absent one is success;
/// a listing covers its prefix only and never a temporary file.
#[tokio::test]
async fn delete_and_list_objects_by_prefix() {
    let dir = fresh_dir("delete");
    let store = LocalStorage::new(&format!("file://{}", dir.display())).unwrap();
    let k = key("storage.put", "photo-1");
    for name in [
        "photos/job-1/a.bin",
        "photos/job-2/b.bin",
        "stream/c.bin",
        "pho.bin",
    ] {
        store.put_object(&k, name, b"fake".to_vec()).await.unwrap();
    }
    std::fs::write(dir.join("photos/job-1/.a.bin.0f.part"), b"x").unwrap();
    let photos = store.list_objects("photos/").await.unwrap();
    assert_eq!(photos, ["photos/job-1/a.bin", "photos/job-2/b.bin"]);
    let job = store.list_objects("photos/job-1").await.unwrap();
    assert_eq!(job, ["photos/job-1/a.bin"]);
    assert_eq!(store.list_objects("pho").await.unwrap().len(), 3);
    assert_eq!(store.list_objects("missing/").await, Ok(Vec::new()));
    assert_eq!(
        store.list_objects("../").await,
        Err(AdapterError::InvalidId)
    );
    assert_eq!(
        store.list_objects("a/.x").await,
        Err(AdapterError::InvalidId)
    );
    let delete = key("storage.delete", "photo-1");
    store
        .delete_object(&delete, "photos/job-1/a.bin")
        .await
        .unwrap();
    store
        .delete_object(&delete, "photos/job-1/a.bin")
        .await
        .unwrap();
    assert!(store.read_object("photos/job-1/a.bin").await.is_err());
    assert_eq!(store.read_object("stream/c.bin").await.unwrap(), b"fake");
    // L-2550. An existing object cannot hold a child, even on a retry.
    let child = key("storage.delete", "absent-child");
    for _ in 0..2 {
        assert_eq!(
            store.delete_object(&child, "stream/c.bin/d.bin").await,
            Ok(())
        );
    }
    assert_eq!(store.read_object("stream/c.bin").await.unwrap(), b"fake");
    let bad = store.delete_object(&delete, "../escape.bin").await;
    assert_eq!(bad, Err(AdapterError::InvalidId));
    let _ = std::fs::remove_dir_all(dir);
}

/// L-2553: a listing never returns a name this store refuses to read or delete, file or folder.
#[tokio::test]
async fn a_listing_holds_only_names_the_store_can_address() {
    let dir = fresh_dir("addressable");
    let store = LocalStorage::new(&format!("file://{}", dir.display())).unwrap();
    let (fits, over) = ("a".repeat(MAX_PART), "b".repeat(MAX_PART + 1));
    std::fs::create_dir_all(dir.join("photos").join(&over)).unwrap();
    std::fs::write(dir.join("photos").join(&over).join("in.bin"), b"x").unwrap();
    std::fs::write(dir.join("photos").join(&fits), b"x").unwrap();
    std::fs::write(dir.join("photos").join("c".repeat(MAX_PART + 1)), b"x").unwrap();
    let names = store.list_objects("photos/").await.unwrap();
    assert_eq!(names, [format!("photos/{fits}")]);
    assert!(store.read_object(&names[0]).await.is_ok());
    let _ = std::fs::remove_dir_all(dir);
}

/// SEC-032, D-2158: a name part longer than `MAX_PART` bytes is `InvalidId`
/// before any write, since its temporary file name could never be created;
/// a part of exactly `MAX_PART` bytes is written and read back.
#[tokio::test]
async fn a_name_part_too_long_to_write_is_refused() {
    let dir = fresh_dir("long");
    let store = LocalStorage::new(&format!("file://{}", dir.display())).unwrap();
    let k = key("storage.put", "photo-long");
    let longest = format!("photos/{}", "a".repeat(MAX_PART));
    store
        .put_object(&k, &longest, b"fake".to_vec())
        .await
        .unwrap();
    assert_eq!(store.read_object(&longest).await.unwrap(), b"fake");
    let too_long = format!("photos/{}", "a".repeat(MAX_PART + 1));
    let refused = store.put_object(&k, &too_long, b"fake".to_vec()).await;
    assert_eq!(refused, Err(AdapterError::InvalidId));
    assert_eq!(left_in(&dir.join("photos")), ["a".repeat(MAX_PART)]);
    let _ = std::fs::remove_dir_all(dir);
}

fn stand_in_config(port: u16) -> TwilioConfig {
    let base = format!("http://127.0.0.1:{port}/twilio");
    let numbers: Vec<String> = (0..10).map(|i| format!("+1500555{:04}", 100 + i)).collect();
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "ci"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        ("LAFTLY_TWILIO_ACCOUNT_SID", SID),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_NUMBERS", &numbers.join(",")),
        ("LAFTLY_TWILIO_BASE_URL", &base),
        ("LAFTLY_TWILIO_VERIFY_BASE_URL", &base),
    ]
    .iter()
    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
    .collect();
    TwilioConfig::from_settings(&Settings::from_pairs(pairs.clone()).unwrap(), pairs).unwrap()
}

/// TD-PRIV-19; PRIV-027, TXT-020: the body delete is Twilio's redaction over
/// HTTP; a repeat succeeds, an unknown message is 404, a bad SID never leaves.
#[tokio::test]
async fn message_body_delete_redacts_at_the_stand_in() {
    let server = stand_in();
    let (sms, _, _) = twilio_clients(&stand_in_config(server.1)).unwrap();
    let send = key("sms.send", "outbox-1");
    let sent = sms
        .send_text(&send, "+15005550010", "+15005550006", "fake text")
        .await
        .unwrap();
    let purge = key("sms.body_delete", "outbox-1");
    assert_eq!(sms.delete_message_body(&purge, &sent.sid).await, Ok(()));
    assert_eq!(sms.delete_message_body(&purge, &sent.sid).await, Ok(()));
    let url = format!(
        "http://127.0.0.1:{}/twilio/2010-04-01/Accounts/{SID}/Messages/{}.json",
        server.1, sent.sid
    );
    let request = reqwest::Client::new()
        .get(url)
        .basic_auth(SID, Some("fake-auth-token"));
    let message: serde_json::Value = request.send().await.unwrap().json().await.unwrap();
    assert_eq!(message["body"], "");
    let missing = format!("SM{}", "f".repeat(32));
    let gone = AdapterError::Vendor {
        status: 404,
        code: Some(20404),
    };
    assert_eq!(sms.delete_message_body(&purge, &missing).await, Err(gone));
    let bad = sms.delete_message_body(&purge, "SM../x").await;
    assert_eq!(bad, Err(AdapterError::InvalidId));
}

/// Set a test staging file's age without waiting for a real daily sweep.
fn age_staging(path: &Path) {
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + Duration::from_secs(1))
        .unwrap();
}

/// L-2547: both interrupted writes and leftovers after a link are reclaimable.
#[tokio::test]
async fn photo_sweep_removes_only_abandoned_staging_files() {
    let dir = fresh_dir("staging");
    let store = LocalStorage::new(&format!("file://{}", dir.display())).unwrap();
    let photos = dir.join("photos");
    std::fs::create_dir(&photos).unwrap();
    let old = photos.join(".pic.bin.0123456789abcdef0123456789abcdef.part");
    let linked = photos.join(".live.0123456789abcdef0123456789abcdef.part");
    let fresh = photos.join(".new.0123456789abcdef0123456789abcdef.part");
    let other = photos.join(".pic.bin.0f.part");
    let outside = dir.join(".export.0123456789abcdef0123456789abcdef.part");
    for path in [&old, &linked, &other, &outside] {
        std::fs::write(path, b"sealed").unwrap();
        age_staging(path);
    }
    std::fs::hard_link(&linked, photos.join("live")).unwrap();
    std::fs::write(&fresh, b"partial").unwrap();
    assert_eq!(
        store.list_objects("photos/").await.unwrap(),
        ["photos/live"]
    );
    assert!(old.exists() && linked.exists());
    let cutoff = std::time::UNIX_EPOCH + Duration::from_secs(2);
    for _ in 0..2 {
        assert_eq!(swept(&store, cutoff).await, ["photos/live"]);
    }
    assert!(!old.exists() && !linked.exists());
    assert!(fresh.exists() && other.exists() && outside.exists());
    assert_eq!(store.read_object("photos/live").await.unwrap(), b"sealed");
    std::fs::remove_dir_all(dir).unwrap();
}

/// A write whose file is old enough for cleanup is protected until publication.
#[tokio::test]
async fn photo_sweep_skips_a_writer_before_the_link() {
    let dir = fresh_dir("active-staging");
    let store = LocalStorage::new(&format!("file://{}", dir.display())).unwrap();
    let path = dir.join("photos/live");
    let (ready, wait) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let mut pause = move |step, temporary: &std::path::Path| {
        if step == Step::Written {
            age_staging(temporary);
            ready.send(()).unwrap();
            paused.recv_timeout(PATIENCE).unwrap();
        }
    };
    let writer =
        std::thread::spawn(move || write_once_observed(&path, b"sealed", true, &mut pause));
    wait.recv_timeout(PATIENCE).unwrap();
    let cutoff = std::time::UNIX_EPOCH + Duration::from_secs(2);
    assert!(swept(&store, cutoff).await.is_empty());
    resume.send(()).unwrap();
    writer.join().unwrap().unwrap();
    assert_eq!(store.read_object("photos/live").await.unwrap(), b"sealed");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Collect the small staging fixtures and check the photo page bound.
async fn swept(store: &LocalStorage, cutoff: std::time::SystemTime) -> Vec<String> {
    let (pages, mut read) = tokio::sync::mpsc::channel::<Vec<String>>(1);
    let collect = async {
        let mut names = Vec::new();
        while let Some(page) = read.recv().await {
            assert!(page.len() <= crate::api::PHOTO_PAGE_SIZE);
            names.extend(page);
        }
        names
    };
    let sweep_key = key("photo.sweep", "local");
    let (listed, names) = tokio::join!(store.sweep_photos(&sweep_key, cutoff, pages), collect);
    listed.expect("sweep");
    names
}

/// L-2542: a storage root that is a regular file stops the start; a folder not made yet does not,
/// and the first write makes it.
#[tokio::test]
async fn a_file_as_the_storage_root_is_a_bad_setting() {
    let dir = fresh_dir("root");
    std::fs::write(dir.join("file"), b"x").unwrap();
    let store = |name: &str| LocalStorage::new(&format!("file://{}", dir.join(name).display()));
    assert_eq!(store("file").err(), Some(AdapterError::BadConfig));
    let made = store("later").unwrap();
    let k = key("storage.put", "root-1");
    made.put_object(&k, "a.bin", b"fake".to_vec())
        .await
        .unwrap();
    assert_eq!(made.read_object("a.bin").await.unwrap(), b"fake");
    let _ = std::fs::remove_dir_all(dir);
}

/// One [`write_once`] with a recorded folder sync that works or `fails`; the folders it reached,
/// under `root`.
fn synced_write(root: &Path, name: &str, fails: bool) -> (Outcome, Vec<PathBuf>) {
    let mut seen = Vec::new();
    let sync = &mut |folder: &Path| {
        seen.push(folder.strip_prefix(root).unwrap().to_owned());
        (!fails).then_some(()).ok_or(AdapterError::OutcomeUnknown)
    };
    let outcome = write_once((root, &root.join(name)), b"sealed", false, sync);
    (outcome, seen)
}

/// L-2544, L-2545: a first write syncs every folder up to the root; a failed sync is not a stored
/// object, and the retry that finds the same bytes syncs them all again before it says stored.
#[test]
fn a_write_is_stored_only_once_its_folders_are_synced() {
    let root = fresh_dir("write-sync");
    let all: Vec<PathBuf> = ["a/b", "a", ""].iter().map(PathBuf::from).collect();
    let unknown = Err(AdapterError::OutcomeUnknown);
    let (first, seen) = synced_write(&root, "a/b/c.bin", true);
    assert_eq!((first, seen.as_slice()), (unknown, &all[..1]));
    assert!(
        root.join("a/b/c.bin").exists(),
        "published, not yet durable"
    );
    assert_eq!(synced_write(&root, "a/b/c.bin", false), (Ok(()), all));
    std::fs::write(root.join("a/b/other.bin"), b"others").unwrap();
    let (other, seen) = synced_write(&root, "a/b/other.bin", false);
    assert_eq!((other, seen), (Err(AdapterError::ObjectExists), Vec::new()));
    std::fs::remove_dir_all(root).unwrap();
}

/// PRIV-009, L-2548: a delete and its retry both sync the folder; a failed sync is unknown, a folder
/// that is not there needs none, and what cannot be removed is an error.
#[test]
fn a_delete_is_done_only_once_its_folder_is_synced() {
    let root = fresh_dir("delete-sync");
    let path = root.join("photo.bin");
    std::fs::write(&path, b"sealed").unwrap();
    let mut seen = 0;
    let failed = remove_once(&path, &mut |_| {
        seen += 1;
        Err(AdapterError::OutcomeUnknown)
    });
    assert_eq!(
        (failed, path.exists()),
        (Err(AdapterError::OutcomeUnknown), false)
    );
    let mut count = |folder: &Path| {
        assert_eq!(folder, root);
        seen += 1;
        Ok(())
    };
    assert_eq!(remove_once(&path, &mut count), Ok(()));
    assert_eq!(remove_once(&root.join("none/x.bin"), &mut count), Ok(()));
    assert_eq!(seen, 2, "the delete and its retry");
    let folder = remove_once(&root, &mut |_| Ok(()));
    assert_eq!(folder, Err(AdapterError::NotSent));
    std::fs::remove_dir_all(&root).unwrap();
}

/// Counts the bytes read from it.
struct Counted<'a>(&'a [u8], &'a mut usize);

impl std::io::Read for Counted<'_> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let read = self.0.read(into)?;
        *self.1 += read;
        Ok(read)
    }
}

/// L-2552: a retry compares a chunk at a time and stops at the first that differs; a differing last
/// byte, a shorter and a longer object are all other bytes.
#[test]
fn a_retry_compares_in_chunks_and_stops_at_the_first_difference() {
    let bytes = vec![b'a'; SIZE];
    let compare = |stored: &[u8]| {
        let mut read = 0;
        let same = holds_exactly(Counted(stored, &mut read), &bytes).unwrap();
        (same, read)
    };
    let (mut first, mut last) = (bytes.clone(), bytes.clone());
    first[0] = b'b';
    last[SIZE - 1] = b'b';
    assert_eq!(compare(&bytes), (true, SIZE));
    assert_eq!(compare(&first), (false, COMPARE_CHUNK));
    assert_eq!(compare(&last), (false, SIZE));
    assert_eq!(compare(&bytes[1..]), (false, SIZE - 1));
    assert_eq!(
        compare(&[bytes.as_slice(), b"a"].concat()),
        (false, SIZE + 1)
    );
    let dir = fresh_dir("compare");
    let path = dir.join("export.age");
    let write = |bytes: &[u8]| write_once_observed(&path, bytes, false, &mut |_, _| {});
    assert_eq!(write(&bytes), Ok(()));
    assert_eq!(write(&bytes), Ok(()));
    for other in [&last[..], &bytes[1..]] {
        assert_eq!(write(other), Err(AdapterError::ObjectExists));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// PRIV-009. Count visits before any caller can filter the resulting names.
#[test]
fn partial_prefix_visits_only_matching_branches() {
    let dir = fresh_dir("partial-prefix");
    for name in [
        "job-1/nested/a",
        "job-10/b",
        "job-2/c",
        "job-1.bin",
        "other",
    ] {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"fake").unwrap();
    }
    let visited = |partial: &str| {
        let mut seen = Vec::new();
        let mut record = |name| {
            seen.push(name);
            Ok(())
        };
        crate::storage::list_under(&dir, "photos/", partial, &mut record, None).unwrap();
        seen.sort();
        seen
    };
    assert_eq!(
        visited("job-1"),
        [
            "photos/job-1.bin",
            "photos/job-1/nested/a",
            "photos/job-10/b"
        ]
    );
    assert!(visited("absent").is_empty());
    assert_eq!(visited("").len(), 5);
    std::fs::remove_dir_all(dir).unwrap();
}
