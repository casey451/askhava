//! The queued-email drain, `messaging.email_due`, on a fresh database with a recording email
//! adapter (T470; SEC-025, OPS-038, SEC-018, PRIV-016, BIZ-019, BIZ-043, BIZ-051, SEC-024; D-3750,
//! D-3889, D-4196, D-4327, D-4670 to D-4673). Every address, ID and body is fake.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{AdapterError, Email, EmailAdapter, IdempotencyKey};
use laftly_businesses::api::{
    Acting, PHONE_STOPPED_EMAIL, Roles, WELCOME_EMAIL, add_member, add_owner, create, leave,
    remove_member,
};
use laftly_core::api::{
    Claimed, Clock, DEFAULT_MAX_ATTEMPTS, Lease, Outcome, Registry, WorkerId, claim,
};
use laftly_messaging::api::{
    ALERT_EMAIL_TEMPLATE, CODE_MARK, COVERAGE_EMAIL_TEMPLATE, DailyLimit, EMAIL_DUE_KIND,
    EXPIRED_ALERT, EmailDrain, EmailError, EmailSent, EmailTo, GIVEN_UP_ALERT, JOB_CARD_TEMPLATE,
    LINK_MARK, MARKED_ALERT, MailboxKind, OWN_RETRY, OWNER_INBOX, REFUSED_ALERT, SELF_SENDING,
    SETUP_ALERT, SIGNIN_LINK_TEMPLATE, ensure_email_due, queue_account_email, register_email_due,
    run_email_due, send_email,
};
use laftly_privacy::api::{NewContact, Vault, mailbox_for, store_contact};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tokio::sync::Notify;

/// The composition's resolver, compiled in place (the server crate is not a dependency).
#[path = r"../../../app/server/src/email_due.rs"]
mod server_email_due;
use server_email_due::NoticeAddresses;

const OWNER: &str = "pat.owner@example.test";
const MEMBER: &str = "lee.member@example.test";
const BACKUP: &str = "pat.backup@example.test";
const HOMEOWNER: &str = "ada.example@example.test";
const INBOX: &str = "owner.inbox@example.test";

type Drain = EmailDrain<Rec, NoticeAddresses>;

fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + secs).expect("time")
}

fn mins(n: i64) -> i64 {
    n * 60
}

/// One recorded provider call: key, address, subject.
type Call = (String, String, String);

/// A recording adapter answering as planted (`Ok` when nothing is planted); with a gate, the
/// first call says so and waits to be let go.
#[derive(Clone, Default)]
struct Rec {
    calls: Arc<Mutex<Vec<Call>>>,
    answers: Arc<Mutex<VecDeque<AdapterError>>>,
    /// The email IDs to answer with, in turn, before the ordinary `re_fake_<n>`.
    ids: Arc<Mutex<VecDeque<String>>>,
    gate: Option<Arc<(Notify, Notify)>>,
}

impl Rec {
    fn plant(&self, answers: impl IntoIterator<Item = AdapterError>) {
        self.answers.lock().expect("lock").extend(answers);
    }
    fn calls(&self) -> Vec<Call> {
        self.calls.lock().expect("lock").clone()
    }
}

impl EmailAdapter for Rec {
    async fn send_email(
        &self,
        key: &IdempotencyKey,
        email: &Email<'_>,
    ) -> Result<String, AdapterError> {
        let n = {
            let mut calls = self.calls.lock().expect("lock");
            let call = (
                key.as_str().to_owned(),
                email.to.to_owned(),
                email.subject.to_owned(),
            );
            calls.push(call);
            calls.len()
        };
        if let Some(gate) = self.gate.as_ref().filter(|_| n == 1) {
            gate.0.notify_one();
            gate.1.notified().await;
        }
        match self.answers.lock().expect("lock").pop_front() {
            Some(e) => Err(e),
            None => {
                let planted = self.ids.lock().expect("lock").pop_front();
                Ok(planted.unwrap_or_else(|| format!("re_fake_{n}")))
            }
        }
    }
    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

fn vendor(status: u16) -> AdapterError {
    AdapterError::Vendor { status, code: None }
}

/// A settable clock that moves `tick` after each read.
struct TestClock {
    now: Mutex<Timestamp>,
    tick: SignedDuration,
}

impl Clock for TestClock {
    fn now(&self) -> Timestamp {
        let mut now = self.now.lock().expect("lock");
        let read = *now;
        *now = read + self.tick;
        read
    }
}

struct Fix {
    pool: PgPool,
    vault: Arc<Vault>,
    mail: Rec,
    clock: Arc<TestClock>,
    drain: Arc<Drain>,
}

impl Fix {
    fn new(pool: &PgPool, mail: Rec, tick: SignedDuration) -> Self {
        let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
        let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
        let vault = Arc::new(Vault::new(&key(0x51), &key(0x61), &url).expect("vault"));
        let clock = Arc::new(TestClock {
            now: Mutex::new(at(0)),
            tick,
        });
        let resolver = NoticeAddresses::new(Arc::clone(&vault), Some(secret(INBOX)));
        let keys = (secret("fake-id-secret-for-tests"), mail.clone(), limit());
        let as_dyn: Arc<dyn Clock> = clock.clone();
        let drain = EmailDrain::new(keys, (Arc::clone(&vault), resolver), as_dyn);
        Self {
            pool: pool.clone(),
            vault,
            mail,
            clock,
            drain: Arc::new(drain),
        }
    }
    fn plain(pool: &PgPool) -> Self {
        Self::new(pool, Rec::default(), SignedDuration::ZERO)
    }
    fn set(&self, secs: i64) {
        *self.clock.now.lock().expect("lock") = at(secs);
    }
    async fn run_at(&self, secs: i64) {
        self.set(secs);
        run(&self.pool, Some(Arc::clone(&self.drain))).await;
    }
    async fn db(&self) -> sqlx::pool::PoolConnection<sqlx::Postgres> {
        self.pool.acquire().await.expect("db")
    }
}

fn secret(v: &str) -> SecretString {
    SecretString::from(v.to_owned())
}

fn limit() -> DailyLimit {
    DailyLimit::new(100, 90).expect("limit")
}

async fn run(pool: &PgPool, drain: Option<Arc<Drain>>) {
    let task = Claimed {
        id: 1,
        kind: EMAIL_DUE_KIND.to_owned(),
        payload: serde_json::json!({}),
        attempts: 1,
    };
    run_email_due(pool.clone(), drain, task).await.expect("run");
}

/// A queued row: template, recipient kind and ID, subjects, class and body, queued at `queued`.
async fn row(
    db: &mut PgConnection,
    (template, kind, to, subjects): (&str, &str, Uuid, &[Uuid]),
    (class, body): (&str, &str),
    queued: i64,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO messaging.email_outbox (idempotency_key, template_id, recipient_id, \
         recipient_kind, subject_ids, class, subject, html, plain, not_before, queued_at) VALUES \
         (encode(sha256(gen_random_uuid()::text::bytea), 'hex'), $1, $2, $3, $4, $5, \
         'Fake subject', $6, $6, to_timestamp($7), to_timestamp($7)) RETURNING id",
    )
    .bind(template)
    .bind(to)
    .bind(kind)
    .bind(subjects)
    .bind(class)
    .bind(body)
    .bind(at(queued).as_second() as f64)
    .fetch_one(db)
    .await
    .expect("row")
}

async fn card(db: &mut PgConnection, to: Uuid, business: Uuid, queued: i64) -> Uuid {
    let ids = (
        JOB_CARD_TEMPLATE,
        "business",
        to,
        &[business, Uuid::new_v4()][..],
    );
    row(db, ids, ("notice", "A fake job card"), queued).await
}

async fn exec(db: &mut PgConnection, sql: &'static str, id: Uuid, secs: i64) {
    sqlx::query(sql)
        .bind(id)
        .bind(at(secs).as_second() as f64)
        .execute(db)
        .await
        .expect("update");
}

/// Status, lease count, `first_unsure_at`, `not_before` and `claimed_at` (seconds after `at(0)`).
async fn state(db: &mut PgConnection, id: Uuid) -> (String, i16, Option<i64>, i64, Option<i64>) {
    let base = at(0).as_second();
    let r: (String, i16, Option<i64>, i64, Option<i64>) = sqlx::query_as(
        "SELECT status, lease_count, extract(epoch FROM first_unsure_at)::int8, \
         extract(epoch FROM not_before)::int8, extract(epoch FROM claimed_at)::int8 \
         FROM messaging.email_outbox WHERE id = $1",
    )
    .bind(id)
    .fetch_one(db)
    .await
    .expect("state");
    (
        r.0,
        r.1,
        r.2.map(|t| t - base),
        r.3 - base,
        r.4.map(|t| t - base),
    )
}

async fn status(db: &mut PgConnection, id: Uuid) -> String {
    state(db, id).await.0
}

async fn alerts(db: &mut PgConnection, kind: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ops.alert WHERE kind = $1")
        .bind(kind)
        .fetch_one(db)
        .await
        .expect("alerts")
}

/// A business with its owner at `OWNER` and a member at `MEMBER`: (business, owner, member,
/// owner mailbox, member mailbox).
async fn team(db: &mut PgConnection, vault: &Vault) -> (Uuid, Acting, Uuid, Uuid, Uuid) {
    let b = create(db, false, at(0)).await.expect("business");
    let (om, mm) = (
        mailbox(db, vault, OWNER).await,
        mailbox(db, vault, MEMBER).await,
    );
    let owner = Acting {
        business: b,
        member: add_owner(db, b, om, at(0)).await.expect("owner"),
    };
    let member = add_member(db, owner, mm, Roles::BOTH, at(0))
        .await
        .expect("member");
    (b, owner, member, om, mm)
}

async fn mailbox(db: &mut PgConnection, vault: &Vault, address: &str) -> Uuid {
    mailbox_for(db, vault, address).await.expect("mailbox")
}

async fn homeowner(db: &mut PgConnection, vault: &Vault, email: Option<&str>) -> Uuid {
    let new = NewContact {
        name: Some(secret("Ada Example")),
        phone: Some(secret("+19285550142")),
        email: email.map(secret),
        address: None,
        onsite_contact: None,
    };
    store_contact(db, vault, &new).await.expect("contact")
}

/// A subscriber keeping every event's and span's fields as text, to search for addresses.
struct Capture(Arc<Mutex<Vec<String>>>);
struct Line(String);

impl tracing::field::Visit for Line {
    fn record_debug(&mut self, f: &tracing::field::Field, v: &dyn std::fmt::Debug) {
        let _ = write!(self.0, "{}={v:?} ", f.name());
    }
}

impl tracing::Subscriber for Capture {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, s: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        let mut line = Line(String::new());
        s.record(&mut line);
        self.0.lock().expect("lock").push(line.0);
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, r: &tracing::span::Record<'_>) {
        let mut line = Line(String::new());
        r.record(&mut line);
        self.0.lock().expect("lock").push(line.0);
    }
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, e: &tracing::Event<'_>) {
        let mut line = Line(String::new());
        e.record(&mut line);
        self.0.lock().expect("lock").push(line.0);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// A queued homeowner email and a queued business notice each go once to the right address, the
/// next run is queued, a second run sends nothing, and no address reaches any log line.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn each_queued_email_goes_once_to_its_address_and_no_address_is_logged(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let her = homeowner(&mut db, &f.vault, Some(HOMEOWNER)).await;
    let mine = row(
        &mut db,
        ("pick_lapsed", "homeowner", her, &[b]),
        ("notice", "Fake"),
        0,
    )
    .await;
    let theirs = card(&mut db, om, b, 0).await;
    let lines = Arc::new(Mutex::new(Vec::new()));
    let guard = tracing::subscriber::set_default(Capture(Arc::clone(&lines)));
    f.run_at(1).await;
    f.run_at(mins(3)).await;
    drop(guard);
    let to: Vec<String> = f.mail.calls().into_iter().map(|c| c.1).collect();
    assert_eq!(to.len(), 2, "{to:?}");
    assert!(to.contains(&HOMEOWNER.to_owned()) && to.contains(&OWNER.to_owned()));
    for id in [mine, theirs] {
        assert_eq!(status(&mut db, id).await, "sent");
    }
    let next: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(EMAIL_DUE_KIND)
        .fetch_one(&mut *db)
        .await
        .expect("tasks");
    assert_eq!(next, 2, "each run queues its next");
    let logged = lines.lock().expect("lock").join("\n");
    for address in [HOMEOWNER, OWNER] {
        assert!(!logged.contains(address), "an address was logged");
    }
}

/// Run the single due task under the queue's real claim and failure rules.
async fn run_scheduled(f: &Fix, registry: &Registry, owner: WorkerId, now: i64) -> Outcome {
    f.set(now);
    let mut tasks = claim(&f.pool, owner, at(now), SignedDuration::from_mins(1), 10)
        .await
        .expect("claim");
    assert_eq!(tasks.len(), 1);
    let task = tasks.pop().expect("one run");
    assert_eq!(task.kind, EMAIL_DUE_KIND);
    registry
        .run(&f.pool, &*f.clock, owner, task, Lease::WORKER)
        .await
        .expect("task result")
}

/// Fail only the successor inserts, leaving leased task updates and retries
/// working. An independent schedule check must respect the retry delay.
async fn exhaust_schedule(f: &Fix, registry: &Registry, owner: WorkerId) -> i64 {
    let mut db = f.db().await;
    ensure_email_due(&mut db, at(0)).await.expect("seed");
    sqlx::query("ALTER TABLE core.task ADD CONSTRAINT refuse_next CHECK (kind <> 'messaging.email_due' OR attempts > 0) NOT VALID")
        .execute(&mut *db).await.expect("stop scheduling");
    let mut now = 0;
    for _ in 1..DEFAULT_MAX_ATTEMPTS {
        let Outcome::Retry(retry) = run_scheduled(f, registry, owner, now).await else {
            panic!("expected backoff");
        };
        now = retry.as_second() - at(0).as_second();
        ensure_email_due(&mut db, at(now - 1))
            .await
            .expect("still pending");
    }
    assert_eq!(run_scheduled(f, registry, owner, now).await, Outcome::Dead);
    assert!(f.mail.calls().is_empty());
    assert!(ensure_email_due(&mut db, at(now + 60)).await.is_err());
    sqlx::query("ALTER TABLE core.task DROP CONSTRAINT refuse_next")
        .execute(&mut *db)
        .await
        .expect("restore scheduling");
    now + 120
}

/// JOB-006, L-2132: no restart. Two workers observe recovery at different
/// minute keys. One run drains the backlog and leaves one successor.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn exhausted_chain_recovers_once_after_inserts_resume(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let email = card(&mut db, OWNER_INBOX, Uuid::new_v4(), 0).await;
    let mut registry = Registry::new();
    register_email_due(&mut registry, Some(Arc::clone(&f.drain)));
    let owner = WorkerId::new(&pool).await.expect("worker");
    let now = exhaust_schedule(&f, &registry, owner).await;
    let mut other = f.db().await;
    let (one, two) = tokio::join!(
        ensure_email_due(&mut db, at(now)),
        ensure_email_due(&mut other, at(now + 60))
    );
    one.expect("first worker");
    two.expect("second worker");
    drop(other);
    assert_eq!(
        run_scheduled(&f, &registry, owner, now + 60).await,
        Outcome::Done
    );
    assert_eq!(status(&mut db, email).await, "sent");
    assert_eq!(
        run_scheduled(&f, &registry, owner, now + 120).await,
        Outcome::Done
    );
    assert_eq!(f.mail.calls().len(), 1);
    let counts: (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE dead_at IS NOT NULL),
         count(*) FILTER (WHERE dead_at IS NULL AND done_at IS NULL)
         FROM core.task WHERE kind = $1",
    )
    .bind(EMAIL_DUE_KIND)
    .fetch_one(&mut *db)
    .await
    .expect("schedule");
    assert_eq!(counts, (1, 1));
}

/// BIZ-043: a member's verified backup gets the notice queued to it; a removed backup does not.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_verified_backup_gets_its_notice_and_a_removed_one_does_not(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, owner, member, _, _) = team(&mut db, &f.vault).await;
    let backup = mailbox(&mut db, &f.vault, BACKUP).await;
    let gone = mailbox(&mut db, &f.vault, "old.backup@example.test").await;
    for (who, mb, removed) in [(owner.member, backup, false), (member, gone, true)] {
        sqlx::query(
            "INSERT INTO businesses.backup_address (business_id, member_id, mailbox_id, \
             requested_by, sent_at, verified_at, removed_at) VALUES ($1, $2, $3, $2, now(), now(), \
             CASE WHEN $4 THEN now() END)",
        )
        .bind(b)
        .bind(who)
        .bind(mb)
        .bind(removed)
        .execute(&mut *db)
        .await
        .expect("backup");
    }
    let (to_backup, to_gone) = (
        card(&mut db, backup, b, 0).await,
        card(&mut db, gone, b, 0).await,
    );
    f.run_at(1).await;
    let to: Vec<String> = f.mail.calls().into_iter().map(|c| c.1).collect();
    assert_eq!(to, [BACKUP.to_owned()]);
    assert_eq!(status(&mut db, to_backup).await, "sent");
    assert_eq!(status(&mut db, to_gone).await, "dropped");
}

/// BIZ-051, SEC-024: a notice to a removed member or a business that left is dropped unsent; a
/// mailbox shared by two businesses gets only its current one's notices; a row naming no
/// business is dropped.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn notices_to_a_removed_member_or_a_business_that_left_are_dropped(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, owner, member, _, mm) = team(&mut db, &f.vault).await;
    let other = create(&mut db, false, at(0)).await.expect("business");
    add_owner(&mut db, other, mm, at(0)).await.expect("owner");
    let (stays, left_one) = (
        card(&mut db, mm, other, 0).await,
        card(&mut db, mm, b, 0).await,
    );
    let nobody = card(&mut db, mm, Uuid::new_v4(), 0).await;
    remove_member(&mut db, owner, member, at(1))
        .await
        .expect("removed");
    let third = create(&mut db, false, at(0)).await.expect("business");
    let pat = mailbox(&mut db, &f.vault, "sam.left@example.test").await;
    add_owner(&mut db, third, pat, at(0)).await.expect("owner");
    let left = card(&mut db, pat, third, 0).await;
    leave(&mut db, third, at(1)).await.expect("left");
    f.run_at(2).await;
    let to: Vec<String> = f.mail.calls().into_iter().map(|c| c.1).collect();
    assert_eq!(
        to,
        [MEMBER.to_owned()],
        "only the current business's notice"
    );
    assert_eq!(status(&mut db, stays).await, "sent");
    for id in [left_one, nobody, left] {
        assert_eq!(status(&mut db, id).await, "dropped");
    }
}

/// Two workers' leases over the same rows, run at once, make one provider call per row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn two_workers_at_once_make_one_call_per_row(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    for _ in 0..5 {
        card(&mut db, om, b, 0).await;
    }
    f.set(1);
    let (one, two) = (Some(Arc::clone(&f.drain)), Some(Arc::clone(&f.drain)));
    tokio::join!(run(&pool, one), run(&pool, two));
    let keys: std::collections::BTreeSet<String> =
        f.mail.calls().into_iter().map(|c| c.0).collect();
    assert_eq!((f.mail.calls().len(), keys.len()), (5, 5));
}

/// A second worker that runs after the first committed its lease but before its send finished
/// takes none of the first's rows.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_second_worker_mid_send_takes_none_of_the_leased_rows(pool: PgPool) {
    let gate = Arc::new((Notify::new(), Notify::new()));
    let mail = Rec {
        gate: Some(Arc::clone(&gate)),
        ..Rec::default()
    };
    let f = Fix::new(&pool, mail, SignedDuration::ZERO);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    for _ in 0..3 {
        card(&mut db, om, b, 0).await;
    }
    f.set(1);
    let second = async {
        gate.0.notified().await;
        run(&pool, Some(Arc::clone(&f.drain))).await;
        let during = f.mail.calls().len();
        gate.1.notify_one();
        during
    };
    let (_, during) = tokio::join!(run(&pool, Some(Arc::clone(&f.drain))), second);
    assert_eq!(during, 1, "the second worker sent nothing");
    assert_eq!(f.mail.calls().len(), 3);
}

/// A `sending` row under a fresh lease is not taken; under a stale one it is, with the same key.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_fresh_lease_is_kept_and_a_stale_one_is_retaken_under_the_same_key(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let id = card(&mut db, om, b, 0).await;
    f.mail.plant([vendor(500)]);
    f.run_at(0).await;
    let lease = "UPDATE messaging.email_outbox SET status = 'sending', claimed_at = to_timestamp($2) WHERE id = $1";
    exec(&mut db, lease, id, mins(9)).await;
    f.run_at(mins(10)).await;
    assert_eq!(f.mail.calls().len(), 1, "a fresh lease is not taken");
    f.run_at(mins(14) + 1).await;
    let calls = f.mail.calls();
    assert_eq!(calls.len(), 2, "a stale lease is taken");
    assert_eq!(calls[0].0, calls[1].0, "the same key");
    assert_eq!(status(&mut db, id).await, "sent");
}

/// A 429 holds the row with no lease and no unsure mark; it waits for its `not_before` and goes;
/// a `dropped` row is never held or sent; a later `not_before` waits.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_held_row_waits_for_its_time_and_a_dropped_row_never_goes(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let held = card(&mut db, om, b, 0).await;
    let later = card(&mut db, om, b, 0).await;
    exec(
        &mut db,
        "UPDATE messaging.email_outbox SET not_before = to_timestamp($2) WHERE id = $1",
        later,
        mins(30),
    )
    .await;
    let dropped = row(
        &mut db,
        ("open_cards", "business", om, &[b]),
        ("bulk", "Fake"),
        0,
    )
    .await;
    let drop = "UPDATE messaging.email_outbox SET status = 'dropped', subject = NULL, html = NULL, \
                plain = NULL WHERE id = $1 AND $2::float8 IS NOT NULL";
    exec(&mut db, drop, dropped, 0).await;
    f.mail.plant([vendor(429)]);
    f.run_at(0).await;
    let s = state(&mut db, held).await;
    assert_eq!((s.0.as_str(), s.2, s.3, s.4), ("queued", None, 60, None));
    f.run_at(30).await;
    assert_eq!(f.mail.calls().len(), 1, "it waits for its time");
    f.run_at(61).await;
    assert_eq!(status(&mut db, held).await, "sent");
    assert_eq!(
        status(&mut db, later).await,
        "queued",
        "a later not_before waits"
    );
    let full = DailyLimit::new(1, 1).expect("limit");
    let keys = (&secret("fake-id-secret-for-tests"), &f.mail, full);
    let again = send_email(&mut db, keys, dropped, EmailTo::Business(OWNER), at(62)).await;
    // L-2120: a dropped email is over; it is never said to be waiting.
    assert_eq!(again, Err(EmailError::Refused));
    let s = state(&mut db, dropped).await;
    assert_eq!((s.0.as_str(), s.3), ("dropped", 0), "never held");
    f.run_at(mins(31)).await;
    assert_eq!(f.mail.calls().len(), 3, "the dropped row never goes");
}

/// Completed sends today, before the next drain takes any leases.
async fn seed_sent(db: &mut PgConnection, n: i32, when: i64) {
    sqlx::query(
        "INSERT INTO messaging.email_outbox (idempotency_key, template_id, recipient_id, \
         recipient_kind, subject_ids, class, status, provider_id, not_before, queued_at, sent_at) \
         SELECT encode(sha256(n::text::bytea), 'hex'), 'job_card_notice', gen_random_uuid(), \
         'business', '{}', 'notice', 'sent', 're_old', to_timestamp($1), to_timestamp($1), \
         to_timestamp($1) FROM generate_series(1, $2::int) AS n",
    )
    .bind(at(when).as_second() as f64)
    .bind(n)
    .execute(db)
    .await
    .expect("sent today");
}

/// OPS-038: above the hold share a bulk row waits for the reset while a job card still goes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_bulk_row_waits_above_the_hold_share_while_a_job_card_goes(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    seed_sent(&mut db, 91, 0).await;
    let bulk = row(
        &mut db,
        ("open_cards", "business", om, &[b]),
        ("bulk", "Fake"),
        0,
    )
    .await;
    let job = card(&mut db, om, b, 0).await;
    f.run_at(1).await;
    assert_eq!(f.mail.calls().len(), 1);
    assert_eq!(status(&mut db, job).await, "sent");
    let s = state(&mut db, bulk).await;
    assert_eq!(s.0, "queued");
    assert!(s.3 > mins(1), "held until the reset");
}

/// OPS-038: one distinct bulk email, including a unique object in its key.
async fn bulk_email(db: &mut PgConnection, member: Uuid, business: Uuid) -> Uuid {
    row(
        db,
        (
            "open_cards",
            "business",
            member,
            &[business, Uuid::new_v4()],
        ),
        ("bulk", "Fake"),
        0,
    )
    .await
}

/// L-2119: a second drain runs during the first bulk call, at exactly 90 of 100.
/// Its bulk email waits through midnight UTC while its job card goes immediately.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn simultaneous_bulk_uses_one_place_and_leaves_job_cards_independent(pool: PgPool) {
    let gate = Arc::new((Notify::new(), Notify::new()));
    let mail = Rec {
        gate: Some(Arc::clone(&gate)),
        ..Rec::default()
    };
    let f = Fix::new(&pool, mail, SignedDuration::ZERO);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    seed_sent(&mut db, 90, 0).await;
    let first = bulk_email(&mut db, om, b).await;
    let second = async {
        gate.0.notified().await;
        let other = bulk_email(&mut db, om, b).await;
        let job = card(&mut db, om, b, 0).await;
        f.run_at(2).await;
        assert_eq!(status(&mut db, job).await, "sent");
        assert_eq!(status(&mut db, other).await, "queued");
        assert_eq!(f.mail.calls().len(), 2);
        gate.1.notify_one();
        other
    };
    let (_, other) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(f.run_at(1), second)
    })
    .await
    .expect("the provider call cannot hold the admission lock");
    assert_eq!(status(&mut db, first).await, "sent");
    let reset = laftly_messaging::api::next_reset(at(1)).as_second() - at(0).as_second();
    assert_eq!(state(&mut db, other).await.3, reset);
    f.run_at(reset).await;
    assert_eq!(status(&mut db, other).await, "sent");
    assert_eq!(f.mail.calls().len(), 3);
}

/// A definite failure frees its place. An unknown outcome keeps one place
/// during backoff, and its own idempotent retry can still use it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn bulk_retry_reuses_one_reservation_after_unknown_delivery(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    seed_sent(&mut db, 90, 0).await;
    let refused = bulk_email(&mut db, om, b).await;
    f.mail.plant([vendor(422), vendor(500)]);
    f.run_at(1).await;
    assert_eq!(status(&mut db, refused).await, "dropped");
    let unsure = bulk_email(&mut db, om, b).await;
    f.run_at(2).await;
    assert_eq!(state(&mut db, unsure).await.2, Some(2));
    let other = bulk_email(&mut db, om, b).await;
    f.run_at(3).await;
    assert_eq!(f.mail.calls().len(), 2);
    f.run_at(62).await;
    let calls = f.mail.calls();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[1].0, calls[2].0);
    assert_eq!(status(&mut db, unsure).await, "sent");
    assert_eq!(status(&mut db, other).await, "queued");
}

/// L-2119: a crashed send still owns one place, including while its lease is
/// retaken. The retry uses it, and the rest of the leased batch waits.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn stale_bulk_reservation_recovers_at_the_boundary(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    seed_sent(&mut db, 90, 0).await;
    let abandoned = bulk_email(&mut db, om, b).await;
    let other = bulk_email(&mut db, om, b).await;
    let lease = "UPDATE messaging.email_outbox SET status = 'sending', claimed_at = to_timestamp($2) WHERE id = $1";
    exec(&mut db, lease, abandoned, 1).await;
    f.run_at(mins(6)).await;
    assert_eq!(f.mail.calls().len(), 1);
    assert_eq!(status(&mut db, abandoned).await, "sent");
    assert_eq!(state(&mut db, abandoned).await.2, Some(1));
    assert_eq!(status(&mut db, other).await, "queued");
}

/// D-4327, OPS-038: return unstarted leases at midnight. The next run counts
/// against the new day and an unknown result keeps that run's exact lease time.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn unstarted_bulk_lease_does_not_cross_utc_midnight(pool: PgPool) {
    let f = Fix::new(&pool, Rec::default(), SignedDuration::from_secs(7));
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    seed_sent(&mut db, 91, 0).await;
    let id = bulk_email(&mut db, om, b).await;
    let reset = laftly_messaging::api::next_reset(at(0)).as_second() - at(0).as_second();
    f.run_at(reset - 2).await;
    let s = state(&mut db, id).await;
    assert_eq!((s.0.as_str(), s.2, s.4), ("queued", None, None));
    assert!(f.mail.calls().is_empty());
    f.mail.plant([vendor(500)]);
    f.run_at(reset).await;
    assert_eq!(f.mail.calls().len(), 1);
    assert_eq!(state(&mut db, id).await.2, Some(reset));
    f.run_at(reset + mins(2)).await;
    assert_eq!(status(&mut db, id).await, "sent");
}

/// L-2204, SEC-018: an accepted email whose ID can't be stored is still sent once: its row settles,
/// its words go and no later run sends it again. An ID of the longest length kept is kept as given.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_unusable_provider_id_never_sends_an_email_twice(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let longest = "r".repeat(128);
    for (n, given) in [String::new(), "r".repeat(129), longest.clone()]
        .into_iter()
        .enumerate()
    {
        f.mail.ids.lock().expect("lock").push_back(given.clone());
        let id = bulk_email(&mut db, om, b).await;
        f.run_at(0).await;
        f.run_at(mins(30)).await;
        assert_eq!(f.mail.calls().len(), n + 1, "sent once");
        let (status, kept, cleared): (String, String, bool) = sqlx::query_as(
            "SELECT status, provider_id, subject IS NULL AND html IS NULL AND plain IS NULL \
             FROM messaging.email_outbox WHERE id = $1",
        )
        .bind(id)
        .fetch_one(&mut *db)
        .await
        .expect("row");
        assert_eq!((status.as_str(), cleared), ("sent", true));
        let expected = if given == longest {
            given
        } else {
            format!("unreadable.{id}")
        };
        assert_eq!(kept, expected);
    }
}

/// L-2119: first unsure is the idempotency deadline anchor, not the latest
/// possible charge. The second day's uncertainty survives backoff and drop.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn overnight_unknown_retry_still_counts_after_recipient_leaves(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, owner, member, om, mm) = team(&mut db, &f.vault).await;
    let reset = laftly_messaging::api::next_reset(at(0)).as_second() - at(0).as_second();
    let id = bulk_email(&mut db, mm, b).await;
    f.mail.plant([vendor(500), vendor(500)]);
    f.run_at(reset - 60).await;
    seed_sent(&mut db, 90, reset).await;
    f.run_at(reset).await;
    assert_eq!(f.mail.calls().len(), 2);
    assert_eq!(state(&mut db, id).await.2, Some(reset - 60));
    let during = bulk_email(&mut db, om, b).await;
    f.run_at(reset + 1).await;
    assert_eq!(f.mail.calls().len(), 2);
    assert_eq!(status(&mut db, during).await, "queued");
    remove_member(&mut db, owner, member, at(reset + 2))
        .await
        .expect("removed");
    f.run_at(reset + mins(2)).await;
    assert_eq!(status(&mut db, id).await, "dropped");
    let after = bulk_email(&mut db, om, b).await;
    f.run_at(reset + mins(3)).await;
    assert_eq!(f.mail.calls().len(), 2);
    assert_eq!(status(&mut db, after).await, "queued");
}

/// A stale second-day send whose recipient has gone also keeps its possible
/// charge when the drain retakes and drops it without another provider call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn stale_unknown_retry_keeps_its_new_day_reservation(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, owner, member, om, mm) = team(&mut db, &f.vault).await;
    let reset = laftly_messaging::api::next_reset(at(0)).as_second() - at(0).as_second();
    let id = bulk_email(&mut db, mm, b).await;
    f.mail.plant([vendor(500)]);
    f.run_at(reset - 60).await;
    seed_sent(&mut db, 90, reset).await;
    let lease = "UPDATE messaging.email_outbox SET status = 'sending', claimed_at = to_timestamp($2) WHERE id = $1";
    exec(&mut db, lease, id, reset).await;
    remove_member(&mut db, owner, member, at(reset + 1))
        .await
        .expect("removed");
    f.run_at(reset + mins(6)).await;
    let s = state(&mut db, id).await;
    assert_eq!((s.0.as_str(), s.2), ("dropped", Some(reset - 60)));
    let other = bulk_email(&mut db, om, b).await;
    f.run_at(reset + mins(7)).await;
    assert_eq!(status(&mut db, other).await, "queued");
    assert_eq!(f.mail.calls().len(), 1);
}

/// If the provider accepted but the sent write failed, backing off must
/// preserve both the retry deadline and capacity until a same-key retry.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_sent_write_does_not_admit_another_bulk_email(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    seed_sent(&mut db, 90, 0).await;
    let id = bulk_email(&mut db, om, b).await;
    sqlx::query("ALTER TABLE messaging.email_outbox ADD CONSTRAINT refuse_sent CHECK (status <> 'sent') NOT VALID")
        .execute(&mut *db).await.expect("block sent write");
    f.run_at(1).await;
    sqlx::query("ALTER TABLE messaging.email_outbox DROP CONSTRAINT refuse_sent")
        .execute(&mut *db)
        .await
        .expect("restore sent write");
    assert_eq!(state(&mut db, id).await.2, Some(1));
    let other = bulk_email(&mut db, om, b).await;
    f.run_at(2).await;
    assert_eq!(status(&mut db, other).await, "queued");
    assert_eq!(f.mail.calls().len(), 1);
    f.run_at(61).await;
    let calls = f.mail.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].0, calls[1].0);
    assert_eq!(status(&mut db, id).await, "sent");
}

/// D-4196: a self-sending row is never taken unheld; a held welcome goes once after its time; a
/// held coverage notice goes to the owner inbox; a held sign-in link is dropped with no alert;
/// an owner alert row is never taken, held or not.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn self_sending_rows_go_only_when_held_and_owner_alerts_never(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let unheld = row(
        &mut db,
        (PHONE_STOPPED_EMAIL, "business", om, &[b]),
        ("notice", "Fake"),
        0,
    )
    .await;
    let welcome = row(
        &mut db,
        (WELCOME_EMAIL, "business", om, &[b]),
        ("notice", "Fake"),
        0,
    )
    .await;
    let cover = row(
        &mut db,
        (COVERAGE_EMAIL_TEMPLATE, "business", OWNER_INBOX, &[b]),
        ("notice", "Fake"),
        0,
    )
    .await;
    let link = format!("Your link: {LINK_MARK}");
    let signin = row(
        &mut db,
        (SIGNIN_LINK_TEMPLATE, "business", om, &[b]),
        ("notice", &link),
        0,
    )
    .await;
    let alert = row(
        &mut db,
        (ALERT_EMAIL_TEMPLATE, "business", om, &[b]),
        ("notice", "Fake"),
        0,
    )
    .await;
    let hold = "UPDATE messaging.email_outbox SET waiting_for = 'daily_limit', \
                not_before = to_timestamp($2) WHERE id = $1";
    for id in [welcome, cover, signin, alert] {
        exec(&mut db, hold, id, mins(10)).await;
    }
    f.run_at(mins(5)).await;
    assert!(f.mail.calls().is_empty(), "nothing before its time");
    f.run_at(mins(11)).await;
    f.run_at(mins(20)).await;
    let to: Vec<String> = f.mail.calls().into_iter().map(|c| c.1).collect();
    assert_eq!(to.len(), 2, "{to:?}");
    assert!(to.contains(&OWNER.to_owned()) && to.contains(&INBOX.to_owned()));
    for (id, want) in [
        (welcome, "sent"),
        (cover, "sent"),
        (signin, "dropped"),
        (unheld, "queued"),
        (alert, "queued"),
    ] {
        assert_eq!(status(&mut db, id).await, want);
    }
    assert_eq!(
        alerts(&mut db, MARKED_ALERT).await,
        0,
        "an expired link raises nothing"
    );
}

/// SEC-024, D-4671: a held "notice address changed" email to the member's old address, which no
/// member has any more, goes once after its time; one for a business that left is dropped.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_held_address_changed_email_goes_to_the_old_address(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, owner, _, om, _) = team(&mut db, &f.vault).await;
    let moved_to = mailbox(&mut db, &f.vault, "pat.new@example.test").await;
    sqlx::query("UPDATE businesses.team_member SET mailbox_id = $2 WHERE id = $1")
        .bind(owner.member)
        .bind(moved_to)
        .execute(&mut *db)
        .await
        .expect("moved");
    let gone = create(&mut db, false, at(0)).await.expect("business");
    let sam = mailbox(&mut db, &f.vault, "sam.left@example.test").await;
    let changed = "business_address_changed";
    let (told, left) = (
        row(
            &mut db,
            (changed, "business", om, &[b, Uuid::new_v4()]),
            ("notice", "Fake"),
            0,
        )
        .await,
        row(
            &mut db,
            (changed, "business", sam, &[gone, Uuid::new_v4()]),
            ("notice", "Fake"),
            0,
        )
        .await,
    );
    leave(&mut db, gone, at(1)).await.expect("left");
    let hold = "UPDATE messaging.email_outbox SET waiting_for = 'daily_limit', \
                not_before = to_timestamp($2) WHERE id = $1";
    for id in [told, left] {
        exec(&mut db, hold, id, mins(10)).await;
    }
    f.run_at(mins(5)).await;
    assert!(f.mail.calls().is_empty(), "nothing before its time");
    f.run_at(mins(11)).await;
    f.run_at(mins(20)).await;
    let to: Vec<String> = f.mail.calls().into_iter().map(|c| c.1).collect();
    assert_eq!(to, [OWNER.to_owned()], "once, to the old address");
    assert_eq!(status(&mut db, told).await, "sent");
    assert_eq!(status(&mut db, left).await, "dropped");
}

/// The self-sending list names every handler's own template.
#[test]
fn the_self_sending_list_names_every_own_sender() {
    for t in [
        WELCOME_EMAIL,
        PHONE_STOPPED_EMAIL,
        SIGNIN_LINK_TEMPLATE,
        COVERAGE_EMAIL_TEMPLATE,
    ] {
        assert!(SELF_SENDING.contains(&t), "{t}");
    }
    assert!(OWN_RETRY.iter().all(|t| SELF_SENDING.contains(t)));
    assert!(!SELF_SENDING.contains(&JOB_CARD_TEMPLATE));
}

/// A row holding `LINK_MARK` or `CODE_MARK` is dropped with one alert and never sent.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_marked_row_is_dropped_with_one_alert_and_never_sent(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let mut ids = Vec::new();
    for mark in [LINK_MARK, CODE_MARK] {
        let body = format!("Fake card {mark}");
        ids.push(
            row(
                &mut db,
                (JOB_CARD_TEMPLATE, "business", om, &[b]),
                ("notice", &body),
                0,
            )
            .await,
        );
    }
    f.run_at(1).await;
    f.run_at(mins(5)).await;
    assert!(f.mail.calls().is_empty());
    for id in ids {
        assert_eq!(status(&mut db, id).await, "dropped");
    }
    assert_eq!(alerts(&mut db, MARKED_ALERT).await, 2);
}

/// Two of each pre-delivery terminal case, including stale sends past the unsure deadline.
async fn pending_drops(f: &Fix, now: i64) -> Vec<(Uuid, &'static str)> {
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let mut rows = Vec::new();
    for mark in [LINK_MARK, CODE_MARK] {
        let marked = row(
            &mut db,
            (JOB_CARD_TEMPLATE, "business", om, &[b]),
            ("notice", mark),
            now,
        )
        .await;
        let expired = card(&mut db, om, b, 0).await;
        let unsure = card(&mut db, om, b, now - mins(24 * 60)).await;
        exec(
            &mut db,
            "UPDATE messaging.email_outbox SET status = 'sending', claimed_at = to_timestamp($2) WHERE id = $1",
            unsure,
            now - mins(24 * 60),
        )
        .await;
        rows.extend([
            (marked, MARKED_ALERT),
            (expired, EXPIRED_ALERT),
            (unsure, GIVEN_UP_ALERT),
        ]);
    }
    rows
}

/// L-2135: a failed alert must leave the unsent row available for a later drain.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pre_delivery_drops_retry_until_their_alert_is_recorded(pool: PgPool) {
    let f = Fix::plain(&pool);
    let now = mins(72 * 60);
    let rows = pending_drops(&f, now).await;
    let mut db = f.db().await;
    sqlx::query(
        "ALTER TABLE ops.alert ADD CONSTRAINT reject_drop_alert CHECK \
         (kind NOT IN ('messaging.email_marked', 'messaging.email_given_up', 'messaging.email_expired'))",
    )
    .execute(&mut *db)
    .await
    .expect("block drop alerts");
    f.run_at(now).await;
    for &(id, kind) in &rows {
        assert_eq!(status(&mut db, id).await, "queued", "{kind}");
        assert!(has_bodies(&mut db, id).await);
        assert_eq!(alerts(&mut db, kind).await, 0);
    }
    sqlx::query("ALTER TABLE ops.alert DROP CONSTRAINT reject_drop_alert")
        .execute(&mut *db)
        .await
        .expect("restore drop alerts");
    f.run_at(now + mins(6)).await;
    f.run_at(now + mins(12)).await;
    assert!(f.mail.calls().is_empty());
    for (id, kind) in rows {
        assert_eq!(status(&mut db, id).await, "dropped", "{kind}");
        assert!(!has_bodies(&mut db, id).await);
        let subject = (kind != EXPIRED_ALERT).then_some(id);
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM ops.alert WHERE kind = $1 AND severity = 'high' \
             AND subject_id IS NOT DISTINCT FROM $2",
        )
        .bind(kind)
        .bind(subject)
        .fetch_one(&mut *db)
        .await
        .expect("drop alert");
        assert_eq!(count, 1, "{kind}");
    }
    assert_eq!(alerts(&mut db, MARKED_ALERT).await, 2);
    assert_eq!(alerts(&mut db, GIVEN_UP_ALERT).await, 2);
    assert_eq!(alerts(&mut db, EXPIRED_ALERT).await, 1);
}

/// With no provider a run leases, sends and marks nothing and queues no next run; a homeowner
/// with no address on file is dropped (D-3889).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn with_no_provider_nothing_changes_and_no_address_drops(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let her = homeowner(&mut db, &f.vault, None).await;
    let id = row(
        &mut db,
        ("pick_lapsed", "homeowner", her, &[her]),
        ("notice", "Fake"),
        0,
    )
    .await;
    run(&pool, None).await;
    let tasks: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(EMAIL_DUE_KIND)
        .fetch_one(&mut *db)
        .await
        .expect("tasks");
    assert_eq!(
        (state(&mut db, id).await, tasks),
        (("queued".to_owned(), 0, None, 0, None), 0)
    );
    f.run_at(1).await;
    assert_eq!(status(&mut db, id).await, "dropped");
    assert!(f.mail.calls().is_empty());
}

/// D-4327: a 400 and a 422 each drop the row after one call with one alert; no later call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_400_or_422_drops_the_row_with_one_alert(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let ids = [card(&mut db, om, b, 0).await, card(&mut db, om, b, 1).await];
    f.mail.plant([vendor(400), vendor(422)]);
    f.run_at(2).await;
    f.run_at(mins(90)).await;
    assert_eq!(f.mail.calls().len(), 2);
    for id in ids {
        assert_eq!(status(&mut db, id).await, "dropped");
    }
    assert_eq!(alerts(&mut db, REFUSED_ALERT).await, 2);
}

/// D-4327: 500s over 22 h 59 min keep the row backing off under one key, its first unsure time
/// the first lease's start; at 23 hours it is dropped with one alert and no call. A 409 and a
/// timeout back off alike, and a success after back-offs resets the count.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn unsure_answers_back_off_until_the_row_is_given_up(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let id = card(&mut db, om, b, 0).await;
    let mut runs: Vec<i64> = (0..22).map(|h| mins(60 * h)).collect();
    runs.push(mins(22 * 60 + 59));
    f.mail.plant(runs.iter().map(|_| vendor(500)));
    for (n, t) in runs.iter().enumerate() {
        f.run_at(*t).await;
        assert_eq!(f.mail.calls().len(), n + 1, "run {n}");
    }
    let s = state(&mut db, id).await;
    assert_eq!((s.0.as_str(), s.2), ("queued", Some(0)));
    let keys: std::collections::BTreeSet<String> =
        f.mail.calls().into_iter().map(|c| c.0).collect();
    assert_eq!(keys.len(), 1, "one key");
    f.run_at(mins(23 * 60 + 59)).await;
    assert_eq!(
        (f.mail.calls().len(), status(&mut db, id).await.as_str()),
        (23, "dropped")
    );
    assert_eq!(alerts(&mut db, GIVEN_UP_ALERT).await, 1);
    let other = card(&mut db, om, b, 0).await;
    f.mail.plant([vendor(409), AdapterError::OutcomeUnknown]);
    f.run_at(mins(24 * 60)).await;
    assert_eq!(state(&mut db, other).await.1, 1);
    f.run_at(mins(24 * 60 + 1)).await;
    let s = state(&mut db, other).await;
    assert_eq!((s.0.as_str(), s.1, s.2), ("queued", 2, Some(mins(24 * 60))));
    f.run_at(mins(24 * 60 + 3)).await;
    let s = state(&mut db, other).await;
    assert_eq!(
        (s.0.as_str(), s.1),
        ("sent", 0),
        "a success resets the count"
    );
}

/// D-4327: a 500 stores the lease's start, not the answer's time; a stale `sending` row whose
/// lease began 23 hours ago is dropped with one alert and no call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_unsure_time_is_the_lease_start_and_an_old_stale_lease_is_given_up(pool: PgPool) {
    let f = Fix::new(&pool, Rec::default(), SignedDuration::from_secs(7));
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let id = card(&mut db, om, b, 0).await;
    f.mail.plant([vendor(503)]);
    f.run_at(100).await;
    assert_eq!(state(&mut db, id).await.2, Some(100), "the lease start");
    f.run_at(mins(5)).await;
    assert_eq!(status(&mut db, id).await, "sent");
    let old = card(&mut db, om, b, 0).await;
    let lease = "UPDATE messaging.email_outbox SET status = 'sending', claimed_at = to_timestamp($2) WHERE id = $1";
    exec(&mut db, lease, old, mins(60)).await;
    f.run_at(mins(23 * 60 + 61)).await;
    assert_eq!(status(&mut db, old).await, "dropped");
    assert_eq!(
        state(&mut db, old).await.2,
        Some(mins(60)),
        "the old lease time"
    );
    assert_eq!(alerts(&mut db, GIVEN_UP_ALERT).await, 1);
    assert_eq!(f.mail.calls().len(), 2, "no call for the old lease");
}

/// D-4327: a 401 on three rows backs all three off with one setup alert, and they go once the
/// provider answers 200; a hold keeps an earlier unsure time and sets none.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_setup_fault_backs_off_with_one_alert_and_holds_keep_the_unsure_time(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let mut ids = Vec::new();
    for _ in 0..3 {
        ids.push(card(&mut db, om, b, 0).await);
    }
    f.mail.plant([vendor(401), vendor(401), vendor(401)]);
    f.run_at(0).await;
    for &id in &ids {
        let s = state(&mut db, id).await;
        assert_eq!((s.0.as_str(), s.1, s.2), ("queued", 1, None));
    }
    assert_eq!(alerts(&mut db, SETUP_ALERT).await, 1);
    f.run_at(mins(2)).await;
    for &id in &ids {
        assert_eq!(status(&mut db, id).await, "sent");
    }
    let unsure = card(&mut db, om, b, 0).await;
    f.mail.plant([vendor(500), vendor(429)]);
    f.run_at(mins(3)).await;
    f.run_at(mins(5)).await;
    let s = state(&mut db, unsure).await;
    assert_eq!(
        (s.0.as_str(), s.1, s.2),
        ("queued", 0, Some(mins(3))),
        "kept, count reset"
    );
}

/// D-4327: a row answered only 401 is dropped with one expiry alert once queued 72 hours, and
/// not at 71 hours 59 minutes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_row_with_no_unsure_call_expires_at_72_hours(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let young = card(&mut db, om, b, mins(1)).await;
    let old = card(&mut db, om, b, 0).await;
    f.mail.plant([vendor(401), vendor(401)]);
    f.run_at(mins(72 * 60)).await;
    assert_eq!(status(&mut db, old).await, "dropped");
    assert_eq!(state(&mut db, young).await.0, "queued");
    assert_eq!(
        f.mail.calls().len(),
        1,
        "only the 71 h 59 min row was tried"
    );
    assert_eq!(alerts(&mut db, EXPIRED_ALERT).await, 1);
}

/// A run stops starting sends after its budget and gives back the leases it did not reach.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_run_past_its_budget_gives_back_the_rest(pool: PgPool) {
    let f = Fix::new(&pool, Rec::default(), SignedDuration::from_secs(20));
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let mut ids = Vec::new();
    for n in 0..6 {
        ids.push(card(&mut db, om, b, n).await);
    }
    f.run_at(10).await;
    let sent = f.mail.calls().len();
    assert!((1..6).contains(&sent), "{sent}");
    let s = state(&mut db, ids[5]).await;
    assert_eq!(
        (s.0.as_str(), s.4),
        ("queued", None),
        "given back with no lease"
    );
}

/// FEE-031: a receipt names only its pick; it goes to the pick's business's current member and is
/// dropped for a mailbox that is not one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_receipt_naming_only_its_pick_goes_to_that_business(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let stranger = mailbox(&mut db, &f.vault, "not.a.member@example.test").await;
    let pick: Uuid = sqlx::query_scalar(
        "INSERT INTO picks.pick (job_id, business_id, quote_number, channel, status, picked_at) \
         VALUES (gen_random_uuid(), $1, 1, 'page', 'awaiting_confirm', now()) RETURNING id",
    )
    .bind(b)
    .fetch_one(&mut *db)
    .await
    .expect("pick");
    let mut ids = Vec::new();
    for to in [om, stranger] {
        ids.push(
            row(
                &mut db,
                ("charge_receipt", "business", to, &[pick]),
                ("notice", "Fake"),
                0,
            )
            .await,
        );
    }
    f.run_at(1).await;
    let to: Vec<String> = f.mail.calls().into_iter().map(|c| c.1).collect();
    assert_eq!(to, [OWNER.to_owned()]);
    assert_eq!(status(&mut db, ids[0]).await, "sent");
    assert_eq!(status(&mut db, ids[1]).await, "dropped");
}

/// Makes every `ops.audit_log` insert fail while `on`, so a vault read cannot be audited: a
/// failure that may pass (PRIV-003), as a database hiccup is.
async fn refuse_audit(db: &mut PgConnection, on: bool) {
    let steps: &[&'static str] = if on {
        &[
            "CREATE FUNCTION public.test_refuse_audit() RETURNS trigger LANGUAGE plpgsql AS \
             $$BEGIN RAISE EXCEPTION 'audit refused for this test'; END$$",
            "CREATE TRIGGER test_refuse_audit BEFORE INSERT ON ops.audit_log \
             FOR EACH ROW EXECUTE FUNCTION public.test_refuse_audit()",
        ]
    } else {
        &["DROP TRIGGER test_refuse_audit ON ops.audit_log"]
    };
    for &sql in steps {
        sqlx::query(sql)
            .execute(&mut *db)
            .await
            .expect("audit switch");
    }
}

/// Whether row `id` still holds its rendered bodies (a dropped row has them cleared).
async fn has_bodies(db: &mut PgConnection, id: Uuid) -> bool {
    sqlx::query_scalar(
        "SELECT subject IS NOT NULL AND html IS NOT NULL AND plain IS NOT NULL \
         FROM messaging.email_outbox WHERE id = $1",
    )
    .bind(id)
    .fetch_one(db)
    .await
    .expect("bodies")
}

/// L-2121, L-2128, D-7412: a homeowner email whose vault read fails in a way that may pass (here
/// the read's audit write) is backed off with its bodies kept, never dropped as having no address
/// (D-3889 drops only a homeowner with none on file); it goes once the read works again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_failed_vault_read_backs_off_and_the_email_goes_later(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let her = homeowner(&mut db, &f.vault, Some(HOMEOWNER)).await;
    let id = row(
        &mut db,
        ("pick_lapsed", "homeowner", her, &[her]),
        ("notice", "Fake"),
        0,
    )
    .await;
    refuse_audit(&mut db, true).await;
    f.run_at(1).await;
    let (kept, _, unsure, not_before, _) = state(&mut db, id).await;
    assert_eq!((kept.as_str(), unsure), ("queued", None), "not dropped");
    assert!(not_before > 1, "backed off, not due at once");
    assert!(has_bodies(&mut db, id).await);
    assert!(f.mail.calls().is_empty());
    refuse_audit(&mut db, false).await;
    f.run_at(mins(5)).await;
    assert_eq!(status(&mut db, id).await, "sent");
    let to: Vec<String> = f.mail.calls().into_iter().map(|c| c.1).collect();
    assert_eq!(to, [HOMEOWNER.to_owned()]);
}

/// L-0098, D-7412 (FEE-031): a receipt naming only its pick, whose pick cannot be read now (here
/// its table is away), is backed off unsent rather than dropped as naming no business; it goes to
/// that business once the read works. A receipt naming no pick at all is still dropped.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_receipt_whose_pick_read_fails_backs_off_and_goes_later(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let pick: Uuid = sqlx::query_scalar(
        "INSERT INTO picks.pick (job_id, business_id, quote_number, channel, status, picked_at) \
         VALUES (gen_random_uuid(), $1, 1, 'page', 'awaiting_confirm', now()) RETURNING id",
    )
    .bind(b)
    .fetch_one(&mut *db)
    .await
    .expect("pick");
    let receipt = ("charge_receipt", "business", om, &[pick][..]);
    let id = row(&mut db, receipt, ("notice", "Fake"), 0).await;
    let away = "ALTER TABLE picks.pick RENAME TO pick_away_for_test";
    sqlx::query(away).execute(&mut *db).await.expect("away");
    f.run_at(1).await;
    assert_eq!(status(&mut db, id).await, "queued", "not dropped");
    assert!(has_bodies(&mut db, id).await);
    assert!(f.mail.calls().is_empty());
    let back = "ALTER TABLE picks.pick_away_for_test RENAME TO pick";
    sqlx::query(back).execute(&mut *db).await.expect("back");
    let unknown = ("charge_receipt", "business", om, &[Uuid::new_v4()][..]);
    let none = row(&mut db, unknown, ("notice", "Fake"), mins(5)).await;
    f.run_at(mins(5)).await;
    assert_eq!(status(&mut db, id).await, "sent");
    assert_eq!(status(&mut db, none).await, "dropped");
    let to: Vec<String> = f.mail.calls().into_iter().map(|c| c.1).collect();
    assert_eq!(to, [OWNER.to_owned()]);
}

fn paused_drain(pool: &PgPool) -> (Fix, Arc<(Notify, Notify)>) {
    let gate = Arc::new((Notify::new(), Notify::new()));
    let mail = Rec {
        gate: Some(Arc::clone(&gate)),
        ..Rec::default()
    };
    (Fix::new(pool, mail, SignedDuration::ZERO), gate)
}

/// L-2134: while the provider waits, the only connection can inspect the
/// committed lease and run another drain. The untouched row is returned
/// after the budget expires and a later run delivers it once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn provider_releases_the_only_connection_and_unused_leases(pool: PgPool) {
    let one = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("one connection");
    let (f, gate) = paused_drain(&one);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    for n in 0..2 {
        card(&mut db, om, b, n).await;
    }
    drop(db);
    let during = async {
        gate.0.notified().await;
        let active: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM messaging.email_outbox WHERE status='sending'",
        )
        .fetch_one(&one)
        .await
        .expect("independent query");
        assert_eq!(active, 1);
        f.run_at(2).await;
        assert_eq!(f.mail.calls().len(), 1);
        f.set(100);
        gate.1.notify_one();
    };
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(f.run_at(1), during);
    })
    .await
    .expect("delivery released the checkout");
    let free: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM messaging.email_outbox WHERE status='queued' AND claimed_at IS NULL",
    )
    .fetch_one(&one)
    .await
    .expect("unused leases");
    assert_eq!(free, 1);
    f.run_at(101).await;
    f.run_at(102).await;
    let calls = f.mail.calls();
    assert_eq!(calls.len(), 2);
    assert_ne!(calls[0].0, calls[1].0);
}

/// L-2134, D-4327: a delayed error from an older attempt must not back off
/// the newer lease while its provider call is in flight.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn late_provider_error_cannot_release_a_new_email_lease(pool: PgPool) {
    let (first, old) = paused_drain(&pool);
    let (second, fresh) = paused_drain(&pool);
    let mut db = first.db().await;
    let her = homeowner(&mut db, &first.vault, Some(HOMEOWNER)).await;
    let id = row(
        &mut db,
        ("pick_lapsed", "homeowner", her, &[Uuid::new_v4()]),
        ("notice", "Fake"),
        0,
    )
    .await;
    first.mail.plant([vendor(503)]);
    let replacement = async {
        old.0.notified().await;
        second.run_at(mins(6)).await;
    };
    let delayed = async {
        let release = async {
            fresh.0.notified().await;
            old.1.notify_one();
        };
        tokio::join!(first.run_at(1), release);
        let s = state(&mut db, id).await;
        assert_eq!((s.0.as_str(), s.4), ("sending", Some(mins(6))));
        fresh.1.notify_one();
    };
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(delayed, replacement);
    })
    .await
    .expect("both provider calls completed");
    assert_eq!(status(&mut db, id).await, "sent");
    assert_eq!(first.mail.calls()[0].0, second.mail.calls()[0].0);
}

/// D-4327, L-2134: alert storage is independent of a known provider response.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_alert_does_not_reopen_a_refusal_or_mark_setup_unsure(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    sqlx::query(
        "ALTER TABLE ops.alert ADD CONSTRAINT reject_email_alert CHECK \
         (kind NOT IN ('messaging.email_refused', 'messaging.email_provider_setup'))",
    )
    .execute(&mut *db)
    .await
    .expect("block alert writes");
    let refused = card(&mut db, om, b, 0).await;
    let setup = card(&mut db, om, b, 2).await;
    f.mail.plant([vendor(422), vendor(401)]);
    f.run_at(1).await;
    assert_eq!(status(&mut db, refused).await, "dropped");
    f.run_at(2).await;
    let s = state(&mut db, setup).await;
    assert_eq!((s.0.as_str(), s.1, s.2, s.3), ("queued", 1, None, 62));
    f.run_at(62).await;
    assert_eq!(status(&mut db, setup).await, "sent");
    assert_eq!(status(&mut db, refused).await, "dropped");
    assert_eq!(f.mail.calls().len(), 3);
}

/// How many alerts of `kind` name email row `id`.
async fn alerts_about(db: &mut PgConnection, kind: &str, id: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM ops.alert WHERE kind = $1 \
         AND subject_kind = 'messaging.email_outbox' AND subject_id = $2",
    )
    .bind(kind)
    .bind(id)
    .fetch_one(db)
    .await
    .expect("alerts")
}

/// D-4327, D-7494, L-2117: a refused email whose alert could not be stored, in the drain or in a
/// producer's own send, stays dropped and gets its one alert on the next run that can store it; a
/// row dropped for another reason gets none, and nothing is sent again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2117_a_refusals_lost_alert_is_raised_once_by_a_later_run(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, _, _, om, _) = team(&mut db, &f.vault).await;
    let block = "ALTER TABLE ops.alert ADD CONSTRAINT reject_email_alert \
                 CHECK (kind <> 'messaging.email_refused')";
    sqlx::query(block).execute(&mut *db).await.expect("block");
    let drained = card(&mut db, om, b, 0).await;
    f.mail.plant([vendor(422)]);
    f.run_at(1).await;
    let produced = card(&mut db, om, b, 1).await;
    let keys = (&secret("fake-id-secret-for-tests"), &f.mail, limit());
    f.mail.plant([vendor(400)]);
    let to = EmailTo::Business(OWNER);
    let sent = send_email(&mut db, keys, produced, to, at(1)).await;
    assert_eq!(sent, Err(EmailError::Database), "its alert failed");
    let gone = homeowner(&mut db, &f.vault, None).await;
    let subject = ("pick_lapsed", "homeowner", gone, &[gone][..]);
    let no_address = row(&mut db, subject, ("notice", "Fake"), 1).await;
    f.run_at(61).await;
    for id in [drained, produced, no_address] {
        assert_eq!(status(&mut db, id).await, "dropped");
    }
    assert_eq!(alerts(&mut db, REFUSED_ALERT).await, 0);
    let unblock = "ALTER TABLE ops.alert DROP CONSTRAINT reject_email_alert";
    sqlx::query(unblock)
        .execute(&mut *db)
        .await
        .expect("unblock");
    for run in [121, 181] {
        f.run_at(run).await;
        assert_eq!(alerts(&mut db, REFUSED_ALERT).await, 2);
    }
    for (id, wanted) in [(drained, 1), (produced, 1), (no_address, 0)] {
        assert_eq!(alerts_about(&mut db, REFUSED_ALERT, id).await, wanted);
        assert_eq!(status(&mut db, id).await, "dropped");
    }
    assert_eq!(f.mail.calls().len(), 2);
}

/// Two job cards the provider refused, whose alerts could not be stored.
async fn two_silent_refusals(f: &Fix, db: &mut PgConnection) -> [Uuid; 2] {
    let (b, _, _, om, _) = team(db, &f.vault).await;
    let ids = [card(db, om, b, 0).await, card(db, om, b, 1).await];
    let block = "ALTER TABLE ops.alert ADD CONSTRAINT reject_email_alert \
                 CHECK (kind <> 'messaging.email_refused')";
    sqlx::query(block).execute(&mut *db).await.expect("block");
    f.mail.plant([vendor(422), vendor(422)]);
    f.run_at(2).await;
    assert_eq!(alerts(db, REFUSED_ALERT).await, 0);
    let unblock = "ALTER TABLE ops.alert DROP CONSTRAINT reject_email_alert";
    sqlx::query(unblock).execute(db).await.expect("unblock");
    ids
}

/// L-2117: the first missed alert failing again does not hold back the one after it, and is itself
/// raised once it can be stored.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2117_a_failing_alert_does_not_block_the_next_one(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let [first, second] = two_silent_refusals(&f, &mut db).await;
    for sql in [
        "CREATE TABLE public.test_refused (id uuid)",
        "CREATE FUNCTION public.test_refuse_alert() RETURNS trigger LANGUAGE plpgsql AS \
         $$BEGIN IF NEW.subject_id IN (SELECT id FROM public.test_refused) THEN \
         RAISE EXCEPTION 'alert refused for this test'; END IF; RETURN NEW; END$$",
        "CREATE TRIGGER test_refuse_alert BEFORE INSERT ON ops.alert \
         FOR EACH ROW EXECUTE FUNCTION public.test_refuse_alert()",
    ] {
        sqlx::query(sql).execute(&mut *db).await.expect("trigger");
    }
    let insert = "INSERT INTO public.test_refused VALUES ($1)";
    let planted = sqlx::query(insert).bind(first).execute(&mut *db).await;
    planted.expect("refuse the first");
    f.run_at(62).await;
    assert_eq!(alerts_about(&mut db, REFUSED_ALERT, first).await, 0);
    assert_eq!(alerts_about(&mut db, REFUSED_ALERT, second).await, 1);
    let lift = "TRUNCATE public.test_refused";
    sqlx::query(lift).execute(&mut *db).await.expect("lift");
    f.run_at(122).await;
    for id in [first, second] {
        assert_eq!(alerts_about(&mut db, REFUSED_ALERT, id).await, 1);
    }
}

/// D-4327, L-2117: two runs that both read a refusal as due raise its one alert between them. The
/// rows are held locked until both runs wait to mark one, so both have read the list by then.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2117_two_runs_at_once_raise_one_alert(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let ids = two_silent_refusals(&f, &mut db).await;
    let mut gate = pool.begin().await.expect("gate");
    sqlx::query("SELECT id FROM messaging.email_outbox WHERE id = ANY($1) FOR UPDATE")
        .bind(&ids[..])
        .execute(&mut *gate)
        .await
        .expect("lock rows");
    let release = async {
        let waiting = "SELECT count(*) FROM pg_stat_activity \
                       WHERE datname = current_database() AND wait_event_type = 'Lock'";
        for _ in 0..500 {
            let seen: i64 = sqlx::query_scalar(waiting)
                .fetch_one(&mut *db)
                .await
                .expect("observe runs");
            if seen == 2 {
                gate.commit().await.expect("release");
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("both runs never waited");
    };
    f.set(62);
    let (one, two) = (Some(Arc::clone(&f.drain)), Some(Arc::clone(&f.drain)));
    tokio::join!(run(&pool, one), run(&pool, two), release);
    for id in ids {
        assert_eq!(alerts_about(&mut db, REFUSED_ALERT, id).await, 1);
    }
}

/// L-2200: a deferred self-sending notice can be retried by its task and the drain.
async fn held_welcome(db: &mut PgConnection, vault: &Vault) -> (Uuid, Uuid, Uuid) {
    let (business, _, _, mailbox, _) = team(db, vault).await;
    let id = row(
        db,
        (WELCOME_EMAIL, "business", mailbox, &[business]),
        ("notice", "Fake"),
        0,
    )
    .await;
    exec(db, "UPDATE messaging.email_outbox SET waiting_for = 'provider_limit', not_before = to_timestamp($2) WHERE id = $1", id, 1).await;
    (id, business, mailbox)
}

/// L-2200, D-4196: both a queued batch lease and an in-flight send exclude the producer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn producer_waits_for_a_drain_owned_welcome(pool: PgPool) {
    let (f, gate) = paused_drain(&pool);
    let mut db = f.db().await;
    let (id, business, mailbox) = held_welcome(&mut db, &f.vault).await;
    let other = card(&mut db, mailbox, business, 0).await;
    let producer = Rec::default();
    producer.plant([vendor(429)]);
    let during = async {
        gate.0.notified().await;
        let mut statuses = Vec::new();
        for target in [id, other] {
            let before = state(&mut db, target).await;
            let keys = (&secret("fake-id-secret-for-tests"), &producer, limit());
            let result = send_email(&mut db, keys, target, EmailTo::Business(OWNER), at(2)).await;
            assert_eq!(result, Ok(EmailSent::Waiting(at(1 + mins(5)))));
            assert_eq!(before, state(&mut db, target).await);
            statuses.push(before.0);
        }
        statuses.sort_unstable();
        assert_eq!(statuses, ["queued", "sending"]);
        assert!(producer.calls().is_empty());
        gate.1.notify_one();
    };
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(f.run_at(1), during);
    })
    .await
    .expect("drain delivered");
    assert_eq!(status(&mut db, id).await, "sent");
    assert_eq!(status(&mut db, other).await, "sent");
    assert_eq!(f.mail.calls().len(), 2);
}

/// L-2200, L-2201: an old producer cannot hold or drop a replacement drain's live claim.
async fn superseded_producer(pool: PgPool, answer: u16) {
    let (first, old) = paused_drain(&pool);
    let (second, fresh) = paused_drain(&pool);
    let mut db = first.db().await;
    let (id, _, _) = held_welcome(&mut db, &first.vault).await;
    first.mail.plant([vendor(answer)]);
    let replacement = async {
        old.0.notified().await;
        second.run_at(mins(6)).await;
    };
    let delayed = async {
        let release = async {
            fresh.0.notified().await;
            old.1.notify_one();
        };
        let keys = (&secret("fake-id-secret-for-tests"), &first.mail, limit());
        let send = send_email(&mut db, keys, id, EmailTo::Business(OWNER), at(1));
        let (result, ()) = tokio::join!(send, release);
        assert_eq!(result, Err(laftly_messaging::api::EmailError::Provider));
        let s = state(&mut db, id).await;
        assert_eq!(
            (s.0.as_str(), s.2, s.4),
            ("sending", Some(1), Some(mins(6)))
        );
        assert!(has_bodies(&mut db, id).await);
        assert_eq!(alerts(&mut db, REFUSED_ALERT).await, 0);
        fresh.1.notify_one();
    };
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(delayed, replacement);
    })
    .await
    .expect("replacement delivered");
    assert_eq!(status(&mut db, id).await, "sent");
    assert_eq!(first.mail.calls()[0].0, second.mail.calls()[0].0);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn producer_hold_cannot_clear_the_replacement_lease(pool: PgPool) {
    superseded_producer(pool, 429).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn producer_refusal_cannot_drop_the_replacement_lease(pool: PgPool) {
    superseded_producer(pool, 422).await;
}

/// L-2203, D-3750: markers must occur within one field, never across two.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn email_markers_are_checked_per_field(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (business, _, _, mailbox, _) = team(&mut db, &f.vault).await;
    for (whole, expected, total_alerts) in [(false, "sent", 0), (true, "dropped", 6)] {
        let mut ids = Vec::new();
        for mark in [LINK_MARK, CODE_MARK] {
            let (left, right) = mark.split_at(mark.len() / 2);
            let cases = if whole {
                vec![
                    [mark, "html", "text"],
                    ["subject", mark, "text"],
                    ["subject", "html", mark],
                ]
            } else {
                vec![[left, right, "text"], ["subject", left, right]]
            };
            for [subject, html, plain] in cases {
                let id = card(&mut db, mailbox, business, 0).await;
                sqlx::query(
                    "UPDATE messaging.email_outbox SET subject = $2, html = $3, plain = $4 WHERE id = $1",
                )
                .bind(id)
                .bind(subject)
                .bind(html)
                .bind(plain)
                .execute(&mut *db)
                .await
                .expect("set card fields");
                ids.push(id);
            }
        }
        f.run_at(1).await;
        for id in ids {
            assert_eq!(status(&mut db, id).await, expected);
        }
        assert_eq!(f.mail.calls().len(), 4);
        assert_eq!(alerts(&mut db, MARKED_ALERT).await, total_alerts);
    }
}

/// One fake account email, always under the same key.
async fn same_email(db: &mut PgConnection) -> Result<(Uuid, bool), EmailError> {
    let postal = ("PO Box 1234, Faketown, AZ 00000", MailboxKind::PoBox);
    let ids = ("fake_notice", Uuid::from_u128(0x2194), &[][..]);
    let words = ("Fake subject", &["A fake line.".to_owned()][..]);
    let secret = secret("test-only-id-secret-2194");
    queue_account_email(db, (&secret, postal), ids, words, at(0)).await
}

/// L-2194 (SEC-018): a producer that waits on another's uncommitted email under the same key gets
/// that email's ID once it commits, never an error, and one row is stored.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn two_producers_of_one_email_at_once_share_its_row(pool: PgPool) {
    let mut first = pool.begin().await.expect("first");
    let (id, new) = same_email(&mut first).await.expect("stored");
    assert!(new);
    let other = pool.clone();
    let second = tokio::spawn(async move {
        let mut db = other.acquire().await.expect("second");
        same_email(&mut db).await
    });
    let waits = "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE datname = current_database() \
                 AND wait_event_type = 'Lock')";
    let mut waiting = false;
    for _ in 0..200 {
        waiting = sqlx::query_scalar(waits)
            .fetch_one(&pool)
            .await
            .expect("activity");
        if waiting {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(waiting, "the second producer waits on the first");
    first.commit().await.expect("commit");
    assert_eq!(second.await.expect("second producer"), Ok((id, false)));
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM messaging.email_outbox")
        .fetch_one(&pool)
        .await
        .expect("rows");
    assert_eq!(rows, 1);
}

/// L-0097. A notice with no mapped purpose still requires a current main
/// address or a verified backup belonging to the named business.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn unmapped_notices_keep_only_current_members_and_verified_backups(pool: PgPool) {
    let f = Fix::plain(&pool);
    let mut db = f.db().await;
    let (b, owner, member, main, former) = team(&mut db, &f.vault).await;
    let other = create(&mut db, false, at(0)).await.expect("business");
    let backup = mailbox(&mut db, &f.vault, BACKUP).await;
    let pending = mailbox(&mut db, &f.vault, "pending@example.test").await;
    let gone = mailbox(&mut db, &f.vault, "former@example.test").await;
    for (who, address, verified) in [
        (owner.member, backup, true),
        (owner.member, pending, false),
        (member, gone, true),
    ] {
        sqlx::query(
            "INSERT INTO businesses.backup_address (business_id, member_id, mailbox_id, \
             requested_by, sent_at, verified_at) VALUES ($1, $2, $3, $2, now(), \
             CASE WHEN $4 THEN now() END)",
        )
        .bind(b)
        .bind(who)
        .bind(address)
        .bind(verified)
        .execute(&mut *db)
        .await
        .expect("backup");
    }
    let mut expected = Vec::new();
    for (business, recipient, outcome) in [
        (b, main, "sent"),
        (b, backup, "sent"),
        (b, pending, "dropped"),
        (b, former, "dropped"),
        (b, gone, "dropped"),
        (other, backup, "dropped"),
    ] {
        let subjects = [business];
        let target = ("unmapped_notice", "business", recipient, &subjects[..]);
        let id = row(&mut db, target, ("notice", "Fake"), 0).await;
        expected.push((id, outcome));
    }
    remove_member(&mut db, owner, member, at(1))
        .await
        .expect("remove");
    f.run_at(2).await;
    for (id, outcome) in expected {
        assert_eq!(status(&mut db, id).await, outcome);
    }
    assert_eq!(f.mail.calls().len(), 2);
}
