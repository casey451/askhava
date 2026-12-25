//! TD-FEE-32 (FEE-047, SEC-018, FEE-005; D-490, D-7671; Hermes L-0620): on a fresh database, a
//! pick keeps at most one chargeable PaymentIntent when Stripe's answer or the insert of it was
//! lost and Stripe has forgotten the idempotency key (after about 24 hours) by the next Confirm
//! load. Also: two loads at once make one, before and after the key's life; a failed lookup makes
//! none; a canceled intent is never stored; and no pick is stuck for ever.
//!
//! Stripe is a fake that keeps what the real one keeps: each key with its first parameters and
//! answer until [`Stripe::forget_keys`], and every intent, listed newest first. The pool the code
//! under test gets holds one connection, and every fake call takes it, so a connection held across
//! a Stripe call fails the test. Fake IDs only.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{
    AdapterError, Charge, IdempotencyKey, ListedIntent, PaymentIntent, PaymentsAdapter,
};
use laftly_payments::api::{
    BusinessId, ChargeError, FeeJob, FeeMode, FeeQuote, INTENT_MISMATCH_ALERT, IntentStripe,
    KEY_LIFE, OffSessionCharge, OffSessionOutcome, OffSessionStripe, PeriodJob, PickNow, Press,
    RecurringCap, Service, VisitTier, charge_off_session, fee_at_pick, fix_fee_at_pick,
    open_intent,
};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;
use tokio::sync::Barrier;

const BUSINESS: BusinessId = BusinessId(Uuid::from_u128(0xb620_0001));
const PICK: Uuid = Uuid::from_u128(0x0620_0042);
const JOB: Uuid = Uuid::from_u128(0x0620_0142);
const CUSTOMER: &str = "cus_FakeL0620";
const CARD: &str = "pm_FakeL0620";
const FEE: u32 = 7500;

/// `hours` and `minutes` after the pick's first Confirm load.
fn at(hours: i64, minutes: i64) -> Timestamp {
    Timestamp::from_second(1_793_700_000 + hours * 3600 + minutes * 60).expect("time")
}

/// What Stripe keeps, and the calls it got.
#[derive(Default)]
struct Kept {
    /// Each live key's first parameters and the intent it answered with.
    keys: HashMap<String, (String, String)>,
    /// Every intent, oldest first, with its creation time.
    intents: Vec<(Timestamp, ListedIntent)>,
    creates: usize,
    lists: usize,
}

struct Stripe {
    kept: Mutex<Kept>,
    /// The one-connection pool the code under test uses.
    pool: PgPool,
    now: Mutex<Timestamp>,
    /// The request never reaches Stripe.
    down: AtomicBool,
    /// Stripe makes the intent, and its answer is lost.
    lose_answer: AtomicBool,
    list_fails: AtomicBool,
    /// Both of two loads must be in their create before either is answered.
    meet: Option<Barrier>,
}

impl Stripe {
    async fn new(pool: &PgPool) -> Self {
        let one = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(Duration::from_secs(5))
            .connect_with(pool.connect_options().as_ref().clone())
            .await
            .expect("one-connection pool");
        Self {
            kept: Mutex::default(),
            pool: one,
            now: Mutex::new(at(0, 0)),
            down: AtomicBool::new(false),
            lose_answer: AtomicBool::new(false),
            list_fails: AtomicBool::new(false),
            meet: None,
        }
    }

    fn forget_keys(&self) {
        self.kept.lock().expect("lock").keys.clear();
    }

    /// An intent of `CUSTOMER` made at Stripe at `made` that no row names.
    fn plant(&self, made: Timestamp, id: &str, pick: Option<Uuid>, status: &str, cents: u32) {
        let intent = ListedIntent {
            id: id.to_owned(),
            status: status.to_owned(),
            amount: i64::from(cents),
            currency: "usd".to_owned(),
            pick_id: pick.map(|p| p.to_string()),
        };
        self.kept.lock().expect("lock").intents.push((made, intent));
    }

    /// The IDs of the pick's intents that can be charged.
    fn chargeable(&self) -> Vec<String> {
        let kept = self.kept.lock().expect("lock");
        let pick = PICK.to_string();
        kept.intents
            .iter()
            .filter(|(_, i)| i.pick_id.as_deref() == Some(&pick) && i.status != "canceled")
            .map(|(_, i)| i.id.clone())
            .collect()
    }

    /// How many creates and lists Stripe got.
    fn calls(&self) -> (usize, usize) {
        let kept = self.kept.lock().expect("lock");
        (kept.creates, kept.lists)
    }

    /// The code under test holds no connection while it waits for Stripe (R11).
    async fn no_connection_held(&self) {
        drop(self.pool.acquire().await.expect("a free connection"));
    }

    /// Stripe's own rule for one key: the first answer again, or 400 for other parameters.
    fn keyed(
        &self,
        key: &str,
        params: String,
        amount: u32,
        pick: &str,
    ) -> Result<String, AdapterError> {
        let now = *self.now.lock().expect("lock");
        let mut kept = self.kept.lock().expect("lock");
        kept.creates += 1;
        if let Some((first, id)) = kept.keys.get(key) {
            return if *first == params {
                Ok(id.clone())
            } else {
                Err(AdapterError::Vendor {
                    status: 400,
                    code: None,
                })
            };
        }
        let id = format!("pi_FakeL0620n{}", kept.intents.len() + 1);
        let made = ListedIntent {
            id: id.clone(),
            status: "requires_payment_method".to_owned(),
            amount: i64::from(amount),
            currency: "usd".to_owned(),
            pick_id: Some(pick.to_owned()),
        };
        kept.intents.push((now, made));
        kept.keys.insert(key.to_owned(), (params, id.clone()));
        Ok(id)
    }
}

impl PaymentsAdapter for Stripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("no customer is made here")
    }

    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        panic!("no confirmed intent is created here (FEE-047)")
    }

    async fn fetch_payment_intent(&self, _: &str) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        panic!("no refund is made here")
    }
}

impl IntentStripe for Stripe {
    async fn create_intent(
        &self,
        key: &IdempotencyKey,
        customer: &str,
        amount: u32,
        pick: &str,
    ) -> Result<String, AdapterError> {
        self.no_connection_held().await;
        if let Some(meet) = &self.meet {
            meet.wait().await;
        }
        if self.down.load(Ordering::SeqCst) {
            return Err(AdapterError::NotSent);
        }
        let params = format!("{customer} {amount} {pick}");
        let made = self.keyed(key.as_str(), params, amount, pick)?;
        if self.lose_answer.load(Ordering::SeqCst) {
            return Err(AdapterError::OutcomeUnknown);
        }
        Ok(made)
    }

    async fn customer_intents(
        &self,
        customer: &str,
        since: Timestamp,
    ) -> Result<Vec<ListedIntent>, AdapterError> {
        self.no_connection_held().await;
        assert_eq!(customer, CUSTOMER);
        let mut kept = self.kept.lock().expect("lock");
        kept.lists += 1;
        if self.list_fails.load(Ordering::SeqCst) {
            return Err(AdapterError::OutcomeUnknown);
        }
        let listed = kept.intents.iter().rev();
        Ok(listed
            .filter(|(made, _)| *made >= since)
            .map(|(_, intent)| intent.clone())
            .collect())
    }

    async fn confirm_intent(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        panic!("no on-session confirm here")
    }
}

impl OffSessionStripe for Stripe {
    async fn confirm_off_session(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }
}

/// The pick's customer and its $75 fee, fixed two hours before the first load.
async fn picked(pool: &PgPool) {
    sqlx::query("INSERT INTO payments.customer (business_id, stripe_customer_id) VALUES ($1, $2)")
        .bind(BUSINESS.0)
        .bind(CUSTOMER)
        .execute(pool)
        .await
        .expect("customer");
    let job = PeriodJob {
        job: FeeJob {
            diagnostic_visit: false,
            visit_tier: VisitTier::DEFAULT,
            fee_free: false,
        },
        service: Service::NotRecurring,
        cap: RecurringCap::DEFAULT,
    };
    let fee = fee_at_pick(FeeQuote::Fixed(100_000), None, job, FeeMode::Tiers, None).expect("fee");
    let mut conn = pool.acquire().await.expect("conn");
    fix_fee_at_pick(&mut conn, PICK, BUSINESS, JOB, &fee, at(-2, 0))
        .await
        .expect("fee fixed");
}

fn secret() -> SecretString {
    SecretString::from("fake-id-secret-l0620".to_owned())
}

/// One Confirm-page load at `when` for a fee of `cents`.
async fn load_for(stripe: &Stripe, when: Timestamp, cents: u32) -> Result<String, ChargeError> {
    *stripe.now.lock().expect("lock") = when;
    let press = Press {
        pick: PICK,
        business: BUSINESS,
        job: JOB,
        amount_cents: cents,
        payment_method: "",
        press: Uuid::nil(),
        emergency: false,
        now: PickNow::Payable,
    };
    open_intent(&stripe.pool, stripe, &secret(), &press, when).await
}

async fn load(stripe: &Stripe, when: Timestamp) -> Result<String, ChargeError> {
    load_for(stripe, when, FEE).await
}

/// The stored intents of every pick.
async fn stored(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT stripe_intent_id FROM payments.pick_intent")
        .fetch_all(pool)
        .await
        .expect("intents")
}

/// The first load's create never reached Stripe, so the pick has a mark and nothing else.
async fn only_marked(pool: &PgPool) -> Stripe {
    picked(pool).await;
    let stripe = Stripe::new(pool).await;
    stripe.down.store(true, Ordering::SeqCst);
    assert_eq!(load(&stripe, at(0, 0)).await, Err(ChargeError::Stripe));
    stripe.down.store(false, Ordering::SeqCst);
    stripe
}

/// L-0620: the insert fails after Stripe made the intent, Stripe forgets the key over the weekend,
/// and the page opens again: still one intent, and it is the stored one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_a_lost_insert_and_a_forgotten_key_keep_one_intent(pool: PgPool) {
    picked(&pool).await;
    let stripe = Stripe::new(&pool).await;
    for sql in [
        "CREATE FUNCTION payments.l0620_refuse() RETURNS trigger LANGUAGE plpgsql
           AS $$ BEGIN RAISE EXCEPTION 'refused by the test'; END $$",
        "CREATE TRIGGER l0620_refuse BEFORE INSERT ON payments.pick_intent
           FOR EACH ROW EXECUTE FUNCTION payments.l0620_refuse()",
    ] {
        sqlx::query(sql).execute(&pool).await.expect("trigger");
    }
    assert_eq!(load(&stripe, at(0, 0)).await, Err(ChargeError::Database));
    sqlx::query("DROP TRIGGER l0620_refuse ON payments.pick_intent")
        .execute(&pool)
        .await
        .expect("dropped");
    let made = stripe.chargeable();
    assert_eq!((made.len(), stored(&pool).await.len()), (1, 0));
    stripe.forget_keys();
    let opened = load(&stripe, at(60, 0)).await.expect("opened");
    assert_eq!(stripe.chargeable(), made);
    assert_eq!((vec![opened], stored(&pool).await), (made.clone(), made));
}

/// A lost answer, then loads while Stripe still holds the key but its list can't be read: the same
/// create goes again. Once the list answers, the intent is found there with no create.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_a_lost_answer_within_the_keys_life_reuses_the_key(pool: PgPool) {
    picked(&pool).await;
    let stripe = Stripe::new(&pool).await;
    stripe.lose_answer.store(true, Ordering::SeqCst);
    assert_eq!(load(&stripe, at(0, 0)).await, Err(ChargeError::Stripe));
    stripe.list_fails.store(true, Ordering::SeqCst);
    assert_eq!(load(&stripe, at(9, 0)).await, Err(ChargeError::Stripe));
    stripe.lose_answer.store(false, Ordering::SeqCst);
    let opened = load(&stripe, at(22, 59)).await.expect("opened");
    assert_eq!(stripe.chargeable(), vec![opened.clone()]);
    assert_eq!(stripe.calls(), (3, 2));
    assert_eq!(stored(&pool).await, vec![opened.clone()]);
    sqlx::query("TRUNCATE payments.pick_intent CASCADE")
        .execute(&pool)
        .await
        .expect("no row");
    stripe.list_fails.store(false, Ordering::SeqCst);
    assert_eq!(load(&stripe, at(1, 0)).await, Ok(opened));
    assert_eq!(stripe.calls(), (3, 3));
}

/// The key's age counts from the first create, not from the latest: a retry at 20 hours does not
/// make a key that dies at 24 look young at 30.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_a_retry_never_renews_the_keys_age(pool: PgPool) {
    picked(&pool).await;
    let stripe = Stripe::new(&pool).await;
    stripe.lose_answer.store(true, Ordering::SeqCst);
    stripe.list_fails.store(true, Ordering::SeqCst);
    for hours in [0, 20, 30] {
        assert_eq!(load(&stripe, at(hours, 0)).await, Err(ChargeError::Stripe));
    }
    assert_eq!(stripe.calls(), (2, 2), "no create at 30 hours");
    stripe.lose_answer.store(false, Ordering::SeqCst);
    stripe.list_fails.store(false, Ordering::SeqCst);
    stripe.forget_keys();
    let opened = load(&stripe, at(31, 0)).await.expect("opened");
    assert_eq!(stripe.chargeable(), vec![opened]);
    assert_eq!(stripe.calls(), (2, 3));
}

/// From 23 hours after the mark, an hour before Stripe may drop the key, a load whose lookup fails
/// creates nothing; a minute sooner the key still leads to the one intent.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_the_key_is_trusted_until_an_hour_before_it_can_go(pool: PgPool) {
    assert_eq!(KEY_LIFE, SignedDuration::from_hours(23));
    let stripe = only_marked(&pool).await;
    stripe.list_fails.store(true, Ordering::SeqCst);
    assert_eq!(load(&stripe, at(23, 0)).await, Err(ChargeError::Stripe));
    assert_eq!(stripe.calls(), (0, 1));
    let opened = load(&stripe, at(22, 59)).await.expect("opened");
    assert_eq!(stripe.calls(), (1, 2));
    assert_eq!(stripe.chargeable(), vec![opened]);
}

/// Two loads at once, both in their create before either is answered: one intent. On the pick's
/// first load, where the second to arrive finds the mark and looks, and on a load after the key's
/// life when Stripe lists nothing for the pick.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_two_loads_at_once_make_one_intent(pool: PgPool) {
    picked(&pool).await;
    let mut stripe = Stripe::new(&pool).await;
    stripe.meet = Some(Barrier::new(2));
    for (when, marked, lists) in [(at(0, 0), false, 1), (at(30, 0), true, 2)] {
        if marked {
            sqlx::query("TRUNCATE payments.pick_intent CASCADE")
                .execute(&pool)
                .await
                .expect("no row");
            *stripe.kept.lock().expect("lock") = Kept::default();
        }
        let (a, b) = tokio::join!(load(&stripe, when), load(&stripe, when));
        let one = a.expect("first tab");
        assert_eq!(b.expect("second tab"), one);
        assert_eq!(stripe.chargeable(), vec![one.clone()]);
        assert_eq!(stripe.calls(), (2, lists));
        assert_eq!(stored(&pool).await, vec![one]);
    }
}

/// A mark whose key has expired and nothing at Stripe for the pick: one is made, and a loss of
/// that answer too, with the key gone again, still leaves one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_an_old_mark_with_no_intent_makes_one(pool: PgPool) {
    let stripe = only_marked(&pool).await;
    let other = Uuid::from_u128(0x0620_0999);
    stripe.plant(at(1, 0), "pi_FakeOther", Some(other), "succeeded", FEE);
    stripe.plant(
        at(1, 0),
        "pi_FakeByHand",
        None,
        "requires_payment_method",
        100,
    );
    stripe.lose_answer.store(true, Ordering::SeqCst);
    assert_eq!(load(&stripe, at(30, 0)).await, Err(ChargeError::Stripe));
    stripe.lose_answer.store(false, Ordering::SeqCst);
    stripe.forget_keys();
    let opened = load(&stripe, at(60, 0)).await.expect("opened");
    assert_eq!(stripe.chargeable(), vec![opened.clone()]);
    assert_eq!(stored(&pool).await, vec![opened]);
    assert_eq!(stripe.calls(), (1, 2));
}

/// A failed lookup creates and stores nothing; the next load that can look goes on.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_a_failed_lookup_creates_nothing(pool: PgPool) {
    let stripe = only_marked(&pool).await;
    stripe.list_fails.store(true, Ordering::SeqCst);
    assert_eq!(load(&stripe, at(30, 0)).await, Err(ChargeError::Stripe));
    assert_eq!(stripe.calls(), (0, 1));
    assert!(stripe.chargeable().is_empty() && stored(&pool).await.is_empty());
    stripe.list_fails.store(false, Ordering::SeqCst);
    let opened = load(&stripe, at(31, 0)).await.expect("opened");
    assert_eq!(stripe.chargeable(), vec![opened]);
}

/// A canceled intent can't be charged: it is never stored, at any age of the mark, though a key
/// Stripe still holds answers with it, and once the key is gone the pick gets a new one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_a_canceled_intent_is_never_stored(pool: PgPool) {
    picked(&pool).await;
    let stripe = Stripe::new(&pool).await;
    stripe.lose_answer.store(true, Ordering::SeqCst);
    assert_eq!(load(&stripe, at(0, 0)).await, Err(ChargeError::Stripe));
    stripe.lose_answer.store(false, Ordering::SeqCst);
    let first = stripe.chargeable();
    stripe.kept.lock().expect("lock").intents[0].1.status = "canceled".to_owned();
    for when in [at(5, 0), at(23, 30)] {
        assert_eq!(load(&stripe, when).await, Err(ChargeError::Stripe));
        assert!(stored(&pool).await.is_empty());
    }
    stripe.forget_keys();
    let opened = load(&stripe, at(30, 0)).await.expect("opened");
    assert!(!first.contains(&opened));
    assert_eq!(stripe.chargeable(), vec![opened.clone()]);
    assert_eq!(stored(&pool).await, vec![opened]);
}

/// The pick's intent at Stripe is for another amount or currency: refused, nothing made or stored,
/// and one High alert names the pick, since only canceling that intent frees it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_a_found_intent_of_another_amount_is_refused(pool: PgPool) {
    let stripe = only_marked(&pool).await;
    let waits = "requires_payment_method";
    stripe.plant(at(0, 0), "pi_FakeRight", Some(PICK), waits, FEE);
    stripe.plant(at(0, 1), "pi_FakeWrong", Some(PICK), waits, 2500);
    let refused = Err(ChargeError::FeeMismatch);
    assert_eq!(load(&stripe, at(30, 0)).await, refused);
    {
        let mut kept = stripe.kept.lock().expect("lock");
        kept.intents[1].1.amount = i64::from(FEE);
        kept.intents[1].1.currency = "cad".to_owned();
    }
    assert_eq!(load(&stripe, at(30, 1)).await, refused);
    assert_eq!(stripe.calls().0, 0);
    assert!(stored(&pool).await.is_empty());
    let alerts: Vec<Uuid> = sqlx::query_scalar(
        "SELECT subject_id FROM ops.alert WHERE kind = $1 AND severity = 'high'",
    )
    .bind(INTENT_MISMATCH_ALERT)
    .fetch_all(&pool)
    .await
    .expect("alerts");
    assert_eq!(alerts, vec![PICK]);
}

/// Two intents an earlier version left for one pick: the older is stored, whoever asks, no third.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_of_two_found_intents_the_older_is_stored(pool: PgPool) {
    let stripe = only_marked(&pool).await;
    for (hours, id) in [(0, "pi_FakeOld"), (25, "pi_FakeNew")] {
        let waits = "requires_payment_method";
        stripe.plant(at(hours, 0), id, Some(PICK), waits, FEE);
    }
    assert_eq!(load(&stripe, at(30, 0)).await.as_deref(), Ok("pi_FakeOld"));
    assert_eq!(stripe.calls(), (0, 1));
}

/// FEE-005, D-1871: another fee than the pick's is refused before Stripe is asked, mark or not.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_another_fee_is_refused_with_a_mark_too(pool: PgPool) {
    let stripe = only_marked(&pool).await;
    for when in [at(1, 0), at(30, 0)] {
        let refused = load_for(&stripe, when, 2500).await;
        assert_eq!(refused, Err(ChargeError::FeeMismatch));
    }
    assert_eq!(stripe.calls(), (0, 0));
}

/// PICK-048: the off-session charge's wrapper asks the same list, so its rerun after the key's
/// life finds the intent too.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_fee_32_the_off_session_charge_finds_the_intent_too(pool: PgPool) {
    let stripe = only_marked(&pool).await;
    let waits = "requires_payment_method";
    stripe.plant(at(0, 0), "pi_FakeLost", Some(PICK), waits, FEE);
    sqlx::query(
        "WITH z AS (INSERT INTO payments.card_authorization (business_id, version, text, accepted_at)
           VALUES ($1, 1, 'Fake authorization text', now()) RETURNING id)
         INSERT INTO payments.payment_method (stripe_payment_method_id, business_id,
           authorization_id, method_type, usage, brand, last4, saved_at)
         SELECT $2, $1, z.id, 'card', 'off_session', 'visa', '4242', now() FROM z",
    )
    .bind(BUSINESS.0)
    .bind(CARD)
    .execute(&pool)
    .await
    .expect("saved card");
    let charge = OffSessionCharge {
        pick: PICK,
        business: BUSINESS,
        job: JOB,
        amount_cents: FEE,
        payment_method: CARD,
        emergency: false,
        answer_filed: true,
    };
    let outcome = charge_off_session(&stripe.pool, &stripe, &secret(), &charge, at(30, 0)).await;
    assert_eq!(outcome, Ok(OffSessionOutcome::Undecided));
    assert_eq!(stored(&pool).await, vec!["pi_FakeLost".to_owned()]);
    assert_eq!(stripe.calls(), (0, 1));
}
