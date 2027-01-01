//! TD-FEE-30, TD-FEE-31 and TD-SEC-17's auto-confirm case (PICK-048, PICK-056, FEE-014, FEE-016,
//! FEE-041, SEC-038; D-401, D-480, D-1758): on a fresh database, the quote form's box is absent
//! until Stripe's written answer is filed, a tick needs a Verify code from the last 5 minutes, a
//! proven pick of a ticked quote makes exactly one off-session confirm with its own key, a decline
//! or `authentication_required` falls back to the normal Confirm step with no card-fix window, an
//! untick before the pick and a text pick charge nothing, and a removed member, a fee change or a
//! card change voids the tick (the card change with a notice to the business). The off-session
//! charge passes the same hard monthly limit as a press.
//!
//! Stripe is a fake whose on-session confirm panics, so only the off-session confirm can charge.
//! Stripe's written answer is inserted directly (T108 files it later, D-491). All IDs are fake.

use std::sync::Mutex;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{
    AdapterError, Charge, IdempotencyKey, IntentMetadata, ListedIntent, PaymentIntent,
    PaymentsAdapter,
};
use laftly_businesses::api::{
    Acting, Checks, Event, add_owner, apply, create, record_session_step_up,
};
use laftly_jobs::api::record_job_facts;
use laftly_licensing::api::{arizona_day, check_license, import_roc_list};
use laftly_ops::api::Actor;
use laftly_payments::api::{
    ATTEMPT_ACTION, BusinessId, CardFixWindow, ChargeOutcome, IntentStripe, JoinDates,
    OffSessionOutcome, OffSessionStripe, PickNow, Press, SavedCard, attempt_label, card_fix_window,
    confirm_and_pay, save_card, set_fee_limit,
};
use laftly_picks::api::{
    AutoConfirmed, PICK_MADE_KIND, PagePick, PickProof, Skip, Void, WaiverFacts, auto_confirm,
    end_for_leaving, lapse, page_pick, withdraw_paused,
};
use laftly_portals::api::{
    AUTO_CONFIRM_ROUTE, AutoConfirmBoxError, BUSINESS_SESSION_LIFE, BusinessPrincipal, CookieJar,
    Realm, auto_confirm_box, business_principal, set_auto_confirm, start_session,
};
use laftly_quotes::api::{AUTO_CONFIRM_VERSION, AutoConfirmTick, Untick, auto_confirm_of};
use laftly_quotes::api::{tick_auto_confirm, untick_auto_confirm};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const FEE: u64 = 7500;
/// The second the pick is made, after every tick but the late one.
const PICKED: i64 = 50;
const CARD: &str = "pm_FakeT209";
type Answer = Result<PaymentIntent, AdapterError>;

fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_793_000_000).expect("time") + SignedDuration::from_secs(secs)
}

fn secret() -> SecretString {
    SecretString::from("fake-id-secret-t209".to_owned())
}

/// Hold the create response while another caller sees the same intent on Stripe's list.
struct DelayedIntent {
    pick: Uuid,
    created: tokio::sync::Notify,
    release: tokio::sync::Notify,
}

/// A fake Stripe: the off-session confirm answers `answer` and is recorded; the on-session
/// confirm answers `press` and is recorded, and panics when no press is expected (FEE-014: only
/// the business's press charges on-session).
struct FakeStripe {
    calls: Mutex<Vec<String>>,
    answer: fn() -> Answer,
    press: Option<fn() -> Answer>,
    delayed: Option<DelayedIntent>,
}

impl FakeStripe {
    fn new(answer: fn() -> Answer) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            answer,
            press: None,
            delayed: None,
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("lock").clone()
    }
}

fn intent(status: &str) -> Answer {
    Ok(PaymentIntent {
        id: "pi_FakeT209".to_owned(),
        status: status.to_owned(),
        amount: 7500,
        currency: "usd".to_owned(),
        customer: "cus_FakeT209".to_owned(),
        metadata: IntentMetadata {
            pick_id: "fake".to_owned(),
        },
        livemode: Some(false),
        latest_charge: (status == "succeeded").then(|| "ch_FakeT209".to_owned()),
    })
}

fn succeeded() -> Answer {
    intent("succeeded")
}

fn declined() -> Answer {
    Err(AdapterError::Vendor {
        status: 402,
        code: None,
    })
}

fn needs_approval() -> Answer {
    intent("requires_action")
}

impl PaymentsAdapter for FakeStripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Ok("cus_FakeT209".to_owned())
    }

    async fn create_payment_intent(&self, _: &IdempotencyKey, _: Charge<'_>) -> Answer {
        panic!("no confirmed intent is created")
    }

    async fn fetch_payment_intent(&self, _: &str) -> Answer {
        (self.answer)()
    }

    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("no refund here")
    }
}

impl IntentStripe for FakeStripe {
    async fn create_intent(
        &self,
        _: &IdempotencyKey,
        _: &str,
        cents: u32,
        _: &str,
    ) -> Result<String, AdapterError> {
        self.calls
            .lock()
            .expect("lock")
            .push(format!("create {cents}"));
        if let Some(delay) = &self.delayed {
            assert_eq!(
                self.calls().len(),
                1,
                "only the first caller creates an intent"
            );
            delay.created.notify_one();
            delay.release.notified().await;
        }
        Ok("pi_FakeT209".to_owned())
    }

    async fn customer_intents(
        &self,
        _: &str,
        _: Timestamp,
    ) -> Result<Vec<ListedIntent>, AdapterError> {
        let delay = self.delayed.as_ref().ok_or(AdapterError::NotSent)?;
        Ok(vec![ListedIntent {
            id: "pi_FakeT209".to_owned(),
            status: "requires_payment_method".to_owned(),
            amount: 7500,
            currency: "usd".to_owned(),
            pick_id: Some(delay.pick.to_string()),
        }])
    }

    async fn confirm_intent(&self, key: &IdempotencyKey, intent: &str, pm: &str) -> Answer {
        let press = self
            .press
            .expect("an auto-confirm never confirms on-session");
        let call = format!("on_session {} {intent} {pm}", key.as_str());
        self.calls.lock().expect("lock").push(call);
        press()
    }
}

impl OffSessionStripe for FakeStripe {
    async fn confirm_off_session(&self, key: &IdempotencyKey, intent: &str, pm: &str) -> Answer {
        let call = format!("off_session {} {intent} {pm}", key.as_str());
        self.calls.lock().expect("lock").push(call);
        (self.answer)()
    }
}

/// One business, its owner signed in, a customer, a saved card, a job with a quote and a waiting
/// page pick made at `at(50)` through `picks`' own `page_pick`, so its fee ($75) is fixed and its
/// pick notice queued as for any pick. Ticks before `at(50)` were placed before the pick.
struct World {
    pool: PgPool,
    who: Acting,
    principal: BusinessPrincipal,
    job: Uuid,
    pick: Uuid,
}

/// FEE-030, TD-FEE-30, D-6798: the signed-in business may Confirm the plumbing job.
async fn eligible(db: &mut PgConnection, business: Uuid) {
    let checks = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    apply(db, business, Event::Checked(checks), Actor::System, at(0))
        .await
        .expect("active account");
    let list = "license_number,class,status,issued_on\nROC900631,CR-37,Active,2016-01-01\n";
    import_roc_list(db, arizona_day(Timestamp::now()), list)
        .await
        .expect("today's ROC list");
    check_license(db, business, "ROC900631")
        .await
        .expect("fresh ROC check");
}

async fn signed_in(db: &mut PgConnection) -> (Acting, BusinessPrincipal) {
    let business = create(db, false, at(0)).await.expect("business");
    let member = add_owner(db, business, Uuid::from_u128(0x2090_00d1), at(0))
        .await
        .expect("owner");
    eligible(db, business).await;
    let jar = start_session(
        db,
        CookieJar::new(),
        (Realm::Business, member),
        BUSINESS_SESSION_LIFE,
        at(0),
    )
    .await
    .expect("session");
    sqlx::query(
        "INSERT INTO portals.business_session (session_id, business_id) \
         SELECT id, $2 FROM portals.session WHERE actor_id = $1",
    )
    .bind(member)
    .bind(business)
    .execute(&mut *db)
    .await
    .expect("business session");
    let principal = business_principal(db, &jar, at(1)).await.expect("read");
    (Acting { business, member }, principal.expect("signed in"))
}

async fn save(db: &mut PgConnection, business: Uuid, card: &str, when: Timestamp) {
    let card = SavedCard::new(card, "card", "visa", "4242").expect("card");
    save_card(db, BusinessId(business), &card, when)
        .await
        .expect("saved");
}

/// Keep the quote open so consent changes can complete before the page pick.
async fn before_pick(pool: &PgPool) -> (Acting, BusinessPrincipal, Uuid) {
    let mut db = pool.acquire().await.expect("db");
    let (who, principal) = signed_in(&mut db).await;
    sqlx::query("INSERT INTO payments.customer (business_id, stripe_customer_id) VALUES ($1, $2)")
        .bind(who.business)
        .bind("cus_FakeT209")
        .execute(&mut *db)
        .await
        .expect("customer");
    save(&mut db, who.business, CARD, at(2)).await;
    let job = Uuid::from_u128(0x2090_000b);
    seed_job(&mut db, (job, who.business)).await;
    (who, principal, job)
}

async fn world(pool: PgPool) -> World {
    let (who, principal, job) = before_pick(&pool).await;
    let pick = pick_quote(&pool, job).await;
    World {
        pool,
        who,
        principal,
        job,
        pick,
    }
}

async fn seed_job(db: &mut PgConnection, (job, business): (Uuid, Uuid)) {
    let statements = [
        "INSERT INTO jobs.job (id, status, created_at, status_at, timer_from) \
         VALUES ($1, 'quotes_ready', $3, $3, $3)",
        "INSERT INTO jobs.job_number (number, job_id, issued_at) VALUES (1209, $1, $3)",
        "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, confirm_on_site, \
         notes, original, ai_read, confirmed, received_at) \
         VALUES ($1, $2, 'firm', 100000, false, '', 'Fake quote', false, true, $3)",
    ];
    for sql in statements {
        sqlx::query(sql)
            .bind(job)
            .bind(business)
            .bind(at(3).to_sqlx())
            .execute(&mut *db)
            .await
            .expect(sql);
    }
    laftly_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    let types = ["leak repair".to_owned()];
    record_job_facts(db, job, "plumbing_repair", &types)
        .await
        .expect("job facts");
}

async fn file_answer(pool: &PgPool, allows: bool, when: Timestamp) {
    sqlx::query(
        "INSERT INTO quotes.stripe_written_answer (answered_on, reference, allows, filed_at) \
         VALUES ('2026-11-01', 'FAKE-REF-209', $1, $2)",
    )
    .bind(allows)
    .bind(when.to_sqlx())
    .execute(pool)
    .await
    .expect("answer filed");
}

impl World {
    async fn tick(&self, member: Uuid, fee: u64, card: &str) {
        self.tick_at(member, (fee, card), at(10)).await;
    }

    async fn tick_at(&self, member: Uuid, (fee, card): (u64, &str), when: Timestamp) {
        let tick = AutoConfirmTick {
            member,
            fee_cents: fee,
            authorization_version: AUTO_CONFIRM_VERSION,
            payment_method: card.to_owned(),
        };
        let mut db = self.pool.acquire().await.expect("db");
        tick_auto_confirm(&mut db, (self.job, self.who.business), &tick, when)
            .await
            .expect("ticked");
    }

    async fn run(&self, stripe: &FakeStripe, proof: PickProof) -> AutoConfirmed {
        self.run_as(stripe, proof, (&no_win(), &[])).await
    }

    async fn run_as(
        &self,
        stripe: &FakeStripe,
        proof: PickProof,
        (dates, same_customer_jobs): (&JoinDates, &[Uuid]),
    ) -> AutoConfirmed {
        let waiver = WaiverFacts {
            dates,
            same_customer_jobs,
        };
        auto_confirm(
            &self.pool,
            stripe,
            &secret(),
            (self.pick, proof, false),
            waiver,
            at(60),
        )
        .await
        .expect("auto-confirm")
    }

    async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .bind(self.pick)
            .fetch_one(&self.pool)
            .await
            .expect(sql)
    }

    async fn pick_notices(&self) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM core.task WHERE kind = $2 AND payload->>'pick' = $1::text",
        )
        .bind(self.pick)
        .bind(PICK_MADE_KIND)
        .fetch_one(&self.pool)
        .await
        .expect("pick notices")
    }

    /// The business's own "Confirm and pay" press on the pick, on-session.
    fn press(&self) -> Press<'static> {
        Press {
            pick: self.pick,
            business: BusinessId(self.who.business),
            job: self.job,
            amount_cents: 7500,
            payment_method: CARD,
            press: Uuid::from_u128(0x2090_00f1),
            emergency: false,
            now: PickNow::Payable,
        }
    }

    async fn void_notices(&self) -> i64 {
        self.count(
            "SELECT count(*) FROM core.task WHERE kind = 'picks.auto_confirm_voided' \
             AND payload->>'why' = 'card_changed' AND payload->>'pick' = $1::text",
        )
        .await
    }
}

/// The dates of a business with no sign-up on file: never a free first win.
fn no_win() -> JoinDates {
    JoinDates {
        joined: Timestamp::MAX,
        launch: Timestamp::MAX,
        trades_opened: Vec::new(),
    }
}

/// The dates of a business that joined in its free-win window (FEE-010).
fn in_window() -> JoinDates {
    JoinDates {
        joined: at(0),
        launch: at(0),
        trades_opened: Vec::new(),
    }
}

fn key(pick: Uuid, try_no: i32) -> String {
    let label = attempt_label(pick, try_no);
    IdempotencyKey::derive(&secret(), ATTEMPT_ACTION, &[&label])
        .as_str()
        .to_owned()
}

/// TD-FEE-30 (PICK-048, D-401): with no filed answer, or one saying no, the box is absent and a
/// ticked quote's pick charges nothing and calls no Stripe.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_no_filed_answer_no_box_and_no_charge(pool: PgPool) {
    let w = world(pool).await;
    let mut db = w.pool.acquire().await.expect("db");
    let shown = auto_confirm_box(&mut db, &w.principal, (w.job, Some(FEE))).await;
    assert_eq!(shown, Ok(None), "no record, no box");
    file_answer(&w.pool, false, at(4)).await;
    let shown = auto_confirm_box(&mut db, &w.principal, (w.job, Some(FEE))).await;
    assert_eq!(shown, Ok(None), "an answer saying no, no box");
    w.tick(w.who.member, FEE, CARD).await;
    let stripe = FakeStripe::new(succeeded);
    let done = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Skipped(Skip::NotFiled));
    assert!(stripe.calls().is_empty());
    file_answer(&w.pool, true, at(5)).await;
    let shown = auto_confirm_box(&mut db, &w.principal, (w.job, Some(FEE))).await;
    let shown = shown.expect("read").expect("box shown once filed");
    assert!(shown.ticked);
    assert!(
        shown
            .authorization
            .contains("$75 for this quote's introduction")
    );
}

/// TD-FEE-30 (PICK-048, FEE-016): a page-code pick of a ticked quote makes exactly one
/// off-session confirm of the fixed fee with its own attempt key; running it again sends nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_one_off_session_charge_with_its_own_key(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let stripe = FakeStripe::new(succeeded);
    let done = w.run(&stripe, PickProof::PageCode).await;
    let paid = OffSessionOutcome::Charged("pi_FakeT209".to_owned());
    assert_eq!(done, AutoConfirmed::Tried(paid.clone()));
    let again = w.run(&stripe, PickProof::PortalSession).await;
    assert_eq!(again, AutoConfirmed::Tried(paid));
    let expected = vec![
        "create 7500".to_owned(),
        format!("off_session {} pi_FakeT209 {CARD}", key(w.pick, 1)),
    ];
    assert_eq!(
        stripe.calls(),
        expected,
        "one intent, one off-session confirm"
    );
    let attempts = w
        .count("SELECT count(*) FROM payments.charge_attempt WHERE pick_id = $1")
        .await;
    assert_eq!(attempts, 1);
}

/// TD-FEE-30 (PICK-048, PICK-019): a decline falls back to the normal Confirm step: nothing
/// charged, the pick still waits with its pick notice queued, no card-fix window runs, and the
/// business's own press afterwards is a new attempt (try 2, its own key) that charges on-session.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_a_decline_falls_back_to_confirm(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let mut stripe = FakeStripe::new(declined);
    let done = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Tried(OffSessionOutcome::FellBack));
    let mut db = w.pool.acquire().await.expect("db");
    let window = card_fix_window(&mut db, w.pick).await.expect("window");
    assert_eq!(window, CardFixWindow::Closed, "no card-fix window");
    let waiting = w
        .count("SELECT count(*) FROM picks.pick WHERE id = $1 AND status = 'awaiting_confirm'")
        .await;
    assert_eq!(waiting, 1, "the pick waits for the normal Confirm step");
    assert_eq!(w.pick_notices().await, 1, "the pick notice is queued");
    stripe.press = Some(succeeded);
    let paid = confirm_and_pay(&w.pool, &stripe, &secret(), &w.press(), at(120)).await;
    assert_eq!(paid, Ok(ChargeOutcome::Succeeded("pi_FakeT209".to_owned())));
    let calls = stripe.calls();
    let expected = format!("on_session {} pi_FakeT209 {CARD}", key(w.pick, 2));
    assert_eq!(calls.last(), Some(&expected), "try 2 with its own key");
    assert_ne!(key(w.pick, 1), key(w.pick, 2));
}

const REPAIR_NOTICES: &str = "SELECT count(*) FROM core.task WHERE kind = 'payments.card_needs_fix'
                             AND payload->>'pick' = $1::text";

/// PICK-048, FEE-020: only the business's own declined press asks for a replacement card.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn repair_notice_only_for_a_manual_decline(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let mut stripe = FakeStripe::new(declined);
    let result = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(result, AutoConfirmed::Tried(OffSessionOutcome::FellBack));
    assert_eq!(w.count(REPAIR_NOTICES).await, 0);
    stripe.press = Some(declined);
    let manual = confirm_and_pay(&w.pool, &stripe, &secret(), &w.press(), at(120)).await;
    assert!(matches!(manual, Ok(ChargeOutcome::Declined(_))));
    assert_eq!(w.count(REPAIR_NOTICES).await, 1);
    let mut db = w.pool.acquire().await.expect("db");
    let window = card_fix_window(&mut db, w.pick).await.expect("window");
    assert!(matches!(window, CardFixWindow::Running(_)));
}

/// A delayed decline must leave the window closed at commit. No auto-confirm replay
/// runs after the check to clean up a mistakenly opened window.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_delayed_off_session_decline_needs_no_repair_notice(pool: PgPool) {
    use laftly_payments::api::{CHECK_AFTER, CHECK_KIND, run_charge_check};

    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let pending = FakeStripe::new(|| intent("processing"));
    let done = w.run(&pending, PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Tried(OffSessionOutcome::Undecided));
    let payload = sqlx::query_scalar(
        "SELECT payload FROM core.task WHERE kind = $1 AND payload->>'pick' = $2::text",
    )
    .bind(CHECK_KIND)
    .bind(w.pick)
    .fetch_one(&w.pool)
    .await
    .expect("scheduled check");
    let answer = FakeStripe::new(|| intent("requires_payment_method"));
    run_charge_check(&w.pool, &answer, &payload, at(60) + CHECK_AFTER)
        .await
        .expect("charge check");
    let declined = w.count("SELECT count(*) FROM payments.charge_attempt WHERE pick_id = $1 AND status = 'declined'").await;
    assert_eq!(declined, 1);
    assert_eq!(w.count(REPAIR_NOTICES).await, 0);
    let mut db = w.pool.acquire().await.expect("db");
    let window = card_fix_window(&mut db, w.pick).await.expect("window");
    assert_eq!(window, CardFixWindow::Closed);
}

/// D-2784: a card-fix window left open by a failed stop (simulated by reopening it) is ended by
/// the next run, which answers from the recorded attempt and never calls Stripe again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_a_rerun_ends_a_card_fix_window_left_open(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let stripe = FakeStripe::new(declined);
    w.run(&stripe, PickProof::PageCode).await;
    sqlx::query("UPDATE payments.pay_timer SET ended_at = NULL WHERE pick_id = $1")
        .bind(w.pick)
        .execute(&w.pool)
        .await
        .expect("reopened");
    let mut db = w.pool.acquire().await.expect("db");
    let open = card_fix_window(&mut db, w.pick).await.expect("window");
    assert!(
        matches!(open, CardFixWindow::Running(_)),
        "reopened: {open:?}"
    );
    let sent = stripe.calls().len();
    let again = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(again, AutoConfirmed::Tried(OffSessionOutcome::FellBack));
    let window = card_fix_window(&mut db, w.pick).await.expect("window");
    assert_eq!(window, CardFixWindow::Closed, "the rerun ends it");
    assert_eq!(stripe.calls().len(), sent, "no second Stripe call");
}

/// TD-FEE-30 (PICK-048): a card the bank must approve off-session falls back the same way.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_authentication_required_falls_back(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let stripe = FakeStripe::new(needs_approval);
    let done = w.run(&stripe, PickProof::PortalSession).await;
    assert_eq!(done, AutoConfirmed::Tried(OffSessionOutcome::FellBack));
    assert_eq!(w.count(REPAIR_NOTICES).await, 0);
    let mut db = w.pool.acquire().await.expect("db");
    let window = card_fix_window(&mut db, w.pick).await.expect("window");
    assert_eq!(window, CardFixWindow::Closed);
}

/// TD-FEE-30 (PICK-048): a box unticked before the pick changes nothing: no Stripe call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_unticked_before_the_pick_changes_nothing(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let mut db = w.pool.acquire().await.expect("db");
    let quote = (w.job, w.who.business);
    let ended = untick_auto_confirm(&mut db, quote, Untick::Business, at(20)).await;
    assert_eq!(ended, Ok(true));
    let stripe = FakeStripe::new(succeeded);
    let done = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Skipped(Skip::NotTicked));
    assert!(stripe.calls().is_empty());
}

/// TD-FEE-31 (PICK-056): a text pick of an auto-confirm quote makes no off-session charge; the
/// tick stays and the normal Confirm email goes as for any pick.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_31_a_text_pick_never_auto_charges(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let stripe = FakeStripe::new(succeeded);
    let done = w.run(&stripe, PickProof::Text).await;
    assert_eq!(done, AutoConfirmed::Skipped(Skip::NotProven));
    assert!(stripe.calls().is_empty());
    let mut db = w.pool.acquire().await.expect("db");
    let kept = auto_confirm_of(&mut db, (w.job, w.who.business), None).await;
    assert!(kept.expect("read").is_some(), "the tick stays");
}

/// TD-FEE-31 (PICK-056, FEE-014): a pick stored as a text pick never auto-charges, even when
/// the caller passes a page-code proof: the stored channel wins.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_31_a_stored_text_pick_never_auto_charges_whatever_the_caller_says(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    sqlx::query("UPDATE picks.pick SET channel = 'text', inbox_id = $2 WHERE id = $1")
        .bind(w.pick)
        .bind(Uuid::from_u128(0x2090_00a1))
        .execute(&w.pool)
        .await
        .expect("a text pick");
    let stripe = FakeStripe::new(succeeded);
    for proof in [PickProof::PageCode, PickProof::PortalSession] {
        let done = w.run(&stripe, proof).await;
        assert_eq!(done, AutoConfirmed::Skipped(Skip::NotProven));
    }
    assert!(stripe.calls().is_empty(), "no Stripe call");
}

/// PICK-048 ("if the homeowner picks it"): a tick placed after the pick never fires for it, and
/// the tick stays for the quote form.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pick_048_a_tick_after_the_pick_does_not_fire(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick_at(w.who.member, (FEE, CARD), at(PICKED + 1)).await;
    let stripe = FakeStripe::new(succeeded);
    let done = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Skipped(Skip::NotTicked));
    assert!(stripe.calls().is_empty());
    let mut db = w.pool.acquire().await.expect("db");
    let at_pick = auto_confirm_of(&mut db, (w.job, w.who.business), Some(at(PICKED))).await;
    assert_eq!(at_pick, Ok(None), "not ticked at the pick");
    let live = auto_confirm_of(&mut db, (w.job, w.who.business), None).await;
    assert!(
        live.expect("read").is_some(),
        "the later tick is still live"
    );
}

/// TD-FEE-31 (PICK-056): a tick by a member since removed does not fire, and is voided.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_31_a_removed_members_tick_does_not_fire(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    let member = Uuid::from_u128(0x2090_00e1);
    sqlx::query(
        "INSERT INTO businesses.team_member (id, business_id, mailbox_id, cards_and_quotes, \
         confirm_and_billing, added_at, removed_at) VALUES ($1, $2, $3, false, true, $4, $5)",
    )
    .bind(member)
    .bind(w.who.business)
    .bind(Uuid::from_u128(0x2090_00e2))
    .bind(at(1).to_sqlx())
    .bind(at(30).to_sqlx())
    .execute(&w.pool)
    .await
    .expect("removed member");
    w.tick(member, FEE, CARD).await;
    let stripe = FakeStripe::new(succeeded);
    let done = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Voided(Void::AuthorGone));
    assert!(stripe.calls().is_empty());
}

/// TD-FEE-31 (PICK-056): a fee change between the tick and the pick falls back to Confirm.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_31_a_fee_change_falls_back(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, 2500, CARD).await;
    let stripe = FakeStripe::new(succeeded);
    let done = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Voided(Void::FeeChanged));
    assert!(stripe.calls().is_empty());
}

/// TD-FEE-31 (PICK-056): a card change voids the tick and the business is told, once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_31_a_card_change_voids_and_tells_the_business(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let mut db = w.pool.acquire().await.expect("db");
    save(&mut db, w.who.business, "pm_FakeT209New", at(40)).await;
    let stripe = FakeStripe::new(succeeded);
    let done = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Voided(Void::CardChanged));
    assert!(stripe.calls().is_empty());
    assert_eq!(w.void_notices().await, 1, "the business is told");
    let tick = auto_confirm_of(&mut db, (w.job, w.who.business), None).await;
    assert_eq!(tick, Ok(None), "the tick is void");
}

/// D-1758, FEE-041: the off-session charge passes the same hard monthly limit as a press: over
/// the limit nothing is confirmed.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn fee_041_the_off_session_charge_keeps_the_monthly_limit(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let mut db = w.pool.acquire().await.expect("db");
    set_fee_limit(&mut db, BusinessId(w.who.business), Some(5000))
        .await
        .expect("limit");
    let stripe = FakeStripe::new(succeeded);
    let done = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Tried(OffSessionOutcome::OverLimit));
    assert!(stripe.calls().iter().all(|c| !c.starts_with("off_session")));
}

/// TD-SEC-17 (SEC-038, D-480): ticking the box with a live session but no Verify code in the last
/// 5 minutes is refused and logged; with a 4-minute-old code it is stored; at 5:01 it is refused.
/// An untick needs no code.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_17_ticking_needs_a_fresh_code(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    let mut db = w.pool.acquire().await.expect("db");
    let tick = |on: bool| (w.job, FEE, on);
    let none = set_auto_confirm(&mut db, &w.principal, tick(true), at(100)).await;
    assert_eq!(none, Err(AutoConfirmBoxError::NeedsCode));
    let logged: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM portals.security_event WHERE kind = 'authz_denied' AND route = $1",
    )
    .bind(AUTO_CONFIRM_ROUTE)
    .fetch_one(&mut *db)
    .await
    .expect("events");
    assert_eq!(logged, 1, "the refusal is logged");
    let code = record_session_step_up(&mut db, w.who, w.principal.session(), at(110));
    code.await.expect("code");
    let late = set_auto_confirm(&mut db, &w.principal, tick(true), at(411)).await;
    assert_eq!(late, Err(AutoConfirmBoxError::NeedsCode), "5:01 refused");
    let fresh = set_auto_confirm(&mut db, &w.principal, tick(true), at(350)).await;
    assert_eq!(fresh, Ok(()), "4 minutes passes");
    let stored = auto_confirm_of(&mut db, (w.job, w.who.business), None).await;
    let stored = stored.expect("read").expect("ticked");
    assert_eq!((stored.member, stored.fee_cents), (w.who.member, FEE));
    assert_eq!(stored.payment_method, CARD);
    let off = set_auto_confirm(&mut db, &w.principal, tick(false), at(900)).await;
    assert_eq!(off, Ok(()), "an untick needs no code");
    let gone = auto_confirm_of(&mut db, (w.job, w.who.business), None).await;
    assert_eq!(gone, Ok(None));
}

/// [`FakeStripe`] whose intent opening saves a new card for `business` on another connection,
/// before it answers: the card changes while the charge is under way.
struct CardSwapStripe {
    inner: FakeStripe,
    swap: (PgPool, Uuid),
}

impl PaymentsAdapter for CardSwapStripe {
    async fn create_customer(
        &self,
        key: &IdempotencyKey,
        id: &str,
    ) -> Result<String, AdapterError> {
        self.inner.create_customer(key, id).await
    }

    async fn create_payment_intent(&self, key: &IdempotencyKey, charge: Charge<'_>) -> Answer {
        self.inner.create_payment_intent(key, charge).await
    }

    async fn fetch_payment_intent(&self, intent: &str) -> Answer {
        self.inner.fetch_payment_intent(intent).await
    }

    async fn create_refund(&self, key: &IdempotencyKey, id: &str) -> Result<String, AdapterError> {
        self.inner.create_refund(key, id).await
    }
}

impl IntentStripe for CardSwapStripe {
    async fn create_intent(
        &self,
        key: &IdempotencyKey,
        customer: &str,
        cents: u32,
        pick: &str,
    ) -> Result<String, AdapterError> {
        let (pool, business) = &self.swap;
        let mut db = pool.acquire().await.expect("second connection");
        save(&mut db, *business, "pm_FakeT209New", at(55)).await;
        self.inner.create_intent(key, customer, cents, pick).await
    }

    async fn confirm_intent(&self, key: &IdempotencyKey, intent: &str, pm: &str) -> Answer {
        self.inner.confirm_intent(key, intent, pm).await
    }
}

impl OffSessionStripe for CardSwapStripe {
    async fn confirm_off_session(&self, key: &IdempotencyKey, intent: &str, pm: &str) -> Answer {
        self.inner.confirm_off_session(key, intent, pm).await
    }
}

/// TD-FEE-31 (PICK-056, Hermes L-0678): a card saved while the off-session charge opens Stripe's
/// intent is seen by the attempt: nothing is confirmed, the tick is void and the business is told.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_31_a_card_change_during_the_charge_charges_nothing(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let stripe = CardSwapStripe {
        inner: FakeStripe::new(succeeded),
        swap: (w.pool.clone(), w.who.business),
    };
    let key = secret();
    let run = (w.pick, PickProof::PageCode, false);
    let dates = no_win();
    let waiver = WaiverFacts {
        dates: &dates,
        same_customer_jobs: &[],
    };
    let done = auto_confirm(&w.pool, &stripe, &key, run, waiver, at(60)).await;
    let done = done.expect("auto-confirm");
    assert_eq!(done, AutoConfirmed::Voided(Void::CardChanged));
    let calls = stripe.inner.calls();
    assert!(
        !calls.iter().any(|c| c.starts_with("off_session")),
        "calls: {calls:?}"
    );
    assert_eq!(w.void_notices().await, 1, "the business is told");
}

async fn pick_quote(pool: &PgPool, job: Uuid) -> Uuid {
    let mut tx = pool.begin().await.expect("tx");
    let picked = page_pick(&mut tx, (job, false), 1, Actor::System, at(PICKED)).await;
    let Ok(PagePick::Picked(pick)) = picked else {
        panic!("a page pick");
    };
    tx.commit().await.expect("commit");
    pick
}

/// L-2916: the untick waits behind an uncommitted replacement. Before the fix
/// it waited on the old tick, then missed the newly committed row entirely.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_withdrawing_during_replacement_leaves_no_authorization(pool: PgPool) {
    let (who, principal, job) = before_pick(&pool).await;
    file_answer(&pool, true, at(4)).await;
    let quote = (job, who.business);
    let replacement = AutoConfirmTick {
        member: who.member,
        fee_cents: FEE,
        authorization_version: AUTO_CONFIRM_VERSION,
        payment_method: CARD.to_owned(),
    };
    let mut db = pool.acquire().await.expect("untick");
    tick_auto_confirm(&mut db, quote, &replacement, at(10))
        .await
        .expect("first tick");
    let mut tx = pool.begin().await.expect("replacement");
    tick_auto_confirm(&mut tx, quote, &replacement, at(20))
        .await
        .expect("replace");
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *db)
        .await
        .expect("untick session");
    let release = async {
        let waiting = "SELECT pg_backend_pid() = ANY(pg_blocking_pids($1))";
        while !sqlx::query_scalar::<_, bool>(waiting)
            .bind(pid)
            .fetch_one(&mut *tx)
            .await
            .expect("waiting on replacement")
        {
            tokio::task::yield_now().await;
        }
        tx.commit().await.expect("commit replacement");
    };
    let off = set_auto_confirm(&mut db, &principal, (job, FEE, false), at(30));
    let ((), ended) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(release, off)
    })
    .await
    .expect("untick waited for replacement");
    assert_eq!(ended, Ok(()));
    assert_eq!(auto_confirm_of(&mut db, quote, None).await, Ok(None));
    drop(db);
    let pick = pick_quote(&pool, job).await;
    let stripe = FakeStripe::new(succeeded);
    let proof = (pick, PickProof::PageCode, false);
    let dates = no_win();
    let waiver = WaiverFacts {
        dates: &dates,
        same_customer_jobs: &[],
    };
    let done = auto_confirm(&pool, &stripe, &secret(), proof, waiver, at(60)).await;
    assert_eq!(done, Ok(AutoConfirmed::Skipped(Skip::NotTicked)));
    assert!(stripe.calls().is_empty());
}

/// TD-FEE-30 (PICK-048, FEE-010, FEE-013): a pick that is the business's free first win, or repeat
/// work for the same homeowner, is never charged by the auto-confirm: no Stripe call, the tick kept
/// and the pick still waiting for the business's own Confirm. The same pick is charged once neither
/// applies.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_a_free_introduction_is_never_auto_charged(pool: PgPool) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let earlier = Uuid::from_u128(0x2090_000e);
    sqlx::query(
        "INSERT INTO payments.ledger_entry (kind, business_id, job_id, amount_cents, \
         idempotency_key) VALUES ('repeat-customer', $1, $2, 0, 'fake.t209.earlier')",
    )
    .bind(w.who.business)
    .bind(earlier)
    .execute(&w.pool)
    .await
    .expect("an earlier introduction");
    let stripe = FakeStripe::new(succeeded);
    let free = [
        (in_window(), vec![], "a free first win"),
        (no_win(), vec![w.job, earlier], "repeat work"),
    ];
    for (dates, jobs, why) in &free {
        let done = w.run_as(&stripe, PickProof::PageCode, (dates, jobs)).await;
        assert_eq!(done, AutoConfirmed::Skipped(Skip::NoFeeDue), "{why}");
        assert!(stripe.calls().is_empty(), "{why}");
    }
    let mut db = w.pool.acquire().await.expect("db");
    let kept = auto_confirm_of(&mut db, (w.job, w.who.business), None).await;
    assert!(kept.expect("read").is_some(), "the tick is kept");
    let waiting = "SELECT count(*) FROM picks.pick WHERE id = $1 AND status = 'awaiting_confirm'";
    assert_eq!(w.count(waiting).await, 1);
    let paid = OffSessionOutcome::Charged("pi_FakeT209".to_owned());
    let done = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Tried(paid), "a fee is due");
}

/// How a pick ends with no press, its job never in Payment pending.
#[derive(Clone, Copy, Debug)]
enum NoPress {
    Leaving,
    Lapse,
    Paused,
    Replaced,
}

/// FEE-021, BIZ-051, PICK-019, CON-029: an auto-confirm that was declined leaves the pick waiting
/// with its PaymentIntent open; when the pick then ends as `how`, that PaymentIntent ends too.
async fn an_ended_pick_closes_its_payment(pool: PgPool, how: NoPress) {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    let done = w.run(&FakeStripe::new(declined), PickProof::PageCode).await;
    assert_eq!(done, AutoConfirmed::Tried(OffSessionOutcome::FellBack));
    let open = "SELECT count(*) FROM payments.pick_intent WHERE pick_id = $1 AND ended_at IS NULL";
    assert_eq!(w.count(open).await, 1, "left open by the declined charge");
    let mut tx = w.pool.begin().await.expect("tx");
    let by = (Actor::System, at(120));
    match how {
        NoPress::Leaving => {
            let ended = end_for_leaving(&mut tx, (w.pick, w.job), false, by).await;
            ended.expect("left");
        }
        NoPress::Lapse => {
            lapse(&mut tx, w.pick, false, by).await.expect("lapsed");
        }
        NoPress::Paused => {
            let ended = withdraw_paused(&mut tx, &[w.job], by.0, by.1).await;
            assert_eq!(ended.expect("withdrawn"), [w.pick]);
        }
        NoPress::Replaced => {
            sqlx::query(
                "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, \
                 confirm_on_site, notes, original, ai_read, confirmed, received_at) \
                 VALUES ($1, $2, 'firm', 100000, false, '', 'Fake quote', false, true, $3)",
            )
            .bind(w.job)
            .bind(Uuid::from_u128(0x2090_00b2))
            .bind(at(70).to_sqlx())
            .execute(&mut *tx)
            .await
            .expect("another quote");
            let other = page_pick(&mut tx, (w.job, false), 2, by.0, by.1).await;
            assert!(matches!(other, Ok(PagePick::Picked(_))), "another pick");
        }
    }
    tx.commit().await.expect("commit");
    assert_eq!(w.count(open).await, 0, "{how:?}: the payment ended too");
    let ended = "SELECT count(*) FROM picks.pick WHERE id = $1 AND ended_at IS NOT NULL";
    assert_eq!(w.count(ended).await, 1, "{how:?}");
}

/// FEE-021, BIZ-051: the business leaves.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_leaving_closes_a_declined_auto_confirm(pool: PgPool) {
    an_ended_pick_closes_its_payment(pool, NoPress::Leaving).await;
}

/// FEE-021, PICK-019: the Confirm window ends.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_a_lapse_closes_a_declined_auto_confirm(pool: PgPool) {
    an_ended_pick_closes_its_payment(pool, NoPress::Lapse).await;
}

/// FEE-021, CON-029: the homeowner's CANCEL pauses the job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_a_pause_closes_a_declined_auto_confirm(pool: PgPool) {
    an_ended_pick_closes_its_payment(pool, NoPress::Paused).await;
}

/// FEE-021, PICK-032: she picks another quote instead.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_30_another_pick_closes_a_declined_auto_confirm(pool: PgPool) {
    an_ended_pick_closes_its_payment(pool, NoPress::Replaced).await;
}

#[path = "auto_confirm/replay.rs"]
mod replay;
