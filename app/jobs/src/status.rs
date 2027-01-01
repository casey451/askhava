//! The twelve statuses of a job and the arrows between them.
//!
//! Every `match` on a status lives here and names every one, so a new status does not build until
//! each place handles it. The arrows are the diagram in `docs/architecture.md` section 6; nothing
//! else may move a job.
//! Requirements: JOB-001, JOB-002, SEC-031.
#![deny(
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants
)]

use crate::business_numbers::Figure;
use crate::rules::{self, Wait};

/// A job's one status (JOB-001). Stored in `jobs.job.status` as [`JobStatus::code`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum JobStatus {
    /// Answering the intake questions.
    Intake,
    /// Cards are out; waiting for the first quote.
    Open,
    /// No quote by 6 p.m. the next day.
    NoQuotesYet,
    /// At least one quote; waiting for a pick.
    QuotesReady,
    /// Picked; waiting for the business to confirm.
    AwaitingConfirm,
    /// Confirmed; waiting for the charge.
    PaymentPending,
    /// Contact released; waiting for the work and the check-ins.
    Connected,
    /// The homeowner said the work is done (final).
    Done,
    /// Closed by a timeout, a close request or a reply (final).
    Closed,
    /// Closed during intake (final).
    ClosedEarly,
    /// No open category or active business covers it (final).
    NotCovered,
    /// The homeowner cancelled (final).
    Cancelled,
}

impl JobStatus {
    /// INT-032. A refusal ends this job without a card approval.
    #[must_use]
    pub const fn declined_at_intake(self) -> bool {
        matches!(self, Self::NotCovered | Self::ClosedEarly)
    }

    /// INT-041. Pending card revisions only belong on an intake page.
    #[must_use]
    pub const fn in_intake(self) -> bool {
        matches!(self, Self::Intake)
    }

    /// JOB-010: only this state takes a reply to the no-quotes menu.
    #[must_use]
    pub const fn awaits_details(self) -> bool {
        matches!(self, Self::NoQuotesYet)
    }

    /// All twelve statuses (JOB-001).
    pub const ALL: [Self; 12] = [
        Self::Intake,
        Self::Open,
        Self::NoQuotesYet,
        Self::QuotesReady,
        Self::AwaitingConfirm,
        Self::PaymentPending,
        Self::Connected,
        Self::Done,
        Self::Closed,
        Self::ClosedEarly,
        Self::NotCovered,
        Self::Cancelled,
    ];

    /// The stored code name, as in `jobs.job.status` and the audit row (JOB-001, PRIV-028).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Intake => "intake",
            Self::Open => "open",
            Self::NoQuotesYet => "no_quotes_yet",
            Self::QuotesReady => "quotes_ready",
            Self::AwaitingConfirm => "awaiting_confirm",
            Self::PaymentPending => "payment_pending",
            Self::Connected => "connected",
            Self::Done => "done",
            Self::Closed => "closed",
            Self::ClosedEarly => "closed_early",
            Self::NotCovered => "not_covered",
            Self::Cancelled => "cancelled",
        }
    }

    /// The status a stored code names, if any.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.code() == code)
    }

    /// The statuses this one may move to: the arrows of `docs/architecture.md` section 6, with
    /// every non-final status able to move to Cancelled (JOB-002, JOB-018). Final statuses have none.
    #[must_use]
    pub const fn targets(self) -> &'static [Self] {
        use JobStatus::{
            AwaitingConfirm, Cancelled, Closed, ClosedEarly, Connected, Done, NoQuotesYet,
            NotCovered, Open, PaymentPending, QuotesReady,
        };
        match self {
            Self::Intake => &[Open, NotCovered, ClosedEarly, Cancelled],
            Self::Open => &[QuotesReady, NoQuotesYet, NotCovered, Cancelled],
            Self::NoQuotesYet => &[QuotesReady, Closed, Cancelled],
            Self::QuotesReady => &[AwaitingConfirm, Closed, Cancelled],
            Self::AwaitingConfirm => &[PaymentPending, QuotesReady, Cancelled],
            Self::PaymentPending => &[Connected, QuotesReady, Cancelled],
            Self::Connected => &[Done, QuotesReady, Closed, Cancelled],
            Self::Done | Self::Closed | Self::ClosedEarly | Self::NotCovered | Self::Cancelled => {
                &[]
            }
        }
    }

    /// True when the arrow from `self` to `to` exists (JOB-002).
    #[must_use]
    pub fn can_move_to(self, to: Self) -> bool {
        self.targets().contains(&to)
    }

    /// What this status waits for before it times out, and where it then moves; none for a final
    /// status (JOB-003, JOB-010 to JOB-014, JOB-026; `docs/architecture.md` section 6).
    #[must_use]
    pub const fn wait(self) -> Option<(Wait, Self)> {
        Some(match self {
            Self::Intake => (Wait::Hours(rules::INTAKE_HOURS), Self::ClosedEarly),
            Self::Open => (Wait::NextDayAt(rules::NO_QUOTES_HOUR), Self::NoQuotesYet),
            Self::NoQuotesYet => (Wait::Days(rules::NO_QUOTES_DAYS), Self::Closed),
            Self::QuotesReady => (Wait::Days(rules::NO_PICK_DAYS), Self::Closed),
            Self::AwaitingConfirm => (
                Wait::BusinessMinutes(rules::CONFIRM_BUSINESS_MINUTES),
                Self::QuotesReady,
            ),
            Self::PaymentPending => (
                Wait::BusinessMinutes(rules::PAYMENT_BUSINESS_MINUTES),
                Self::QuotesReady,
            ),
            Self::Connected => (Wait::Days(rules::CONNECTED_DAYS), Self::Closed),
            Self::Done | Self::Closed | Self::ClosedEarly | Self::NotCovered | Self::Cancelled => {
                return None;
            }
        })
    }

    /// The homeowner text, by template ID, that this status's timeout sends with its move: the
    /// "no quotes yet" text at 6 p.m. (JOB-010) and the two closing notes (JOB-011,
    /// JOB-012). The Intake close text is INT-019's own task's, and a return to Quotes
    /// ready is told by `picks` (PICK-045); Connected closes with no text and no review request
    /// (JOB-026).
    #[must_use]
    pub const fn timeout_text(self) -> Option<&'static str> {
        match self {
            Self::Open => Some("no_quotes_yet"),
            Self::NoQuotesYet => Some("closed_no_quotes"),
            Self::QuotesReady => Some("closed_no_pick"),
            Self::Intake
            | Self::AwaitingConfirm
            | Self::PaymentPending
            | Self::Connected
            | Self::Done
            | Self::Closed
            | Self::ClosedEarly
            | Self::NotCovered
            | Self::Cancelled => None,
        }
    }

    /// True for Quotes ready, the only status the all-quotes-in text and the every-window-ended
    /// close apply to (TXT-042, JOB-025).
    #[must_use]
    pub const fn awaits_pick(self) -> bool {
        matches!(self, Self::QuotesReady)
    }

    /// True for Open and No quotes yet, the statuses in which a business that becomes eligible
    /// still gets the job card, with its own 24 hours (CARD-018).
    #[must_use]
    pub const fn takes_late_cards(self) -> bool {
        matches!(self, Self::Open | Self::NoQuotesYet)
    }

    /// True for Open and No quotes yet, the statuses the first confirmed quote moves to Quotes
    /// ready (JOB-009, JOB-011); a quote in any other status moves nothing.
    #[must_use]
    pub const fn moves_on_first_quote(self) -> bool {
        matches!(self, Self::Open | Self::NoQuotesYet)
    }

    /// True for Open, No quotes yet, Quotes ready and Awaiting confirm, the statuses in which a
    /// business may still quote inside its own 24 hours; once the picked business taps Confirm the
    /// job has left them (PICK-001).
    #[must_use]
    pub const fn takes_quotes(self) -> bool {
        matches!(
            self,
            Self::Open | Self::NoQuotesYet | Self::QuotesReady | Self::AwaitingConfirm
        )
    }

    /// True for Open, No quotes yet and Quotes ready, the statuses in which a business may still
    /// edit its quote: from Awaiting confirm on the job has had a pick (PICK-051). A job
    /// back in Quotes ready after a failed pick is caught by `quotes`' unavailable quote.
    #[must_use]
    pub const fn takes_quote_edits(self) -> bool {
        matches!(self, Self::Open | Self::NoQuotesYet | Self::QuotesReady)
    }

    /// True for Quotes ready only, the status in which a newly shown quote asks for the
    /// quote-count update text (TXT-017): the first quote's text is TXT-016's, and no
    /// update follows a pick (Awaiting confirm, TXT-042).
    #[must_use]
    pub const fn gets_count_updates(self) -> bool {
        matches!(self, Self::QuotesReady)
    }

    /// True for Quotes ready and Awaiting confirm, the statuses in which the homeowner may pick or
    /// re-pick a quote, on the page or by text, until the picked business taps Confirm (PICK-012,
    /// PICK-032, PICK-045). The quote page's Pick buttons, the review step and the final
    /// Pick all read it; `picks`' text stage (Ready or Waiting) equals it.
    #[must_use]
    pub const fn takes_pick(self) -> bool {
        matches!(self, Self::QuotesReady | Self::AwaitingConfirm)
    }

    /// True for Connected, the only status that gets the day-3 and day-14 check-ins and takes
    /// their replies (JOB-015, JOB-028).
    #[must_use]
    pub const fn takes_check_ins(self) -> bool {
        matches!(self, Self::Connected)
    }

    /// True for Done, the only status whose feedback page takes private feedback: the request is
    /// sent only after Done (JOB-017).
    #[must_use]
    pub const fn takes_feedback(self) -> bool {
        matches!(self, Self::Done)
    }

    /// True for the five final statuses, which wait for nothing (JOB-001, JOB-003).
    #[must_use]
    pub const fn is_final(self) -> bool {
        self.targets().is_empty()
    }

    /// JOB-014: true only for Payment pending, whose timer moves nothing and hands the
    /// wait's end to `picks` (`payment_wait`), since `payments` may still hold the pick.
    #[must_use]
    pub const fn timer_defers_to_payments(self) -> bool {
        match self {
            Self::PaymentPending => true,
            Self::Intake
            | Self::Open
            | Self::NoQuotesYet
            | Self::QuotesReady
            | Self::AwaitingConfirm
            | Self::Connected
            | Self::Done
            | Self::Closed
            | Self::ClosedEarly
            | Self::NotCovered
            | Self::Cancelled => false,
        }
    }

    /// The "Your numbers" figure a move out of Connected into this status counts
    /// in, as `rules::connected_move` maps the replies: Done is DONE, Quotes ready is NO, Closed
    /// the third figure; any other status none (BIZ-025).
    #[must_use]
    pub const fn finished_figure(self) -> Option<Figure> {
        match self {
            Self::Done => Some(Figure::Done),
            Self::QuotesReady => Some(Figure::No),
            Self::Closed => Some(Figure::Other),
            Self::Intake
            | Self::Open
            | Self::NoQuotesYet
            | Self::AwaitingConfirm
            | Self::PaymentPending
            | Self::Connected
            | Self::ClosedEarly
            | Self::NotCovered
            | Self::Cancelled => None,
        }
    }
}
