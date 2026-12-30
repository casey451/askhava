//! Defines ledger entries, refund reasons and money reports.
//! Requirements: FEE-026, FEE-029, FEE-030, FEE-046, FEE-051.

use super::*;

impl StripeCharge {
    /// True when every ID has its Stripe prefix and the amounts fit (`0 <= refunded <= amount`).
    #[must_use]
    pub fn is_well_formed(&self) -> bool {
        let id = |v: &str, p: &str| {
            v.strip_prefix(p).is_some_and(|rest| {
                (1..=200).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_alphanumeric())
            })
        };
        id(&self.id, "ch_")
            && id(&self.payment_intent, "pi_")
            && id(&self.balance_transaction, "txn_")
            && self
                .dispute
                .as_ref()
                .is_none_or(|(d, a)| id(d, "dp_") && *a > 0)
            && self.amount_cents > 0
            && (0..=self.amount_cents).contains(&self.refunded_cents)
            && self.fee_cents >= 0
    }
}

/// The pick a Stripe charge names, from `payments.pick_intent` (FEE-029).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickFacts {
    /// The pick.
    pub pick: Uuid,
    /// Its business.
    pub business: Uuid,
    /// Its job.
    pub job: Uuid,
    /// The charge is on the pick's one PaymentIntent (else it is a second charge).
    pub own_intent: bool,
    /// `payments` ended the pick, so its job is closed to charging.
    pub ended: bool,
}

/// Why the reconcile refunds a charge (FEE-029); the code is stored in
/// `payments.reconcile_charge.refund_reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefundWhy {
    /// The charge names no pick the service knows.
    NoPick,
    /// The charge is on a pick whose job is closed (always refunded).
    ClosedJob,
    /// A second kept charge for a pick that has its own PaymentIntent.
    SecondCharge,
}

impl RefundWhy {
    /// The stored code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NoPick => "no-pick",
            Self::ClosedJob => "closed-job",
            Self::SecondCharge => "second-charge",
        }
    }
}

/// What the reconcile does with one charge: the ledger lines it appends now, the refund it sends,
/// and whether the charge was unknown (no ledger `charge` entry yet, alerted once).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChargePlan {
    /// Entries to append now, as kind and cents.
    pub lines: Vec<(EntryKind, i64)>,
    /// The refund to send, if any; its ledger entry follows Stripe's answer.
    pub refund: Option<RefundWhy>,
    /// No ledger `charge` entry named this charge before.
    pub unknown: bool,
}

/// FEE-029, FEE-026, FEE-051: auto-matches or auto-refunds one Stripe charge. A charge on a
/// known pick gets its missing `charge` entry, its processing fee and any refund Stripe already
/// made; it is refunded when the job is closed or it is a second charge, and never when it is
/// disputed or already refunded. A charge naming no pick is refunded and never enters the ledger.
#[must_use]
pub fn plan_charge(
    charge: &StripeCharge,
    pick: Option<PickFacts>,
    (has_charge, has_refund): (bool, bool),
) -> ChargePlan {
    let untouched = charge.refunded_cents == 0 && charge.dispute.is_none();
    let Some(pick) = pick else {
        let refund = untouched.then_some(RefundWhy::NoPick);
        return ChargePlan {
            lines: Vec::new(),
            refund,
            unknown: true,
        };
    };
    let mut lines = Vec::new();
    if !has_charge {
        lines.push((EntryKind::Charge, charge.amount_cents));
    }
    if charge.fee_cents > 0 {
        lines.push((EntryKind::ProcessingFee, charge.fee_cents));
    }
    if charge.refunded_cents > 0 && !has_refund {
        lines.push((EntryKind::Refund, charge.refunded_cents));
    }
    let why = if pick.own_intent {
        RefundWhy::ClosedJob
    } else {
        RefundWhy::SecondCharge
    };
    let refund = (untouched && (pick.ended || !pick.own_intent)).then_some(why);
    ChargePlan {
        lines,
        refund,
        unknown: !has_charge,
    }
}

/// The FEE-030 match: gross charges, refunds and disputes in cents (FEE-051).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MoneyTotals {
    /// Gross charges.
    pub charged: i64,
    /// Refunds.
    pub refunded: i64,
    /// Disputed amounts, without the dispute fee.
    pub disputed: i64,
}

impl MoneyTotals {
    /// Stripe's side of the match, over the charges given (FEE-030).
    ///
    /// # Errors
    /// [`LedgerError::Amount`] if a subtotal cannot be represented in cents.
    pub fn of_stripe<'a>(
        charges: impl IntoIterator<Item = &'a StripeCharge>,
    ) -> Result<Self, LedgerError> {
        let add = |sum: i128, cents: i64| {
            sum.checked_add(i128::from(cents))
                .ok_or(LedgerError::Amount)
        };
        let (mut charged, mut refunded, mut disputed) = (0, 0, 0);
        for charge in charges {
            charged = add(charged, charge.amount_cents)?;
            refunded = add(refunded, charge.refunded_cents)?;
            if let Some((_, amount)) = &charge.dispute {
                disputed = add(disputed, *amount)?;
            }
        }
        let narrow = |sum| i64::try_from(sum).map_err(|_| LedgerError::Amount);
        Ok(Self {
            charged: narrow(charged)?,
            refunded: narrow(refunded)?,
            disputed: narrow(disputed)?,
        })
    }

    /// FEE-030: combine two report pages with checked arithmetic.
    ///
    /// # Errors
    /// [`LedgerError::Amount`] if any combined subtotal is outside signed cents.
    pub(crate) fn checked_add(self, page: Self) -> Result<Self, LedgerError> {
        let add = |a: i64, b| a.checked_add(b).ok_or(LedgerError::Amount);
        Ok(Self {
            charged: add(self.charged, page.charged)?,
            refunded: add(self.refunded, page.refunded)?,
            disputed: add(self.disputed, page.disputed)?,
        })
    }
}

/// The owner money view and a statement's totals, in cents, folded from ledger entries only
/// (FEE-030, FEE-046, FEE-051). A `dispute` entry holds the amount plus `DISPUTE_FEE_CENTS`,
/// so its fee is split out to `dispute_fees` with the countering fees; a won dispute's
/// `dispute-reversal` comes in as a negative `Dispute` and takes back only the amount, never the
/// fee.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MoneyView {
    /// Introduction fees charged.
    pub charges: i64,
    /// Refunds, less refunds Stripe later failed or canceled (a reversal folds in as a negative
    /// refund).
    pub refunds: i64,
    /// Credits given.
    pub credits: i64,
    /// Disputed amounts, without fees, less the amounts of disputes won.
    pub disputes: i64,
    /// Stripe dispute fees and countering fees, less countering fees returned.
    pub dispute_fees: i64,
    /// Stripe processing fees (FEE-051).
    pub processing_fees: i64,
    /// Payouts to the bank.
    pub payouts: i64,
}

impl MoneyView {
    /// Folds ledger entries (kind and cents) into the view; $0 kinds add nothing.
    /// Reversals can bring a subtotal back into range, so narrow only after the last line.
    ///
    /// # Errors
    /// [`LedgerError::Amount`] if a subtotal or net cannot be represented in signed cents.
    pub fn from_entries(
        entries: impl IntoIterator<Item = (EntryKind, i64)>,
    ) -> Result<Self, LedgerError> {
        let (mut charges, mut refunds, mut credits, mut disputes) = (0, 0, 0, 0);
        let (mut dispute_fees, mut processing_fees, mut payouts) = (0, 0, 0);
        let add = |total: &mut i128, amount| {
            *total = total.checked_add(amount).ok_or(LedgerError::Amount)?;
            Ok::<_, LedgerError>(())
        };
        for (kind, cents) in entries {
            let cents = i128::from(cents);
            match kind {
                EntryKind::Charge => add(&mut charges, cents)?,
                EntryKind::Refund => add(&mut refunds, cents)?,
                EntryKind::Credit => add(&mut credits, cents)?,
                EntryKind::Dispute => {
                    let fee = cents.clamp(0, i128::from(DISPUTE_FEE_CENTS));
                    add(&mut disputes, cents - fee)?;
                    add(&mut dispute_fees, fee)?;
                }
                EntryKind::CounteringFee => add(&mut dispute_fees, cents)?,
                EntryKind::CounteringFeeReturn => add(&mut dispute_fees, -cents)?,
                EntryKind::ProcessingFee => add(&mut processing_fees, cents)?,
                EntryKind::Payout => add(&mut payouts, cents)?,
                EntryKind::FreeFirstWin | EntryKind::RepeatCustomer | EntryKind::FeeFreeJobType => {
                }
            }
        }
        let narrow = |n: i128| i64::try_from(n).map_err(|_| LedgerError::Amount);
        let view = Self {
            charges: narrow(charges)?,
            refunds: narrow(refunds)?,
            credits: narrow(credits)?,
            disputes: narrow(disputes)?,
            dispute_fees: narrow(dispute_fees)?,
            processing_fees: narrow(processing_fees)?,
            payouts: narrow(payouts)?,
        };
        view.net()?;
        Ok(view)
    }

    /// The ledger's side of the FEE-030 match.
    #[must_use]
    pub const fn gross(&self) -> MoneyTotals {
        MoneyTotals {
            charged: self.charges,
            refunded: self.refunds,
            disputed: self.disputes,
        }
    }

    /// What the service kept: charges less refunds, credits, disputes and every Stripe fee.
    ///
    /// # Errors
    /// [`LedgerError::Amount`] if the net is outside signed cents.
    pub fn net(&self) -> Result<i64, LedgerError> {
        let cents = i128::from(self.charges)
            - i128::from(self.refunds)
            - i128::from(self.credits)
            - i128::from(self.disputes)
            - i128::from(self.dispute_fees)
            - i128::from(self.processing_fees);
        i64::try_from(cents).map_err(|_| LedgerError::Amount)
    }
}
