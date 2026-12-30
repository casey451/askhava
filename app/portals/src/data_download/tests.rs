//! TD-PRIV-15 (PRIV-031): the file holds only her records and no business contact detail; a
//! request waits for its own right code, is due 30 days after its stored received time and is
//! acted on once. Fake data only.

use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
use laftly_ops::api::export_audit;
use secrecy::SecretString;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;

use super::{
    Acted, DataRequest, DataRequestKind, HeldItem, RequestError, Section, confirm_request,
    download_file, open_request, resend_request_code,
};
use crate::homeowner_portal::OnFile;
use laftly_catalog::api::{Question, QuestionBank, QuestionSet};
use laftly_intake::api::JobAnswer;

use super::{answer_words, chosen, optout_words};

const CODE: &str = "123456";

/// One shared Verify service: any code it sent to her number passes, whatever it was sent
/// for (the sign-in code included); counts what reaches it, or hangs (TD-SEC-60).
#[derive(Default)]
struct Counting {
    reached: AtomicUsize,
    hang: bool,
}

impl VerifyAdapter for Counting {
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: CodeChannel,
    ) -> Result<String, AdapterError> {
        self.reached.fetch_add(1, Ordering::SeqCst);
        if self.hang {
            std::future::pending::<()>().await;
        }
        Ok("VEfake".to_owned())
    }
    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        self.reached.fetch_add(1, Ordering::SeqCst);
        if self.hang {
            std::future::pending::<()>().await;
        }
        Ok(code == CODE)
    }
}

struct FakeVerify;

impl VerifyAdapter for FakeVerify {
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: CodeChannel,
    ) -> Result<String, AdapterError> {
        Ok("VEfake".to_owned())
    }
    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        Ok(code == CODE)
    }
}

fn her() -> OnFile {
    OnFile::new(Uuid::from_u128(7), "+19285550100")
}

fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(secs).expect("time")
}

fn item(contact: u128, section: Section, words: &str) -> HeldItem {
    let (contact, words) = (Uuid::from_u128(contact), words.to_owned());
    HeldItem {
        contact,
        section,
        at: at(1_800_000_000),
        words,
    }
}

async fn actions(db: &mut PgConnection) -> Vec<String> {
    let rows = export_audit(db, 0, 100).await.expect("audit");
    rows.into_iter()
        .map(|row| row.action)
        .filter(|a| a.starts_with("portals."))
        .collect()
}

async fn open(pool: &PgPool, kind: DataRequestKind) -> DataRequest {
    let key = SecretString::from("fake-key-for-tests".to_owned());
    let now = Timestamp::now();
    let opened = open_request(pool, (&FakeVerify, &key), &her(), (kind, now)).await;
    opened.expect("open")
}

/// TD-PRIV-15: her own records only, no other person's in any of the seven sections.
#[test]
fn the_file_holds_only_her_records() {
    let items = [
        item(7, Section::Requests, "Leaky kitchen faucet"),
        item(7, Section::Quotes, "Example Plumbing: $180"),
        item(7, Section::Consent, "Texts on"),
        item(8, Section::Messages, "Someone else's words"),
    ];
    let theirs = Section::ALL.map(|section| item(8, section, "Someone else's words"));
    let items = [items.as_slice(), theirs.as_slice()].concat();
    let file = download_file(&her(), &items);
    assert!(file.contains("Leaky kitchen faucet") && file.contains("Example Plumbing"));
    assert!(file.contains("\"messages\":[]") && file.contains("Texts on"));
    assert!(!file.contains("Someone else"));
}

/// TD-PRIV-15: no business phone, email or web address leaves in the file, and `Debug` of a
/// held item prints no words.
#[test]
fn the_file_holds_no_business_contact_detail() {
    let quote = "Example Plumbing: $180. Call (928) 555-0142 or +1 928.555.0143, \
                 office@plumbing.example, https://plumbing.example or www.plumbing.example";
    let items = [
        item(7, Section::Quotes, quote),
        item(7, Section::Messages, "Text me at 555-0144 tomorrow"),
    ];
    let file = download_file(&her(), &items);
    assert!(file.contains("Example Plumbing: $180. Call [removed] or [removed],"));
    assert!(file.contains("Text me at [removed] tomorrow"));
    for gone in ["555", "@", "http", "www"] {
        assert!(!file.contains(gone), "{gone}");
    }
    assert!(!format!("{:?}", items[0]).contains("Plumbing"));
}

/// TD-PRIV-15, SEC-055: received as stored and due 30 days later; a wrong code acts on
/// nothing, the right one acts once and uses the request's code.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_request_waits_for_the_right_code(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let request = open(&pool, DataRequestKind::Delete).await;
    let due = request.received_at + SignedDuration::from_hours(30 * 24);
    assert_eq!(request.due_at(), due);
    let now = request.received_at;
    for wrong in ["654321", "12", "abcdef"] {
        let try_wrong = (request.id, wrong, now);
        let refused = confirm_request(&pool, &FakeVerify, &her(), try_wrong).await;
        assert_eq!(refused, Err(RequestError::WrongCode));
    }
    // Only the six-digit code spent a try.
    assert_eq!(challenges(&pool).await[0].1, 1);
    assert_eq!(actions(&mut db).await, ["portals.data_delete_requested"]);
    let done = confirm_request(&pool, &FakeVerify, &her(), (request.id, CODE, now)).await;
    assert!(matches!(done, Ok(Acted::Deleted(_))));
    let again = confirm_request(&pool, &FakeVerify, &her(), (request.id, CODE, now)).await;
    assert_eq!(again, Err(RequestError::NoLiveCode));
    let last = actions(&mut db).await;
    assert_eq!(
        last,
        [
            "portals.data_delete_requested",
            "portals.data_delete_confirmed"
        ]
    );
}

/// TD-PRIV-15: a right code with no open request of hers (none made, someone else's, or past
/// its due date) acts on nothing; a copy request gives the copy.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_code_without_her_open_request_acts_on_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let request = open(&pool, DataRequestKind::Copy).await;
    let now = request.received_at;
    let other = OnFile::new(Uuid::from_u128(8), "+19285550101");
    let late = request.due_at() + SignedDuration::from_secs(1);
    let cases = [
        (&her(), request.id + 1, now),
        (&other, request.id, now),
        (&her(), request.id, late),
    ];
    for (who, id, when) in cases {
        let refused = confirm_request(&pool, &FakeVerify, who, (id, CODE, when)).await;
        assert_eq!(refused, Err(RequestError::NoRequest));
    }
    assert_eq!(actions(&mut db).await, ["portals.data_copy_requested"]);
    let copy = confirm_request(&pool, &FakeVerify, &her(), (request.id, CODE, now)).await;
    assert_eq!(copy, Ok(Acted::Copy));
}

async fn challenges(pool: &PgPool) -> Vec<(String, i32, bool)> {
    let rows = sqlx::query!(
        r#"SELECT purpose, tries, used_at IS NOT NULL AS "used!" FROM portals.code_challenge ORDER BY id"#
    )
    .fetch_all(pool)
    .await
    .expect("challenges");
    rows.into_iter()
        .map(|r| (r.purpose, r.tries, r.used))
        .collect()
}

/// TD-SEC-60 (SEC-055, PRIV-031): a code that passes Verify for her number (a sign-in code)
/// confirms no request whose own challenge expired or was used; each is refused before
/// Verify is called.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_60_a_request_needs_its_own_live_challenge(pool: PgPool) {
    let (verify, key) = (Counting::default(), SecretString::from("k".to_owned()));
    let t0 = Timestamp::now();
    let delete = (DataRequestKind::Delete, t0);
    let request = open_request(&pool, (&verify, &key), &her(), delete).await;
    let late = (
        request.expect("open").id,
        CODE,
        t0 + SignedDuration::from_secs(600),
    );
    let refused = confirm_request(&pool, &verify, &her(), late).await;
    assert_eq!(refused, Err(RequestError::NoLiveCode));
    let copy = (DataRequestKind::Copy, t0);
    let request = open_request(&pool, (&verify, &key), &her(), copy).await;
    let right = (request.expect("open").id, CODE, t0);
    let copied = confirm_request(&pool, &verify, &her(), right).await;
    assert_eq!(copied, Ok(Acted::Copy));
    let used = confirm_request(&pool, &verify, &her(), right).await;
    assert_eq!(used, Err(RequestError::NoLiveCode));
    assert_eq!(verify.reached.load(Ordering::SeqCst), 3);
    let rows = [
        ("data_delete".to_owned(), 0, false),
        ("data_copy".to_owned(), 1, true),
    ];
    assert_eq!(challenges(&pool).await, rows);
}

/// TD-SEC-60 (SEC-055): a re-send inside the code's life reuses the request's challenge and
/// gives no more tries; the sixth check is refused before Verify; a re-send after expiry
/// opens a new challenge, whose right code acts.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_60_a_request_resend_gives_no_more_tries(pool: PgPool) {
    let (verify, key) = (Counting::default(), SecretString::from("k".to_owned()));
    let t0 = Timestamp::now();
    let delete = (DataRequestKind::Delete, t0);
    let id = open_request(&pool, (&verify, &key), &her(), delete)
        .await
        .expect("open")
        .id;
    for n in 0..6 {
        let when = t0 + SignedDuration::from_secs(n * 60);
        let again = resend_request_code(&pool, (&verify, &key), &her(), (id, when)).await;
        assert!(again.is_ok());
        let wrong = confirm_request(&pool, &verify, &her(), (id, "654321", t0)).await;
        let refused = [RequestError::WrongCode, RequestError::NoLiveCode][usize::from(n == 5)];
        assert_eq!(wrong, Err(refused));
    }
    assert_eq!(verify.reached.load(Ordering::SeqCst), 1 + 6 + 5);
    let fresh = t0 + SignedDuration::from_secs(600);
    assert!(
        resend_request_code(&pool, (&verify, &key), &her(), (id, fresh))
            .await
            .is_ok()
    );
    let done = confirm_request(&pool, &verify, &her(), (id, CODE, fresh)).await;
    assert!(matches!(done, Ok(Acted::Deleted(_))));
    let rows = [
        ("data_delete".to_owned(), 5, false),
        ("data_delete".to_owned(), 1, true),
    ];
    assert_eq!(challenges(&pool).await, rows);
}

/// TD-SEC-60 (AVAIL-01): with Verify hanging, an open, a re-send and a check of a
/// request leave a pool of one connection free.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_60_request_steps_hold_no_connection_across_verify(pool: PgPool) {
    let one = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(2));
    let one = one
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("pool");
    let (key, t0, she) = (SecretString::from("k".to_owned()), Timestamp::now(), her());
    let id = open(&one, DataRequestKind::Copy).await.id;
    let hung = Counting {
        hang: true,
        ..Counting::default()
    };
    let delete = (DataRequestKind::Delete, t0);
    let mut steps: [Pin<Box<dyn Future<Output = bool> + '_>>; 3] = [
        Box::pin(async {
            open_request(&one, (&hung, &key), &she, delete)
                .await
                .is_ok()
        }),
        Box::pin(async {
            let resent = resend_request_code(&one, (&hung, &key), &she, (id, t0));
            resent.await.is_ok()
        }),
        Box::pin(async {
            confirm_request(&one, &hung, &she, (id, CODE, t0))
                .await
                .is_ok()
        }),
    ];
    std::future::poll_fn(|cx| {
        for step in &mut steps {
            assert!(step.as_mut().poll(cx).is_pending(), "a step ended");
        }
        match hung.reached.load(Ordering::SeqCst) {
            3 => Poll::Ready(()),
            _ => Poll::Pending,
        }
    })
    .await;
    let mut db = one
        .acquire()
        .await
        .expect("no connection is held across Verify");
    assert_eq!(actions(&mut db).await.len(), 2);
}

/// A fake question: multiple choice with `options`, else free text.
fn question(id: &str, en: &str, options: Option<&[&str]>) -> Question {
    let options = options.map(|o| o.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
    Question {
        id: id.to_owned(),
        en: en.to_owned(),
        es: en.to_owned(),
        options_en: options.clone(),
        options_es: options,
        card_field: false,
        size_band: false,
        band_floor: Vec::new(),
        emergency: false,
        ask_if: None,
    }
}

fn set(questions: Vec<Question>) -> QuestionSet {
    QuestionSet {
        version: 1,
        kb_trade: None,
        photos: Vec::new(),
        questions,
    }
}

fn answer(question: &str, value: &str) -> JobAnswer {
    JobAnswer {
        question: question.to_owned(),
        value: value.to_owned(),
    }
}

/// CON-035: a text reads "You texted ..."; every other channel names itself.
#[test]
fn td_priv_15_optout_words_name_the_channel() {
    assert_eq!(optout_words(false, "text"), "You texted STOP");
    assert_eq!(optout_words(true, "text"), "You texted START");
    let channels = [
        ("email", "by email"),
        ("email_reply", "by a reply to one of our emails"),
        ("help_form", "through the help form"),
        ("portal", "in your account on our website"),
        ("owner", "by our team when you asked"),
        ("carrier", "by your phone carrier"),
        ("web_chat", "in the web chat"),
        ("fax", "(we have no note of how)"),
    ];
    for (channel, by) in channels {
        assert_eq!(
            optout_words(false, channel),
            format!("Texts turned off {by}")
        );
        assert_eq!(optout_words(true, channel), format!("Texts turned on {by}"));
    }
}

/// PRIV-031: a stored code reads as the option, "Not sure" or a note; never a guess.
#[test]
fn td_priv_15_chosen_reads_the_stored_code() {
    let pick = question("fixture", "Which fixture?", Some(&["Sink", "Toilet"]));
    assert_eq!(chosen(&pick, "2"), "Toilet");
    assert_eq!(chosen(&pick, "not_sure"), "Not sure");
    for code in ["0", "3", "text"] {
        assert_eq!(chosen(&pick, code), "You answered in your own words.");
    }
    let free = question("details", "Anything else?", None);
    assert_eq!(chosen(&free, "1"), "You answered in your own words.");
}

/// PRIV-031: the set holding most of her answers is used; a question no set holds,
/// and so the address row, is left out.
#[test]
fn td_priv_15_answer_words_use_the_best_set() {
    let empty = QuestionBank {
        version: 1,
        sets: std::collections::BTreeMap::new(),
    };
    assert!(answer_words(&empty, &[answer("fixture", "1")]).is_empty());
    let plumbing = set(vec![
        question(
            "fixture",
            "Which fixture? (pick one)",
            Some(&["Sink", "Toilet"]),
        ),
        question("leak", "Is it leaking?", Some(&["Yes", "No"])),
    ]);
    let roofing = set(vec![question("leak", "Roof leak?", Some(&["Yes"]))]);
    let bank = QuestionBank {
        version: 1,
        sets: [("PLB".to_owned(), plumbing), ("ROF".to_owned(), roofing)].into(),
    };
    let answers = [
        answer("fixture", "1"),
        answer("leak", "not_sure"),
        answer("address", "text"),
    ];
    assert_eq!(
        answer_words(&bank, &answers),
        [
            "Which fixture? Your answer: Sink",
            "Is it leaking? Your answer: Not sure",
        ]
    );
}
