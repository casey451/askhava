//! TD-BIZ-56 (T690, D-4361; BIZ-026, BIZ-002, QH-001): a sign-up parked by "That number is old"
//! resumes when a new ROC list is recorded and its record shows a new contact.
//!
//! Fake records are written to a temporary `file://` directory and read through the real
//! `adapters::api::LicenseLists` (the license-record stand-in), counted by a thin wrapper; a fake
//! Verify records where each code went. The worker is played by [`drain`], which runs every due
//! `businesses.record_resume_one` task and marks it done at the fake time. All data is fake.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use jiff::civil::date;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{
    AdapterError, CodeChannel, IdempotencyKey, LicenseLists, LicenseRecords, VerifyAdapter,
};
use laftly_businesses::api::{
    RESUME_BATCH, RESUME_BATCH_KEY, RESUME_KIND, RESUME_ONE_KIND, SignupRecord, create,
    number_is_old, queue_resumes, resume_batch, run_record_resume, run_resume_one,
    schedule_record_resume, send_code_pooled, signup_record, waiting_on_record,
};
use laftly_core::api::{Claimed, MIGRATOR, ManualClock};
use laftly_licensing::api::{
    DailyListSettings, RECORD_HEADER, check_license, import_city_list, import_roc_list,
    latest_roc_list, roc_lists,
};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const OLD_PHONE: &str = "928-555-0142";
const NEW_PHONE: &str = "928-555-0199";
const PACIFIC_PHONE: &str = "213-555-0177";
const OLD_MAIL: &str = "old@example.test";
const NEW_MAIL: &str = "new@example.test";
const OLD_STREET: &str = "100 Sample Way";
const NEW_STREET: &str = "200 Fake Road";

/// The fake record source: `file://` fixtures through `LicenseLists`, with every read counted;
/// each read moves the worker's clock on by `slow` seconds (a slow lookup, 0 by default).
struct Records {
    dir: PathBuf,
    lists: LicenseLists,
    reads: AtomicUsize,
    clock: ManualClock,
    slow: AtomicI64,
}

impl Records {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("laftly-resume-{}", Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("record").join("roc")).expect("fixture dir");
        let lists = LicenseLists::new(&format!("file://{}", dir.display())).expect("source");
        let reads = AtomicUsize::new(0);
        let (clock, slow) = (ManualClock::new(Timestamp::UNIX_EPOCH), AtomicI64::new(0));
        Self {
            dir,
            lists,
            reads,
            clock,
            slow,
        }
    }

    fn write(&self, number: &str, (phone, mail, street): (&str, &str, &str)) {
        let row = format!(
            "{number},Example Plumbing Co,,{phone},mobile,{mail},{street},Lake Havasu City,86403"
        );
        self.raw(number, &format!("{RECORD_HEADER}\n{row}\n"));
    }

    fn raw(&self, number: &str, text: &str) {
        let path = self.dir.join("record").join("roc").join(number);
        std::fs::write(path, text).expect("record");
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

impl LicenseRecords for Records {
    fn lookup_record(
        &self,
        list: &str,
        number: &str,
    ) -> impl Future<Output = Result<Vec<u8>, AdapterError>> + Send {
        self.reads.fetch_add(1, Ordering::SeqCst);
        let slow = self.slow.load(Ordering::SeqCst);
        self.clock.advance(SignedDuration::from_secs(slow));
        self.lists.lookup_record(list, number)
    }
}

impl Drop for Records {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A fake Verify recording each code's destination and whether it went by text.
#[derive(Default)]
struct FakeVerify(Mutex<Vec<(String, bool)>>);

impl VerifyAdapter for FakeVerify {
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        to: &str,
        channel: CodeChannel,
    ) -> Result<String, AdapterError> {
        let sms = matches!(channel, CodeChannel::Sms);
        self.0.lock().expect("lock").push((to.to_owned(), sms));
        Ok("VEfake".to_owned())
    }
    async fn check_code(&self, _: &str, _: &str) -> Result<bool, AdapterError> {
        Ok(false)
    }
}

impl FakeVerify {
    fn sent(&self) -> Vec<(String, bool)> {
        self.0.lock().expect("lock").clone()
    }
}

fn secret() -> SecretString {
    SecretString::from("fake-id-secret-for-tests-only-0123456789".to_owned())
}

fn at(text: &str) -> Timestamp {
    text.parse().expect("fake time")
}

/// 10 a.m. Arizona on the second list's day.
fn day_time() -> Timestamp {
    at("2026-11-20T17:00:00Z")
}

fn number(i: usize) -> String {
    format!("ROC{:06}", 100_000 + i)
}

async fn import(conn: &mut PgConnection, day: i8, count: usize) {
    let mut text = "license_number,class,status,issued_on\n".to_owned();
    for i in 0..count {
        text.push_str(&format!("{},R-37,Active,2015-06-01\n", number(i)));
    }
    import_roc_list(conn, date(2026, 11, day), &text)
        .await
        .expect("roc list");
}

/// `count` sign-ups bound to their ROC numbers on the first list, each parked on its old record.
async fn parked(pool: &PgPool, records: &Records, count: usize) -> Vec<Uuid> {
    let mut conn = pool.acquire().await.expect("connection");
    import(&mut conn, 19, count).await;
    let mut ids = Vec::new();
    for i in 0..count {
        records.write(&number(i), (OLD_PHONE, OLD_MAIL, OLD_STREET));
        let id = create(&mut conn, false, at("2026-11-19T17:00:00Z")).await;
        let id = id.expect("business");
        sqlx::query(
            "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
             VALUES ($1, gen_random_uuid(), now(), ARRAY['plumbing_repair'])",
        )
        .bind(id)
        .execute(&mut *conn)
        .await
        .expect("sign-up row");
        check_license(&mut conn, id, &number(i))
            .await
            .expect("check");
        let SignupRecord::Read(found) = signup_record(&mut conn, records, id).await.expect("read")
        else {
            panic!("record");
        };
        let s = secret();
        let wait = at("2026-11-19T17:00:00Z") + jiff::SignedDuration::from_secs(i as i64);
        number_is_old(&mut conn, &s, (id, found.seen()), wait)
            .await
            .expect("parked");
        ids.push(id);
    }
    let seeded = schedule_record_resume(&mut conn, at("2026-11-19T17:00:00Z"), lists()).await;
    seeded.expect("seeded");
    ids
}

fn lists() -> DailyListSettings {
    DailyListSettings::default()
}

/// Runs every due lookup task as the worker would and marks it done at `now`.
async fn drain(pool: &PgPool, records: &Records, verify: &FakeVerify, now: Timestamp) {
    let due: Vec<(i64, serde_json::Value)> = sqlx::query_as(
        "SELECT id, payload FROM core.task WHERE kind = $1 AND done_at IS NULL \
         AND run_at <= $2::timestamptz ORDER BY id",
    )
    .bind(RESUME_ONE_KIND)
    .bind(now.to_string())
    .fetch_all(pool)
    .await
    .expect("due tasks");
    let s = secret();
    for (id, payload) in due {
        let kind = RESUME_ONE_KIND.to_owned();
        let task = Claimed {
            id,
            kind,
            payload,
            attempts: 1,
        };
        records.clock.set(now);
        let ran = run_resume_one(pool, &task, (records, verify, &s), &records.clock).await;
        ran.expect("handler");
        sqlx::query("UPDATE core.task SET done_at = $2::timestamptz WHERE id = $1")
            .bind(id)
            .bind(now.to_string())
            .execute(pool)
            .await
            .expect("done");
    }
}

async fn step(pool: &PgPool, id: Uuid) -> Option<String> {
    sqlx::query_scalar("SELECT identity_step FROM businesses.signup WHERE business_id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("step")
}

async fn waiting(pool: &PgPool, id: Uuid) -> bool {
    let mut conn = pool.acquire().await.expect("connection");
    waiting_on_record(&mut conn, id).await.expect("waiting")
}

/// Lookup tasks queued for a list (held ones left out).
async fn lookups(pool: &PgPool) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = $1 AND NOT starts_with(dedupe_key, $2)",
    )
    .bind(RESUME_ONE_KIND)
    .bind(format!("{RESUME_ONE_KIND}.held."))
    .fetch_one(pool)
    .await
    .expect("lookups")
}

/// Runs the `id` run task at `now` as the worker would, marks it done and returns how many
/// lookups it queued.
async fn run_task(pool: &PgPool, (id, payload): (i64, serde_json::Value), now: Timestamp) -> i64 {
    let before = lookups(pool).await;
    let kind = RESUME_KIND.to_owned();
    let task = Claimed {
        id,
        kind,
        payload,
        attempts: 1,
    };
    let ran = run_record_resume(pool, &task, now, (lists(), 25)).await;
    ran.expect("run");
    sqlx::query("UPDATE core.task SET done_at = $2::timestamptz WHERE id = $1")
        .bind(id)
        .bind(now.to_string())
        .execute(pool)
        .await
        .expect("done");
    lookups(pool).await - before
}

/// Runs the next run of the chain (finished `false`) or again the last finished one (`true`), at
/// `now` or its due time when later, as the worker would.
async fn run(pool: &PgPool, now: Timestamp, again: bool) -> i64 {
    let (id, payload, due): (i64, serde_json::Value, String) = sqlx::query_as(
        "SELECT id, payload, to_char(GREATEST(run_at, $3::timestamptz) AT TIME ZONE 'UTC', \
           'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') FROM core.task \
         WHERE kind = $1 AND (done_at IS NOT NULL) = $2 ORDER BY id DESC LIMIT 1",
    )
    .bind(RESUME_KIND)
    .bind(again)
    .bind(now.to_string())
    .fetch_one(pool)
    .await
    .expect("run task");
    run_task(pool, (id, payload), at(&due)).await
}

async fn queue(pool: &PgPool, now: Timestamp) -> i64 {
    run(pool, now, false).await
}

/// Rows in any table whose text holds `value`.
async fn rows_holding(pool: &PgPool, value: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT coalesce(sum((xpath('/row/n/text()', query_to_xml(format( \
           'SELECT count(*) AS n FROM %I.%I t WHERE t::text LIKE %L', table_schema, table_name, \
           '%' || $1 || '%'), false, true, '')))[1]::text::bigint), 0)::bigint \
         FROM information_schema.tables WHERE table_type = 'BASE TABLE' \
         AND table_schema NOT IN ('pg_catalog', 'information_schema')",
    )
    .bind(value)
    .fetch_one(pool)
    .await
    .expect("scan")
}

/// TD-BIZ-56 (BIZ-026, BIZ-002, D-1712): a new phone resumes at the text step with the code to
/// the new number only; an email-only change at the email step with no text; an address-only
/// change at the letter with no text or email; the same contacts or a removed one keep waiting;
/// one lookup each per list (a rerun makes none); no record contact is written anywhere.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_56_a_new_record_contact_resumes_at_its_step(pool: PgPool) {
    let (records, verify) = (Records::new(), FakeVerify::default());
    let ids = parked(&pool, &records, 5).await;
    records.write(&number(0), (NEW_PHONE, OLD_MAIL, OLD_STREET));
    records.write(&number(1), (OLD_PHONE, NEW_MAIL, OLD_STREET));
    records.write(&number(2), (OLD_PHONE, OLD_MAIL, NEW_STREET));
    records.write(&number(4), ("", OLD_MAIL, OLD_STREET));
    let mut conn = pool.acquire().await.expect("connection");
    import(&mut conn, 20, 5).await;
    let before = records.reads();
    assert_eq!(queue(&pool, day_time()).await, 5);
    drain(&pool, &records, &verify, day_time()).await;
    assert_eq!(records.reads() - before, 5, "one lookup each");
    let mut sent = verify.sent();
    sent.sort();
    let want = vec![(NEW_PHONE.to_owned(), true), (NEW_MAIL.to_owned(), false)];
    assert_eq!(sent, want, "codes go to the new contacts only");
    for (id, want) in ids.iter().zip(["text", "email", "letter"]) {
        assert!(!waiting(&pool, *id).await);
        assert_eq!(step(&pool, *id).await.as_deref(), Some(want));
    }
    assert!(
        waiting(&pool, ids[3]).await,
        "the same contacts keep waiting"
    );
    assert!(
        waiting(&pool, ids[4]).await,
        "a removed contact keeps waiting"
    );
    assert_eq!(queue(&pool, day_time()).await, 0, "a rerun queues none");
    drain(&pool, &records, &verify, day_time()).await;
    assert_eq!(records.reads() - before, 5);
    for value in [
        NEW_PHONE, "5550199", NEW_MAIL, NEW_STREET, OLD_MAIL, OLD_STREET,
    ] {
        assert_eq!(
            rows_holding(&pool, value).await,
            0,
            "no record contact stored"
        );
    }
}

/// TD-BIZ-56 (BIZ-026, LIC-008): a failed lookup does nothing and waits for the next list.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_56_a_failed_lookup_waits_for_the_next_list(pool: PgPool) {
    let (records, verify) = (Records::new(), FakeVerify::default());
    let ids = parked(&pool, &records, 1).await;
    records.raw(&number(0), "license_number,business_name\nROC100000,Fake\n");
    let mut conn = pool.acquire().await.expect("connection");
    import(&mut conn, 20, 1).await;
    assert_eq!(queue(&pool, day_time()).await, 1);
    drain(&pool, &records, &verify, day_time()).await;
    assert!(waiting(&pool, ids[0]).await && verify.sent().is_empty());
    let alerts: i64 =
        sqlx::query_scalar("SELECT count(*) FROM ops.alert WHERE kind = $1 AND subject_id IS NULL")
            .bind(laftly_licensing::api::RECORD_UNREADABLE_ALERT)
            .fetch_one(&pool)
            .await
            .expect("read alert");
    assert_eq!(alerts, 1);
    records.write(&number(0), (NEW_PHONE, OLD_MAIL, OLD_STREET));
    let later = at("2026-11-21T17:00:00Z");
    assert_eq!(queue(&pool, later).await, 0, "no new list, no lookup");
    import(&mut conn, 21, 1).await;
    let next_day = at("2026-11-22T17:00:00Z");
    assert_eq!(queue(&pool, next_day).await, 1);
    drain(&pool, &records, &verify, next_day).await;
    assert!(!waiting(&pool, ids[0]).await);
    assert_eq!(verify.sent(), vec![(NEW_PHONE.to_owned(), true)]);
}

/// TD-BIZ-56 (BIZ-026): at most the batch per list; with 30 waiting and a batch of 25 the 5 not
/// looked up come first on the next list (the run chain's payload carries the last one queued,
/// D-5217), with no new column; a retried run queues none; the batch setting.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_56_the_batch_reaches_every_waiting_sign_up(pool: PgPool) {
    let (records, verify) = (Records::new(), FakeVerify::default());
    let ids = parked(&pool, &records, 30).await;
    let mut conn = pool.acquire().await.expect("connection");
    import(&mut conn, 20, 30).await;
    assert_eq!(queue(&pool, day_time()).await, 25);
    assert_eq!(
        run(&pool, day_time(), true).await,
        0,
        "a retried run queues none"
    );
    assert_eq!(
        queue(&pool, day_time()).await,
        0,
        "at most the batch per list"
    );
    drain(&pool, &records, &verify, day_time()).await;
    let looked: Vec<String> = sqlx::query_scalar(
        "SELECT payload ->> 'business' FROM core.task WHERE kind = $1 AND done_at IS NOT NULL",
    )
    .bind(RESUME_ONE_KIND)
    .fetch_all(&pool)
    .await
    .expect("finished rows");
    let missed: Vec<Uuid> = ids
        .iter()
        .filter(|id| !looked.contains(&id.to_string()))
        .copied()
        .collect();
    assert_eq!(missed.len(), 5);
    import(&mut conn, 21, 30).await;
    let later = at("2026-11-21T17:00:00Z");
    assert_eq!(queue(&pool, later).await, 25);
    for id in missed {
        let key = format!("{RESUME_ONE_KIND}.{id}.2026-11-21");
        let queued: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM core.task WHERE dedupe_key = $1)")
                .bind(key)
                .fetch_one(&pool)
                .await
                .expect("queued");
        assert!(queued, "a sign-up not looked up comes first");
    }
    let columns: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.columns WHERE table_schema = 'businesses' \
         AND table_name = 'signup' AND column_name LIKE '%look%'",
    )
    .fetch_one(&pool)
    .await
    .expect("columns");
    assert_eq!(columns, 0);
    let pair = |v: &str| vec![(RESUME_BATCH_KEY.to_owned(), v.to_owned())];
    assert_eq!(resume_batch(Vec::new()), Ok(RESUME_BATCH));
    assert_eq!(resume_batch(pair("40")), Ok(40));
    assert!(resume_batch(pair("0")).is_err() && resume_batch(pair("x")).is_err());
}

async fn held_keys(pool: &PgPool) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT dedupe_key, to_char(run_at AT TIME ZONE 'UTC', 'HH24:MI') FROM core.task \
         WHERE kind = $1 AND starts_with(dedupe_key, $2) ORDER BY id",
    )
    .bind(RESUME_ONE_KIND)
    .bind(format!("{RESUME_ONE_KIND}.held."))
    .fetch_all(pool)
    .await
    .expect("held")
}

/// TD-BIZ-56 (QH-001, BIZ-026): a run at 6 a.m. Arizona makes no lookup until 8 a.m. and then
/// exactly one, and the code goes at 8 a.m.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_56_an_early_run_looks_up_at_eight_arizona(pool: PgPool) {
    let (records, verify) = (Records::new(), FakeVerify::default());
    let ids = parked(&pool, &records, 1).await;
    records.write(&number(0), (NEW_PHONE, OLD_MAIL, OLD_STREET));
    let mut conn = pool.acquire().await.expect("connection");
    import(&mut conn, 20, 1).await;
    let (six, eight) = (at("2026-11-20T13:00:00Z"), at("2026-11-20T15:00:00Z"));
    let before = records.reads();
    assert_eq!(queue(&pool, six).await, 1);
    drain(&pool, &records, &verify, six).await;
    drain(&pool, &records, &verify, at("2026-11-20T14:59:00Z")).await;
    assert_eq!(records.reads(), before, "no lookup before 8 a.m.");
    let key = format!(
        "{RESUME_ONE_KIND}.held.{}.2026-11-20.{}",
        ids[0],
        eight.as_second()
    );
    assert_eq!(held_keys(&pool).await, vec![(key, "15:00".to_owned())]);
    drain(&pool, &records, &verify, eight).await;
    assert_eq!(records.reads() - before, 1);
    assert_eq!(verify.sent(), vec![(NEW_PHONE.to_owned(), true)]);
    assert!(!waiting(&pool, ids[0]).await);
}

/// TD-BIZ-56 (QH-001, BIZ-026): a 6 a.m. run with a winter Pacific record phone looks up once at
/// 8 a.m. Arizona, re-queues under `.held.<sign-up>.<list date>.<until>` for 9 a.m. Arizona (8
/// a.m. Pacific), sends nothing and resumes nothing before then, and the re-queued task sends.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_56_a_pacific_phone_waits_for_its_own_eight(pool: PgPool) {
    let (records, verify) = (Records::new(), FakeVerify::default());
    let ids = parked(&pool, &records, 1).await;
    records.write(&number(0), (PACIFIC_PHONE, OLD_MAIL, OLD_STREET));
    let mut conn = pool.acquire().await.expect("connection");
    import(&mut conn, 20, 1).await;
    let before = records.reads();
    let (six, eight, nine) = (
        at("2026-11-20T13:00:00Z"),
        at("2026-11-20T15:00:00Z"),
        at("2026-11-20T16:00:00Z"),
    );
    assert_eq!(queue(&pool, six).await, 1);
    drain(&pool, &records, &verify, six).await;
    assert_eq!(records.reads(), before);
    drain(&pool, &records, &verify, eight).await;
    assert_eq!(records.reads() - before, 1, "one lookup at 8 a.m. Arizona");
    assert!(verify.sent().is_empty() && waiting(&pool, ids[0]).await);
    let key = format!(
        "{RESUME_ONE_KIND}.held.{}.2026-11-20.{}",
        ids[0],
        nine.as_second()
    );
    let held = held_keys(&pool).await;
    assert_eq!(held.last(), Some(&(key, "16:00".to_owned())));
    drain(&pool, &records, &verify, at("2026-11-20T15:59:00Z")).await;
    assert!(verify.sent().is_empty());
    drain(&pool, &records, &verify, nine).await;
    assert_eq!(verify.sent(), vec![(PACIFIC_PHONE.to_owned(), true)]);
    assert!(!waiting(&pool, ids[0]).await);
    assert_eq!(step(&pool, ids[0]).await.as_deref(), Some("text"));
}

/// The chain's run tasks: dedupe key, due time (UTC) and payload, oldest first.
async fn chain(pool: &PgPool) -> Vec<(String, String, serde_json::Value)> {
    sqlx::query_as(
        "SELECT dedupe_key, to_char(run_at AT TIME ZONE 'UTC', 'MM-DD HH24:MI'), payload \
         FROM core.task WHERE kind = $1 ORDER BY id",
    )
    .bind(RESUME_KIND)
    .fetch_all(pool)
    .await
    .expect("chain")
}

/// BIZ-026, JOB-006 (D-5217): a start-up seed between the list hour and its run, or after the run
/// is due but before it is claimed, never takes the key the live chain's next run needs, so the
/// run still queues its batch and keeps its turn; with no live run, a seed between 6:00 and 6:30
/// Arizona queues today's 6:30 run, not tomorrow's.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_56_a_seed_before_the_run_keeps_the_batch_and_turn(pool: PgPool) {
    let records = Records::new();
    parked(&pool, &records, 30).await;
    let mut conn = pool.acquire().await.expect("connection");
    import(&mut conn, 20, 30).await;
    for seed in ["2026-11-20T13:15:00Z", "2026-11-20T14:00:00Z"] {
        let seeded = schedule_record_resume(&mut conn, at(seed), lists()).await;
        seeded.expect("seeded");
    }
    assert_eq!(chain(&pool).await.len(), 1, "a seed adds no run");
    assert_eq!(queue(&pool, at("2026-11-20T14:00:00Z")).await, 25);
    let seeded = schedule_record_resume(&mut conn, at("2026-11-20T14:05:00Z"), lists()).await;
    seeded.expect("seeded");
    let runs = chain(&pool).await;
    assert_eq!(runs.len(), 2, "a seed adds no run");
    let (_, due, payload) = &runs[1];
    assert_eq!(due, "11-21 13:30");
    assert_eq!(payload["list"], "2026-11-20", "the turn is kept");
    assert!(payload["after"].is_string(), "the turn is kept");
    sqlx::query("UPDATE core.task SET done_at = now() WHERE kind = $1")
        .bind(RESUME_KIND)
        .execute(&pool)
        .await
        .expect("chain lost");
    let seeded = schedule_record_resume(&mut conn, at("2026-11-22T13:15:00Z"), lists()).await;
    seeded.expect("seeded");
    let runs = chain(&pool).await;
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[2].1, "11-22 13:30", "today's run, not tomorrow's");
}

/// QH-001, BIZ-026 (Hermes L-2861): a lookup that runs past 8 p.m. Arizona sends no code and
/// resumes nothing: the time is read again after the lookup and the task is held for 8 a.m.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_56_a_lookup_past_eight_pm_holds_the_code(pool: PgPool) {
    let (records, verify) = (Records::new(), FakeVerify::default());
    let ids = parked(&pool, &records, 1).await;
    records.write(&number(0), (NEW_PHONE, OLD_MAIL, OLD_STREET));
    let mut conn = pool.acquire().await.expect("connection");
    import(&mut conn, 20, 1).await;
    let before_eight = at("2026-11-21T02:59:00Z");
    assert_eq!(queue(&pool, before_eight).await, 1);
    records.slow.store(120, Ordering::SeqCst);
    drain(&pool, &records, &verify, before_eight).await;
    assert_eq!(verify.sent(), Vec::new(), "no code after 8 p.m.");
    assert!(waiting(&pool, ids[0]).await, "nothing resumed");
    let next_eight = at("2026-11-21T15:00:00Z");
    let key = format!(
        "{RESUME_ONE_KIND}.held.{}.2026-11-20.{}",
        ids[0],
        next_eight.as_second()
    );
    assert_eq!(held_keys(&pool).await, vec![(key, "15:00".to_owned())]);
}

/// TD-BIZ-56: another "That number is old" commits while an earlier list
/// lookup is in flight. Both records have the same phone and mailing address.
struct ReplacedDuringLookup<'a> {
    pool: &'a PgPool,
    business: Uuid,
    records: &'a Records,
    replacement: laftly_businesses::api::RecordSeen<'a>,
}

impl LicenseRecords for ReplacedDuringLookup<'_> {
    async fn lookup_record(&self, list: &str, number: &str) -> Result<Vec<u8>, AdapterError> {
        let stale = self.records.lookup_record(list, number).await?;
        let mut db = self.pool.acquire().await.expect("second session");
        let seen = (self.business, self.replacement);
        number_is_old(&mut db, &secret(), seen, day_time())
            .await
            .expect("replace wait");
        Ok(stale)
    }
}

/// L-1415, L-2865, BIZ-026: the provider waits for a competing replacement
/// using the same pool's only slot. The old lookup cannot resume or send.
/// A later lookup of the new baseline must see it as unchanged.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_new_wait_during_lookup_prevents_the_stale_code(pool: PgPool) {
    let records = Records::new();
    let business = parked(&pool, &records, 1).await[0];
    let mut db = pool.acquire().await.expect("db");
    records.write(&number(0), (OLD_PHONE, NEW_MAIL, OLD_STREET));
    let SignupRecord::Read(new) = signup_record(&mut db, &records, business)
        .await
        .expect("read")
    else {
        panic!("replacement");
    };
    drop(db);
    records.write(&number(0), (OLD_PHONE, "earlier@example.test", OLD_STREET));
    let single = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("single checkout pool");
    let source = ReplacedDuringLookup {
        pool: &single,
        business,
        records: &records,
        replacement: new.seen(),
    };
    let task = Claimed {
        id: 1,
        kind: RESUME_ONE_KIND.to_owned(),
        payload: serde_json::json!({ "business": business }),
        attempts: 1,
    };
    let verify = FakeVerify::default();
    let clock = ManualClock::new(day_time());
    run_resume_one(&single, &task, (&source, &verify, &secret()), &clock)
        .await
        .expect("stale lookup");
    assert!(waiting(&pool, business).await);
    assert_eq!(step(&pool, business).await, None);
    records.write(&number(0), (OLD_PHONE, NEW_MAIL, OLD_STREET));
    run_resume_one(&single, &task, (&records, &verify, &secret()), &clock)
        .await
        .expect("unchanged replacement");
    assert!(waiting(&pool, business).await);
    assert!(verify.sent().is_empty());
}

/// TD-BIZ-56: force the resume UPDATE to wait for a replacement that
/// changed only the email key within the same clock tick.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_new_email_wait_wins_while_resume_is_blocked(pool: PgPool) {
    let records = Records::new();
    let business = parked(&pool, &records, 1).await[0];
    let mut tx = pool.begin().await.expect("replacement");
    records.write(&number(0), (OLD_PHONE, NEW_MAIL, OLD_STREET));
    let SignupRecord::Read(new) = signup_record(&mut tx, &records, business)
        .await
        .expect("read")
    else {
        panic!("replacement");
    };
    number_is_old(
        &mut tx,
        &secret(),
        (business, new.seen()),
        at("2026-11-19T17:00:00Z"),
    )
    .await
    .expect("replace");
    let release = async {
        let blocked = "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE NOT granted
                       AND pg_backend_pid() = ANY(pg_blocking_pids(pid)))";
        while !sqlx::query_scalar::<_, bool>(blocked)
            .fetch_one(&mut *tx)
            .await
            .expect("wait")
        {
            tokio::task::yield_now().await;
        }
        tx.commit().await.expect("commit");
    };
    let mut db = pool.acquire().await.expect("db");
    let s = secret();
    let resume = laftly_businesses::api::resume_on_new_record(&mut db, &s, (business, new.seen()));
    let ((), resumed) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(release, resume)
    })
    .await
    .expect("UPDATE waited for replacement");
    assert!(!resumed.expect("stale decision"));
    assert!(waiting(&pool, business).await);
    assert_eq!(step(&pool, business).await, None);
}

/// L-2865: the business bound another license while its old lookup was away.
struct Rebound<'a>(&'a PgPool, Uuid, &'a Records);

impl LicenseRecords for Rebound<'_> {
    async fn lookup_record(&self, list: &str, old: &str) -> Result<Vec<u8>, AdapterError> {
        let stale = self.2.lookup_record(list, old).await?;
        let mut conn = self.0.acquire().await.expect("checkout");
        check_license(&mut conn, self.1, &number(1))
            .await
            .expect("rebind");
        Ok(stale)
    }
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_changed_license_discards_the_old_record_contact(pool: PgPool) {
    let records = Records::new();
    let business = parked(&pool, &records, 1).await[0];
    import(&mut pool.acquire().await.expect("db"), 20, 2).await;
    records.write(&number(0), (NEW_PHONE, OLD_MAIL, OLD_STREET));
    let task = Claimed {
        id: 1,
        kind: RESUME_ONE_KIND.to_owned(),
        payload: serde_json::json!({ "business": business }),
        attempts: 1,
    };
    let source = Rebound(&pool, business, &records);
    let verify = FakeVerify::default();
    let clock = ManualClock::new(day_time());
    let reads = records.reads();
    run_resume_one(&pool, &task, (&source, &verify, &secret()), &clock)
        .await
        .expect("lookup");
    assert_eq!(records.reads(), reads + 1);
    assert!(waiting(&pool, business).await);
    assert!(verify.sent().is_empty());
}

/// BIZ-026, JOB-006 (Hermes L-2859): a run held up past the next day's list hour but claimed
/// before that day's run is due queues that day's run, not the one after, whether or not it found
/// a new list.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_56_a_late_run_keeps_the_same_days_run(pool: PgPool) {
    let records = Records::new();
    parked(&pool, &records, 1).await;
    assert_eq!(queue(&pool, at("2026-11-21T13:10:00Z")).await, 1);
    assert_eq!(chain(&pool).await[1].1, "11-21 13:30", "with a new list");
    assert_eq!(queue(&pool, at("2026-11-22T13:10:00Z")).await, 0);
    assert_eq!(chain(&pool).await[2].1, "11-22 13:30", "with no new list");
    assert_eq!(queue(&pool, at("2026-11-22T13:30:00Z")).await, 0);
    assert_eq!(chain(&pool).await[3].1, "11-23 13:30", "on time");
}

/// BIZ-026, JOB-006 (Hermes L-2857): two workers starting at once on either side of the run's due
/// time seed one chain: the second waits for the first and then sees its run.
#[sqlx::test(migrator = "MIGRATOR")]
async fn td_biz_56_two_seeds_at_once_leave_one_run(pool: PgPool) {
    let mut first = pool.begin().await.expect("first worker");
    schedule_record_resume(&mut first, at("2026-11-20T13:29:59Z"), lists())
        .await
        .expect("seeded");
    let p = pool.clone();
    let second = tokio::spawn(async move {
        let mut c = p.acquire().await.expect("second worker");
        schedule_record_resume(&mut c, at("2026-11-20T13:30:01Z"), lists()).await
    });
    let waited = laftly_integration::wait_for_lock_waiters(&pool, 1).await;
    first.commit().await.expect("commit");
    second.await.expect("task").expect("seeded");
    let runs = chain(&pool).await;
    assert_eq!(runs.len(), 1, "one live run");
    assert_eq!(runs[0].1, "11-20 13:30");
    assert!(waited, "the second seed waits for the first");
}

/// BIZ-026, LIC-006 (Hermes L-2858): the latest ROC list's date is read alone, whatever order the
/// lists were recorded in; a city list is not one, and before any list there is none.
#[sqlx::test(migrator = "MIGRATOR")]
async fn the_latest_roc_list_is_the_newest_by_date(pool: PgPool) {
    let mut conn = pool.acquire().await.expect("connection");
    assert_eq!(latest_roc_list(&mut conn).await, Ok(None));
    for day in [19, 21, 20] {
        import(&mut conn, day, 1).await;
    }
    let city = "license_number,business_name,trade_name,owner_name,issued_on\n\
                CL-100001,Sample Yard Care LLC,,,2020-02-03\n";
    import_city_list(&mut conn, date(2026, 11, 22), city)
        .await
        .expect("city list");
    let latest = latest_roc_list(&mut conn).await;
    assert_eq!(latest, Ok(Some(date(2026, 11, 21))));
    let all = roc_lists(&mut conn).await.expect("lists");
    assert_eq!(all.last().map(|l| l.list_date), latest.expect("read"));
}

/// What the fake Verify of the L-2862 tests does with a send it has noted.
enum Act {
    /// Takes it, after proving the only connection is free and the resume is committed.
    Take,
    /// Answers with this HTTP status and Twilio error code.
    Answer(u16, Option<i64>),
    /// Gives no complete answer.
    Lost,
    /// Never answers (the worker is killed meanwhile).
    Hang,
    /// Takes it and the database is gone right after.
    TakeThenNoDatabase,
}

/// A Verify noting each send's key and destination before it does `act`.
struct Scripted {
    pool: PgPool,
    act: Act,
    calls: Mutex<Vec<(String, String)>>,
}

impl Scripted {
    fn new(pool: &PgPool, act: Act) -> Self {
        let calls = Mutex::default();
        let pool = pool.clone();
        Self { pool, act, calls }
    }

    fn calls(&self) -> Vec<(String, String)> {
        self.calls.lock().expect("lock").clone()
    }
}

impl VerifyAdapter for Scripted {
    async fn send_code(
        &self,
        key: &IdempotencyKey,
        to: &str,
        _: CodeChannel,
    ) -> Result<String, AdapterError> {
        let call = (key.as_str().to_owned(), to.to_owned());
        self.calls.lock().expect("lock").push(call);
        match self.act {
            Act::Take => {
                let free = "SELECT waiting_on_record_since IS NULL FROM businesses.signup \
                            FOR UPDATE NOWAIT";
                let resumed: Result<bool, _> = sqlx::query_scalar(free).fetch_one(&self.pool).await;
                assert!(resumed.expect("a free connection and row"), "committed");
            }
            Act::Answer(status, code) => return Err(AdapterError::Vendor { status, code }),
            Act::Lost => return Err(AdapterError::OutcomeUnknown),
            Act::Hang => std::future::pending().await,
            Act::TakeThenNoDatabase => self.pool.close().await,
        }
        Ok("VEfake".to_owned())
    }
    async fn check_code(&self, _: &str, _: &str) -> Result<bool, AdapterError> {
        Ok(false)
    }
}

/// A pool of one connection to `pool`'s database.
async fn single(pool: &PgPool) -> PgPool {
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(3))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("single checkout pool")
}

/// One parked sign-up whose record now shows `contacts`, and its lookup task.
async fn changed(
    pool: &PgPool,
    records: &Records,
    contacts: (&str, &str, &str),
) -> (Uuid, Claimed) {
    let business = parked(pool, records, 1).await[0];
    records.write(&number(0), contacts);
    let task = Claimed {
        id: 1,
        kind: RESUME_ONE_KIND.to_owned(),
        payload: serde_json::json!({ "business": business }),
        attempts: 1,
    };
    records.clock.set(day_time());
    (business, task)
}

const NEW_PHONE_ONLY: (&str, &str, &str) = (NEW_PHONE, OLD_MAIL, OLD_STREET);

/// L-2862, D-7683 (BIZ-026, SEC-018): Verify is called with the resume committed and neither the
/// pool's only connection nor the sign-up's row held; then the step is recorded.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l2862_no_connection_is_held_while_verify_sends(pool: PgPool) {
    let records = Records::new();
    let (business, task) = changed(&pool, &records, NEW_PHONE_ONLY).await;
    let one = single(&pool).await;
    let verify = Scripted::new(&one, Act::Take);
    run_resume_one(&one, &task, (&records, &verify, &secret()), &records.clock)
        .await
        .expect("sent");
    assert_eq!(verify.calls().len(), 1);
    assert!(!waiting(&pool, business).await);
    assert_eq!(step(&pool, business).await.as_deref(), Some("text"));
}

/// L-2862, D-7683: a code Verify refused (a 4xx, or Twilio's rate-limit code under any status) puts
/// the wait back, so the page still shows the saved screen and the next list may resume it; the
/// retry sends under the same key. The refused try's own begun task then changes nothing.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l2862_a_refused_send_waits_again_and_keeps_its_key(pool: PgPool) {
    let records = Records::new();
    let (business, task) = changed(&pool, &records, NEW_PHONE_ONLY).await;
    let s = secret();
    for (status, code) in [(400, None), (429, None), (503, Some(20429))] {
        park_again(&pool, &records, business).await;
        let refuse = Scripted::new(&pool, Act::Answer(status, code));
        let ran = run_resume_one(&pool, &task, (&records, &refuse, &s), &records.clock).await;
        assert!(ran.is_err(), "{status}: the task is tried again");
        assert!(waiting(&pool, business).await, "{status}");
        let later = day_time() + SignedDuration::from_mins(2);
        drain(&pool, &records, &FakeVerify::default(), later).await;
        assert!(
            waiting(&pool, business).await,
            "the begun task undoes nothing"
        );
        assert_eq!(step(&pool, business).await, None);
        let take = Scripted::new(&pool, Act::Take);
        run_resume_one(&pool, &task, (&records, &take, &s), &records.clock)
            .await
            .expect("retry");
        assert_eq!(take.calls(), refuse.calls(), "the same key and number");
        assert!(!waiting(&pool, business).await);
        assert_eq!(step(&pool, business).await.as_deref(), Some("text"));
    }
}

/// L-2862, D-7683 (SEC-018): a 5xx may come after Twilio took the send, so it is an unknown outcome
/// as a lost answer is: the step is recorded, the wait stays ended and the task sends nothing again.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l2862_a_server_fault_is_not_sent_again(pool: PgPool) {
    let records = Records::new();
    let (business, task) = changed(&pool, &records, NEW_PHONE_ONLY).await;
    let s = secret();
    for status in [500, 502, 503, 504] {
        park_again(&pool, &records, business).await;
        let fault = Scripted::new(&pool, Act::Answer(status, None));
        for _ in 0..2 {
            run_resume_one(&pool, &task, (&records, &fault, &s), &records.clock)
                .await
                .expect("settled, then nothing to do");
        }
        assert_eq!(fault.calls().len(), 1, "{status}: one code");
        assert!(!waiting(&pool, business).await, "{status}");
        assert_eq!(step(&pool, business).await.as_deref(), Some("text"));
    }
}

/// L-2862, D-7683 (SEC-018): a worker killed during the send, or a database gone right after it,
/// leaves one code sent: the retry sends none and looks nothing up, and the begun task records the
/// step, so the page shows the code screen with the email as the next way.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l2862_a_run_lost_after_the_send_sends_no_second_code(pool: PgPool) {
    let records = Records::new();
    let (business, task) = changed(&pool, &records, NEW_PHONE_ONLY).await;
    for act in [Act::Hang, Act::TakeThenNoDatabase] {
        park_again(&pool, &records, business).await;
        let one = single(&pool).await;
        let (verify, s) = (Scripted::new(&one, act), secret());
        let run = run_resume_one(&one, &task, (&records, &verify, &s), &records.clock);
        let ran = tokio::time::timeout(std::time::Duration::from_secs(2), run).await;
        assert!(!matches!(ran, Ok(Ok(()))), "the run ended badly");
        assert_eq!(verify.calls().len(), 1);
        let (again, reads) = (FakeVerify::default(), records.reads());
        run_resume_one(&pool, &task, (&records, &again, &s), &records.clock)
            .await
            .expect("retry");
        drain(&pool, &records, &again, day_time()).await;
        assert_eq!(step(&pool, business).await, None, "not yet settled");
        drain(
            &pool,
            &records,
            &again,
            day_time() + SignedDuration::from_mins(2),
        )
        .await;
        assert_eq!(again.sent(), Vec::new(), "no second code");
        assert_eq!(records.reads(), reads, "no second lookup");
        assert!(!waiting(&pool, business).await);
        assert_eq!(step(&pool, business).await.as_deref(), Some("text"));
    }
}

/// `business` parked again on the old contacts, its record then showing the new phone, as before
/// any code went, at [`day_time`] and with no lookup or begun task left.
async fn park_again(pool: &PgPool, records: &Records, business: Uuid) {
    records.write(&number(0), (OLD_PHONE, OLD_MAIL, OLD_STREET));
    let mut db = pool.acquire().await.expect("db");
    let read = signup_record(&mut db, records, business).await;
    let SignupRecord::Read(old) = read.expect("read") else {
        panic!("record");
    };
    let seen = (business, old.seen());
    number_is_old(&mut db, &secret(), seen, day_time())
        .await
        .expect("parked");
    sqlx::query("UPDATE businesses.signup SET identity_step = NULL WHERE business_id = $1")
        .bind(business)
        .execute(&mut *db)
        .await
        .expect("step");
    sqlx::query("DELETE FROM core.task WHERE kind = $1")
        .bind(RESUME_ONE_KIND)
        .execute(&mut *db)
        .await
        .expect("tasks");
    records.write(&number(0), NEW_PHONE_ONLY);
    records.clock.set(day_time());
}

/// L-2862, D-7683 (SEC-018): with no complete answer from Verify the code may have gone, so it is
/// recorded as sent and never sent again by itself. When the record has no later step to go on
/// to, the step stays open instead and the person's own press sends the code, under the same key.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l2862_an_unknown_outcome_is_not_sent_again_and_strands_no_one(pool: PgPool) {
    let records = Records::new();
    let (business, task) = changed(&pool, &records, NEW_PHONE_ONLY).await;
    let s = secret();
    let lost = Scripted::new(&pool, Act::Lost);
    run_resume_one(&pool, &task, (&records, &lost, &s), &records.clock)
        .await
        .expect("settled");
    assert_eq!(lost.calls().len(), 1);
    assert!(!waiting(&pool, business).await);
    assert_eq!(step(&pool, business).await.as_deref(), Some("text"));

    park_again(&pool, &records, business).await;
    records.write(&number(0), (NEW_PHONE, "", ""));
    let only = Scripted::new(&pool, Act::Lost);
    run_resume_one(&pool, &task, (&records, &only, &s), &records.clock)
        .await
        .expect("left open");
    drain(
        &pool,
        &records,
        &FakeVerify::default(),
        day_time() + SignedDuration::from_mins(2),
    )
    .await;
    assert!(!waiting(&pool, business).await);
    assert_eq!(
        step(&pool, business).await,
        None,
        "the page offers the code"
    );
    let mut db = pool.acquire().await.expect("db");
    let read = signup_record(&mut db, &records, business).await;
    let SignupRecord::Read(found) = read.expect("read") else {
        panic!("record");
    };
    drop(db);
    let press = Scripted::new(&pool, Act::Take);
    let sent = send_code_pooled(&pool, (&press, &s), business, found.seen(), day_time()).await;
    assert!(sent.expect("press").is_some());
    assert_eq!(press.calls(), only.calls(), "the same key");
}

/// A fresh run slot can still encounter a lookup already queued for this list.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_resume_batch_counts_only_new_lookups(pool: PgPool) {
    parked(&pool, &Records::new(), 2).await;
    let mut conn = pool.acquire().await.expect("connection");
    let list = || ("2026-11-20".to_owned(), None);
    let first = (at("2026-11-20T17:00:00Z"), lists(), 1);
    let next = (at("2026-11-21T17:00:00Z"), lists(), 2);
    let seed = queue_resumes(&mut conn, first, list()).await;
    assert_eq!(seed.expect("seed one lookup"), 1);
    let mixed = queue_resumes(&mut conn, next, list()).await;
    assert_eq!(mixed.expect("one existing, one new"), 1);
    let replay = queue_resumes(&mut conn, next, list()).await;
    assert_eq!(replay.expect("same run slot"), 0);
}
