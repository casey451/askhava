//! Lists everything other crates may call in `laftly-payments`.
//! In order of use: the fee and its terms; Stripe customers and saved cards; the Confirm-and-pay
//! charge; the free first win and other $0 decisions; the release proof; refunds and disputes; the
//! nightly reconcile; the owner's money view and receipts. Each name is explained where it is
//! defined. `record_fee_at_confirm` is here for tests only: a new caller would book a second fee
//! entry. Nothing here takes a homeowner.
//! Requirements: BIZ-051, CALL-007, FEE-001 to FEE-004, FEE-005, FEE-006, FEE-007, FEE-008,
//! FEE-009, FEE-010, FEE-011, FEE-012, FEE-013, FEE-014, FEE-015, FEE-016, FEE-017, FEE-018,
//! FEE-019, FEE-020, FEE-021, FEE-022 to FEE-026, FEE-027, FEE-028, FEE-029, FEE-030, FEE-031,
//! FEE-032, FEE-033, FEE-035, FEE-036, FEE-037, FEE-038, FEE-039, FEE-041, FEE-042, FEE-043,
//! FEE-045, FEE-047, FEE-048, FEE-049, FEE-050, FEE-051, FEE-052, FEE-053, JOB-016, PICK-022,
//! PICK-048, PICK-056, PRIV-027, REC-002 to REC-006, REC-010, SEC-017, SEC-030, SEC-039, SEC-049.

pub use crate::card_list::{CardOnFile, saved_cards};
pub use crate::charge::{
    ATTEMPT_ACTION, ATTEMPT_SUBJECT, CHARGE_FEE_MISMATCH_ALERT, IN_FLIGHT, INTENT_ACTION,
    IntentStripe, confirm_and_pay, fee_limit, set_fee_limit,
};
pub use crate::charge_rebuild::{Rebuilt, rebuild_charge};
pub use crate::charge_time::charged_at;
pub use crate::disputes::DISPUTE_OPENED_KIND;
pub use crate::disputes::{
    DISPUTE_ACTION, DISPUTE_EARLY_ALERT, DISPUTE_FEE_CENTS, DisputeStripe, EVIDENCE_ACTION,
    SUBMIT_BEFORE, SUBMIT_KIND, charge_disputed, disputes_of, evidence_pack, list_disputes,
    mark_auto_submit, record_dispute, record_owner_submission, record_pick_owner_submission,
    run_dispute_submit,
};
pub use crate::fee_facts::{FeeFactsError, JobCodes, JobFeeFacts, resolve_fee_facts};
pub use crate::flags::{
    FlagError, LAST_BASES, TIER_EDGES, TierEdgeFlag, TierEdgeRule, tier_edge_flag,
};
pub use crate::free_wins::{
    FREE_WIN_ACTION, FREE_WIN_WINDOW_DAYS, REPEAT_ACTION, SHARED_CARD_ALERT, Standing, Waiver,
    WinCheck, fee_due, in_free_win_window, record_card_fingerprint, record_entity_keys,
    waive_at_confirm,
};
pub use crate::handlers::{
    CARD_FIX_KIND, CARD_FIX_SECONDS, CHECK_AFTER, CHECK_KIND, CardFixWindow, EndReason,
    PAUSE_EVERY, PAUSE_KIND, PICK_ENDED_KIND, RECHECK_AFTER, STRIPE_DOWN_SECONDS, TIMER_KIND,
    card_fix_window, charges_paused, run_charge_check, run_pause_watch, run_pay_timer, sync_pause,
};
pub use crate::health_figures::{HealthFigureError, PaymentErrors, payment_errors};
pub use crate::intent_open::{INTENT_MISMATCH_ALERT, open_intent};
pub use crate::late::{
    LATE_KIND, LATE_SUCCESS_ALERT, LATE_TRIGGER, LateSuccess, late_success, run_late_refund,
};
pub use crate::ledger::{
    Appended, DISPUTE_REVERSAL_CODE, EntryKind, LedgerEntry, LedgerError, NewEntry,
    REFUND_REVERSAL_CODE, ledger_append,
};
pub use crate::models::{
    AUTHORIZATION_TEXT, AUTHORIZATION_VERSION, BusinessId, CardError, ChargeError, ChargeOutcome,
    ChargePlan, CustomerId, DESCRIPTOR_MAX, DisputeOpened, DisputeView, ENTITY_KEY_ACTION,
    EVIDENCE_PRODUCT, EntityKey, EntityKind, EvidencePack, FreeWinError, IntentText, JoinDates,
    MoneyEventError, MoneyTotals, MoneyView, OwnerSubmission, PickFacts, PickNow, Press,
    RefundOutcome, RefundStep, RefundTrigger, RefundWhy, SavedCard, SetupIntentRequest,
    StripeCharge, attempt_label, intent_label, plan_charge, statement_prefix,
};
pub use crate::money_view::{
    CSV_HEADER, Expense, ExpenseError, Month, NewExpense, OwnerMoneyView, add_expense,
    add_owner_expense, money_view_csv, owner_money_view,
};
pub use crate::off_session::{
    OffSessionCharge, OffSessionOutcome, OffSessionStripe, charge_off_session, prior_auto_outcome,
    saved_card_of,
};
pub use crate::payment_hold::{
    CANCEL_UNCONFIRMED_KIND, PaymentHold, cancel_ended_open, end_pick_intent, payment_held,
    press_may_charge, queue_ended_open,
};
pub use crate::pick_fee::end_intent_unless_charging;
pub use crate::pick_fee::{
    PickFeeError, StoredPickFee, fee_terms_in_force, fix_fee_at_pick, pick_fee,
};
pub use crate::purge::{
    DISPUTE_OPEN_AFTER_DUE, place_dispute_holds, run_dispute_holds, run_dispute_holds_at,
};
pub use crate::receipts::{
    ChargeReceipt, RECEIPT_KIND, latest_receipt, queue_receipt, receipt_for, tier_of_fee,
};
pub use crate::reclear::reclear_release;
pub use crate::reconcile::{
    CATCH_UP_MARGIN, CHARGE_FAILED_ALERT, ChargePage, GAP_ALERT_AFTER, LOOKBACK, MISMATCH_ALERT,
    OPEN_ALERT_AFTER, OPEN_CHARGE_ALERT, OpenWhy, PAGE_SIZE, RECONCILE_ACTION, RECONCILE_EVERY,
    RECONCILE_GAP_ALERT, RECONCILE_HOUR_UTC, RECONCILE_KIND, ReconcileReport, ReconcileStripe,
    Statement, StatementLine, UNKNOWN_CHARGE_ALERT, business_statement, money_view,
    next_reconcile_task, reconcile, run_reconcile,
};
pub use crate::refund_rules::{
    ATTEMPT_GAP, ATTEMPT_WINDOW, Answer, CallRecord, Caller, CancelFacts, Contact, DECIDE_AFTER,
    EmailCheck, NoShow, RefundDecision, RefundReason, Unmet, UnreachableFacts, counted_attempts,
    decide_cancel, decide_unreachable, no_show, refund_label, talked,
};
pub use crate::refund_state::{PickRefundState, refund_state};
pub use crate::refund_stripe::{
    REFUND_CURRENCY, Refund, RefundAmount, RefundState, RefundStripe, loopback_refund_client,
};
pub use crate::refunds::{
    FRAUD_WARNING_ALERT, REFUND_ACTION, REFUND_BLOCKED_ALERT, REFUND_CHECK_EVERY,
    REFUND_CHECK_KIND, REFUND_FAILED_ALERT, REFUND_MISMATCH_ALERT, REFUND_UNCONFIRMED_ALERT,
    RETRY_EVERY, RETRY_KIND, early_fraud_warning, refund_canceled, refund_failed, refund_in_full,
    refund_succeeded, request_refund, run_refund_check, run_refund_retry,
};
pub use crate::release_proof::{
    Minter, Releasable, ReleaseError, SUCCEEDED_EVENT, StripeAccount, VerifiedStripeEvent,
    held_release, no_fee_release, paid_release,
};
pub use crate::routes::{
    DISPUTE_CLOSED_ACTION, FRAUD_WARNING_KIND, ReleaseSink, STRIPE_WEBHOOK_PATH, StripeWebhook,
    UNREADABLE_EVENT_ALERT, stripe_webhook_routes,
};
pub use crate::rules::{
    Fee, FeeError, FeeJob, FeeMode, FeeQuote, FeeTerms, Period, PeriodJob, PickedFee,
    RECURRING_MONTHS, RecurringCap, Service, Tier, VisitTier, fee_at_pick, fee_for, flat_tier,
    period_fee_for,
};
pub use crate::scorecard_inputs::{
    ChargeOutcomes, FreeShares, LedgerTotals, Share, charge_outcomes, free_share, free_shares,
    ledger_totals, paying_again, refund_reasons,
};
pub use crate::service::{
    Authorized, CONFIRM_FEE_ACTION, CUSTOMER_ACTION, ConfirmError, Confirmed, FEE_MODE_ACTION,
    FEE_MODE_ID, FEE_MODE_SUBJECT_KIND, Saved, accept_authorization, customer_of, ensure_customer,
    may_confirm, record_fee_at_confirm, save_card, switch_fee_mode,
};
pub use crate::status::{AttemptStatus, RefundStatus};
pub use crate::stripe_errors::{StripeCall, StripeCallError, stripe_calls};
pub use crate::three_ds::{
    ThreeDsStripe, record_three_ds, record_three_ds_pool, three_ds_authenticated,
};
pub use laftly_adapters::api::{StripeRefund, ThreeDs};
use laftly_core::api::database_failure;

/// BIZ-051: marks every saved card of `business` removed, at the
/// transaction's own time (this file names no date type, TD-FEE-41), inside the caller's
/// transaction, and returns their `pm_…` IDs for the caller to detach at Stripe after the commit;
/// [`saved_card_of`] then finds none, so no charge can use them. The rows, the ledger and the
/// authorizations stay.
///
/// # Errors
///
/// [`CardError::Database`].
pub async fn remove_saved_cards(
    tx: &mut sqlx::PgConnection,
    business: BusinessId,
) -> Result<Vec<String>, CardError> {
    sqlx::query_scalar!(
        "UPDATE payments.payment_method SET removed_at = now() \
         WHERE business_id = $1 AND removed_at IS NULL RETURNING stripe_payment_method_id",
        business.0,
    )
    .fetch_all(tx)
    .await
    .map_err(database_failure(CardError::Database))
}

/// BIZ-051: an opaque task and audit identifier for one globally unique payment method.
/// The Stripe ID stays out of the queue and logs.
#[must_use]
pub fn detach_id(method: &str) -> sqlx::types::Uuid {
    // sha256_hex always returns 64 ASCII hex digits. The first 32 encode the 16 ID bytes.
    let digest = laftly_core::api::sha256_hex(method);
    sqlx::types::Uuid::parse_str(&digest[..32]).unwrap_or_default()
}

/// BIZ-051: resolves a queued detach only against the leaving business's removed methods.
///
/// # Errors
///
/// [`CardError::Database`] for a failed read.
pub async fn removed_card_for_detach(
    db: &mut sqlx::PgConnection,
    business: BusinessId,
    card: sqlx::types::Uuid,
) -> Result<Option<String>, CardError> {
    let removed = sqlx::query_scalar!(
        "SELECT stripe_payment_method_id FROM payments.payment_method \
         WHERE business_id = $1 AND removed_at IS NOT NULL",
        business.0,
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(CardError::Database))?;
    Ok(removed.into_iter().find(|id| detach_id(id) == card))
}
