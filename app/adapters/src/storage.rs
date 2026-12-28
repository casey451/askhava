//! The storage adapter: write-once files behind one trait.
//!
//! It holds the off-database audit copy, the nightly encrypted export and the encrypted photos.
//! Callers pass bytes that are already encrypted. A file is never overwritten: storing the same
//! name and bytes again does nothing, and other bytes are refused with `ObjectExists`. Each write
//! finishes its own temporary file and then publishes it with a hard link, so two racing tries
//! can't empty or change a stored file. Only a local folder works today; the real storage service
//! is not built yet (see `docs/status.md`). [`StorageDelete`] adds delete and list, for photos.
//!
//! Requirements: OPS-010, PRIV-009, PRIV-023, PRIV-029, SEC-018.

use std::fs::{File, OpenOptions};
use std::future::Future;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use rand::TryRng;
use rand::rngs::SysRng;

use crate::base::{AdapterError, IdempotencyKey, is_safe_name};

/// Writing and reading stored objects (SEC-018 on every write).
pub trait StorageAdapter {
    /// Stores `bytes` as object `name` (`a/b/c`, each part a safe name) once.
    fn put_object(
        &self,
        idempotency: &IdempotencyKey,
        name: &str,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Result<(), AdapterError>> + Send;

    /// Reads object `name` back (restore and export).
    fn read_object(&self, name: &str)
    -> impl Future<Output = Result<Vec<u8>, AdapterError>> + Send;
}

/// PRIV-009: photo cleanup never touches PRIV-029 audit and export objects.
pub trait StorageDelete: StorageAdapter {
    /// Delete once. An absent object is success (PRIV-009, SEC-018).
    fn delete_object(
        &self,
        idempotency: &IdempotencyKey,
        name: &str,
    ) -> impl Future<Output = Result<(), AdapterError>> + Send;

    /// Published names starting with `prefix`, sorted. Never includes staging files.
    fn list_objects(
        &self,
        prefix: &str,
    ) -> impl Future<Output = Result<Vec<String>, AdapterError>> + Send;

    /// Stream published photo pages and reclaim abandoned staging files through the cutoff.
    fn sweep_photos(
        &self,
        _idempotency: &IdempotencyKey,
        _cutoff: std::time::SystemTime,
        pages: PhotoPages,
    ) -> impl Future<Output = Result<(), AdapterError>> + Send {
        send_pages(self.list_objects("photos/"), pages)
    }
}

/// Naming what is stored, for the nightly audit chain check (PRIV-029); it carries no
/// right to delete.
pub trait StorageList {
    /// Every published name starting with `prefix`. A listing that could not be read to its end is an
    /// error, never a short list.
    fn list_names(
        &self,
        prefix: &str,
    ) -> impl Future<Output = Result<Vec<String>, AdapterError>> + Send;
}

impl<S: StorageDelete + Sync> StorageList for S {
    fn list_names(
        &self,
        prefix: &str,
    ) -> impl Future<Output = Result<Vec<String>, AdapterError>> + Send {
        self.list_objects(prefix)
    }
}

/// The store that keeps files in a local folder, the only one built so far.
#[derive(Debug, Clone)]
pub struct LocalStorage {
    root: PathBuf,
}

impl LocalStorage {
    /// A store under the `file://` directory `base_url`; a missing one is made by the first write.
    /// # Errors
    ///
    /// [`AdapterError::BadConfig`] unless `base_url` is a `file://` directory URL, or when what
    /// stands there is not a directory.
    pub fn new(base_url: &str) -> Result<Self, AdapterError> {
        let url = reqwest::Url::parse(base_url).map_err(|_| AdapterError::BadConfig)?;
        let root = (url.scheme() == "file")
            .then(|| url.to_file_path().ok())
            .flatten()
            .ok_or(AdapterError::BadConfig)?;
        if root.metadata().is_ok_and(|found| !found.is_dir()) {
            return Err(AdapterError::BadConfig);
        }
        Ok(Self { root })
    }

    /// The decoded local directory used for all objects in this store.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn path(&self, name: &str) -> Result<PathBuf, AdapterError> {
        let mut path = self.root.clone();
        for part in name.split('/') {
            if !is_storable_part(part) {
                return Err(AdapterError::InvalidId);
            }
            path.push(part);
        }
        Ok(path)
    }
}

/// Steps where competing-writer tests can pause [`write_once_observed`] (TD-SEC-39).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// The attempt's own temporary file was created exclusively.
    Created,
    /// The bytes were written, synced and the file closed.
    Written,
    /// The hard link into place was tried (made, or refused by an existing object).
    Linked,
    /// The attempt removed its own temporary file.
    Removed,
}

/// Write-once publication of `bytes` at `path` in the store at `root`, then a [`sync_directory`]
/// (`sync`) of the object's folder and each one above it up to `root` (SEC-018).
/// Every `Ok` passes the sync: a new link, a same-bytes retry (the write before it may have
/// failed at its own sync) and a lost race alike, and it covers a folder any writer just made. The
/// root's own entry is the operator's.
pub(crate) fn write_once(
    (root, path): (&Path, &Path),
    bytes: &[u8],
    photo: bool,
    sync: &mut dyn FnMut(&Path) -> Result<(), AdapterError>,
) -> Result<(), AdapterError> {
    write_once_observed(path, bytes, photo, &mut |_, _| {})?;
    let folders = path.ancestors().skip(1);
    folders
        .take_while(|folder| folder.starts_with(root))
        .try_for_each(sync)
}

/// PRIV-009: removes the object at `path` and syncs its folder, so it cannot come back
/// after a crash. An object already gone syncs too, since the delete before this retry may have
/// failed at its own sync; a missing folder holds nothing.
pub(crate) fn remove_once(
    path: &Path,
    sync: &mut dyn FnMut(&Path) -> Result<(), AdapterError>,
) -> Result<(), AdapterError> {
    match std::fs::remove_file(path) {
        // A file in place of a parent means the child is absent and there is no folder to sync.
        Err(error) if error.kind() == std::io::ErrorKind::NotADirectory => return Ok(()),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(AdapterError::NotSent);
        }
        _ => {}
    }
    match path.parent() {
        Some(folder) if folder.exists() => sync(folder),
        _ => Ok(()),
    }
}

/// Each attempt creates its own temporary file `.<name>.<random>.part`
/// exclusively beside the object (dot-led, so never an object name), writes
/// it fully, syncs and closes it, then hard-links it into place: the link
/// never replaces an existing object, so a published object is always
/// complete and no racing writer can empty or change it. Bytes are compared
/// only with an object at `path`, which exists only once its publication is
/// complete; a same-bytes object is a retry and succeeds, other bytes are
/// [`AdapterError::ObjectExists`]. The attempt removes only its own temporary
/// file; a failure after the link is `OutcomeUnknown`, since the object is
/// published and a retry compares. The name survives a crash only once
/// [`write_once`] has synced its folders (SEC-018).
pub(crate) fn write_once_observed(
    path: &Path,
    bytes: &[u8],
    photo: bool,
    observe: &mut dyn FnMut(Step, &Path),
) -> Result<(), AdapterError> {
    write_with_fill(path, bytes, photo, observe, fill)
}

/// Supply the file writer separately so tests can reproduce a failed write before publication.
pub(crate) fn write_with_fill(
    path: &Path,
    bytes: &[u8],
    photo: bool,
    observe: &mut dyn FnMut(Step, &Path),
    write: impl FnOnce(File, &[u8]) -> std::io::Result<()>,
) -> Result<(), AdapterError> {
    if path.exists() {
        return same_bytes(path, bytes);
    }
    let parent = path.parent().ok_or(AdapterError::InvalidId)?;
    std::fs::create_dir_all(parent).map_err(|_| AdapterError::NotSent)?;
    let (temporary, file) = create_temporary(path)?;
    let _guard = photo.then(|| protect_photo(&temporary)).transpose()?;
    observe(Step::Created, &temporary);
    let linked = write(file, bytes).and_then(|()| {
        observe(Step::Written, &temporary);
        let result = std::fs::hard_link(&temporary, path);
        observe(Step::Linked, &temporary);
        result
    });
    let removed = std::fs::remove_file(&temporary);
    if removed.is_ok() {
        observe(Step::Removed, &temporary);
    }
    match linked {
        Ok(()) => removed.map_err(|_| AdapterError::OutcomeUnknown),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => removed
            .map_err(|_| AdapterError::NotSent)
            .and_then(|()| same_bytes(path, bytes)),
        Err(_) => Err(AdapterError::NotSent),
    }
}

/// The longest part of an object name, in bytes: the temporary file
/// `.<part>.<32 hex>.part` adds 39 bytes and must still fit a 255-byte file
/// name, so a longer part could never be written.
pub(crate) const MAX_PART: usize = 200;

/// A part of an object name: a safe name (`base::is_safe_name`, SEC-032) no
/// longer than [`MAX_PART`] bytes, so every accepted name is writable.
fn is_storable_part(part: &str) -> bool {
    part.len() <= MAX_PART && is_safe_name(part)
}

/// How many random names one attempt tries before it gives up.
const TEMPORARY_TRIES: usize = 4;

/// Creates this attempt's own temporary file beside `path` with `create_new`
/// and a 128-bit random suffix from the OS source, so no other attempt can
/// open, truncate or remove it.
fn create_temporary(path: &Path) -> Result<(PathBuf, File), AdapterError> {
    let name = path.file_name().ok_or(AdapterError::InvalidId)?;
    for _ in 0..TEMPORARY_TRIES {
        let mut suffix = [0u8; 16];
        SysRng
            .try_fill_bytes(&mut suffix)
            .map_err(|_| AdapterError::NotSent)?;
        let hex: String = suffix.iter().map(|b| format!("{b:02x}")).collect();
        let mut temporary_name = std::ffi::OsString::from(".");
        temporary_name.push(name);
        temporary_name.push(format!(".{hex}.part"));
        let temporary = path.with_file_name(temporary_name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(AdapterError::NotSent),
        }
    }
    Err(AdapterError::NotSent)
}

/// Writes all of `bytes`, syncs data and metadata, and closes the file.
fn fill(mut file: File, bytes: &[u8]) -> std::io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

/// Syncs `directory` so a new or removed name in it survives a crash.
fn sync_directory(directory: &Path) -> Result<(), AdapterError> {
    File::open(directory)
        .and_then(|handle| handle.sync_all())
        .map_err(|_| AdapterError::OutcomeUnknown)
}

/// `Ok` when the stored object at `path` holds exactly `bytes`: the length first, then the content
/// a chunk at a time, so a retry of a large export never holds a second copy of it.
fn same_bytes(path: &Path, bytes: &[u8]) -> Result<(), AdapterError> {
    let stored = File::open(path).and_then(|file| file.metadata().map(|found| (file, found)));
    let (file, found) = stored.map_err(|_| AdapterError::NotSent)?;
    if !found.is_file() {
        return Err(AdapterError::NotSent);
    }
    let same = found.len() == bytes.len() as u64
        && holds_exactly(file, bytes).map_err(|_| AdapterError::NotSent)?;
    same.then_some(()).ok_or(AdapterError::ObjectExists)
}

/// The most of a stored object [`holds_exactly`] keeps in memory.
pub(crate) const COMPARE_CHUNK: usize = 64 * 1024;

/// Whether `stored` reads as exactly `bytes`; stops at the first chunk that differs.
pub(crate) fn holds_exactly(mut stored: impl Read, bytes: &[u8]) -> std::io::Result<bool> {
    let mut chunk = vec![0; COMPARE_CHUNK];
    let mut rest = bytes;
    loop {
        let read = match stored.read(&mut chunk) {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            other => other?,
        };
        if read == 0 {
            return Ok(rest.is_empty());
        }
        match rest.strip_prefix(&chunk[..read]) {
            Some(left) => rest = left,
            None => return Ok(false),
        }
    }
}

impl StorageAdapter for LocalStorage {
    /// The name is the write-once key here, so the derived key adds nothing (SEC-018).
    async fn put_object(
        &self,
        _idempotency: &IdempotencyKey,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<(), AdapterError> {
        let path = self.path(name)?;
        let photo = name.starts_with("photos/");
        let root = self.root.clone();
        let write = move || write_once((&root, &path), &bytes, photo, &mut sync_directory);
        let written = tokio::task::spawn_blocking(write).await;
        written.map_err(|_| AdapterError::OutcomeUnknown)?
    }

    async fn read_object(&self, name: &str) -> Result<Vec<u8>, AdapterError> {
        let path = self.path(name)?;
        let read = tokio::task::spawn_blocking(move || std::fs::read(path)).await;
        read.map_err(|_| AdapterError::OutcomeUnknown)?
            .map_err(read_error)
    }
}

/// PRIV-029, LIC-008: only a missing file reads as the not-found answer (`Vendor` 404);
/// any other file-system error is [`AdapterError::OutcomeUnknown`], so a storage fault is never
/// taken for a missing object or license record.
pub(crate) fn read_error(error: std::io::Error) -> AdapterError {
    if error.kind() == std::io::ErrorKind::NotFound {
        AdapterError::Vendor {
            status: 404,
            code: None,
        }
    } else {
        AdapterError::OutcomeUnknown
    }
}

impl StorageDelete for LocalStorage {
    /// The name is the key here; deleting twice deletes once (SEC-018, PRIV-009). A failed sync is
    /// `OutcomeUnknown`, so the caller's task deletes again.
    async fn delete_object(
        &self,
        _idempotency: &IdempotencyKey,
        name: &str,
    ) -> Result<(), AdapterError> {
        let path = self.path(name)?;
        let removed =
            tokio::task::spawn_blocking(move || remove_once(&path, &mut sync_directory)).await;
        removed.map_err(|_| AdapterError::OutcomeUnknown)?
    }

    async fn list_objects(&self, prefix: &str) -> Result<Vec<String>, AdapterError> {
        let (start, folders) = self.prefix_start(prefix)?;
        let prefix = prefix.to_owned();
        let listed =
            tokio::task::spawn_blocking(move || matching_names(&start, &folders, &prefix)).await;
        let mut names = listed
            .map_err(|_| AdapterError::OutcomeUnknown)?
            .map_err(|_| AdapterError::NotSent)?;
        names.sort();
        Ok(names)
    }

    /// SEC-018: removal is keyed locally by the locked staging file. A retry skips
    /// missing files and must still publish the remaining names for reconciliation.
    async fn sweep_photos(
        &self,
        _idempotency: &IdempotencyKey,
        cutoff: std::time::SystemTime,
        pages: PhotoPages,
    ) -> Result<(), AdapterError> {
        let (start, folders) = self.prefix_start("photos/")?;
        tokio::task::spawn_blocking(move || publish_sweep(&start, &folders, cutoff, pages))
            .await
            .map_err(|_| AdapterError::OutcomeUnknown)?
            .map_err(|_| AdapterError::NotSent)
    }
}

/// Maximum number of published names per photo sweep page (PRIV-009).
pub const PHOTO_PAGE_SIZE: usize = 256;
type PhotoPages = tokio::sync::mpsc::Sender<Vec<String>>;

/// Compatibility for small stores that only implement the sorted listing API.
/// Production stores stream directly from their own underlying listing.
async fn send_pages(
    list: impl Future<Output = Result<Vec<String>, AdapterError>>,
    pages: PhotoPages,
) -> Result<(), AdapterError> {
    let mut names = list.await?.into_iter();
    while !names.as_slice().is_empty() {
        let page = names.by_ref().take(PHOTO_PAGE_SIZE).collect();
        pages.send(page).await.map_err(|_| AdapterError::NotSent)?;
    }
    Ok(())
}

impl LocalStorage {
    /// The directory a listing of `prefix` starts in and its name so far:
    /// every complete part of `prefix` (before its last `/`) must be a safe
    /// name, and the last, partial part only safe characters (SEC-032).
    fn prefix_start(&self, prefix: &str) -> Result<(PathBuf, String), AdapterError> {
        let (folders, partial) = prefix.rsplit_once('/').unwrap_or(("", prefix));
        if !partial.is_empty() && !is_storable_part(partial) {
            return Err(AdapterError::InvalidId);
        }
        if folders.is_empty() {
            return Ok((self.root.clone(), String::new()));
        }
        Ok((self.path(folders)?, format!("{folders}/")))
    }
}

/// Collect prefix matches on the blocking worker.
fn matching_names(start: &Path, folders: &str, prefix: &str) -> std::io::Result<Vec<String>> {
    let mut names = Vec::new();
    let mut collect = |name: String| {
        names.push(name);
        Ok(())
    };
    let partial = prefix.strip_prefix(folders).unwrap_or(prefix);
    list_under(start, folders, partial, &mut collect, None).map(|()| names)
}

/// Publish each full page and any final partial page on the blocking worker.
fn publish_sweep(
    start: &Path,
    folders: &str,
    cutoff: std::time::SystemTime,
    pages: PhotoPages,
) -> std::io::Result<()> {
    let mut page = Vec::with_capacity(PHOTO_PAGE_SIZE);
    let flush = |page: &mut Vec<String>| {
        pages
            .blocking_send(std::mem::take(page))
            .map_err(|_| std::io::Error::from(std::io::ErrorKind::BrokenPipe))
    };
    let mut publish = |name| {
        page.push(name);
        if page.len() == PHOTO_PAGE_SIZE {
            flush(&mut page)?;
        }
        Ok(())
    };
    list_under(start, folders, "", &mut publish, Some(cutoff))?;
    if !page.is_empty() {
        flush(&mut page)?;
    }
    Ok::<_, std::io::Error>(())
}

/// Concurrent staging cleanup may already have removed this entry.
fn discard_if_present(
    entry: &std::fs::DirEntry,
    before: std::time::SystemTime,
) -> std::io::Result<()> {
    match discard_unused(entry, before) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Visits each object file under `directory`, named `<folders><part>/…`: only names this store can
/// read and delete, without one removed while it lists;
/// during the photo sweep also reclaim old unused staging files. Do not follow links.
/// Match the partial name only in the first directory. All descendants of a matching
/// directory have the requested prefix (PRIV-009).
pub(crate) fn list_under(
    directory: &Path,
    folders: &str,
    partial: &str,
    visit: &mut dyn FnMut(String) -> std::io::Result<()>,
    cutoff: Option<std::time::SystemTime>,
) -> std::io::Result<()> {
    if cutoff.is_some() && directory.is_symlink() {
        return Ok(());
    }
    let entries = match std::fs::read_dir(directory) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        other => other?,
    };
    for entry in entries {
        let entry = entry?;
        let Some(part) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !part.starts_with(partial) {
            continue;
        }
        if !is_storable_part(&part) {
            if let Some(before) = cutoff
                && is_staging_name(&part)
            {
                discard_if_present(&entry, before)?;
            }
            continue;
        }
        let kind = match entry.file_type() {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            other => other?,
        };
        let name = format!("{folders}{part}");
        if kind.is_dir() {
            list_under(&entry.path(), &format!("{name}/"), "", visit, cutoff)?;
        } else if kind.is_file() {
            visit(name)?;
        }
    }
    Ok(())
}

/// A separate read handle holds the lock until the temporary name is removed.
/// The writer still syncs and closes before the hard link. A crash releases the lock.
fn protect_photo(path: &Path) -> Result<File, AdapterError> {
    let guard = File::open(path).and_then(|f| f.lock_shared().map(|()| f));
    guard.map_err(|_| {
        let _ = std::fs::remove_file(path);
        AdapterError::NotSent
    })
}

/// Match only the exact format created by `create_temporary`.
fn is_staging_name(part: &str) -> bool {
    let Some(stem) = part.strip_prefix('.').and_then(|s| s.strip_suffix(".part")) else {
        return false;
    };
    let Some((name, suffix)) = stem.rsplit_once('.') else {
        return false;
    };
    is_storable_part(name)
        && suffix.len() == 32
        && suffix
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// A concurrent writer or sweep keeps its file. A link already published under
/// the object name survives the unlink and follows the normal orphan policy.
fn discard_unused(entry: &std::fs::DirEntry, cutoff: std::time::SystemTime) -> std::io::Result<()> {
    if !entry.file_type()?.is_file() || entry.metadata()?.modified()? > cutoff {
        return Ok(());
    }
    let file = File::open(entry.path())?;
    match file.try_lock() {
        Ok(()) if file.metadata()?.modified()? <= cutoff => std::fs::remove_file(entry.path()),
        Ok(()) | Err(std::fs::TryLockError::WouldBlock) => Ok(()),
        Err(std::fs::TryLockError::Error(error)) => Err(error),
    }
}
