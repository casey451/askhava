//! Closing a job by text through the route's entry, `intake::api::receive_raw_reply` (TD-JOB-05:
//! JOB-018 to JOB-023; INT-002; D-4051, D-4064). Fake IDs, fake keys and fake text only.
//!
//! "CLOSE <number>", "CLOSE ALL", a cancel-intent message and a lone open number answering
//! "Close which?" close jobs inside the reply; "cancel" alone (an opt-out) and a mere mention close
//! nothing, a mention getting the JOB-023 line on top of the usual handling; "never mind, I smell
//! gas" keeps its 911 text and closes nothing; a CLOSE text never reaches the name-and-address step.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_core::api::{Claimed, Guarded};
use laftly_intake::api::rules::{Inbound, SAFETY_TEMPLATE, Settings};
use laftly_intake::api::{
    CLOSE_MENTION_TEMPLATE, CLOSE_WHICH_TEMPLATE, Closing, Handled, JOB_CLOSED_TEMPLATE,
    JOBS_CLOSED_TEMPLATE, JobStart, Opened, RawReply, Reply, Screened, TextIn,
    ZIP_QUESTION_TEMPLATE, begin_job, close_from_page, name_address_open, receive_raw_reply,
    receive_text,
};
use laftly_jobs::api::{
    JobStatus, LINE_CLOSE_KIND, TIMER_KIND, current, job_number, move_to, run_timer,
};
use laftly_ops::api::Actor;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::types::Uuid;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x57), &key(0x58), &url).expect("vault")
}

fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_793_000_000 + minute * 60).expect("time")
}

fn text(contact: u128, words: &str, minute: i64) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(0x57_0000 + contact * 100 + minute.unsigned_abs() as u128),
        contact: Uuid::from_u128(contact),
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    }
}

/// A fake request with one job per trade in `trades`; (request, jobs with their numbers).
async fn request(db: &mut Db, contact: u128, trades: &[&'static str]) -> (Uuid, Vec<(Uuid, i64)>) {
    let msg = text(contact, "my kitchen sink is leaking under the cabinet", 0);
    let handled = receive_text(db, &secret(), &msg, Settings::default())
        .await
        .expect("open");
    let id = handled.conversation.expect("request");
    let mut jobs = Vec::new();
    for (minute, trade) in (1..).zip(trades) {
        let start = JobStart {
            conversation: id,
            words: "my kitchen sink is leaking and the AC is warm",
            emergency: false,
            trade,
            at: at(minute),
        };
        let Opened::Created(job) = begin_job(db, &start).await.expect("job") else {
            panic!("a new job");
        };
        jobs.push((job, job_number(db, job).await.expect("number")));
    }
    (id, jobs)
}

/// The reply to `msg` through the route's entry.
async fn reply(db: &mut Db, msg: &TextIn<'_>) -> Reply {
    let raw = SecretString::from(msg.inbound.words.to_owned());
    let vault = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    receive_raw_reply(db, &secret(), (msg, keys), (Settings::default(), &[]))
        .await
        .expect("reply")
}

async fn status(db: &mut Db, job: Uuid) -> &'static str {
    current(db, job).await.expect("job").status.code()
}

async fn audits(db: &mut Db, job: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ops.audit_log WHERE subject_id = $1")
        .bind(job)
        .fetch_one(&mut **db)
        .await
        .expect("audit rows")
}

async fn body(db: &mut Db, outbox: Uuid) -> String {
    sqlx::query_scalar("SELECT body FROM messaging.outbox WHERE id = $1")
        .bind(outbox)
        .fetch_one(&mut **db)
        .await
        .expect("body")
}

/// The `Handled` of a reply that went on to `receive_text`.
fn handled(reply: Reply) -> Handled {
    match reply {
        Reply::Handled(handled) => handled,
        other => panic!("handled as any reply, got {other:?}"),
    }
}

fn templates(handled: &Handled) -> Vec<&'static str> {
    handled.texts.iter().map(|q| q.template).collect()
}

/// JOB-019: withdrawing an unfinished request never invents a job or request number.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn withdraw_before_job_in_request_language(mut db: Db) {
    for (contact, first, intent, expected) in [
        (
            0xa105,
            "I need help",
            "Never mind",
            "we closed your request",
        ),
        (
            0xa106,
            "Necesito ayuda",
            "Ya no lo necesito",
            "cerramos su solicitud",
        ),
    ] {
        let mut opening = text(contact, first, 0);
        opening.inbound.ai_spanish = Some(contact == 0xa106);
        let settings = Settings {
            spanish_conversations_on: true,
            ..Settings::default()
        };
        let request = receive_text(&mut db, &secret(), &opening, settings)
            .await
            .expect("open")
            .conversation
            .expect("request");
        let Reply::Closed(Closing::Withdrew, Some(line)) =
            reply(&mut db, &text(contact, intent, 1)).await
        else {
            panic!("expected a withdrawal confirmation")
        };
        assert_eq!(line.template, "request_withdrawn");
        assert!(body(&mut db, line.outbox_id).await.contains(expected));
        let closed: bool = sqlx::query_scalar(
            "SELECT closed_at IS NOT NULL AND job_id IS NULL FROM intake.conversation WHERE id=$1",
        )
        .bind(request)
        .fetch_one(&mut *db)
        .await
        .expect("closed request");
        assert!(closed);
    }
}

/// TD-JOB-05 (JOB-018, JOB-019, JOB-022, D-4051): "CLOSE <number>" closes that open job with its
/// audit row and texts `job_closed`; so does "please cancel my request" with one open job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_job_05_close_number_and_intent_close_by_text(mut db: Db) {
    for (contact, words) in [
        (0xa001, None),
        (0xa002, Some("please cancel my request")),
        (0xa003, Some("Cancel, please")),
        (0xa004, Some("Por favor, cancele")),
    ] {
        let (_, jobs) = request(&mut db, contact, &["plumbing"]).await;
        let (job, number) = jobs[0];
        let before = audits(&mut db, job).await;
        let close = format!("CLOSE {number}");
        let words = words.unwrap_or(&close);
        let Reply::Closed(done, sent) = reply(&mut db, &text(contact, words, 10)).await else {
            panic!("{words} closes");
        };
        assert_eq!(done, Closing::Closed(vec![number]), "{words}");
        assert_eq!(status(&mut db, job).await, "cancelled", "{words}");
        assert_eq!(audits(&mut db, job).await, before + 1, "{words}");
        let sent = sent.expect("says so");
        assert_eq!(sent.template, JOB_CLOSED_TEMPLATE);
        assert!(
            body(&mut db, sent.outbox_id)
                .await
                .contains(&number.to_string())
        );
    }
}

/// TD-JOB-05 (JOB-019, JOB-021): "CLOSE ALL" with two open jobs closes both and texts `jobs_closed`.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_job_05_close_all_by_text(mut db: Db) {
    let (_, jobs) = request(&mut db, 0xa101, &["plumbing", "hvac"]).await;
    let Reply::Closed(done, sent) = reply(&mut db, &text(0xa101, "CLOSE ALL", 10)).await else {
        panic!("CLOSE ALL closes");
    };
    assert_eq!(done, Closing::Closed(jobs.iter().map(|j| j.1).collect()));
    assert_eq!(sent.expect("text").template, JOBS_CLOSED_TEMPLATE);
    for (job, _) in &jobs {
        assert_eq!(status(&mut db, *job).await, "cancelled");
    }
}

/// L-1635: hold the real timer after its update, before its history insert. Release it only
/// once the close command has selected the old status and is waiting on the timer's job lock.
async fn timer_first<T>(pool: &sqlx::PgPool, job: Uuid, close: impl Future<Output = T>) -> T {
    let (id, payload) = sqlx::query_as(
        "SELECT id, payload FROM core.task WHERE kind = $1 AND payload->>'job' = $2 ORDER BY id DESC LIMIT 1",
    )
    .bind(TIMER_KIND)
    .bind(job.to_string())
    .fetch_one(pool)
    .await
    .expect("job timer");
    let task = Claimed {
        id,
        kind: TIMER_KIND.to_owned(),
        payload,
        attempts: 1,
    };
    let mut gate = pool.begin().await.expect("gate");
    sqlx::query("LOCK TABLE jobs.status_history IN SHARE MODE")
        .execute(&mut *gate)
        .await
        .expect("stop timer at history");
    let compete = async {
        let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut *gate)
            .await
            .expect("gate pid");
        let timer = waiting_on(&mut gate, pid).await;
        let release = async {
            waiting_on(&mut gate, timer).await;
            gate.commit().await.expect("release timer");
        };
        tokio::join!(close, release).0
    };
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        let (timer, result) = tokio::join!(run_timer(pool.clone(), task), compete);
        timer.expect("timer");
        result
    })
    .await
    .expect("timer and cancellation")
}

/// Observe a real lock wait without relying on sleep duration or thread scheduling.
async fn waiting_on(db: &mut sqlx::PgConnection, blocker: i32) -> i32 {
    loop {
        let waiter = sqlx::query_scalar(
            "SELECT pid FROM pg_locks WHERE NOT granted AND $1 = ANY(pg_blocking_pids(pid)) LIMIT 1",
        )
        .bind(blocker)
        .fetch_optional(&mut *db)
        .await
        .expect("lock wait");
        if let Some(pid) = waiter {
            return pid;
        }
        tokio::task::yield_now().await;
    }
}

async fn line_closes(db: &mut Db, job: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1 AND payload->>'job' = $2")
        .bind(LINE_CLOSE_KIND)
        .bind(job.to_string())
        .fetch_one(&mut **db)
        .await
        .expect("line closes")
}

/// JOB-018: the Open timer leaves a cancellable job. The Intake timer ends it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_close_observes_timer_result(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("db");
    for (contact, open) in [(0xa161, true), (0xa162, false)] {
        let (_, jobs) = request(&mut db, contact, &["plumbing"]).await;
        let job = jobs[0].0;
        if open {
            let moved = move_to(
                &mut db,
                job,
                (JobStatus::Intake, JobStatus::Open),
                at(2),
                Actor::System,
            )
            .await
            .expect("open");
            assert_eq!(moved, Guarded::Applied(()));
        }
        let close = close_from_page(&mut db, job, at(4321));
        assert_eq!(timer_first(&pool, job, close).await.expect("close"), open);
        assert_eq!(
            status(&mut db, job).await,
            if open { "cancelled" } else { "closed_early" }
        );
        assert_eq!(line_closes(&mut db, job).await, i64::from(open));
    }
}

/// The SMS path restarts Intake timers before checking for CLOSE. Race the three-day
/// QuotesReady timer instead, so the first wait on the job is inside cancellation.
async fn quotes_ready(db: &mut Db, job: Uuid) {
    for (from, to, minute) in [
        (JobStatus::Intake, JobStatus::Open, 3),
        (JobStatus::Open, JobStatus::QuotesReady, 4),
    ] {
        let moved = move_to(db, job, (from, to), at(minute), Actor::System)
            .await
            .expect("prepare quotes");
        assert_eq!(moved, Guarded::Applied(()));
    }
}

/// JOB-021: confirm only the job the command cancelled, never the one its timer ended.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn close_all_after_timer_names_only_applied_jobs(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, jobs) = request(&mut db, 0xa163, &["plumbing", "hvac"]).await;
    quotes_ready(&mut db, jobs[0].0).await;
    let msg = text(0xa163, "CLOSE ALL", 4324);
    let got = timer_first(&pool, jobs[0].0, reply(&mut db, &msg)).await;
    let Reply::Closed(done, Some(sent)) = got else {
        panic!("close confirmation")
    };
    assert_eq!(done, Closing::Closed(vec![jobs[1].1]));
    assert_eq!(sent.template, JOB_CLOSED_TEMPLATE);
    let said = body(&mut db, sent.outbox_id).await;
    assert!(said.contains(&jobs[1].1.to_string()));
    assert!(!said.contains(&jobs[0].1.to_string()));
    assert_eq!(status(&mut db, jobs[0].0).await, "closed");
    assert_eq!(status(&mut db, jobs[1].0).await, "cancelled");
    assert_eq!(line_closes(&mut db, jobs[0].0).await, 0);
    assert_eq!(line_closes(&mut db, jobs[1].0).await, 1);
}

/// JOB-022: an explicit close lost to a final transition must not restart intake.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn final_job_consumes_close_without_confirmation(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, jobs) = request(&mut db, 0xa164, &["plumbing"]).await;
    quotes_ready(&mut db, jobs[0].0).await;
    let msg = text(0xa164, "CLOSE ALL", 4324);
    let got = timer_first(&pool, jobs[0].0, reply(&mut db, &msg)).await;
    assert!(matches!(got, Reply::Closed(Closing::AlreadyFinal, None)));
    assert_eq!(status(&mut db, jobs[0].0).await, "closed");
    assert_eq!(line_closes(&mut db, jobs[0].0).await, 0);
}

/// TD-JOB-05 (JOB-021): with two open jobs a cancel-intent text gets "Close which?" and closes
/// nothing; a following lone open number closes that one only.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_job_05_close_which_by_text(mut db: Db) {
    let (_, jobs) = request(&mut db, 0xa201, &["plumbing", "hvac"]).await;
    let numbers: Vec<i64> = jobs.iter().map(|j| j.1).collect();
    let ask = text(0xa201, "please cancel my request", 10);
    let Reply::Closed(done, sent) = reply(&mut db, &ask).await else {
        panic!("asks which");
    };
    assert_eq!(done, Closing::Which(numbers.clone()));
    assert_eq!(sent.expect("Close which?").template, CLOSE_WHICH_TEMPLATE);
    for (job, _) in &jobs {
        assert_eq!(status(&mut db, *job).await, "intake", "nothing closes yet");
    }
    let first = numbers[0].to_string();
    let Reply::Closed(done, _) = reply(&mut db, &text(0xa201, &first, 11)).await else {
        panic!("the lone number answers");
    };
    assert_eq!(done, Closing::Closed(vec![numbers[0]]));
    assert_eq!(status(&mut db, jobs[0].0).await, "cancelled");
    assert_eq!(status(&mut db, jobs[1].0).await, "intake");
}

/// TD-JOB-05 (JOB-020, D-005): "cancel" alone is an opt-out `messaging` answered; it closes no job
/// and no close text goes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_job_05_cancel_alone_closes_nothing_by_text(mut db: Db) {
    let (_, jobs) = request(&mut db, 0xa301, &["plumbing"]).await;
    let mut stop = text(0xa301, "cancel", 10);
    stop.inbound.opt_out = true;
    let handled = handled(reply(&mut db, &stop).await);
    assert!(handled.texts.is_empty(), "{:?}", templates(&handled));
    assert_eq!(status(&mut db, jobs[0].0).await, "intake");
}

/// TD-JOB-05 (JOB-023): "how do I cancel" gets the JOB-023 line and closes nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_job_05_how_do_i_cancel_gets_the_close_line(mut db: Db) {
    let (_, jobs) = request(&mut db, 0xa401, &["plumbing"]).await;
    let (job, number) = jobs[0];
    let handled = handled(reply(&mut db, &text(0xa401, "how do I cancel", 10)).await);
    let line = handled
        .texts
        .iter()
        .find(|q| q.template == CLOSE_MENTION_TEMPLATE)
        .expect("the JOB-023 line");
    let said = body(&mut db, line.outbox_id).await;
    assert!(said.ends_with(&format!("To close request {number}, reply CLOSE {number}.")));
    assert_eq!(status(&mut db, job).await, "intake");
}

/// TD-JOB-05 (JOB-023, D-4051): a mention inside a longer intake answer gets the JOB-023 line and
/// is still handled by `receive_text` as it would be without the line.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_job_05_a_mention_in_an_answer_is_still_taken(mut db: Db) {
    let words = "I had to cancel the plumber and the sink still drips";
    let (_, jobs) = request(&mut db, 0xa501, &["plumbing"]).await;
    let (_, twin) = request(&mut db, 0xa502, &["plumbing"]).await;
    let got = handled(reply(&mut db, &text(0xa501, words, 10)).await);
    let usual = receive_text(
        &mut db,
        &secret(),
        &text(0xa502, words, 10),
        Settings::default(),
    )
    .await
    .expect("usual");
    let mut expected = templates(&usual);
    expected.push(CLOSE_MENTION_TEMPLATE);
    // INT-043, INT-049 (D-4360): the reply goes on, so the request's ZIP question follows.
    expected.push(ZIP_QUESTION_TEMPLATE);
    assert_eq!(templates(&got), expected);
    assert_eq!((got.then, got.screened), (usual.then, usual.screened));
    assert_eq!(status(&mut db, jobs[0].0).await, "intake");
    assert_eq!(status(&mut db, twin[0].0).await, "intake");
}

/// TD-JOB-05 (INT-002, D-4064): "never mind, I smell gas" with one open job reads as intent but
/// is not clear: it goes to `receive_text`, whose 911 text is queued, and no job closes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_job_05_never_mind_i_smell_gas_keeps_the_911_text(mut db: Db) {
    let (_, jobs) = request(&mut db, 0xa601, &["plumbing"]).await;
    let msg = text(0xa601, "never mind, I smell gas", 10);
    let handled = handled(reply(&mut db, &msg).await);
    assert!(matches!(handled.screened, Screened::Matched(_)));
    assert!(templates(&handled).contains(&SAFETY_TEMPLATE));
    assert!(!templates(&handled).contains(&JOB_CLOSED_TEMPLATE));
    assert_eq!(status(&mut db, jobs[0].0).await, "intake");
}

/// TD-JOB-05 (JOB-019, INT-027, D-3703): while the name-and-address question is open, a CLOSE
/// text closes its job and a CLOSE for a number not open gets the JOB-023 line; neither is taken
/// as her name and address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_job_05_close_never_reaches_the_name_and_address_step(mut db: Db) {
    for (contact, closes) in [(0xa701_u128, true), (0xa702, false)] {
        let (id, jobs) = request(&mut db, contact, &["plumbing"]).await;
        sqlx::query(
            "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) \
             VALUES ($1, 'name_address_asked', 'asked', to_timestamp($2))",
        )
        .bind(id)
        .bind(at(5).as_second() as f64)
        .execute(&mut *db)
        .await
        .expect("ask");
        let contact_id = Uuid::from_u128(contact);
        assert!(name_address_open(&mut db, contact_id).await.expect("open"));
        let number = if closes { jobs[0].1 } else { jobs[0].1 + 7 };
        let words = format!("CLOSE {number}");
        match reply(&mut db, &text(contact, &words, 10)).await {
            Reply::Closed(Closing::Closed(n), _) if closes => assert_eq!(n, vec![number]),
            Reply::Handled(h) if !closes => {
                assert!(templates(&h).contains(&CLOSE_MENTION_TEMPLATE));
                assert!(name_address_open(&mut db, contact_id).await.expect("still"));
            }
            other => panic!("{words}: {other:?}"),
        }
    }
}

/// L-1633, L-1635, JOB-018: an Open timer wins the job lock and advances to
/// No quotes yet. A numbered text must still cancel it before confirming.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn numbered_close_cancels_after_a_nonfinal_timer_move(pool: sqlx::PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, jobs) = request(&mut db, 0xa165, &["plumbing", "hvac"]).await;
    let (job, number) = jobs[0];
    let open = (JobStatus::Intake, JobStatus::Open);
    let moved = move_to(&mut db, job, open, at(3), Actor::System).await;
    assert_eq!(moved.expect("open"), Guarded::Applied(()));
    let words = format!("CLOSE {number}");
    let msg = text(0xa165, &words, 4321);
    let result = timer_first(&pool, job, reply(&mut db, &msg)).await;
    let Reply::Closed(done, Some(sent)) = result else {
        panic!("expected one cancellation confirmation");
    };
    assert_eq!(done, Closing::Closed(vec![number]));
    assert_eq!(sent.template, JOB_CLOSED_TEMPLATE);
    let said = body(&mut db, sent.outbox_id).await;
    assert!(said.contains(&number.to_string()));
    assert!(!said.contains(&jobs[1].1.to_string()));
    assert_eq!(status(&mut db, job).await, "cancelled");
    assert_eq!(status(&mut db, jobs[1].0).await, "intake");
    assert_eq!(line_closes(&mut db, job).await, 1);
    assert_eq!(line_closes(&mut db, jobs[1].0).await, 0);
}

/// JOB-019, L-1883, L-1884: a conditional update or a reduction in scope
/// leaves the only job open. An explicit cancellation still closes it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn conditional_and_partial_updates_keep_the_only_job_open(mut db: Db) {
    for (contact, words) in [
        (0xa801, "Si no lo necesito, te aviso"),
        (0xa802, "I don’t need it all, just the kitchen sink"),
    ] {
        let (_, jobs) = request(&mut db, contact, &["plumbing"]).await;
        let (job, number) = jobs[0];
        let update = reply(&mut db, &text(contact, words, 10)).await;
        assert!(!matches!(update, Reply::Closed(..)), "{words}");
        assert_eq!(status(&mut db, job).await, "intake", "{words}");
        let cancel = text(contact, "Ya no lo necesito, gracias", 11);
        let Reply::Closed(done, _) = reply(&mut db, &cancel).await else {
            panic!("explicit cancellation should close the job");
        };
        assert_eq!(done, Closing::Closed(vec![number]));
        assert_eq!(status(&mut db, job).await, "cancelled");
    }
}

/// INT-027: seed the area check and open the real address question.
async fn address_question(db: &mut Db, contact: u128) -> (Uuid, Uuid) {
    let (id, jobs) = request(db, contact, &["plumbing"]).await;
    let msg = text(contact, "ready", 5);
    sqlx::query(
        "INSERT INTO intake.property (homeowner_id, contact_id, town, created_at)
         SELECT homeowner_id, $2, 'lake_havasu_city', opened_at FROM intake.conversation WHERE id = $1",
    )
    .bind(id)
    .bind(msg.contact)
    .execute(&mut **db)
    .await
    .expect("property");
    let ask = laftly_intake::api::ask_name_address(db, &secret(), &msg, id, false)
        .await
        .expect("ask")
        .expect("question queued");
    assert!(name_address_open(db, msg.contact).await.expect("open"));
    (jobs[0].0, ask.outbox_id)
}

/// JOB-023, INT-027, L-1849: the explanation precedes the address re-ask on a missed answer. In a
/// SAFE hold it precedes the text that asks for SAFE again, since "I am safe. The plumber had to
/// cancel" says more than the reader knows (INT-025, D-7635); the address question stays open.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cancellation_mention_during_address_question(mut db: Db) {
    use laftly_intake::api::rules::NAME_ADDRESS_TEMPLATE;
    use laftly_intake::api::{SAFE_AGAIN_TEMPLATE, Taken};
    for (contact, safe) in [(0xa703, false), (0xa704, true)] {
        let (job, first) = address_question(&mut db, contact).await;
        let words = if safe {
            let hazard = text(contact, "I smell gas", 6);
            let warning = handled(reply(&mut db, &hazard).await);
            assert!(matches!(warning.screened, Screened::Matched(_)));
            "I am safe. The plumber had to cancel"
        } else {
            "The plumber had to cancel"
        };
        let msg = text(contact, words, 10);
        let got = match reply(&mut db, &msg).await {
            Reply::NameAddress(Taken::Again, h) if !safe => h,
            Reply::NameAddress(_, h) if safe && h.screened == Screened::Clear => h,
            _ => panic!("expected the open address question to continue"),
        };
        let asked = if safe {
            SAFE_AGAIN_TEMPLATE
        } else {
            NAME_ADDRESS_TEMPLATE
        };
        assert_eq!(templates(&got), [CLOSE_MENTION_TEMPLATE, asked]);
        let rows: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM messaging.outbox WHERE recipient_id = $1 AND id <> $2
             AND template_id IN ($3, $4) ORDER BY template_id = $4",
        )
        .bind(msg.contact)
        .bind(first)
        .bind(CLOSE_MENTION_TEMPLATE)
        .bind(asked)
        .fetch_all(&mut *db)
        .await
        .expect("queued explanation and re-ask");
        assert_eq!(rows, [got.texts[0].outbox_id, got.texts[1].outbox_id]);
        assert!(name_address_open(&mut db, msg.contact).await.expect("open"));
        assert_eq!(status(&mut db, job).await, "intake");
    }
}
