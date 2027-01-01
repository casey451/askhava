//! Saves the card when the business ticked "Save this card for next time".
//!
//! Changing a saved card needs a code from the last 5 minutes; without it the payment still goes
//! ahead and the card is not saved.
//! Never break: the card stored is always the one Stripe's answer names, never the one the browser
//! posted.
//! Requirements: FEE-011, FEE-014, FEE-015, FEE-036, FEE-048, SEC-038.

use jiff::Timestamp;
use laftly_adapters::api::IdempotencyKey;
use laftly_payments::api::{
    BusinessId, IntentStripe, ReleaseSink, SavedCard, SetupIntentRequest, ensure_customer,
    record_card_fingerprint, save_card, saved_cards,
};
use secrecy::SecretString;
use sqlx::{PgConnection, PgPool};

use super::access::Mine;
use super::press::Attempt;
use super::press_reply::PressReply;
use super::routes::{CONFIRM_ROUTE, ConfirmRoute};
use super::stripe_calls::ConfirmSettings;
use super::wording::{
    APPROVE_NOT_SAVED_LINE, CONFIRMED_CODE_LINE, CONFIRMED_NOT_SAVED_LINE, CONFIRMED_SAVED_LINE,
    PAID_CODE_LINE, PAID_NOT_SAVED_LINE, SAVE_CODE_LABEL,
};
use super::{ConfirmFailure, database};
use crate::business_auth::BusinessPrincipal;
use crate::business_portal::{SensitiveChange, StepUpError, change_saved_card, require_step_up};
use crate::models::lock_first_card;
use crate::step_up_page::BUSINESS_STEP_UP_ROUTE;

/// What a ticked save box does on this press (FEE-014, FEE-015, SEC-038).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SavePlan {
    /// The box was not ticked.
    Not,
    /// No saved card yet: [`save_first_card`].
    New,
    /// A saved card exists and a step-up passed in the last 5 minutes: `change_saved_card`.
    Change,
    /// A saved card exists and no step-up passed: nothing is sent for saving.
    NeedsCode,
    /// The box's own reads failed: nothing is sent for saving.
    Unread,
}

impl SavePlan {
    /// Whether the card is sent for saving (`setup_future_usage` or the $0 SetupIntent).
    pub(super) const fn stores(self) -> bool {
        matches!(self, Self::New | Self::Change)
    }
}

/// What to do about `attempt`'s save box. The press has already moved the job, so a database error
/// here is logged and answered as [`SavePlan::Unread`]; it never stops the payment (FEE-014,
/// FEE-048, SEC-038).
pub(super) async fn save_plan(pool: &PgPool, mine: &Mine, attempt: Attempt<'_>) -> SavePlan {
    read_save_plan(pool, mine, attempt)
        .await
        .unwrap_or_else(|_| {
            tracing::warn!("saved card: the save box could not be checked");
            SavePlan::Unread
        })
}

/// [`save_plan`]'s reads; a change of a saved card without a fresh code is refused and logged by
/// `require_step_up` (an `authz_denied` event, kept apart from any transaction), and the payment
/// still goes ahead.
async fn read_save_plan(
    pool: &PgPool,
    mine: &Mine,
    attempt: Attempt<'_>,
) -> Result<SavePlan, ConfirmFailure> {
    if !attempt.save {
        return Ok(SavePlan::Not);
    }
    let mut db = pool.acquire().await.map_err(database())?;
    let cards = saved_cards(&mut db, mine.fee.business.0).await;
    if cards.map_err(|_| ConfirmFailure::Payment)?.is_empty() {
        return Ok(SavePlan::New);
    }
    let step = (SensitiveChange::SavedCard, CONFIRM_ROUTE);
    match require_step_up(&mut db, &mine.who, step, attempt.now).await {
        Ok(()) => Ok(SavePlan::Change),
        Err(StepUpError::NeedsCode) => Ok(SavePlan::NeedsCode),
        Err(StepUpError::Database) => Err(ConfirmFailure::Database),
    }
}

/// After a $0 Confirm is released: its save plan, and whether the card was stored (FEE-048,
/// SEC-038).
pub(super) async fn plan_and_save_unpaid<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    attempt: Attempt<'_>,
) -> (SavePlan, bool)
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let plan = save_plan(&route.hooks.pool, mine, attempt).await;
    let saved = save_unpaid(route, settings, mine, (plan, attempt)).await;
    (plan, saved)
}

/// Saves a card on a $0 Confirm through a SetupIntent. Only a `succeeded` answer saves, and the
/// card is the one it names. One that needs a bank check saves nothing (FEE-036, FEE-048).
async fn save_unpaid<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    (plan, attempt): (SavePlan, Attempt<'_>),
) -> bool
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    if !plan.stores() || !attempt.card.starts_with("pm_") {
        return false;
    }
    let (pool, stripe, secret) = (&route.hooks.pool, &route.hooks.stripe, &settings.secret);
    let Ok(customer) = ensure_customer(pool, stripe, secret, mine.fee.business).await else {
        return false;
    };
    let request = SetupIntentRequest::for_customer(customer);
    let ids = [mine.pick.to_string(), attempt.id.to_string()];
    let key = IdempotencyKey::derive(secret, "confirm.save_card", &[&ids[0], &ids[1]]);
    let form = request.form();
    let set = route.approval.set_up_card(&key, &form, attempt.card).await;
    let Some(method) = set
        .ok()
        .filter(|set| set.status == "succeeded")
        .and_then(|set| set.payment_method)
    else {
        return false;
    };
    store_reported(route, mine, plan, (&method, &method), (attempt.now, secret)).await
}

/// Stores `method` with what Stripe reports about `read`, the charge or the card itself. A non-card
/// method, a bad field or a failed read stores nothing. The `pm_…` is never logged (FEE-014,
/// FEE-015, SEC-038).
///
/// The card's fingerprint is recorded first. If that fails the card is not stored, so no saved card
/// is ever missing it (FEE-011).
pub(super) async fn store_reported<S, R>(
    route: &ConfirmRoute<S, R>,
    mine: &Mine,
    plan: SavePlan,
    (method, read): (&str, &str),
    (now, secret): (Timestamp, &SecretString),
) -> bool {
    let Ok(read) = route.approval.read_card_with_fingerprint(read).await else {
        tracing::warn!("saved card: Stripe's card read failed");
        return false;
    };
    let facts = &read.facts;
    let Ok(card) = SavedCard::new(method, &facts.method_type, &facts.brand, &facts.last4) else {
        return false;
    };
    let Ok(mut db) = route.hooks.pool.acquire().await.map_err(database()) else {
        return false;
    };
    let keyed = !plan.stores() || card_key(&mut db, secret, mine, read.fingerprint.as_ref()).await;
    let stored = keyed
        && match plan {
            SavePlan::New => save_first_card(&mut db, &mine.who, &card, now).await,
            SavePlan::Change => change_saved_card(&mut db, &mine.who, &card, now)
                .await
                .is_ok(),
            SavePlan::Not | SavePlan::NeedsCode | SavePlan::Unread => false,
        };
    if !stored {
        tracing::warn!("saved card: not stored");
    }
    stored
}

/// Records the card's `fingerprint` for the pick's business, as a digest only. A card shared with
/// another business after a free win is flagged there for the owner. `true` when recorded, or when
/// Stripe gave none (FEE-011).
async fn card_key(
    db: &mut PgConnection,
    secret: &SecretString,
    mine: &Mine,
    fingerprint: Option<&SecretString>,
) -> bool {
    let Some(fingerprint) = fingerprint else {
        return true;
    };
    let recorded = record_card_fingerprint(db, secret, mine.fee.business, fingerprint).await;
    if recorded.is_err() {
        tracing::warn!("saved card: card key not recorded");
    }
    recorded.is_ok()
}

/// Stores the business's first saved card. The plan was made before the Stripe call, so the cards
/// are read again under a lock: if another press saved one meanwhile, this is a change and needs
/// its fresh code (FEE-014, SEC-038).
async fn save_first_card(
    db: &mut PgConnection,
    who: &BusinessPrincipal,
    card: &SavedCard,
    now: Timestamp,
) -> bool {
    let business = who.business();
    let Ok(mut tx) = sqlx::Connection::begin(&mut *db).await.map_err(database()) else {
        return false;
    };
    if lock_first_card(&mut tx, business).await.is_err() {
        return false;
    }
    let Ok(cards) = saved_cards(&mut tx, business).await else {
        return false;
    };
    if cards.is_empty() {
        let saved = save_card(&mut tx, BusinessId(business), card, now).await;
        return saved.is_ok() && tx.commit().await.map_err(database()).is_ok();
    }
    tx.rollback().await.map_err(database()).is_ok()
        && change_saved_card(db, who, card, now).await.is_ok()
}

/// Adds to `reply` what became of a ticked save box: saved, not saved, or not saved for want of a
/// code, with a link to the page that sends one. A decline, an end, an unticked box and a paid
/// press whose card was saved keep their words (FEE-014, SEC-038, TD-FEE-45).
pub(super) fn with_save(reply: PressReply, plan: SavePlan, saved: bool) -> PressReply {
    let code = plan == SavePlan::NeedsCode;
    let message = match (reply.state, plan, saved) {
        (_, SavePlan::Not, _) | ("waiting", _, true) => return reply,
        ("waiting", _, false) if code => PAID_CODE_LINE,
        ("waiting", _, false) => PAID_NOT_SAVED_LINE,
        ("approve", _, _) => APPROVE_NOT_SAVED_LINE,
        ("confirmed", _, true) => CONFIRMED_SAVED_LINE,
        ("confirmed", _, false) if code => CONFIRMED_CODE_LINE,
        ("confirmed", _, false) => CONFIRMED_NOT_SAVED_LINE,
        _ => return reply,
    };
    let to_code = code && !saved && reply.state != "approve";
    PressReply {
        message,
        link: if to_code {
            Some(BUSINESS_STEP_UP_ROUTE)
        } else {
            reply.link
        },
        link_label: to_code.then_some(SAVE_CODE_LABEL),
        ..reply
    }
}
