//! T896; FEE-019/020/038, BIZ-015/025, D-6040 and D-6117 (F7); fake data only.
//! TD-FEE-20/24 controls are preserved in charge_attempts.rs.

use std::collections::VecDeque;
use std::sync::Mutex;

use askhava_adapters::api::{
    AdapterError, Charge, IdempotencyKey, IntentMetadata, PaymentIntent, PaymentsAdapter,
};
use askhava_core::api::arizona;
use askhava_ops::api::{Actor, Switch, set_switch};
use askhava_payments::api::{
    BusinessId, ChargeOutcome, IntentStripe, PickNow, Press, confirm_and_pay, run_pay_timer,
};
use askhava_payments::api::{
    FeeJob, FeeMode, FeeQuote, PeriodJob, RecurringCap, Service, VisitTier, fee_at_pick,
    fix_fee_at_pick,
};
use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use serde_json::Value;
use sqlx::PgPool;
use sqlx::types::Uuid;

const BUSINESS: BusinessId = BusinessId(Uuid::from_u128(0xb062_0001));
type Answer = Result<PaymentIntent, AdapterError>;

/// A scripted Stripe: each confirm and fetch takes the next scripted answer.
struct FakeStripe {
    calls: Mutex<Vec<String>>,
    intent_id: String,
    confirms: Mutex<VecDeque<Answer>>,
    fetches: Mutex<VecDeque<Answer>>,
}

impl FakeStripe {
    /// Test fixture or adapter operation.
    fn new(confirms: Vec<Answer>, fetches: Vec<Answer>) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            intent_id: "pi_FakeT062".to_owned(),
            confirms: Mutex::new(confirms.into()),
            fetches: Mutex::new(fetches.into()),
        }
    }

    /// Test fixture or adapter operation.
    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("lock").clone()
    }

    /// Test fixture or adapter operation.
    fn log(&self, call: String) {
        self.calls.lock().expect("lock").push(call);
    }
}

/// Test fixture or adapter operation.
fn intent(status: &str) -> Answer {
    Ok(PaymentIntent {
        id: "pi_FakeT062".to_owned(),
        status: status.to_owned(),
        amount: 2500,
        currency: "usd".to_owned(),
        customer: "cus_FakeT062".to_owned(),
        metadata: IntentMetadata {
            pick_id: "fake".to_owned(),
        },
        livemode: Some(false),
        latest_charge: (status == "succeeded").then(|| "ch_FakeT062".to_owned()),
    })
}

impl PaymentsAdapter for FakeStripe {
    /// Test fixture or adapter operation.
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("no customer is made here")
    }

    /// Test fixture or adapter operation.
    async fn create_payment_intent(&self, _: &IdempotencyKey, _: Charge<'_>) -> Answer {
        panic!("a charge never creates a second, confirmed intent (FEE-047)")
    }

    /// Test fixture or adapter operation.
    async fn fetch_payment_intent(&self, id: &str) -> Answer {
        self.log(format!("fetch {id}"));
        let next = self.fetches.lock().expect("lock").pop_front();
        next.unwrap_or(Err(AdapterError::NotSent))
    }

    /// Test fixture or adapter operation.
    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("no refund is made here")
    }
}

impl IntentStripe for FakeStripe {
    /// Test fixture or adapter operation.
    async fn create_intent(
        &self,
        key: &IdempotencyKey,
        customer: &str,
        cents: u32,
        _: &str,
    ) -> Result<String, AdapterError> {
        self.log(format!("create {} {customer} {cents}", key.as_str()));
        let made = self
            .calls()
            .iter()
            .filter(|c| c.starts_with("create"))
            .count();
        Ok(if made == 1 {
            self.intent_id.clone()
        } else {
            format!("{}_{made}", self.intent_id)
        })
    }

    /// Test fixture or adapter operation.
    async fn confirm_intent(&self, key: &IdempotencyKey, intent: &str, pm: &str) -> Answer {
        self.log(format!("confirm {} {intent} {pm}", key.as_str()));
        let next = self.confirms.lock().expect("lock").pop_front();
        next.expect("a scripted confirm answer")
    }
}

/// Test fixture or adapter operation.
fn secret() -> SecretString {
    SecretString::from("fake-id-secret-t062".to_owned())
}

/// Arizona wall-clock time on fake days in November 2026.
/// Test fixture or adapter operation.
fn az(day: i8, hour: i8, minute: i8) -> Timestamp {
    jiff::civil::date(2026, 11, day)
        .at(hour, minute, 0, 0)
        .to_zoned(arizona())
        .expect("zoned")
        .timestamp()
}

/// Test fixture or adapter operation.
fn press(pick: u128, n: u128, cents: u32) -> Press<'static> {
    Press {
        pick: Uuid::from_u128(pick),
        business: BUSINESS,
        job: Uuid::from_u128(pick + 0x100),
        amount_cents: cents,
        payment_method: "pm_FakeCard",
        press: Uuid::from_u128(pick * 100 + n),
        emergency: false,
        now: PickNow::Payable,
    }
}

/// Test fixture or adapter operation.
async fn with_customer(pool: &PgPool) {
    sqlx::query("INSERT INTO payments.customer (business_id, stripe_customer_id) VALUES ($1, $2)")
        .bind(BUSINESS.0)
        .bind("cus_FakeT062")
        .execute(pool)
        .await
        .expect("customer");
}

/// T287 (D-1871): stores the fee fixed at `p`'s pick, for its job, as `fee_at_pick` gives it for
/// a firm quote of that tier, so the press matches it; a press of another business finds the
/// pick's own business's fee, and a $0 press stores nothing.
/// Test fixture or adapter operation.
async fn fixed(pool: &PgPool, p: &Press<'_>) {
    let basis = match p.amount_cents {
        0 => return,
        2500 => 10_000,
        7500 => 100_000,
        _ => 200_000,
    };
    if p.business != BUSINESS {
        return;
    }
    let job = PeriodJob {
        job: FeeJob {
            diagnostic_visit: false,
            visit_tier: VisitTier::DEFAULT,
            fee_free: false,
        },
        service: Service::NotRecurring,
        cap: RecurringCap::DEFAULT,
    };
    let fee = fee_at_pick(FeeQuote::Fixed(basis), None, job, FeeMode::Tiers, None).expect("fee");
    assert_eq!(fee.cents(), u64::from(p.amount_cents));
    let mut conn = pool.acquire().await.expect("conn");
    fix_fee_at_pick(&mut conn, p.pick, BUSINESS, p.job, &fee, az(1, 9, 0))
        .await
        .expect("fee fixed");
}

/// Test fixture or adapter operation.
async fn pay(pool: &PgPool, stripe: &FakeStripe, p: &Press<'_>, at: Timestamp) -> ChargeOutcome {
    fixed(pool, p).await;
    confirm_and_pay(pool, stripe, &secret(), p, at)
        .await
        .expect("press")
}

/// Test fixture or adapter operation.
async fn tasks(pool: &PgPool, kind: &str) -> Vec<(Value, Timestamp)> {
    let rows: Vec<(Value, jiff_sqlx::Timestamp)> =
        sqlx::query_as("SELECT payload, run_at FROM core.task WHERE kind = $1 ORDER BY id")
            .bind(kind)
            .fetch_all(pool)
            .await
            .expect("tasks");
    rows.into_iter().map(|(p, t)| (p, t.to_jiff())).collect()
}

#[derive(Clone, Copy)]
enum Change {
    None,
    Charging,
    All,
    SafeMode,
    Retime,
    Stop,
    End,
    Paid,
    Unavailable,
    ResumedWhileUnavailable,
}

struct DuringFetch {
    pool: PgPool,
    change: Change,
    pick: Uuid,
    due: Timestamp,
    calls: std::sync::atomic::AtomicUsize,
}

impl DuringFetch {
    /// Commit a competing change before delivering Stripe's stale answer.
    async fn change(&self) {
        use Change::*;
        let mut db = self.pool.acquire().await.expect("independent connection");
        match self.change {
            Charging | All => {
                let switch = if matches!(self.change, Charging) {
                    Switch::Charging
                } else {
                    Switch::All
                };
                set_switch(&mut db, switch, true, Actor::Owner(Uuid::from_u128(0x896)))
                    .await
                    .expect("pause");
            }
            SafeMode => {
                sqlx::query(r#"UPDATE ops.safe_mode SET "on" = true, since = now()"#)
                    .execute(&mut *db)
                    .await
                    .expect("safe mode fixture");
            }
            Retime => {
                sqlx::query("UPDATE payments.pay_timer SET due_at = due_at + interval '5 minutes' WHERE pick_id = $1 AND kind = 'card-fix'")
                    .bind(self.pick).execute(&mut *db).await.expect("retime");
            }
            Stop => {
                sqlx::query("UPDATE payments.pay_timer SET due_at = NULL, left_seconds = 0 WHERE pick_id = $1 AND kind = 'card-fix'")
                    .bind(self.pick).execute(&mut *db).await.expect("stop");
            }
            End => {
                sqlx::query("UPDATE payments.pay_timer SET ended_at = due_at WHERE pick_id = $1 AND kind = 'card-fix'")
                    .bind(self.pick).execute(&mut *db).await.expect("end timer");
            }
            Paid => {
                // D-6117: distinct latest try, without the normal success side effects.
                sqlx::query("INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at, decided_at) SELECT pick_id, 2, $2, 'succeeded', started_at, $3 FROM payments.charge_attempt WHERE pick_id = $1 AND try_no = 1 AND status = 'declined'")
                    .bind(self.pick).bind(Uuid::from_u128(0x896002)).bind(jiff_sqlx::Timestamp::from(self.due)).execute(&mut *db).await.expect("paid fixture");
            }
            ResumedWhileUnavailable => self.pause_and_resume(&mut db).await,
            None | Unavailable => {}
        }
    }

    /// FEE-038: exercise the normal timer rewrite while the old task is still waiting.
    async fn pause_and_resume(&self, db: &mut sqlx::PgConnection) {
        let owner = Actor::Owner(Uuid::from_u128(0x896));
        for (paused, at) in [(true, self.due), (false, az(3, 10, 20))] {
            set_switch(db, Switch::Charging, paused, owner)
                .await
                .expect("charging switch");
            askhava_payments::api::sync_pause(&self.pool, at)
                .await
                .expect("sync timers");
        }
    }
}

impl PaymentsAdapter for DuringFetch {
    /// Timers never create customers.
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("unexpected customer")
    }
    /// Timers never charge.
    async fn create_payment_intent(&self, _: &IdempotencyKey, _: Charge<'_>) -> Answer {
        panic!("unexpected charge")
    }
    /// The timer must have reached the external fetch, not an early skip.
    async fn fetch_payment_intent(&self, id: &str) -> Answer {
        assert_eq!(id, "pi_FakeT062");
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.change().await;
        match self.change {
            Change::Unavailable | Change::ResumedWhileUnavailable => Err(AdapterError::NotSent),
            _ => intent("requires_payment_method"),
        }
    }
    /// Timers do not refund directly.
    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("unexpected refund")
    }
}

/// Set up the timer through the real Confirm path.
async fn setup(pool: &PgPool, change: Change, status: &str) -> (DuringFetch, Value) {
    with_customer(pool).await;
    let p = press(0x896, 1, 2500);
    let stripe = FakeStripe::new(vec![intent(status)], vec![]);
    assert!(matches!(
        pay(pool, &stripe, &p, az(3, 9, 0)).await,
        ChargeOutcome::Declined(_)
    ));
    let timers = tasks(pool, askhava_payments::api::TIMER_KIND).await;
    assert_eq!(timers.len(), 1);
    let (payload, due) = timers[0].clone();
    (
        DuringFetch {
            pool: pool.clone(),
            change,
            pick: p.pick,
            due,
            calls: 0.into(),
        },
        payload,
    )
}

/// The end event, intent and ledger must agree; no charge or duplicate event is allowed.
async fn check(pool: &PgPool, f: &DuringFetch, ended: bool) {
    let actual: bool = sqlx::query_scalar(
        "SELECT ended_at IS NOT NULL FROM payments.pick_intent WHERE pick_id = $1",
    )
    .bind(f.pick)
    .fetch_one(pool)
    .await
    .expect("intent");
    assert_eq!(actual, ended);
    let events = tasks(pool, askhava_payments::api::PICK_ENDED_KIND).await;
    assert_eq!(events.len(), if ended { 1 } else { 0 });
    if ended {
        assert_eq!(events[0].0["reason"], "card-fix");
    }
    let charges: i64 =
        sqlx::query_scalar("SELECT count(*) FROM payments.ledger_entry WHERE kind = 'charge'")
            .fetch_one(pool)
            .await
            .expect("charge count");
    assert_eq!(charges, 0);
    assert_eq!(f.calls.load(std::sync::atomic::Ordering::SeqCst), 1);
}

/// The exact running timer state, including the pause's saved seconds.
async fn timer(pool: &PgPool, f: &DuringFetch) -> (Option<Timestamp>, Option<i64>, bool) {
    let (due, left, ended): (Option<jiff_sqlx::Timestamp>, Option<i64>, bool) = sqlx::query_as("SELECT due_at, left_seconds, ended_at IS NOT NULL FROM payments.pay_timer WHERE pick_id = $1 AND kind = 'card-fix'")
        .bind(f.pick).fetch_one(pool).await.expect("timer state");
    (due.map(|t| t.to_jiff()), left, ended)
}

/// Drive the actual timer at its queued due time.
async fn run(pool: &PgPool, f: &DuringFetch, payload: &Value) {
    run_pay_timer(pool, f, payload, f.due)
        .await
        .expect("timer handler");
}

/// D-6040: pause set while stripe is asked does not end pick.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn pause_set_while_stripe_is_asked_does_not_end_pick(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::Charging, "requires_payment_method").await;
    run(&pool, &f, &payload).await;
    check(&pool, &f, false).await;
    assert_eq!(timer(&pool, &f).await, (None, Some(0), false));
}

/// D-6040: all pause set while stripe is asked does not end pick.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn all_pause_set_while_stripe_is_asked_does_not_end_pick(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::All, "requires_payment_method").await;
    run(&pool, &f, &payload).await;
    check(&pool, &f, false).await;
    assert_eq!(timer(&pool, &f).await, (None, Some(0), false));
}

/// D-6040: retimed while stripe is asked does not end pick.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn retimed_while_stripe_is_asked_does_not_end_pick(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::Retime, "requires_payment_method").await;
    run(&pool, &f, &payload).await;
    check(&pool, &f, false).await;
    assert_eq!(
        timer(&pool, &f).await.0,
        f.due.checked_add(SignedDuration::from_mins(5)).ok()
    );
}

/// D-6040: stopped timer during fetch is ignored.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn stopped_timer_during_fetch_is_ignored(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::Stop, "requires_payment_method").await;
    run(&pool, &f, &payload).await;
    check(&pool, &f, false).await;
    assert_eq!(timer(&pool, &f).await, (None, Some(0), false));
}

/// D-6040: ended timer during fetch is ignored.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn ended_timer_during_fetch_is_ignored(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::End, "requires_payment_method").await;
    run(&pool, &f, &payload).await;
    check(&pool, &f, false).await;
    assert!(timer(&pool, &f).await.2);
}

/// D-6040: new success while stripe is asked does not end pick.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn new_success_while_stripe_is_asked_does_not_end_pick(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::Paid, "requires_payment_method").await;
    run(&pool, &f, &payload).await;
    check(&pool, &f, false).await;
    let tries: Vec<String> = sqlx::query_scalar(
        "SELECT status FROM payments.charge_attempt WHERE pick_id = $1 ORDER BY try_no",
    )
    .bind(f.pick)
    .fetch_all(&pool)
    .await
    .expect("tries");
    assert_eq!(tries, ["declined", "succeeded"]);
    assert!(!timer(&pool, &f).await.2);
}

/// D-6040: unchanged card fix ends once.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn unchanged_card_fix_ends_once(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::None, "requires_payment_method").await;
    run(&pool, &f, &payload).await;
    check(&pool, &f, true).await;
    assert!(timer(&pool, &f).await.2);
    run(&pool, &f, &payload).await;
    check(&pool, &f, true).await;
}

/// D-6040: unavailable card fix retimes.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn unavailable_card_fix_retimes(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::Unavailable, "requires_payment_method").await;
    run(&pool, &f, &payload).await;
    run(&pool, &f, &payload).await;
    check(&pool, &f, false).await;
    assert_eq!(
        timer(&pool, &f).await.0,
        f.due.checked_add(SignedDuration::from_mins(5)).ok()
    );
    let timers = tasks(&pool, askhava_payments::api::TIMER_KIND).await;
    assert_eq!(timers.len(), 2);
    assert_eq!(timers[1].1, az(3, 10, 5));
}

/// The database retains fractions of a second, while the task carries whole seconds.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn unavailable_card_fix_matches_fractional_due(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::Unavailable, "requires_payment_method").await;
    sqlx::query("UPDATE payments.pay_timer SET due_at = due_at + interval '750 milliseconds' WHERE pick_id = $1 AND kind = 'card-fix'")
        .bind(f.pick).execute(&pool).await.expect("fractional due");
    run(&pool, &f, &payload).await;
    check(&pool, &f, false).await;
    assert_eq!(timer(&pool, &f).await.0, Some(az(3, 10, 5)));
}

/// FEE-019, FEE-038, L-0658: the timer expired at 10:00. While Stripe was being
/// asked, a charging pause moved it to 10:20. The stale fetch must not queue 10:05.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn unavailable_card_fix_preserves_resumed_deadline(pool: PgPool) {
    let (f, payload) = setup(
        &pool,
        Change::ResumedWhileUnavailable,
        "requires_payment_method",
    )
    .await;
    run(&pool, &f, &payload).await;
    check(&pool, &f, false).await;
    let resumed = az(3, 10, 20);
    assert_eq!(timer(&pool, &f).await, (Some(resumed), None, false));
    let timers = tasks(&pool, askhava_payments::api::TIMER_KIND).await;
    assert_eq!(timers.len(), 2);
    assert_eq!(timers[1].1, resumed);
    assert_eq!(timers[1].0["due"], resumed.as_second());
}

/// The append-only ledger uses a database clock; seed only the input rows at exact instants.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn owner_money_view_splits_ledger_at_arizona_midnight(pool: PgPool) {
    use askhava_payments::api::{Month, owner_money_view};
    for (at, cents, stripe, key) in [
        ("2026-11-01T06:59:59Z", 2500_i64, "ch_FakeOct", "fake.oct"),
        ("2026-11-01T07:00:00Z", 7500_i64, "ch_FakeNov", "fake.nov"),
    ] {
        sqlx::query("INSERT INTO payments.ledger_entry (kind, business_id, job_id, amount_cents, stripe_id, idempotency_key, recorded_at) VALUES ('charge', $1, $2, $3, $4, $5, $6)")
            .bind(BUSINESS.0).bind(Uuid::new_v4()).bind(cents).bind(stripe).bind(key)
            .bind(jiff_sqlx::Timestamp::from(at.parse::<Timestamp>().expect("timestamp")))
            .execute(&pool).await.expect("ledger fixture");
    }
    for (month, cents) in [(10, 2500), (11, 7500), (12, 0)] {
        let view = owner_money_view(&pool, Month::new(2026, month).expect("month"), 0)
            .await
            .expect("view");
        assert_eq!(view.collected, cents);
        assert_eq!(view.ledger.charges, cents);
    }
}

/// D-2625: exact business-facing labels and signs, excluding the Stripe dispute fee.
#[test]
fn statement_csv_dispute_and_reversal_labels() {
    use askhava_payments::api::{
        DISPUTE_FEE_CENTS, EntryKind, MoneyView, Statement, StatementLine,
    };
    let a = Uuid::from_u128(0x89601);
    let b = Uuid::from_u128(0x89602);
    let lines = vec![
        StatementLine {
            kind: EntryKind::Dispute,
            job: Some(a),
            amount_cents: -2500,
            recorded_at: az(1, 9, 0),
        },
        StatementLine {
            kind: EntryKind::Dispute,
            job: Some(b),
            amount_cents: 7500 + DISPUTE_FEE_CENTS,
            recorded_at: az(2, 9, 0),
        },
    ];
    let totals = MoneyView::from_entries(lines.iter().map(|l| (l.kind, l.amount_cents)))
        .expect("ledger totals");
    let csv = askhava_portals::api::statement_csv(&Statement { lines, totals });
    assert_eq!(
        csv,
        format!(
            "date,entry,job,amount\n2026-11-01,Bank dispute closed: fee owed again,{a},25.00\n2026-11-02,You disputed this charge with your bank,{b},-75.00\n"
        )
    );
}

/// Safe mode is also a charging pause even if both explicit switches remain clear.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn safe_mode_set_while_stripe_is_asked_does_not_end_pick(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::SafeMode, "requires_payment_method").await;
    run(&pool, &f, &payload).await;
    check(&pool, &f, false).await;
    assert_eq!(timer(&pool, &f).await, (None, Some(0), false));
}

/// D-6040: wait on the actual intent lock, then commit a competing retime before releasing it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn intent_lock_wait_revalidates_fresh_snapshot(pool: PgPool) {
    let (f, payload) = setup(&pool, Change::None, "requires_payment_method").await;
    let mut writer = pool.begin().await.expect("writer");
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *writer)
        .await
        .expect("pid");
    sqlx::query("SELECT pick_id FROM payments.pick_intent WHERE pick_id = $1 FOR UPDATE")
        .bind(f.pick)
        .fetch_one(&mut *writer)
        .await
        .expect("intent lock");
    let f = std::sync::Arc::new(f);
    let worker = {
        let f = f.clone();
        let pool = pool.clone();
        tokio::spawn(async move { run(&pool, &f, &payload).await })
    };
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let blocked: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE $1 = ANY(pg_blocking_pids(pid)))")
                .bind(pid).fetch_one(&pool).await.expect("lock observation");
            if blocked { break; }
            tokio::task::yield_now().await;
        }
    }).await.expect("timer must reach the held intent lock");
    assert_eq!(f.calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    sqlx::query("UPDATE payments.pay_timer SET due_at = due_at + interval '5 minutes' WHERE pick_id = $1 AND kind = 'card-fix'")
        .bind(f.pick).execute(&mut *writer).await.expect("retime");
    writer.commit().await.expect("release lock");
    tokio::time::timeout(std::time::Duration::from_secs(10), worker)
        .await
        .expect("worker timeout")
        .expect("worker");
    check(&pool, &f, false).await;
    assert_eq!(
        timer(&pool, &f).await.0,
        f.due.checked_add(SignedDuration::from_mins(5)).ok()
    );
}

/// A Stripe-down timer with a now-declined Stripe answer stays open for card fix, not pick end.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn stripe_down_answered_stays_open(pool: PgPool) {
    with_customer(&pool).await;
    let p = press(0x897, 1, 2500);
    let stripe = FakeStripe::new(
        vec![Err(AdapterError::NotSent)],
        vec![intent("requires_payment_method")],
    );
    let _ = pay(&pool, &stripe, &p, az(3, 9, 0)).await;
    let timers = tasks(&pool, askhava_payments::api::TIMER_KIND).await;
    assert_eq!(timers.len(), 1);
    let (payload, due) = timers[0].clone();
    assert_eq!(payload["kind"], "stripe-down");
    run_pay_timer(&pool, &stripe, &payload, due)
        .await
        .expect("timer");
    assert!(
        tasks(&pool, askhava_payments::api::PICK_ENDED_KIND)
            .await
            .is_empty()
    );
    assert_eq!(
        stripe
            .calls()
            .iter()
            .filter(|c| c.starts_with("fetch"))
            .count(),
        1
    );
    assert_eq!(
        stripe
            .calls()
            .iter()
            .filter(|c| c.starts_with("confirm"))
            .count(),
        1
    );
    let ended: bool = sqlx::query_scalar(
        "SELECT ended_at IS NOT NULL FROM payments.pick_intent WHERE pick_id = $1",
    )
    .bind(p.pick)
    .fetch_one(&pool)
    .await
    .expect("intent");
    assert!(!ended);
}

/// FEE-030, L-0676: neither ledger reports nor statements may expose a wrapped subtotal.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn overflowing_ledger_rejects_reports(pool: PgPool) {
    use askhava_payments::api::{
        ExpenseError, LedgerError, MoneyEventError, Month, business_statement, money_view,
        owner_money_view,
    };
    let at = "2026-11-05T00:00:00Z"
        .parse::<Timestamp>()
        .expect("timestamp");
    for (cents, stripe) in [(i64::MAX, "ch_FakeMax"), (1, "ch_FakeOne")] {
        sqlx::query("INSERT INTO payments.ledger_entry (kind, business_id, job_id, amount_cents, stripe_id, idempotency_key, recorded_at) VALUES ('charge', $1, $2, $3, $4, $4, $5)")
            .bind(BUSINESS.0).bind(Uuid::new_v4()).bind(cents).bind(stripe)
            .bind(jiff_sqlx::Timestamp::from(at))
            .execute(&pool).await.expect("ledger fixture");
    }
    let window = (at, at + SignedDuration::from_hours(1));
    assert_eq!(
        money_view(&pool, window).await,
        Err(MoneyEventError::Ledger(LedgerError::Amount))
    );
    assert_eq!(
        business_statement(&pool, BUSINESS.0, window).await,
        Err(MoneyEventError::Ledger(LedgerError::Amount))
    );
    let month = Month::new(2026, 11).expect("month");
    assert_eq!(
        owner_money_view(&pool, month, 860).await,
        Err(ExpenseError::Amount)
    );
}

/// FEE-030, L-0676: signed reversals can bring a subtotal back into range.
#[test]
fn ledger_narrows_after_reversals_and_fee_splits() {
    use askhava_payments::api::{
        DISPUTE_FEE_CENTS,
        EntryKind::{Charge, CounteringFee, CounteringFeeReturn, Credit, Dispute, Refund},
        LedgerError, MoneyView,
    };

    let max = i64::MAX;
    let entries = [(Refund, max), (Refund, 1), (Refund, -1)];
    let view = MoneyView::from_entries(entries).expect("reversal");
    assert_eq!(view.refunds, max);
    assert_eq!(view.net(), Ok(-max));
    let fee = DISPUTE_FEE_CENTS;
    let split = [(Charge, max), (CounteringFee, max), (Dispute, fee + 1)];
    assert_eq!(MoneyView::from_entries(split), Err(LedgerError::Amount));
    let view = MoneyView::from_entries(split.into_iter().chain([(CounteringFeeReturn, fee)]))
        .expect("fee return");
    assert_eq!(
        (view.disputes, view.dispute_fees, view.net()),
        (1, max, Ok(-1))
    );
    let min = MoneyView::from_entries([(Refund, max), (Credit, 1)]).expect("negative net");
    assert_eq!(min.net(), Ok(i64::MIN));
    assert_eq!(
        MoneyView::from_entries([(Refund, max), (Credit, 2)]),
        Err(LedgerError::Amount)
    );
    assert_eq!(
        MoneyView::from_entries([(Charge, max), (CounteringFeeReturn, 1)]),
        Err(LedgerError::Amount)
    );
    let offset = MoneyView::from_entries([(Refund, max), (Credit, 2), (CounteringFeeReturn, 2)]);
    assert_eq!(offset.expect("net cancellation").net(), Ok(-max));
}
