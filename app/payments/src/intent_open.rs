//! Opening a pick's one PaymentIntent (FEE-047, SEC-018; D-490, D-1871, D-7671; Hermes L-0620).
//!
//! [`open_intent`] creates the intent on the first Confirm-page load under the key derived from
//! `pick-<id>-intent`, and stores it. Stripe makes the intent before any row can name it, so a
//! lost answer or a failed insert leaves one that `payments` does not know. The same key finds it
//! again, but Stripe removes a key once it is at least 24 hours old, and a weekend's Confirm
//! window is longer. So `payments.intent_start` keeps when the pick's create was first started,
//! written before Stripe is called and never changed. The load that writes the mark creates the
//! intent. Every later load with no stored intent first reads the customer's PaymentIntents from
//! Stripe's list and stores the one whose `metadata[pick_id]` is the pick's; a full list without
//! one leads to a create. When the list can't be read, a mark younger than [`KEY_LIFE`] still lets
//! the same create go again (same key, same parameters: the customer and the fee of a pick never
//! change); an older one creates nothing.
//!
//! The create after a lookup uses the same key, so two loads that both found nothing still make
//! one intent, and the mark stays old, so a load after a second lost answer looks again. No
//! transaction, row lock or pooled connection is held across a Stripe call (R11).

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{IdempotencyKey, ListedIntent};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use laftly_ops::api::{Severity, raise_alert_once};

use crate::charge::{INTENT_ACTION, IntentStripe, db, fee_matches, intent_of};
use crate::models::{ChargeError, Press, intent_label};
use crate::service::customer_of;

/// How long after a pick's create was first started its key is trusted to reach the same intent
/// (FEE-047, D-7671): Stripe keeps a key at least 24 hours, less an hour for a clock that is off
/// and a request that is slow.
pub const KEY_LIFE: SignedDuration = SignedDuration::from_hours(23);
/// How far before the mark the lookup reads Stripe's list, for a clock that differs from Stripe's.
const LOOK_BACK: SignedDuration = SignedDuration::from_hours(24);
/// Stripe's status of an intent that can never be charged.
const CANCELED: &str = "canceled";
/// The High alert about a pick whose intent at Stripe is of another amount or currency: only
/// canceling that one at Stripe lets the pick be paid (D-7671).
pub const INTENT_MISMATCH_ALERT: &str = "payments.intent_mismatch";
/// The alert's subject, the pick, as the crate's other alerts about a pick name it.
const PICK_SUBJECT: &str = "payments.pick_intent";

/// The pick's one PaymentIntent, created on the first call under the key derived from
/// `pick-<id>-intent`, so two tabs, a reload or a retry reach the same one, also after a lost
/// answer or insert and after Stripe forgot the key (FEE-047, D-490, D-7671; the module docs).
///
/// # Errors
/// [`ChargeError::BadField`] for a $0 fee or an answer that is not `pi_…`;
/// [`ChargeError::FeeMismatch`] when the press does not match the fee fixed at the pick (no
/// Stripe call, D-1871), or the pick's intent found at Stripe is of another amount;
/// [`ChargeError::NoCustomer`]; [`ChargeError::Stripe`] (nothing stored; when the lookup failed,
/// nothing created either); `Database`.
pub async fn open_intent(
    pool: &PgPool,
    stripe: &impl IntentStripe,
    secret: &SecretString,
    press: &Press<'_>,
    at: Timestamp,
) -> Result<String, ChargeError> {
    if press.amount_cents == 0 {
        return Err(ChargeError::BadField);
    }
    let mut conn = db(pool.acquire().await)?;
    if fee_matches(&mut conn, press).await?.is_some() {
        return Err(ChargeError::FeeMismatch);
    }
    if let Some(found) = intent_of(&mut conn, press.pick).await? {
        return Ok(found);
    }
    let customer = customer_of(&mut conn, press.business)
        .await
        .map_err(|_| ChargeError::Database)?
        .ok_or(ChargeError::NoCustomer)?;
    let earlier = mark_start(&mut conn, press.pick, at).await?;
    drop(conn);
    let customer = customer.as_str();
    let opened = match earlier {
        None => create(stripe, secret, customer, press).await,
        Some(started) => {
            let ages = (started, at.duration_since(started) < KEY_LIFE);
            find_or_create(stripe, secret, customer, press, ages).await
        }
    };
    if opened == Err(ChargeError::FeeMismatch) {
        let mut conn = db(pool.acquire().await)?;
        let subject = (PICK_SUBJECT, press.pick);
        raise_alert_once(&mut conn, INTENT_MISMATCH_ALERT, Severity::High, subject)
            .await
            .map_err(|_| ChargeError::Database)?;
    }
    store(pool, press, &opened?, at).await
}

/// Marks that the pick's create starts at `at`, `None`; or when an earlier load started it.
/// Committed before Stripe is called, so a crash at any later point leaves it (D-7671).
async fn mark_start(
    conn: &mut PgConnection,
    pick: Uuid,
    at: Timestamp,
) -> Result<Option<Timestamp>, ChargeError> {
    let marked = db(sqlx::query!(
        "INSERT INTO payments.intent_start (pick_id, started_at) VALUES ($1, $2)
         ON CONFLICT (pick_id) DO NOTHING",
        pick,
        at.to_sqlx() as _,
    )
    .execute(&mut *conn)
    .await)?;
    if marked.rows_affected() == 1 {
        return Ok(None);
    }
    let started = db(sqlx::query_scalar!(
        r#"SELECT started_at AS "started_at: jiff_sqlx::Timestamp"
           FROM payments.intent_start WHERE pick_id = $1"#,
        pick
    )
    .fetch_one(&mut *conn)
    .await)?;
    Ok(Some(started.to_jiff()))
}

/// Creates the pick's intent under its one key, or gets Stripe's first answer to that key again
/// (SEC-018).
async fn create(
    stripe: &impl IntentStripe,
    secret: &SecretString,
    customer: &str,
    press: &Press<'_>,
) -> Result<String, ChargeError> {
    let key = IdempotencyKey::derive(secret, INTENT_ACTION, &[&intent_label(press.pick)]);
    let pick = press.pick.to_string();
    let created = stripe
        .create_intent(&key, customer, press.amount_cents, &pick)
        .await
        .map_err(|_| ChargeError::Stripe)?;
    if !created.starts_with("pi_") {
        return Err(ChargeError::BadField);
    }
    Ok(created)
}

/// The pick's intent when an earlier load `started` its create: the one Stripe lists for the pick,
/// else a new one (D-7671). After a failed lookup only a `young` key, which Stripe still holds,
/// creates. A canceled intent is no intent: it can't be charged. A key Stripe still holds answers
/// with it again, and as it was when made, so only the list tells; that is a Stripe failure to try
/// again later, never an intent to store.
async fn find_or_create(
    stripe: &impl IntentStripe,
    secret: &SecretString,
    customer: &str,
    press: &Press<'_>,
    (started, young): (Timestamp, bool),
) -> Result<String, ChargeError> {
    let since = started.saturating_sub(LOOK_BACK).unwrap_or(started);
    let listed = match stripe.customer_intents(customer, since).await {
        Ok(listed) => listed,
        Err(_) if young => return create(stripe, secret, customer, press).await,
        Err(_) => return Err(ChargeError::Stripe),
    };
    let pick = press.pick.to_string();
    let (canceled, live): (Vec<ListedIntent>, Vec<ListedIntent>) = listed
        .into_iter()
        .filter(|intent| intent.pick_id.as_deref() == Some(pick.as_str()))
        .partition(|intent| intent.status == CANCELED);
    if let Some(found) = usable(live, press)? {
        return Ok(found);
    }
    let created = create(stripe, secret, customer, press).await?;
    if canceled.iter().any(|intent| intent.id == created) {
        return Err(ChargeError::Stripe);
    }
    Ok(created)
}

/// The pick's oldest `live` intent (Stripe lists the newest first), `None` when it has none;
/// refused while any of them is not for the press's fee in dollars, so a second chargeable intent
/// is never made beside it (FEE-005, FEE-047).
fn usable(live: Vec<ListedIntent>, press: &Press<'_>) -> Result<Option<String>, ChargeError> {
    let fee = i64::from(press.amount_cents);
    if live.iter().any(|i| i.amount != fee || i.currency != "usd") {
        return Err(ChargeError::FeeMismatch);
    }
    let Some(found) = live.into_iter().next_back() else {
        return Ok(None);
    };
    if !found.id.starts_with("pi_") {
        return Err(ChargeError::BadField);
    }
    Ok(Some(found.id))
}

/// Stores the pick's intent unless another load did first, and answers the stored one.
async fn store(
    pool: &PgPool,
    press: &Press<'_>,
    opened: &str,
    at: Timestamp,
) -> Result<String, ChargeError> {
    let mut conn = db(pool.acquire().await)?;
    db(sqlx::query!(
        "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents,
           stripe_intent_id, emergency, created_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (pick_id) DO NOTHING",
        press.pick,
        press.business.0,
        press.job,
        i64::from(press.amount_cents),
        opened,
        press.emergency,
        at.to_sqlx() as _,
    )
    .execute(&mut *conn)
    .await)?;
    intent_of(&mut conn, press.pick)
        .await?
        .ok_or(ChargeError::Database)
}
