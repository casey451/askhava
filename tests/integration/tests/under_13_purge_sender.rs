//! T899; TD-INT-62, TD-INT-44, INT-038 (D-6047, D-6062, D-6087, D-6090, D-6102).
//! Fake data only. Historical fixtures preserve durable job links.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_intake::api::rules::{AgeStop, Inbound, Settings};
use laftly_intake::api::{
    JobStart, Opened, RawReply, Reply, TextIn, answer_close, begin_job, receive_raw_reply,
    stop_if_under_18,
};
use laftly_jobs::api::current;
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sqlx::types::Uuid;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;
const LEAK: &str = "my kitchen sink is leaking under the cabinet";

/// Fixed fake clock.
fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_793_000_000 + minute * 60).expect("time")
}

/// Fake ID secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Fake vault keys.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x57), &key(0x58), &url).expect("vault")
}

/// Fake contact with a reserved 555 phone.
async fn contact(db: &mut Db, n: u8) -> Uuid {
    let new = NewContact {
        phone: Some(SecretString::from(format!("+192855501{n:02}"))),
        ..NewContact::default()
    };
    store_contact(db, &vault(), &new).await.expect("contact")
}

/// A deterministic inbound ID for replay.
fn text(who: Uuid, words: &str, minute: i64) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(who.as_u128() ^ (0x899_0000 + minute as u128)),
        contact: who,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: words.contains("gas"),
            ai_spanish: None,
        },
        received_at: at(minute),
    }
}

/// Real raw-reply entry used by the SMS route.
async fn reply(db: &mut Db, msg: &TextIn<'_>) -> Reply {
    let raw = SecretString::from(msg.inbound.words.to_owned());
    let v = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &v,
    };
    receive_raw_reply(db, &secret(), (msg, keys), (Settings::default(), &[]))
        .await
        .expect("reply")
}

/// A real open request.
async fn request(db: &mut Db, who: Uuid, minute: i64) -> Uuid {
    let Reply::Handled(got) = reply(db, &text(who, LEAK, minute)).await else {
        panic!("first reply");
    };
    got.conversation.expect("request")
}

/// Real job creation.
async fn job(db: &mut Db, req: Uuid, trade: &str, minute: i64) -> Uuid {
    let start = JobStart {
        conversation: req,
        words: LEAK,
        emergency: false,
        trade,
        at: at(minute),
    };
    let Opened::Created(id) = begin_job(db, &start).await.expect("job") else {
        panic!("new job");
    };
    id
}

/// Scalar count for a single fake identifier.
async fn count(db: &mut Db, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(&mut **db)
        .await
        .expect("count")
}

/// Seed an answer that is not a job link.
async fn answer(db: &mut Db, req: Uuid) {
    sqlx::query("INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) VALUES ($1, 'how_soon', 'today', now())")
        .bind(req)
        .execute(&mut **db)
        .await
        .expect("answer");
}

/// Read all remaining answer rows.
async fn answers(db: &mut Db, req: Uuid) -> i64 {
    count(
        db,
        "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1",
        req,
    )
    .await
}

/// Count age replies independently of the returned queue handle.
async fn age_replies(db: &mut Db, who: Uuid) -> i64 {
    count(
        db,
        "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND template_id = 'under_18'",
        who,
    )
    .await
}

/// Read durable close state.
async fn closed(db: &mut Db, req: Uuid) -> bool {
    sqlx::query_scalar("SELECT closed_at IS NOT NULL FROM intake.conversation WHERE id = $1")
        .bind(req)
        .fetch_one(&mut **db)
        .await
        .expect("closed")
}

/// Seed a historical close with the same removal of job links as the real closer.
async fn historical_close(db: &mut Db, req: Uuid) {
    for sql in [
        "UPDATE intake.conversation SET closed_at = opened_at WHERE id = $1",
        "DELETE FROM intake.intake_answer WHERE conversation_id = $1 AND question_id LIKE 'job.%'",
    ] {
        sqlx::query(sql)
            .bind(req)
            .execute(&mut **db)
            .await
            .expect("historical close");
    }
    assert!(closed(db, req).await);
}

/// Test-only status fixture; not an operation under test.
async fn status(db: &mut Db, id: Uuid, code: &str) {
    sqlx::query("UPDATE jobs.job SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(code)
        .execute(&mut **db)
        .await
        .expect("status fixture");
}

/// Assert the public stop result, including a replay of a closed request.
async fn stop(db: &mut Db, who: Uuid, req: Uuid, words: &str, minute: i64, tier: AgeStop) {
    let msg = text(who, words, minute);
    let got = stop_if_under_18(db, &secret(), &msg, req, false)
        .await
        .expect("stop");
    assert_eq!(got.map(|(s, _)| s), Some(tier));
}

/// Build an earlier closed request and a newer open one with non-final jobs.
async fn pair(db: &mut Db, n: u8) -> (Uuid, Uuid, Uuid, Uuid, Uuid) {
    let who = contact(db, n).await;
    let a = request(db, who, 0).await;
    let ja = job(db, a, "plumbing", 1).await;
    historical_close(db, a).await;
    let b = request(db, who, 20).await;
    assert_ne!(a, b);
    let jb = job(db, b, "electrical", 21).await;
    (who, a, ja, b, jb)
}

/// Seed kept job and request words, a photo and a card with distinct fake keys.
async fn content(db: &mut Db, req: Uuid, job: Uuid) {
    for sql in [
        "INSERT INTO privacy.photo (id, job_id, key_version, storage_key, stored_at) VALUES (gen_random_uuid(), $1, 1, 'photos/fake-' || $1::uuid::text, now())",
        "INSERT INTO quotes.job_description (request_id, job_id, message_id, words, recorded_at) VALUES ($2, $1, gen_random_uuid(), 'fake words', now()), ($2, $2, gen_random_uuid(), 'fake request words', now())",
        "INSERT INTO quotes.shown_card (request_id, job_id, digest, card_text, town, place, photo_ids, category, candidates, emergency, recorded_at) VALUES ($2, $1, md5($1::uuid::text), 'fake card', 'Lake Havasu City', 'house', '{}', 'plumbing_repair', '{leak_repair}', false, now())",
        "INSERT INTO privacy.message_body (inbox_id, job_id, words, safety, created_at) VALUES (gen_random_uuid(), $1, 'fake words', false, now())",
    ] {
        let q = sqlx::query(sql).bind(job);
        let q = if sql.contains("$2") { q.bind(req) } else { q };
        q.execute(&mut **db).await.expect("seed content");
    }
    answer(db, req).await;
}

/// Each table is counted separately, including words keyed by the request itself.
async fn content_counts(db: &mut Db, req: Uuid, job: Uuid) -> [i64; 6] {
    [
        count(
            db,
            "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 AND question_id NOT LIKE 'job.%'",
            req,
        )
        .await,
        count(db, "SELECT count(*) FROM privacy.photo WHERE job_id = $1", job).await,
        count(db, "SELECT count(*) FROM quotes.job_description WHERE request_id = $1", req).await,
        count(db, "SELECT count(*) FROM quotes.shown_card WHERE request_id = $1", req).await,
        count(db, "SELECT count(*) FROM privacy.message_body WHERE job_id = $1", job).await,
        count(db, "SELECT count(*) FROM quotes.job_description WHERE job_id = $1", req).await,
    ]
}

/// Real timeout closer that reaches close_if_done (INT-019).
async fn timeout_close(db: &mut Db, req: Uuid, j: Uuid, minute: i64) {
    use laftly_intake::api::{NoReply, Wait, no_reply_step};
    let from = current(db, j).await.expect("job").timer_from;
    let wait = Wait {
        job: j,
        conversation: req,
        step: NoReply::Close,
        from,
    };
    no_reply_step(db, &secret(), &wait, at(minute + 72 * 60))
        .await
        .expect("timeout");
    assert!(closed(db, req).await);
}

/// Sender-wide content purge and unrelated control.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_an_under_13_stop_purges_every_request_table_by_table(mut db: Db) {
    let (who, a, ja, b, jb) = pair(&mut db, 11).await;
    let other = contact(&mut db, 12).await;
    let c = request(&mut db, other, 0).await;
    let jc = job(&mut db, c, "plumbing", 1).await;
    for (r, j) in [(a, ja), (b, jb), (c, jc)] {
        content(&mut db, r, j).await;
        assert!(content_counts(&mut db, r, j).await.iter().all(|n| *n > 0));
    }
    let control = content_counts(&mut db, c, jc).await;
    stop(&mut db, who, b, "I'm 11", 30, AgeStop::Under13).await;
    for (r, j) in [(a, ja), (b, jb)] {
        assert_eq!(content_counts(&mut db, r, j).await, [0; 6]);
        assert!(closed(&mut db, r).await);
        assert_eq!(
            current(&mut db, j).await.expect("job").status.code(),
            "cancelled"
        );
    }
    assert_eq!(content_counts(&mut db, c, jc).await, control);
    assert!(!closed(&mut db, c).await);
    assert_eq!(
        current(&mut db, jc).await.expect("other").status.code(),
        "intake"
    );
}

/// Closed earlier ALSO job via durable link.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_a_closed_requests_second_job_is_cancelled(mut db: Db) {
    let who = contact(&mut db, 13).await;
    let a = request(&mut db, who, 0).await;
    let first = job(&mut db, a, "plumbing", 1).await;
    let second = job(&mut db, a, "electrical", 2).await;
    historical_close(&mut db, a).await;
    let b = request(&mut db, who, 20).await;
    assert_ne!(first, second);
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.request_job WHERE job_id = $1",
            second
        )
        .await,
        1,
    );
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.conversation WHERE job_id = $1",
            second
        )
        .await,
        0,
    );
    stop(&mut db, who, b, "I'm 11", 30, AgeStop::Under13).await;
    assert_eq!(
        current(&mut db, second)
            .await
            .expect("second")
            .status
            .code(),
        "cancelled"
    );
}

/// D-6087 own closed Connected second job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_a_stop_on_a_closed_request_cancels_its_connected_second_job(mut db: Db) {
    let who = contact(&mut db, 14).await;
    let a = request(&mut db, who, 0).await;
    let first = job(&mut db, a, "plumbing", 1).await;
    let second = job(&mut db, a, "electrical", 2).await;
    assert_ne!(first, second);
    historical_close(&mut db, a).await;
    status(&mut db, second, "connected").await;
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.conversation WHERE job_id = $1",
            second
        )
        .await,
        0,
    );
    stop(&mut db, who, a, "I'm 11", 30, AgeStop::Under13).await;
    assert_eq!(
        current(&mut db, second)
            .await
            .expect("second")
            .status
            .code(),
        "cancelled"
    );
}

/// Stop on old request closes newer one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_a_newer_open_request_closes_under_the_same_lock(mut db: Db) {
    let (who, a, _, b, jb) = pair(&mut db, 15).await;
    assert!(!closed(&mut db, b).await);
    stop(&mut db, who, a, "I'm 11", 30, AgeStop::Under13).await;
    assert!(closed(&mut db, b).await);
    assert_eq!(
        current(&mut db, jb).await.expect("job").status.code(),
        "cancelled"
    );
}

/// Teen stop cancels but retains content.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_a_13_to_17_stop_cancels_other_jobs_and_purges_nothing(mut db: Db) {
    let (who, a, ja, b, jb) = pair(&mut db, 16).await;
    content(&mut db, a, ja).await;
    content(&mut db, b, jb).await;
    let before_a = content_counts(&mut db, a, ja).await;
    let before_b = content_counts(&mut db, b, jb).await;
    stop(&mut db, who, b, "I'm 15", 30, AgeStop::Under18).await;
    assert_eq!(
        current(&mut db, ja).await.expect("old").status.code(),
        "cancelled"
    );
    assert!(before_b.iter().all(|n| *n > 0));
    assert_eq!(content_counts(&mut db, a, ja).await, before_a);
    assert_eq!(content_counts(&mut db, b, jb).await, before_b);
}

/// Under13 PaymentPending own vs other.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_under13_paymentpending_own_vs_other(mut db: Db) {
    let (who, _, ja, b, jb) = pair(&mut db, 20).await;
    status(&mut db, ja, "payment_pending").await;
    status(&mut db, jb, "payment_pending").await;
    stop(&mut db, who, b, "I'm 11", 30, AgeStop::Under13).await;
    assert_eq!(
        current(&mut db, ja).await.expect("other").status.code(),
        "payment_pending"
    );
    assert_eq!(
        current(&mut db, jb).await.expect("own").status.code(),
        "cancelled"
    );
}

/// Under13 Connected own vs other.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_under13_connected_own_vs_other(mut db: Db) {
    let (who, _, ja, b, jb) = pair(&mut db, 21).await;
    status(&mut db, ja, "connected").await;
    status(&mut db, jb, "connected").await;
    stop(&mut db, who, b, "I'm 11", 30, AgeStop::Under13).await;
    assert_eq!(
        current(&mut db, ja).await.expect("other").status.code(),
        "connected"
    );
    assert_eq!(
        current(&mut db, jb).await.expect("own").status.code(),
        "cancelled"
    );
}

/// Under18 PaymentPending own vs other.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_under18_paymentpending_own_vs_other(mut db: Db) {
    let (who, _, ja, b, jb) = pair(&mut db, 22).await;
    status(&mut db, ja, "payment_pending").await;
    status(&mut db, jb, "payment_pending").await;
    stop(&mut db, who, b, "I'm 15", 30, AgeStop::Under18).await;
    assert_eq!(
        current(&mut db, ja).await.expect("other").status.code(),
        "payment_pending"
    );
    assert_eq!(
        current(&mut db, jb).await.expect("own").status.code(),
        "cancelled"
    );
}

/// Under18 Connected own vs other.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_under18_connected_own_vs_other(mut db: Db) {
    let (who, _, ja, b, jb) = pair(&mut db, 23).await;
    status(&mut db, ja, "connected").await;
    status(&mut db, jb, "connected").await;
    stop(&mut db, who, b, "I'm 15", 30, AgeStop::Under18).await;
    assert_eq!(
        current(&mut db, ja).await.expect("other").status.code(),
        "connected"
    );
    assert_eq!(
        current(&mut db, jb).await.expect("own").status.code(),
        "cancelled"
    );
}

/// Real closing path.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_a_request_closed_by_closing_still_purges(mut db: Db) {
    let who = contact(&mut db, 25).await;
    let a = request(&mut db, who, 0).await;
    let j = job(&mut db, a, "plumbing", 1).await;
    content(&mut db, a, j).await;
    answer_close(&mut db, &secret(), &text(who, "CLOSE ALL", 10))
        .await
        .expect("close");
    assert!(closed(&mut db, a).await);
    assert!(content_counts(&mut db, a, j).await[1] > 0);
    stop(&mut db, who, a, "I'm 11", 30, AgeStop::Under13).await;
    assert_eq!(content_counts(&mut db, a, j).await, [0; 6]);
    assert_eq!(age_replies(&mut db, who).await, 1);
}

/// Replay identical inbox.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_the_same_inbound_twice_writes_one_outbox_row(mut db: Db) {
    let who = contact(&mut db, 26).await;
    let a = request(&mut db, who, 0).await;
    for _ in 0..2 {
        stop(&mut db, who, a, "I'm 11", 30, AgeStop::Under13).await;
        assert_eq!(age_replies(&mut db, who).await, 1);
    }
}

/// F21 actual timeout closer + replay.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_f21_a_repeat_after_close_if_done_is_some_twice_with_one_row(mut db: Db) {
    let who = contact(&mut db, 27).await;
    let a = request(&mut db, who, 0).await;
    let j: Uuid =
        sqlx::query_scalar("SELECT job_id FROM intake.request_job WHERE conversation_id = $1")
            .bind(a)
            .fetch_one(&mut *db)
            .await
            .expect("first job");
    content(&mut db, a, j).await;
    timeout_close(&mut db, a, j, 1).await;
    for _ in 0..2 {
        stop(&mut db, who, a, "I'm 11", 4400, AgeStop::Under13).await;
        assert_eq!(age_replies(&mut db, who).await, 1);
        assert_eq!(content_counts(&mut db, a, j).await, [0; 6]);
    }
}

/// D-5982 consent refusal.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_a_refused_stop_text_still_purges(mut db: Db) {
    let who = contact(&mut db, 28).await;
    let a = request(&mut db, who, 0).await;
    let j = job(&mut db, a, "plumbing", 1).await;
    content(&mut db, a, j).await;
    sqlx::query("DELETE FROM intake.consent_record WHERE conversation_id = $1")
        .bind(a)
        .execute(&mut *db)
        .await
        .expect("remove consent fixture");
    let msg = text(who, "I'm 11", 30);
    let got = stop_if_under_18(&mut db, &secret(), &msg, a, false)
        .await
        .expect("stop");
    assert!(matches!(got, Some((AgeStop::Under13, None))));
    assert_eq!(age_replies(&mut db, who).await, 0);
    assert!(closed(&mut db, a).await);
    assert_eq!(content_counts(&mut db, a, j).await, [0; 6]);
}

/// INT-002 emergency ordering.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_gas_smell_gets_the_911_text_first(mut db: Db) {
    let who = contact(&mut db, 29).await;
    let a = request(&mut db, who, 0).await;
    answer(&mut db, a).await;
    let Reply::Handled(got) = reply(&mut db, &text(who, "gas smell, I'm 12", 30)).await else {
        panic!("emergency response");
    };
    let templates: Vec<_> = got.texts.iter().map(|q| q.template).collect();
    assert_eq!(templates.first(), Some(&"emergency_911"));
    assert_eq!(templates.last(), Some(&"under_18"));
    assert_eq!(templates, ["emergency_911", "under_18"]);
    assert_eq!(age_replies(&mut db, who).await, 1);
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND template_id = 'emergency_911'",
            who,
        )
        .await,
        1,
    );
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.emergency_event WHERE conversation_id = $1",
            a
        )
        .await,
        0,
    );
    assert!(closed(&mut db, a).await);
    assert_eq!(answers(&mut db, a).await, 0);
}

/// HELP keyword boundary.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_help_with_an_age_stops_bare_help_and_stop_do_not(mut db: Db) {
    use laftly_intake::api::rules::age_stop;
    use laftly_messaging::api::{detect_opt_out, keyword as help_keyword};
    let keyword = |words: &str| {
        help_keyword(words)
            .map(|_| ())
            .or_else(|| detect_opt_out(words).map(|_| ()))
    };
    assert!(keyword("help, I'm 12").is_none());
    for words in ["HELP", "STOP"] {
        assert!(keyword(words).is_some());
        assert_eq!(age_stop(words), None);
    }
    let who = contact(&mut db, 30).await;
    let a = request(&mut db, who, 0).await;
    answer(&mut db, a).await;
    let got = reply(&mut db, &text(who, "help, I'm 12", 30)).await;
    assert!(matches!(got, Reply::UnderAge(AgeStop::Under13, _)));
    assert!(closed(&mut db, a).await);
    assert_eq!(answers(&mut db, a).await, 0);
}

/// Language hint does not decide age.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_the_stop_reads_age_stop_alone(mut db: Db) {
    for (n, hint) in [(31, None), (32, Some(true)), (33, Some(false))] {
        let who = contact(&mut db, n).await;
        let a = request(&mut db, who, 0).await;
        let mut msg = text(who, "I'm 11", 30);
        msg.inbound.ai_spanish = hint;
        let got = stop_if_under_18(&mut db, &secret(), &msg, a, false)
            .await
            .expect("stop");
        assert_eq!(got.map(|(s, _)| s), Some(AgeStop::Under13));
        assert!(closed(&mut db, a).await);
    }
}

/// F22 second-request fault rollback.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_f22_a_purge_fault_on_the_second_request_rolls_everything_back(mut db: Db) {
    let (who, a, ja, b, jb) = pair(&mut db, 34).await;
    content(&mut db, a, ja).await;
    content(&mut db, b, jb).await;
    let before = content_counts(&mut db, a, ja).await;
    sqlx::query("INSERT INTO intake.emergency_event (conversation_id, inbox_id, matched, created_at) VALUES ($1, gen_random_uuid(), 'gas', now())")
        .bind(b)
        .execute(&mut *db)
        .await
        .expect("seed fault target");
    sqlx::query("CREATE FUNCTION public.t899_fail() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF EXISTS (SELECT 1 FROM public.t899_target WHERE conversation_id = OLD.conversation_id) THEN RAISE EXCEPTION 'fake purge failure'; END IF; RETURN OLD; END $$")
        .execute(&mut *db)
        .await
        .expect("function");
    sqlx::query("CREATE TABLE public.t899_target (conversation_id uuid NOT NULL)")
        .execute(&mut *db)
        .await
        .expect("target table");
    sqlx::query("INSERT INTO public.t899_target (conversation_id) VALUES ($1)")
        .bind(b)
        .execute(&mut *db)
        .await
        .expect("target");
    sqlx::query("CREATE TRIGGER t899_fail BEFORE DELETE ON intake.emergency_event FOR EACH ROW WHEN (OLD.conversation_id IS NOT NULL) EXECUTE FUNCTION public.t899_fail()")
        .execute(&mut *db)
        .await
        .expect("trigger");
    let msg = text(who, "I'm 11", 30);
    assert!(
        stop_if_under_18(&mut db, &secret(), &msg, b, false)
            .await
            .is_err()
    );
    assert_eq!(content_counts(&mut db, a, ja).await, before);
    assert!(!closed(&mut db, b).await);
    assert_eq!(age_replies(&mut db, who).await, 0);
    assert_eq!(
        current(&mut db, ja).await.expect("old job").status.code(),
        "intake"
    );
}

/// The fake code step for the verified page fixture; nothing leaves the test.
struct FakeVerify;

impl laftly_intake::api::CodeStep for FakeVerify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    /// Accept a fake send.
    async fn send(
        &self,
        _number: &SecretString,
        _key: &str,
    ) -> Result<(), laftly_intake::api::ChatError> {
        Ok(())
    }
    /// Accept only the fake code.
    async fn check(
        &self,
        _number: &SecretString,
        code: &str,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(code == "246810")
    }
}

/// A verified web-chat request for fake number +1 928 555 01`n` (T874's page fixture):
/// (request, session, contact).
async fn page_request(db: &mut Db, n: u8, minute: i64) -> (Uuid, Uuid, Uuid) {
    use laftly_intake::api::{
        ChatIn, ChatSettings, Checked, chat_contact, chat_message, check_code, send_code,
        start_chat,
    };
    let (key, v) = (
        SecretString::from(format!("fake-session-key-{n:02}")),
        vault(),
    );
    let session = start_chat(db, &key, None, at(minute)).await.expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(0x8990_0000 + u128::from(n)),
        words: "my sink leaks",
        received_at: at(minute + 1),
    };
    let s = ChatSettings {
        language: laftly_messaging::api::Language::En,
        settings: Settings::default(),
        ip: None,
    };
    chat_message(db, &secret(), &key, &first, s.settings)
        .await
        .expect("message");
    let number = SecretString::from(format!("928-555-01{n:02}"));
    send_code(db, (&v, &FakeVerify), &key, &number, at(minute + 2))
        .await
        .expect("send");
    let checked = check_code(
        db,
        (&secret(), &v, &FakeVerify),
        &key,
        (&number, "246810"),
        (s, at(minute + 3)),
    )
    .await
    .expect("check");
    let Checked::Verified(request, _) = checked else {
        panic!("not verified")
    };
    let who = chat_contact(db, &key)
        .await
        .expect("contact query")
        .expect("contact");
    (request, session, who)
}

/// Every outbox row, for the page stop's zero-new-rows baseline.
async fn outbox_rows(db: &mut Db) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox")
        .fetch_one(&mut **db)
        .await
        .expect("outbox")
}

/// K04 (D-6311): T874's page age stop takes the same sender-wide path through the stop core:
/// the current and the earlier request purged, the own job cancelled, the earlier request's
/// non-final job cancelled and its Connected job left, Under13, another homeowner untouched,
/// zero new outbox rows against the fixture's own baseline.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_the_page_stop_takes_the_same_sender_wide_path(mut db: Db) {
    use laftly_intake::api::stop_if_under_18_for_page;
    let who = contact(&mut db, 61).await;
    let a = request(&mut db, who, 0).await;
    let ja = job(&mut db, a, "plumbing", 1).await;
    let exempt = job(&mut db, a, "electrical", 2).await;
    status(&mut db, exempt, "connected").await;
    content(&mut db, a, ja).await;
    historical_close(&mut db, a).await;
    let (b, session, page_who) = page_request(&mut db, 61, 10).await;
    assert_eq!(page_who, who, "the page fixture reaches the same sender");
    let jb = job(&mut db, b, "roofing", 15).await;
    content(&mut db, b, jb).await;
    let (_, oa, oj, _, _) = pair(&mut db, 62).await;
    content(&mut db, oa, oj).await;
    let other_before = content_counts(&mut db, oa, oj).await;
    let before = outbox_rows(&mut db).await;
    let mut msg = text(who, "I'm 12", 30);
    msg.inbox_id = Uuid::from_u128(0x899_7777);
    let got = stop_if_under_18_for_page(&mut db, session, &msg, b, false)
        .await
        .expect("page stop");
    assert_eq!(got.map(|(s, _)| s), Some(AgeStop::Under13));
    assert!(closed(&mut db, b).await);
    assert_eq!(content_counts(&mut db, a, ja).await, [0; 6]);
    assert_eq!(content_counts(&mut db, b, jb).await, [0; 6]);
    assert_eq!(
        current(&mut db, ja).await.expect("a").status.code(),
        "cancelled"
    );
    assert_eq!(
        current(&mut db, jb).await.expect("b").status.code(),
        "cancelled"
    );
    assert_eq!(
        current(&mut db, exempt).await.expect("x").status.code(),
        "connected"
    );
    assert_eq!(content_counts(&mut db, oa, oj).await, other_before);
    assert_eq!(
        current(&mut db, oj).await.expect("o").status.code(),
        "intake"
    );
    assert_eq!(outbox_rows(&mut db).await, before);
}

/// TD-INT-62: real routing closer followed by a stop on that closed request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_a_request_closed_by_routing_still_purges(mut db: Db) {
    use laftly_intake::api::{Outcome, Request, Routing, apply_routing};
    use laftly_messaging::api::Language;
    let who = contact(&mut db, 35).await;
    let a = request(&mut db, who, 0).await;
    let j = job(&mut db, a, "plumbing", 1).await;
    content(&mut db, a, j).await;
    let msg = text(who, LEAK, 10);
    let req = Request {
        town: "fake_town",
        area: &["lake_havasu_city"],
        trade: "plumbing",
        trade_open: true,
        words: LEAK,
        move_states: None,
        job_types: &[],
    };
    let routing = Routing {
        conversation: a,
        msg: &msg,
        language: Language::En,
        spanish_on: false,
        label: "plumbing",
        job_type: None,
    };
    apply_routing(&mut db, &secret(), (&req, Outcome::OutOfArea), &routing)
        .await
        .expect("route close");
    assert!(closed(&mut db, a).await);
    assert!(content_counts(&mut db, a, j).await[1] > 0);
    stop(&mut db, who, a, "I'm 11", 30, AgeStop::Under13).await;
    assert_eq!(content_counts(&mut db, a, j).await, [0; 6]);
    assert_eq!(age_replies(&mut db, who).await, 1);
}

/// Open help via the public API and keep one fake body under its ID (T839 fixture).
async fn help_words(db: &mut Db, who: Uuid) -> Uuid {
    use jiff::SignedDuration;
    use laftly_ops::api::{Asker, HelpLimits, HelpOpened, open_help_request};
    let inbox = Uuid::new_v4();
    let key = (inbox, at(23), at(23) + SignedDuration::from_hours(24));
    let HelpOpened::Opened { request, .. } =
        open_help_request(db, Asker::Homeowner(who), key, HelpLimits::default())
            .await
            .expect("help")
    else {
        panic!("new help request");
    };
    sqlx::query("INSERT INTO privacy.message_body (inbox_id, job_id, words, safety, created_at) VALUES ($1, $2, 'fake help words', false, now())")
        .bind(inbox)
        .bind(request)
        .execute(&mut **db)
        .await
        .expect("help body");
    request
}

/// TD-INT-44 / D-5399: job bodies from both requests and help bodies, not another sender's.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_44_her_message_bodies_go_anothers_stay(mut db: Db) {
    let (who, a, ja, b, jb) = pair(&mut db, 36).await;
    let other = contact(&mut db, 37).await;
    let c = request(&mut db, other, 0).await;
    let jc = job(&mut db, c, "plumbing", 1).await;
    for (r, j) in [(a, ja), (b, jb), (c, jc)] {
        content(&mut db, r, j).await;
    }
    let h = help_words(&mut db, who).await;
    let hc = help_words(&mut db, other).await;
    let sql = "SELECT count(*) FROM privacy.message_body WHERE job_id = $1";
    for id in [ja, jb, h, jc, hc] {
        assert_eq!(count(&mut db, sql, id).await, 1);
    }
    stop(&mut db, who, b, "I'm 11", 30, AgeStop::Under13).await;
    for id in [ja, jb, h] {
        assert_eq!(count(&mut db, sql, id).await, 0);
    }
    for id in [jc, hc] {
        assert_eq!(count(&mut db, sql, id).await, 1);
    }
}

/// Seed records that a content purge must not delete, using the supplied migrations.
async fn seed_kept(db: &mut Db, req: Uuid, j: Uuid) {
    for sql in [
        "INSERT INTO intake.homeowner_pause (conversation_id, job_id, inbox_id, paused_at) VALUES ($1, $2, gen_random_uuid(), now())",
        "INSERT INTO payments.ledger_entry (kind, business_id, job_id, amount_cents, idempotency_key) VALUES ('charge', gen_random_uuid(), $1, 2500, 'fake-' || $1::uuid::text)",
        "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents, stripe_intent_id, emergency, created_at) VALUES ($1, gen_random_uuid(), $1, 2500, 'pi_fake' || replace($1::uuid::text, '-', ''), false, now())",
        "INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at) VALUES ($1, 1, gen_random_uuid(), 'succeeded', now())",
        "INSERT INTO ops.audit_log (actor_kind, action, subject_kind, subject_id) VALUES ('system', 'test.seed', 'jobs.job', $1)",
    ] {
        if sql.contains("$2") {
            sqlx::query(sql)
                .bind(req)
                .bind(j)
                .execute(&mut **db)
                .await
                .expect("kept fixture");
        } else {
            sqlx::query(sql)
                .bind(j)
                .execute(&mut **db)
                .await
                .expect("kept fixture");
        }
    }
}

/// Read independently each retention class, excluding audit rows added by the stop.
async fn kept_counts(db: &mut Db, req: Uuid, j: Uuid) -> [i64; 8] {
    [
        count(
            db,
            "SELECT count(*) FROM intake.consent_record WHERE conversation_id = $1",
            req,
        )
        .await,
        count(
            db,
            "SELECT count(*) FROM intake.conversation WHERE id = $1",
            req,
        )
        .await,
        count(
            db,
            "SELECT count(*) FROM intake.request_job WHERE job_id = $1",
            j,
        )
        .await,
        count(db, "SELECT count(*) FROM jobs.job WHERE id = $1", j).await,
        count(
            db,
            "SELECT count(*) FROM intake.homeowner_pause WHERE job_id = $1",
            j,
        )
        .await,
        count(
            db,
            "SELECT count(*) FROM payments.ledger_entry WHERE job_id = $1",
            j,
        )
        .await,
        count(
            db,
            "SELECT count(*) FROM payments.charge_attempt WHERE pick_id = $1",
            j,
        )
        .await,
        count(
            db,
            "SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = 'test.seed'",
            j,
        )
        .await,
    ]
}

/// TD-INT-62: retained financial, pause, audit, consent and IDs-only rows.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_kept_rows_survive_sender_wide_purge(mut db: Db) {
    let (who, a, ja, b, jb) = pair(&mut db, 38).await;
    for (r, j) in [(a, ja), (b, jb)] {
        seed_kept(&mut db, r, j).await;
        assert_eq!(kept_counts(&mut db, r, j).await, [1; 8]);
    }
    stop(&mut db, who, b, "I'm 11", 30, AgeStop::Under13).await;
    for (r, j) in [(a, ja), (b, jb)] {
        assert_eq!(kept_counts(&mut db, r, j).await, [1; 8]);
    }
}

/// TD-INT-62: a previously suppressed contact's opt-out records survive an under-13 stop.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_optout_records_survive(mut db: Db) {
    let who = contact(&mut db, 39).await;
    let a = request(&mut db, who, 0).await;
    answer(&mut db, a).await;
    let event: Uuid = sqlx::query_scalar(
        "INSERT INTO messaging.optout_event (action, channel, detected, index_version, digest, effective_at) SELECT 'opt_out', 'text', 'word:stop', key_version::smallint, digest, now() FROM privacy.contact_index WHERE contact_id = $1 AND purpose = 'homeowner-phone' RETURNING id",
    )
    .bind(who)
    .fetch_one(&mut *db)
    .await
    .expect("optout event");
    sqlx::query("INSERT INTO messaging.suppression (index_version, digest, event_id, since) SELECT index_version, digest, id, effective_at FROM messaging.optout_event WHERE id = $1")
        .bind(event)
        .execute(&mut *db)
        .await
        .expect("suppression");
    let events = "SELECT count(*) FROM messaging.optout_event WHERE id = $1";
    let suppression = "SELECT count(*) FROM messaging.suppression WHERE event_id = $1";
    assert_eq!(count(&mut db, events, event).await, 1);
    assert_eq!(count(&mut db, suppression, event).await, 1);
    stop(&mut db, who, a, "I'm 11", 30, AgeStop::Under13).await;
    assert_eq!(count(&mut db, events, event).await, 1);
    assert_eq!(count(&mut db, suppression, event).await, 1);
    assert!(closed(&mut db, a).await);
    assert_eq!(answers(&mut db, a).await, 0);
}

/// INT-038, PRIV-007: a mismatched recipient cannot close or purge either sender.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_mismatched_recipient_cannot_purge(mut db: Db) {
    let who = contact(&mut db, 46).await;
    let other = contact(&mut db, 47).await;
    let a = request(&mut db, who, 0).await;
    let b = request(&mut db, other, 0).await;
    answer(&mut db, a).await;
    answer(&mut db, b).await;
    let before = (answers(&mut db, a).await, answers(&mut db, b).await);
    let msg = text(other, "I'm 11", 30);
    assert!(
        stop_if_under_18(&mut db, &secret(), &msg, a, false)
            .await
            .is_err()
    );
    assert!(!closed(&mut db, a).await);
    assert!(!closed(&mut db, b).await);
    assert_eq!(
        (answers(&mut db, a).await, answers(&mut db, b).await),
        before
    );
    assert_eq!(age_replies(&mut db, who).await, 0);
    assert_eq!(age_replies(&mut db, other).await, 0);
}

// The signed, in-process carrier webhook is the same entry used by inbound_text_guards.rs.
#[path = r"../../../app/server/src/inbound_text.rs"]
mod inbound_text;

use axum::body::Body;
use axum::http::{Request as HttpRequest, StatusCode};
use hmac::{Hmac, KeyInit, Mac};
use inbound_text::{INBOUND_PATH, Webhooks, routes};
use laftly_core::api::{Environment, ManualClock};
use sha1::Sha1;
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;

const ROUTE_BASE: &str = "https://hooks.example.test";
const ROUTE_TOKEN: &str = "fake_twilio_auth_token";
const ROUTE_TO: &str = "+19285550100";

fn hooks(pool: &PgPool) -> Arc<Webhooks> {
    Arc::new(Webhooks {
        pool: pool.clone(),
        clock: Arc::new(ManualClock::new(at(0))),
        public_base: ROUTE_BASE.to_owned(),
        auth_token: SecretString::from(ROUTE_TOKEN),
        id_secret: secret(),
        vault: vault(),
        environment: Environment::Test,
        intake: Settings::default(),
    })
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Text `words` from `from` as MessageSid number `sid`, signed; the route's status.
async fn route_text(hooks: &Arc<Webhooks>, sid: u32, from: &str, words: &str) -> StatusCode {
    route_text_with(hooks, (sid, from, words), &[]).await
}

/// [`route_text`] with the `extra` form fields Twilio adds (such as `OptOutType`).
async fn route_text_with(
    hooks: &Arc<Webhooks>,
    (sid, from, words): (u32, &str, &str),
    extra: &[(&'static str, &str)],
) -> StatusCode {
    let sid = format!("SM{sid:032}");
    let mut fields = vec![
        ("MessageSid", sid.as_str()),
        ("From", from),
        ("To", ROUTE_TO),
        ("Body", words),
    ];
    fields.extend_from_slice(extra);
    let body: Vec<String> = fields
        .iter()
        .map(|(n, v)| format!("{n}={}", encode(v)))
        .collect();
    fields.sort_unstable();
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(ROUTE_TOKEN.as_bytes()).expect("key");
    mac.update(format!("{ROUTE_BASE}{INBOUND_PATH}").as_bytes());
    for (name, value) in fields {
        mac.update(name.as_bytes());
        mac.update(value.as_bytes());
    }
    let request = HttpRequest::post(INBOUND_PATH)
        .header(
            "X-Twilio-Signature",
            STANDARD.encode(mac.finalize().into_bytes()),
        )
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(body.join("&")))
        .expect("request");
    let answer = routes(Arc::clone(hooks)).oneshot(request).await;
    answer.expect("answer").status()
}

/// INT-038, CON-008, CON-018: bare keywords keep their carrier effects, not an age stop.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_62_bare_help_and_stop_keep_the_carrier_effects(pool: PgPool) {
    let h = hooks(&pool);
    let phone = "+19285550148";
    assert_eq!(route_text(&h, 1, phone, LEAK).await, StatusCode::OK);
    let mut db = pool.acquire().await.expect("db");
    let (req, who): (Uuid, Uuid) = sqlx::query_as(
        "SELECT c.id, h.contact_id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE c.closed_at IS NULL",
    )
    .fetch_one(&mut *db)
    .await
    .expect("request");
    answer(&mut db, req).await;
    let marker = "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = 'how_soon' AND choice = 'today'";
    let audit = "SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = 'intake.under_18_closed'";
    let help = "SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND template_id = 'help_reply'";
    let before = count(&mut db, marker, req).await;
    assert!(before > 0);
    assert_eq!(count(&mut db, help, who).await, 0);
    assert_eq!(route_text(&h, 2, phone, "HELP").await, StatusCode::OK);
    assert_eq!(count(&mut db, help, who).await, 1);
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM ops.help_keyword WHERE contact_id = $1",
            who
        )
        .await,
        1,
    );
    assert_eq!(count(&mut db, marker, req).await, before);
    assert_eq!(count(&mut db, audit, req).await, 0);
    assert_eq!(age_replies(&mut db, who).await, 0);
    assert_eq!(
        route_text_with(&h, (3, phone, "STOP"), &[("OptOutType", "STOP")]).await,
        StatusCode::OK,
    );
    let suppressed: i64 = sqlx::query_scalar("SELECT count(*) FROM messaging.suppression")
        .fetch_one(&mut *db)
        .await
        .expect("suppression");
    assert_eq!(suppressed, 1);
    assert_eq!(count(&mut db, marker, req).await, before);
    assert_eq!(count(&mut db, audit, req).await, 0);
    assert_eq!(age_replies(&mut db, who).await, 0);
}
