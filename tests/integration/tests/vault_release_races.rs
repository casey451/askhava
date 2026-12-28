//! T925; TD-PICK-59, TD-PICK-10, TD-CALL-05, TD-JOB-02; D-6194; fake data only.
//! PostgreSQL ordering witnesses: separate connections, actual release/re-view/retry APIs, no sleeps.
//! The composition root supplies the existing proof singleton (never a new privacy mint).
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use laftly_adapters::api::{
    AdapterError, Charge, Delivery, IdempotencyKey, IntentMetadata, PaymentIntent, PaymentsAdapter,
    WebhookVendor, verify_webhook,
};
use laftly_adapters::api::{MaskedPool, TwilioConfig};
use laftly_businesses::api::{Acting, Roles, add_member, add_owner, set_roles};
use laftly_calls::api::{
    Answer, Attestation, CallTurn, CloseReason, IncomingCall, Step, answer_call, close_line,
};
use laftly_core::api::Claimed;
use laftly_jobs::api::{JobStatus, current, job_number, move_to};
use laftly_ops::api::Actor;
use laftly_payments::api::{DisputeOpened, record_dispute};
use laftly_payments::api::{Releasable, StripeAccount, VerifiedStripeEvent, paid_release};
use laftly_picks::api::{LINE_RETRY_KIND, Released, ViewAnswer, released_view, retry_line};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::{ExposeSecret, SecretString};
use serde_json::json;
use sha2::Sha256;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;
/// The existing composition root, compiled in place as in problem_complaint.rs.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only selected composition entry points are used")]
mod server;
use server::*;
/// Test fixture or assertion helper.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x66), &key(0x76), &url).expect("vault")
}

/// A masked pool of one fake number.
fn masked() -> MaskedPool {
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let settings = laftly_core::api::Settings::from_pairs(pairs.clone()).expect("settings");
    TwilioConfig::from_settings(&settings, pairs)
        .expect("pool")
        .pool()
        .clone()
}

const PICK: Uuid = Uuid::from_u128(0x332_0042);
const INTENT: &str = "pi_FakeT332";
const WEBHOOK_SECRET: &str = "whsec_fake_t332_not_a_real_secret";
const NOW: i64 = 1_794_100_000;

/// A scripted Stripe: fetches take the next answer (`"down"`: unreachable); refunds are counted.
struct FakeStripe {
    fetches: Mutex<VecDeque<&'static str>>,
    refunds: Mutex<u32>,
}

/// Creates a scripted Stripe stand-in.
fn fake(fetches: &[&'static str]) -> FakeStripe {
    FakeStripe {
        fetches: Mutex::new(fetches.iter().copied().collect()),
        refunds: Mutex::new(0),
    }
}

impl PaymentsAdapter for FakeStripe {
    /// No customer creation in this vector.
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("no customer is made here")
    }

    /// No charge creation in this vector.
    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        panic!("nothing is charged here")
    }

    /// Returns the scripted verified success.
    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        assert_eq!(id, INTENT);
        let status = self
            .fetches
            .lock()
            .expect("lock")
            .pop_front()
            .expect("scripted");
        if status == "down" {
            return Err(AdapterError::NotSent);
        }
        Ok(PaymentIntent {
            id: INTENT.to_owned(),
            status: status.to_owned(),
            amount: 7500,
            currency: "usd".to_owned(),
            customer: "cus_FakeT332".to_owned(),
            metadata: IntentMetadata {
                pick_id: PICK.to_string(),
            },
            livemode: Some(false),
            latest_charge: (status == "succeeded").then(|| "ch_FakeT332".to_owned()),
        })
    }

    /// Counts fake refunds.
    async fn create_refund(
        &self,
        _: &IdempotencyKey,
        intent: &str,
    ) -> Result<String, AdapterError> {
        assert_eq!(intent, INTENT);
        *self.refunds.lock().expect("lock") += 1;
        Ok("re_FakeT332".to_owned())
    }
}

/// The fake Stripe account.
fn account() -> StripeAccount {
    StripeAccount {
        live: false,
        account: "acct_testfake".to_owned(),
    }
}

/// A signature-checked `payment_intent.succeeded` for the pick's own intent.
fn succeeded() -> VerifiedStripeEvent {
    let body = json!({"id": "evt_FakeT332", "type": "payment_intent.succeeded", "livemode": false,
        "data": {"object": {"id": INTENT, "object": "payment_intent"}}})
    .to_string();
    let mut mac =
        <Hmac<Sha256> as KeyInit>::new_from_slice(WEBHOOK_SECRET.as_bytes()).expect("key");
    mac.update(format!("{NOW}.{body}").as_bytes());
    let sig: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let header = format!("t={NOW},v1={sig}");
    let headers = [("Stripe-Signature", header.as_str())];
    let delivery = Delivery {
        url: "https://hooks.example.test/webhooks/stripe",
        body: body.as_bytes(),
        headers: &headers,
    };
    let secret = SecretString::from(WEBHOOK_SECRET.to_owned());
    let hook = verify_webhook(WebhookVendor::Stripe, &secret, delivery, NOW).expect("signed");
    VerifiedStripeEvent::from_webhook(&hook).expect("event")
}

/// A recorded payment intent and pending charge attempt, as in late_success_ended.rs.
async fn cleared(pool: &PgPool, job: Uuid, business: Uuid) -> Releasable {
    sqlx::query("INSERT INTO payments.customer (business_id, stripe_customer_id) VALUES ($1, 'cus_FakeT332')")
        .bind(business).execute(pool).await.expect("customer");
    sqlx::query("INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents, stripe_intent_id, emergency, created_at) VALUES ($1,$2,$3,7500,$4,false,to_timestamp($5 - 18000))")
        .bind(PICK).bind(business).bind(job).bind(INTENT).bind(NOW).execute(pool).await.expect("intent");
    sqlx::query("INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at) VALUES ($1,1,$2,'sent',to_timestamp($3 - 18000))")
        .bind(PICK).bind(business).bind(NOW).execute(pool).await.expect("attempt");
    paid_release(
        pool,
        &fake(&["succeeded"]),
        &account(),
        &succeeded(),
        PICK,
        stamp(),
    )
    .await
    .expect("verified payment")
}

/// The manual release time.
fn stamp() -> Timestamp {
    Timestamp::from_second(NOW).expect("time")
}

/// Connected job and paid pick, seeded as in release_fraud_race.rs.
async fn paid_job(pool: &PgPool, business: Uuid) -> Uuid {
    let mut db = pool.acquire().await.expect("connection");
    let job = laftly_jobs::api::create(&mut db, stamp(), false, Actor::System)
        .await
        .expect("job");
    let path = [
        JobStatus::Intake,
        JobStatus::Open,
        JobStatus::QuotesReady,
        JobStatus::AwaitingConfirm,
        JobStatus::PaymentPending,
        JobStatus::Connected,
    ];
    for pair in path.windows(2) {
        let moved = move_to(&mut db, job, (pair[0], pair[1]), stamp(), Actor::System)
            .await
            .expect("move");
        assert!(moved.applied().is_some());
    }
    sqlx::query("INSERT INTO picks.pick (id, job_id, business_id, quote_number, channel, status, picked_at) VALUES ($1,$2,$3,1,'page','paid',to_timestamp($4))")
        .bind(PICK).bind(job).bind(business).bind(NOW).execute(&mut *db).await.expect("pick");
    job
}

/// The business, team member, connected job and encrypted homeowner for a verified paid pick.
struct Case {
    by: Acting,
    member: Uuid,
    job: Uuid,
    contact: Uuid,
}

/// Seeds a normal paid job and a confirm/billing member; fake names and numbers only.
async fn case(pool: &PgPool) -> Case {
    let mut db = pool.acquire().await.expect("connection");
    let business = laftly_businesses::api::create(&mut db, false, stamp())
        .await
        .expect("business");
    let owner = add_owner(&mut db, business, Uuid::new_v4(), stamp())
        .await
        .expect("owner");
    let by = Acting {
        business,
        member: owner,
    };
    let member = add_member(&mut db, by, Uuid::new_v4(), Roles::BOTH, stamp())
        .await
        .expect("member");
    let contact = store_contact(
        &mut db,
        &vault(),
        &NewContact {
            name: Some("Zelda".into()),
            phone: Some("+19285550177".into()),
            address: Some("12 Test St".into()),
            ..NewContact::default()
        },
    )
    .await
    .expect("contact");
    drop(db);
    let job = paid_job(pool, business).await;
    name_job(pool, contact, job).await;
    Case {
        by,
        member,
        job,
        contact,
    }
}

/// Links `contact` to `job` through her intake answer, as the release's contact lookup reads it.
async fn name_job(pool: &PgPool, contact: Uuid, job: Uuid) {
    let mut db = pool.acquire().await.expect("connection");
    let text = laftly_intake::api::TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound: laftly_intake::api::rules::Inbound {
            words: "my sink leaks",
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: stamp(),
    };
    let opened = laftly_intake::api::receive_text(
        &mut db,
        &SecretString::from("fake-id-secret"),
        &text,
        laftly_intake::api::rules::Settings::default(),
    )
    .await
    .expect("request");
    let code = job.simple().to_string();
    let answer = laftly_intake::api::Answer {
        conversation: opened.conversation.expect("conversation"),
        question: "job.plumbing.p0",
        options: Some(&[(code.as_str(), "fakejob")]),
        words: "fakejob",
        reply: (Uuid::new_v4(), stamp()),
    };
    laftly_intake::api::record_answer(&mut db, &answer)
        .await
        .expect("job named");
    link_job(&mut db, answer.conversation, job).await;
}

/// Mirror intake's set_first_job for this pre-created integration fixture.
async fn link_job(db: &mut sqlx::PgConnection, conversation: Uuid, job: Uuid) {
    sqlx::query("UPDATE intake.conversation SET job_id = COALESCE(job_id, $2) WHERE id = $1")
        .bind(conversation)
        .bind(job)
        .execute(&mut *db)
        .await
        .expect("first job");
    sqlx::query(
        "INSERT INTO intake.request_job (conversation_id, job_id, opened_at) \
         SELECT $1, $2, COALESCE((SELECT max(answered_at) FROM intake.intake_answer \
         WHERE conversation_id = $1 AND question_id LIKE 'job.%' AND choice = $3), now()) \
         ON CONFLICT (conversation_id, job_id) DO NOTHING",
    )
    .bind(conversation)
    .bind(job)
    .bind(job.simple().to_string())
    .execute(db)
    .await
    .expect("request job");
}

/// The release event counts, business notice, vault read and still-open line for this pick/job.
/// All are read after the racing operations join, not from their transactions.
async fn effects(pool: &PgPool, c: &Case) -> (i64, i64, i64, i64) {
    let releases = sqlx::query_scalar("SELECT count(*) FROM picks.release WHERE pick_id = $1")
        .bind(PICK)
        .fetch_one(pool)
        .await
        .expect("release count");
    let notices = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE dedupe_key LIKE '%.release_notice.%' AND payload->>'pick' = $1")
        .bind(PICK.to_string()).fetch_one(pool).await.expect("notice count");
    let reads = audits(pool, "vault_read.picks.release").await;
    let lines = open_lines(pool, c.job).await;
    (releases, notices, reads, lines)
}

/// Counts committed successful vault reads of the named action in this isolated database.
async fn audits(pool: &PgPool, action: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ops.audit_log WHERE action = $1")
        .bind(action)
        .fetch_one(pool)
        .await
        .expect("audit count")
}

/// Open lines for the subject job only.
async fn open_lines(pool: &PgPool, job: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM calls.number_pool WHERE job_id = $1 AND closed_at IS NULL",
    )
    .bind(job)
    .fetch_one(pool)
    .await
    .expect("line count")
}

/// The lock holder's backend PID, used as an observable deterministic synchronization point.
async fn backend(tx: &mut Transaction<'_, Postgres>) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut **tx)
        .await
        .expect("backend")
}

/// Waits for PostgreSQL itself to report that the worker is blocked on our lock.
/// A timeout is a failed harness, never a successful timing-based assertion. No sleeps.
async fn wait_blocked(pool: &PgPool, pid: i32) {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let waiting: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid)))")
                .bind(pid).fetch_one(pool).await.expect("blocking state");
            if waiting { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("worker never reached lock checkpoint");
}

/// Changes job finality through jobs, then runs the same close operation the queued worker uses.
async fn finish_job(pool: &PgPool, job: Uuid, status: JobStatus) {
    let mut db = pool.acquire().await.expect("connection");
    let moved = move_to(
        &mut db,
        job,
        (JobStatus::Connected, status),
        stamp(),
        Actor::System,
    )
    .await
    .expect("final move");
    assert!(moved.applied().is_some(), "job did not become final");
    let number = job_number(&mut db, job).await.expect("job number");
    close_line(&mut db, (job, number), CloseReason::Cancelled, stamp())
        .await
        .expect("close line");
}

/// The real Stripe dispute path, against the succeeded charge from the verified fake webhook.
async fn dispute(pool: &PgPool) {
    let event = DisputeOpened {
        dispute: "dp_FakeT925",
        payment_intent: INTENT,
        amount_cents: 7500,
        due_at: stamp() + jiff::SignedDuration::from_hours(7 * 24),
    };
    assert!(
        record_dispute(pool, &event, stamp())
            .await
            .expect("dispute")
    );
}

/// Real composition sink; proof issuance stays inside the approved production path.
fn sink(pool: &PgPool) -> release_sink::PickReleaser {
    release_sink::PickReleaser::new(
        pool.clone(),
        vault(),
        masked(),
        Arc::new(laftly_core::api::ManualClock::new(stamp())),
    )
}

/// A valid paid clearing, then real production release. No fabricated proof.
async fn show(pool: &PgPool, c: &Case) -> Released {
    sink(pool)
        .settle_and_release(cleared(pool, c.job, c.by.business).await)
        .await
        .expect("release")
}

/// V04: cancel commits while the release sink waits at post-settlement contact lookup.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v04_cancel_before_claim(pool: PgPool) {
    claim_loses(&pool, Some(JobStatus::Cancelled)).await;
}

/// V04: final close commits before the claim (a separate vector from cancellation).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v04_close_before_claim(pool: PgPool) {
    claim_loses(&pool, Some(JobStatus::Closed)).await;
}

/// V04: dispute commits before the claim on the same paid charge.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v04_dispute_before_claim(pool: PgPool) {
    claim_loses(&pool, None).await;
}

/// L-3262, L-3267, L-3269 (FEE-026, PICK-022): a refund stored after the paid pick was cleared and
/// before the release claims it: the claim refuses, so the refunded pick discloses nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l_3262_refund_between_clearing_and_claim_releases_nothing(pool: PgPool) {
    let c = case(&pool).await;
    let cleared = cleared(&pool, c.job, c.by.business).await;
    sqlx::query(
        "INSERT INTO payments.refund (pick_id, trigger, status, tries, requested_at)
         VALUES ($1, 'owner', 'sending', 1, now())",
    )
    .bind(PICK)
    .execute(&pool)
    .await
    .expect("refund");
    let result = sink(&pool).settle_and_release(cleared).await;
    assert!(
        matches!(result, Ok(Released::MovedOn)),
        "a refunded pick was released"
    );
    assert_eq!(effects(&pool, &c).await, (0, 0, 0, 0), "refunded claim");
}

/// Pauses the real sink at contact lookup, after its settlement/finality check.
async fn claim_loses(pool: &PgPool, final_status: Option<JobStatus>) {
    let c = case(pool).await;
    let cleared = cleared(pool, c.job, c.by.business).await;
    let mut check = pool.acquire().await.expect("connection");
    assert!(
        !current(&mut check, c.job)
            .await
            .expect("job")
            .status
            .is_final()
    );
    drop(check);
    let mut lock = pool.begin().await.expect("lock transaction");
    sqlx::query("LOCK TABLE intake.conversation IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *lock)
        .await
        .expect("contact lookup lock");
    let pid = backend(&mut lock).await;
    let worker_pool = pool.clone();
    let worker = tokio::spawn(async move { sink(&worker_pool).settle_and_release(cleared).await });
    wait_blocked(pool, pid).await;
    tokio::time::timeout(Duration::from_secs(10), async {
        if let Some(status) = final_status {
            finish_job(pool, c.job, status).await;
        } else {
            dispute(pool).await;
        }
    })
    .await
    .expect("disqualifying event blocked; ordering checkpoint needs adjustment");
    lock.commit().await.expect("unlock");
    let result = worker.await.expect("worker").expect("release");
    let counts = effects(pool, &c).await;
    assert!(
        matches!(result, Released::MovedOn),
        "disqualified claim did not move on"
    );
    assert_eq!(counts, (0, 0, 0, 0), "disqualified claim side effects");
}

/// V04 reverse order: a legitimate paid release completes before cancellation.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v04_claim_before_cancel(pool: PgPool) {
    claim_wins(&pool, JobStatus::Cancelled).await;
}

/// V04 reverse order: the already-disclosed release remains recorded when the job closes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v04_claim_before_close(pool: PgPool) {
    claim_wins(&pool, JobStatus::Closed).await;
}

/// Reverse order checks that a paid view works, then finality closes its masked line.
async fn claim_wins(pool: &PgPool, status: JobStatus) {
    let c = case(pool).await;
    let Released::Shown(view) = show(pool, &c).await else {
        panic!("paid control not shown")
    };
    assert!(
        view.first_name()
            .is_some_and(|s| s.expose_secret() == "Zelda")
    );
    assert!(
        view.address()
            .is_some_and(|s| s.expose_secret() == "12 Test St")
    );
    let before = effects(pool, &c).await;
    assert_eq!(before.0, 1);
    assert!(
        before.2 > 0 && before.3 == 1,
        "control did not read/open line"
    );
    finish_job(pool, c.job, status).await;
    let after = effects(pool, &c).await;
    assert_eq!(after, (before.0, before.1, before.2, 0));
}

/// V04 reverse order: later dispute does not recall a legitimately disclosed introduction.
/// The current paid re-view behavior is a product-policy pin, not a demand for a new policy.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v04_claim_before_dispute_policy_pin(pool: PgPool) {
    let c = case(&pool).await;
    assert!(matches!(show(&pool, &c).await, Released::Shown(_)));
    dispute(&pool).await;
    let proof = session_minter().business(c.by.member, c.by.business);
    let result = released_view(&pool, &vault(), &proof, PICK)
        .await
        .expect("view");
    assert!(
        matches!(result, ViewAnswer::Shown(_)),
        "post-release dispute policy changed"
    );
}

/// A member demotion or a refused pick status, written on the given connection (its own
/// transaction, or the barrier transaction of a race).
async fn revoke(db: &mut PgConnection, c: &Case, demote: bool) {
    if demote {
        let roles = Roles::new(true, false).expect("roles");
        set_roles(db, c.by, c.member, roles)
            .await
            .expect("demotion");
    } else {
        // BLOCKED: no common public API for all refused status transitions. Seed the exact
        // refused state as released_view's existing database tests do; do not fake the view.
        sqlx::query("UPDATE picks.pick SET status = 'fraud_refunded' WHERE id = $1")
            .bind(PICK)
            .execute(&mut *db)
            .await
            .expect("refused status");
    }
}

/// V05: billing-seat removal after eligibility but before the first vault SELECT.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v05_demotion_before_open(pool: PgPool) {
    view_loses(&pool, true).await;
}

/// V05: a paid pick becomes a refused status after eligibility but before the vault SELECT.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v05_refused_status_before_open(pool: PgPool) {
    view_loses(&pool, false).await;
}

/// D-6238: the revocation's open transaction is the barrier: the view's bare pre-check passes,
/// it then waits on the pick or member row lock the revocation holds, and the revocation commits.
async fn view_loses(pool: &PgPool, demote: bool) {
    let c = case(pool).await;
    assert!(matches!(show(pool, &c).await, Released::Shown(_)));
    let before = audits(pool, "vault_read.picks.released_view").await;
    let mut lock = pool.begin().await.expect("lock transaction");
    revoke(&mut lock, &c, demote).await;
    let pid = backend(&mut lock).await;
    let proof = session_minter().business(c.member, c.by.business);
    let worker_pool = pool.clone();
    let worker =
        tokio::spawn(async move { released_view(&worker_pool, &vault(), &proof, PICK).await });
    wait_blocked(pool, pid).await;
    lock.commit().await.expect("revocation");
    let result = worker.await.expect("worker").expect("view");
    let after = audits(pool, "vault_read.picks.released_view").await;
    assert!(
        matches!(result, ViewAnswer::NotFound),
        "revoked view was not refused"
    );
    assert_eq!(before, after, "refused view opened vault");
}

/// D-6238: with a pool of one the re-view gets no second connection: an error inside 5 seconds,
/// no details and no vault read.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v05_pool_of_one_fails_closed(pool: PgPool) {
    let c = case(&pool).await;
    assert!(matches!(show(&pool, &c).await, Released::Shown(_)));
    let before = audits(&pool, "vault_read.picks.released_view").await;
    let options = (*pool.connect_options()).clone();
    let one = PgPoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .expect("pool of one");
    let proof = session_minter().business(c.member, c.by.business);
    let result = tokio::time::timeout(
        Duration::from_secs(5),
        released_view(&one, &vault(), &proof, PICK),
    )
    .await
    .expect("re-view not bounded");
    assert!(
        result.is_err(),
        "re-view without a second connection answered"
    );
    assert_eq!(
        audits(&pool, "vault_read.picks.released_view").await,
        before
    );
}

/// V05 reverse order: authorized member opens first, demotion then prevents another open.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v05_open_before_demotion(pool: PgPool) {
    view_wins(&pool, true).await;
}

/// V05 reverse order: authorized view first, refused pick status then prevents re-view.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v05_open_before_refused_status(pool: PgPool) {
    view_wins(&pool, false).await;
}

/// Both orders use the same valid session proof and check the successful-read audit delta.
async fn view_wins(pool: &PgPool, demote: bool) {
    let c = case(pool).await;
    assert!(matches!(show(pool, &c).await, Released::Shown(_)));
    let proof = session_minter().business(c.member, c.by.business);
    let result = released_view(pool, &vault(), &proof, PICK)
        .await
        .expect("view");
    assert!(matches!(result, ViewAnswer::Shown(_)));
    let before = audits(pool, "vault_read.picks.released_view").await;
    assert!(before > 0);
    revoke(&mut pool.acquire().await.expect("connection"), &c, demote).await;
    let result = released_view(pool, &vault(), &proof, PICK)
        .await
        .expect("view");
    assert!(matches!(result, ViewAnswer::NotFound));
    assert_eq!(audits(pool, "vault_read.picks.released_view").await, before);
}

/// Release binding with no assigned line: simulate the real release's line-allocation failure.
async fn released_without_line(pool: &PgPool, c: &Case) {
    let _cleared = cleared(pool, c.job, c.by.business).await;
    sqlx::query("INSERT INTO picks.release (pick_id, job_id, business_id, basis, released_at, contact_id, mail_chosen) VALUES ($1,$2,$3,'paid',to_timestamp($4),$5,false)")
        .bind(PICK).bind(c.job).bind(c.by.business).bind(NOW).bind(c.contact)
        .execute(pool).await.expect("release binding");
}

/// Retry payload as the real queue handler consumes it, not a call to assign_number alone.
fn retry_task() -> Claimed {
    Claimed {
        id: 1,
        kind: LINE_RETRY_KIND.to_owned(),
        payload: json!({"pick": PICK}),
        attempts: 1,
    }
}

/// V06: cancellation wins after retry eligibility but before allocation's advisory lock.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v06_cancel_before_retry_assignment(pool: PgPool) {
    retry_loses(&pool, JobStatus::Cancelled).await;
}

/// V06: close wins after retry eligibility but before allocation's advisory lock.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v06_close_before_retry_assignment(pool: PgPool) {
    retry_loses(&pool, JobStatus::Closed).await;
}

/// Hold the same advisory lock that calls::assign_number takes. Close before letting it proceed.
async fn retry_loses(pool: &PgPool, status: JobStatus) {
    let c = case(pool).await;
    released_without_line(pool, &c).await;
    let mut lock = pool.begin().await.expect("lock transaction");
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('calls.number_pool', 76))")
        .execute(&mut *lock)
        .await
        .expect("allocation lock");
    let pid = backend(&mut lock).await;
    let worker_pool = pool.clone();
    let worker =
        tokio::spawn(async move { retry_line(worker_pool, masked(), retry_task(), stamp()).await });
    wait_blocked(pool, pid).await;
    tokio::time::timeout(Duration::from_secs(10), finish_job(pool, c.job, status))
        .await
        .expect("finality blocked; ordering harness requires an earlier checkpoint");
    lock.commit().await.expect("unlock");
    worker.await.expect("worker").expect("retry");
    assert_eq!(
        open_lines(pool, c.job).await,
        0,
        "line opened after finality"
    );
    no_routing(pool).await;
}

/// V06 reverse: allocation completes before cancel; close still removes the line, never reopens.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v06_retry_assignment_before_cancel(pool: PgPool) {
    retry_wins(&pool, JobStatus::Cancelled).await;
}

/// V06 reverse: allocation completes before close; close still removes the line, never reopens.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v06_retry_assignment_before_close(pool: PgPool) {
    retry_wins(&pool, JobStatus::Closed).await;
}

/// Release/assignment first control, then close and retry again.
async fn retry_wins(pool: &PgPool, status: JobStatus) {
    let c = case(pool).await;
    released_without_line(pool, &c).await;
    retry_line(pool.clone(), masked(), retry_task(), stamp())
        .await
        .expect("retry");
    assert_eq!(
        open_lines(pool, c.job).await,
        1,
        "control did not open line"
    );
    finish_job(pool, c.job, status).await;
    retry_line(pool.clone(), masked(), retry_task(), stamp())
        .await
        .expect("final retry");
    assert_eq!(open_lines(pool, c.job).await, 0);
    no_routing(pool).await;
}

/// V06: actual initial release follow-up pauses at the same allocation lock after claim/read.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v06_cancel_before_initial_assignment(pool: PgPool) {
    initial_loses(&pool, JobStatus::Cancelled).await;
}

/// V06: initial assignment after a final close is refused too.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn v06_close_before_initial_assignment(pool: PgPool) {
    initial_loses(&pool, JobStatus::Closed).await;
}

/// Claim and read may legitimately precede finality; only the subsequent assignment loses.
async fn initial_loses(pool: &PgPool, status: JobStatus) {
    let c = case(pool).await;
    let cleared = cleared(pool, c.job, c.by.business).await;
    let mut lock = pool.begin().await.expect("lock transaction");
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('calls.number_pool', 76))")
        .execute(&mut *lock)
        .await
        .expect("allocation lock");
    let pid = backend(&mut lock).await;
    let worker_pool = pool.clone();
    let worker = tokio::spawn(async move { sink(&worker_pool).settle_and_release(cleared).await });
    wait_blocked(pool, pid).await;
    let before = audits(pool, "vault_read.picks.release").await;
    assert!(before > 0, "release did not reach follow-up");
    tokio::time::timeout(Duration::from_secs(10), finish_job(pool, c.job, status))
        .await
        .expect("finality blocked; ordering harness requires an earlier checkpoint");
    lock.commit().await.expect("unlock");
    let _result = worker.await.expect("worker").expect("release");
    assert_eq!(
        open_lines(pool, c.job).await,
        0,
        "initial line opened after close"
    );
    assert_eq!(audits(pool, "vault_read.picks.release").await, before);
    no_routing(pool).await;
}

/// A previously authorized homeowner cannot bridge or get read-back on a closed line.
// BLOCKED: business-side two-wrong-PIN read-back needs a linked business phone fixture.
// This drives the actual routing API with the homeowner phone.
async fn no_routing(pool: &PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let caller = SecretString::from("+19285550177");
    let call = IncomingCall {
        pool_number: "+15005550100",
        caller: &caller,
    };
    let turn = CallTurn {
        attestation: Attestation::A,
        tries_call: 2,
        tries_today: 2,
        entered: None,
    };
    let before = audits(pool, "vault_read.calls.call_readback").await;
    let result = answer_call(&mut db, &vault(), &call, turn)
        .await
        .expect("routing");
    assert!(
        !matches!(
            result,
            Answer::Step(Step::Connect(_) | Step::ReadBack(_)) | Answer::ReadBack(..)
        ),
        "closed line routed"
    );
    assert_eq!(audits(pool, "vault_read.calls.call_readback").await, before);
}

/// CALL-017, OPS-004, L-2425: filling all PINs makes both assignment paths refuse.
/// Their outer transactions must preserve the pool alert and the retry must still fail.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn full_pool_alert_survives_release_and_retry(pool: PgPool) {
    use laftly_calls::api::POOL_ALERT;
    use laftly_picks::api::RELEASE_LINE_FAILED_ALERT;

    let c = case(&pool).await;
    sqlx::query(
        "INSERT INTO calls.number_pool (job_id, homeowner_id, business_id, pool_number, shared,
         pin, assigned_at) SELECT gen_random_uuid(), gen_random_uuid(), gen_random_uuid(),
         '+15005550100', true, lpad(n::text, 4, '0'), now() FROM generate_series(0, 9999) AS n",
    )
    .execute(&pool)
    .await
    .expect("every PIN held");
    let alerts = |kind: &'static str| {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM ops.alert WHERE kind = $1 AND severity = 'high'
             AND resolved_at IS NULL",
        )
        .bind(kind)
        .fetch_one(&pool)
    };
    assert!(matches!(show(&pool, &c).await, Released::Shown(_)));
    assert_eq!(open_lines(&pool, c.job).await, 0);
    assert_eq!(alerts(POOL_ALERT).await.expect("pool alert"), 1);
    assert_eq!(
        alerts(RELEASE_LINE_FAILED_ALERT)
            .await
            .expect("release alert"),
        1
    );
    let retries: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = $1 AND payload->>'pick' = $2",
    )
    .bind(LINE_RETRY_KIND)
    .bind(PICK.to_string())
    .fetch_one(&pool)
    .await
    .expect("retry");
    assert_eq!(retries, 1);

    // First retry sees the open alert. After acknowledgement the next retry must
    // independently persist a new alert, even though assignment still fails.
    for acknowledge in [false, true] {
        if acknowledge {
            sqlx::query("UPDATE ops.alert SET resolved_at = now() WHERE kind = $1")
                .bind(POOL_ALERT)
                .execute(&pool)
                .await
                .expect("acknowledge");
        }
        assert!(
            retry_line(pool.clone(), masked(), retry_task(), stamp())
                .await
                .is_err()
        );
        assert_eq!(alerts(POOL_ALERT).await.expect("pool alert"), 1);
        assert_eq!(open_lines(&pool, c.job).await, 0);
    }
}

/// TXT-027: a paid pick alone is not a caller notice. The release must match,
/// the line must have been assigned and the job must still be connected.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn web_caller_notice_tracks_the_current_release_and_line(pool: PgPool) {
    use laftly_messaging::api::Language;
    use laftly_picks::api::web_call_notice;

    let c = case(&pool).await;
    let mut db = pool.acquire().await.expect("db");
    let language = (Language::En, false);
    let parties = (c.job, c.contact);
    for ids in [(Uuid::new_v4(), c.contact), parties] {
        let notice = web_call_notice(&mut db, ids, language, stamp())
            .await
            .expect("lookup");
        assert!(notice.is_none(), "no released pick");
    }
    released_without_line(&pool, &c).await;
    let waiting = web_call_notice(&mut db, parties, language, stamp())
        .await
        .expect("waiting");
    assert!(waiting.is_none());
    retry_line(pool.clone(), masked(), retry_task(), stamp())
        .await
        .expect("line");
    let other = (c.job, Uuid::new_v4());
    let absent = web_call_notice(&mut db, other, language, stamp())
        .await
        .expect("other contact");
    assert!(absent.is_none());
    let body = web_call_notice(&mut db, parties, language, stamp())
        .await
        .expect("notice");
    assert!(body.is_some(), "active release and line");
    finish_job(&pool, c.job, JobStatus::Closed).await;
    let ended = web_call_notice(&mut db, parties, language, stamp())
        .await
        .expect("closed");
    assert!(ended.is_none());
}

/// BIZ-035, TXT-030: only the business's calls from this release count. A missed
/// first attempt has one delivery status even when the next call reaches a person.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn released_attempts_start_at_release_and_report_the_first_miss_once(pool: PgPool) {
    use laftly_messaging::api::NoticeDelivery;
    use laftly_picks::api::released_calls;

    let c = case(&pool).await;
    let proof = session_minter().business(c.by.member, c.by.business);
    let mut db = pool.acquire().await.expect("db");
    let before = released_calls(&mut db, &proof, PICK)
        .await
        .expect("not released");
    assert!(before.is_empty());
    released_without_line(&pool, &c).await;
    let waiting = released_calls(&mut db, &proof, PICK)
        .await
        .expect("no line");
    assert!(waiting.is_empty());
    retry_line(pool.clone(), masked(), retry_task(), stamp())
        .await
        .expect("line");
    let empty = released_calls(&mut db, &proof, PICK)
        .await
        .expect("no attempts");
    assert!(empty.is_empty());
    sqlx::query(
        "INSERT INTO calls.call_log
         (line_id, call_sid, caller, answered_by, length_seconds, reached_45s, ended_at)
         SELECT n.id, 'CA' || md5(v.delta::text), v.caller, v.answer, 20, false,
                to_timestamp($2::bigint + v.delta)
         FROM calls.number_pool n CROSS JOIN (VALUES
           (-60, 'business', 'person'), (0, 'business', 'nobody'),
           (60, 'homeowner', 'person'), (120, 'business', 'person')
         ) AS v(delta, caller, answer) WHERE n.job_id = $1",
    )
    .bind(c.job)
    .bind(NOW)
    .execute(&mut *db)
    .await
    .expect("call history");
    let attempts = released_calls(&mut db, &proof, PICK)
        .await
        .expect("attempts");
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0].0.at, stamp());
    assert_eq!(attempts[0].1, Some(NoticeDelivery::Absent));
    assert_eq!(attempts[1].0.at.as_second(), NOW + 120);
    assert_eq!(attempts[1].1, None);
}
