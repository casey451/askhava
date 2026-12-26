//! What the Confirm page says about the fee besides its amount.
//!
//! That is the package the homeowner chose and how the fee was set. The served page takes both from
//! `picks::api::fee_shown`, which works them out from the picked quote.
//! Never break: a reason it doesn't know is left out, so the page never tells a business something
//! false about the fee it is about to pay.
//! Requirements: PICK-021, PICK-034, PICK-053.

use laftly_messaging::api::Language;
use laftly_payments::api::Tier;
use laftly_picks::api::{ChosenTier, FeeSetBy, FeeShown, fee_line};

use super::page_view::{PageFee, money, tier_name};
use crate::receipts_page::{Basis, basis_line};

/// The page's package line and the sentence after the fee, each shown only when it is `Some`.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct FeeWords {
    /// "The homeowner chose: <name>, $<price>." (PICK-053).
    pub(super) package: Option<String>,
    /// How the fee was set (PICK-021).
    pub(super) set_by: Option<String>,
}

impl FeeWords {
    /// The words for `fee`, the page's own fee, from what `picks` knows of it.
    pub(super) fn new(shown: &FeeShown, fee: PageFee) -> Self {
        Self {
            package: shown.package.as_ref().map(package_line),
            set_by: shown.set_by.and_then(|by| sentence(by, fee)),
        }
    }

    /// The words for a `fee` that carries its own basis: a one-price quote's, or none for a price
    /// set on site.
    pub(super) fn of(fee: PageFee) -> Self {
        let by = match fee {
            PageFee::Charged {
                basis: Some(cents), ..
            } => FeeSetBy::Price(cents),
            _ => FeeSetBy::VisitFee,
        };
        Self {
            package: None,
            set_by: sentence(by, fee),
        }
    }
}

fn package_line(package: &ChosenTier) -> String {
    format!(
        "The homeowner chose: {}, {}.",
        package.name,
        money(package.cents)
    )
}

/// How a charged `fee` was set. None for a fee-free job type, and for an amount no longer in the
/// fee table. A range or an hourly estimate reads as on "Why was I charged?" (FEE-003), a recurring
/// service as PICK-034 words it.
fn sentence(by: FeeSetBy, fee: PageFee) -> Option<String> {
    let PageFee::Charged {
        tier: Some(tier), ..
    } = fee
    else {
        return None;
    };
    match by {
        FeeSetBy::VisitFee => Some(visit_fee_line(tier)),
        FeeSetBy::Price(cents) => Some(price_line(cents, tier)),
        FeeSetBy::Midpoint(cents) => Some(basis_line(Some(tier), Basis::Quote(cents))),
        FeeSetBy::FourMonths(basis) => {
            let cents = i64::try_from(tier.cents()).ok()?;
            fee_line(cents, Some(basis), Language::En).map(|line| format!("{line}."))
        }
    }
}

/// FEE-004: the price is set on site.
fn visit_fee_line(tier: Tier) -> String {
    let tier = tier_name(tier);
    format!(
        "The price gets set on site, so the fee goes by this trade's usual visit fee: the {tier}."
    )
}

/// PICK-021: one price, the quote's or its chosen package's.
fn price_line(cents: u64, tier: Tier) -> String {
    format!(
        "Your {} quote makes this a {}.",
        money(cents),
        tier_name(tier)
    )
}
