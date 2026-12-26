//! Defines the pick statuses, and every decision that depends on one.
//!
//! Every `match` on a [`PickStatus`] or on `jobs`' `JobStatus` in this crate lives here and names
//! every variant (`docs/architecture.md` section 4), so a new status can't be missed. The stored
//! codes are the check on `picks.pick.status`. The length of the job's Awaiting confirm backstop is
//! here too.
//!
//! Requirements: PICK-019, PICK-020, PICK-031, PICK-032, PICK-036, SEC-031.
#![deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]

use laftly_businesses::api::AccountStatus;
use laftly_jobs::api::JobStatus;
use laftly_jobs::api::rules::Wait;
use laftly_privacy::api::ReleaseBasis;

use crate::portal_picks::ConfirmedAs;
use crate::rules::Stage;
use crate::settle::SettleStep;

/// A pick's status (`docs/architecture.md` section 6, FEE-052). Stored as [`PickStatus::code`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickStatus {
    /// Picked; waiting for the business's Confirm.
    AwaitingConfirm,
    /// The Confirm window ended with no Confirm (PICK-019, PICK-035).
    Expired,
    /// Ended before a Confirm: replaced by another pick (PICK-032) or withdrawn by a pause
    /// (CON-029).
    Cancelled,
    /// The charge succeeded; the details may be released (PICK-022).
    Paid,
    /// A $0 fee decision was recorded; the details may be released (PICK-022).
    Free,
    /// JOB-013, FEE-035: the business placed no call within 72 hours of the release.
    NoShow,
    /// FEE-052: an early fraud warning refunded the charge before the release.
    FraudRefunded,
    /// FEE-018, FEE-020, FEE-041: `payments` ended the pick before it was paid (Stripe unreachable,
    /// the card-fix window ran out, the fee limit), `payments::api::PICK_ENDED_KIND`.
    PaymentFailed,
}

impl PickStatus {
    /// Every status, in the order of the enum.
    pub const ALL: [Self; 8] = [
        Self::AwaitingConfirm,
        Self::Expired,
        Self::Cancelled,
        Self::Paid,
        Self::Free,
        Self::NoShow,
        Self::FraudRefunded,
        Self::PaymentFailed,
    ];

    /// The stored code name.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::AwaitingConfirm => "awaiting_confirm",
            Self::Expired => "expired",
            Self::Cancelled => "cancelled",
            Self::Paid => "paid",
            Self::Free => "free",
            Self::NoShow => "no_show",
            Self::FraudRefunded => "fraud_refunded",
            Self::PaymentFailed => "payment_failed",
        }
    }
}

/// The only pick status a release proof of `basis` may release from: paid for a paid charge, free
/// for a $0 fee decision (PICK-022, PRIV-005); every other status releases nothing.
#[must_use]
pub const fn release_status(basis: ReleaseBasis) -> PickStatus {
    match basis {
        ReleaseBasis::PaidCharge => PickStatus::Paid,
        ReleaseBasis::NoFeeDue => PickStatus::Free,
    }
}

/// The settle's step for status code `code` and `basis` (see [`SettleStep`]).
#[must_use]
pub(crate) fn settle_step(code: &str, basis: ReleaseBasis) -> SettleStep {
    let at = PickStatus::ALL.into_iter().find(|s| s.code() == code);
    match (at, release_status(basis)) {
        (Some(PickStatus::AwaitingConfirm), _) => SettleStep::Move,
        (Some(PickStatus::Paid), PickStatus::Paid) | (Some(PickStatus::Free), PickStatus::Free) => {
            SettleStep::Was
        }
        (
            None
            | Some(
                PickStatus::Paid
                | PickStatus::Free
                | PickStatus::Expired
                | PickStatus::Cancelled
                | PickStatus::NoShow
                | PickStatus::FraudRefunded
                | PickStatus::PaymentFailed,
            ),
            _,
        ) => SettleStep::Leave,
    }
}

/// PICK-022: how the pick at status code `code` was confirmed; none while it waits or once it
/// ended another way.
#[must_use]
pub(crate) fn settled_as(code: &str) -> Option<ConfirmedAs> {
    match PickStatus::ALL.into_iter().find(|s| s.code() == code)? {
        PickStatus::Paid => Some(ConfirmedAs::Paid),
        PickStatus::Free => Some(ConfirmedAs::Free),
        PickStatus::AwaitingConfirm
        | PickStatus::Expired
        | PickStatus::Cancelled
        | PickStatus::NoShow
        | PickStatus::FraudRefunded
        | PickStatus::PaymentFailed => None,
    }
}

/// The audit action of a settle of `basis`.
#[must_use]
pub(crate) const fn settle_action(basis: ReleaseBasis) -> &'static str {
    match basis {
        ReleaseBasis::PaidCharge => "picks.settled_paid",
        ReleaseBasis::NoFeeDue => "picks.settled_free",
    }
}

/// Whether the business portal may show a released pick's details again at `status`: only while
/// it stays paid or free (PICK-022, PRIV-005); a no-show, fraud-refunded or any other
/// status shows nothing.
#[must_use]
pub const fn shows_release(status: PickStatus) -> bool {
    match status {
        PickStatus::Paid | PickStatus::Free => true,
        PickStatus::AwaitingConfirm
        | PickStatus::Expired
        | PickStatus::Cancelled
        | PickStatus::NoShow
        | PickStatus::FraudRefunded
        | PickStatus::PaymentFailed => false,
    }
}

/// The stored codes of every status [`shows_release`] allows.
#[must_use]
pub fn release_shown_codes() -> Vec<String> {
    PickStatus::ALL
        .into_iter()
        .filter(|s| shows_release(*s))
        .map(|s| s.code().to_owned())
        .collect()
}

/// The text-pick stage of a job status (PICK-031, PICK-032, PICK-036).
#[must_use]
pub const fn stage(status: JobStatus) -> Stage {
    match status {
        JobStatus::Intake | JobStatus::Open | JobStatus::NoQuotesYet => Stage::Collecting,
        JobStatus::QuotesReady => Stage::Ready,
        JobStatus::AwaitingConfirm => Stage::Waiting,
        JobStatus::PaymentPending | JobStatus::Connected => Stage::Accepted,
        JobStatus::Done
        | JobStatus::Closed
        | JobStatus::ClosedEarly
        | JobStatus::NotCovered
        | JobStatus::Cancelled => Stage::Final,
    }
}

/// The status a text pick moves a job in `stage` from, to Awaiting confirm: Quotes ready only; a
/// job already Awaiting confirm (a replacement, or a pick after a pause withdrew one) stays put.
#[must_use]
pub const fn pick_move(stage: Stage) -> Option<(JobStatus, JobStatus)> {
    match stage {
        Stage::Ready => Some((JobStatus::QuotesReady, JobStatus::AwaitingConfirm)),
        Stage::Collecting | Stage::Waiting | Stage::Accepted | Stage::Final => None,
    }
}

/// Whether an account in `status` may Confirm a pick: Active only (PICK-020).
#[must_use]
pub const fn account_confirms(status: AccountStatus) -> bool {
    match status {
        AccountStatus::Active => true,
        AccountStatus::Pending
        | AccountStatus::Paused
        | AccountStatus::Waitlist
        | AccountStatus::NeedsReview
        | AccountStatus::Removed => false,
    }
}

/// Whether a job in `status` still waits for the business's Confirm (PICK-019).
#[must_use]
pub const fn awaits_confirm(status: JobStatus) -> bool {
    match status {
        JobStatus::AwaitingConfirm => true,
        JobStatus::Intake
        | JobStatus::Open
        | JobStatus::NoQuotesYet
        | JobStatus::QuotesReady
        | JobStatus::PaymentPending
        | JobStatus::Connected
        | JobStatus::Done
        | JobStatus::Closed
        | JobStatus::ClosedEarly
        | JobStatus::NotCovered
        | JobStatus::Cancelled => false,
    }
}

/// Whether the unreachable-homeowner steps act on a job in `status`: only while Connected
/// (FEE-022, FEE-035, TXT-026, TXT-030); a job that moved on gets no step.
#[must_use]
pub const fn steps_run(status: JobStatus) -> bool {
    match status {
        JobStatus::Connected => true,
        JobStatus::Intake
        | JobStatus::Open
        | JobStatus::NoQuotesYet
        | JobStatus::QuotesReady
        | JobStatus::AwaitingConfirm
        | JobStatus::PaymentPending
        | JobStatus::Done
        | JobStatus::Closed
        | JobStatus::ClosedEarly
        | JobStatus::NotCovered
        | JobStatus::Cancelled => false,
    }
}

/// Whether the 96-hour step of a pick whose refund succeeded still finishes its decision on a job
/// in `status` (FEE-022): only Closed, where the refund's close moved it; a job
/// that went elsewhere (Done on her DONE reply, back to Quotes ready) gets no decision email.
#[must_use]
pub const fn refund_finishes(status: JobStatus) -> bool {
    match status {
        JobStatus::Closed => true,
        JobStatus::Intake
        | JobStatus::Open
        | JobStatus::NoQuotesYet
        | JobStatus::QuotesReady
        | JobStatus::AwaitingConfirm
        | JobStatus::PaymentPending
        | JobStatus::Connected
        | JobStatus::Done
        | JobStatus::ClosedEarly
        | JobStatus::NotCovered
        | JobStatus::Cancelled => false,
    }
}

/// Whether a job in `status` is Connected, where the settle leaves a `paid` pick, so an
/// unreleased fraud refund ends it there (FEE-052).
#[must_use]
pub(crate) const fn connected(status: JobStatus) -> bool {
    match status {
        JobStatus::Connected => true,
        JobStatus::Intake
        | JobStatus::Open
        | JobStatus::NoQuotesYet
        | JobStatus::QuotesReady
        | JobStatus::AwaitingConfirm
        | JobStatus::PaymentPending
        | JobStatus::Done
        | JobStatus::Closed
        | JobStatus::ClosedEarly
        | JobStatus::NotCovered
        | JobStatus::Cancelled => false,
    }
}

/// Whether a job in `status` still waits for the charge (FEE-041, FEE-018, FEE-020): an ended
/// pick there moves to no backup until `payments`' caller returns the job to Quotes ready
/// (PICK-047).
#[must_use]
pub const fn awaits_charge(status: JobStatus) -> bool {
    match status {
        JobStatus::PaymentPending => true,
        JobStatus::Intake
        | JobStatus::Open
        | JobStatus::NoQuotesYet
        | JobStatus::QuotesReady
        | JobStatus::AwaitingConfirm
        | JobStatus::Connected
        | JobStatus::Done
        | JobStatus::Closed
        | JobStatus::ClosedEarly
        | JobStatus::NotCovered
        | JobStatus::Cancelled => false,
    }
}

/// Whether a waiting pick is dead because its job in `status` no longer waits for this pick's
/// Confirm and no Confirm moved it on (PICK-019, PICK-044): `jobs`' backstop or an
/// emergency's 60 minutes returned it to Quotes ready, or it closed or was cancelled. Payment
/// pending, Connected and Done follow a Confirm, so they are not a dead pick.
#[must_use]
pub const fn pick_lost(status: JobStatus) -> bool {
    match status {
        JobStatus::Intake
        | JobStatus::Open
        | JobStatus::NoQuotesYet
        | JobStatus::QuotesReady
        | JobStatus::Closed
        | JobStatus::ClosedEarly
        | JobStatus::NotCovered
        | JobStatus::Cancelled => true,
        JobStatus::AwaitingConfirm
        | JobStatus::PaymentPending
        | JobStatus::Connected
        | JobStatus::Done => false,
    }
}

/// Whether a waiting pick's job in `status` was returned to Quotes ready without a Confirm, so its
/// lapse still runs there (PICK-019, PICK-044, PICK-046, PICK-047): `jobs`' backstop or an
/// emergency's 60 minutes came before the window's end or the notice's send. A closed or
/// cancelled job only expires the pick.
#[must_use]
pub const fn returned_unconfirmed(status: JobStatus) -> bool {
    match status {
        JobStatus::QuotesReady => true,
        JobStatus::Intake
        | JobStatus::Open
        | JobStatus::NoQuotesYet
        | JobStatus::AwaitingConfirm
        | JobStatus::PaymentPending
        | JobStatus::Connected
        | JobStatus::Done
        | JobStatus::Closed
        | JobStatus::ClosedEarly
        | JobStatus::NotCovered
        | JobStatus::Cancelled => false,
    }
}

/// `jobs`' Awaiting confirm backstop in business minutes, read from `jobs`' own wait (JOB-013),
/// so the Confirm window's restart follows any change there; zero if `jobs` ever
/// stops counting it in business minutes (the restart then starts at the window's end).
#[must_use]
pub const fn confirm_backstop_minutes() -> u32 {
    match JobStatus::AwaitingConfirm.wait() {
        Some((Wait::BusinessMinutes(minutes), _)) => minutes,
        Some((Wait::Hours(_) | Wait::Days(_) | Wait::NextDayAt(_), _)) | None => 0,
    }
}

/// BIZ-025: true for a status only a Confirm reaches: paid, free, and the later no-show and
/// fraud-refund ends of a paid pick; the "Your numbers" panel counts these as confirms.
#[must_use]
pub const fn confirmed(status: PickStatus) -> bool {
    match status {
        PickStatus::Paid | PickStatus::Free | PickStatus::NoShow | PickStatus::FraudRefunded => {
            true
        }
        PickStatus::AwaitingConfirm
        | PickStatus::Expired
        | PickStatus::Cancelled
        | PickStatus::PaymentFailed => false,
    }
}
