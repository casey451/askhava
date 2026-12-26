//! Says a quote's price in words, in English and Spanish.
//!
//! The quote page, the pick review, the LIST text, the accepted-quote email and the owner's HELP
//! email all use these words, so one price reads the same everywhere. An amount is written exactly
//! as the business gave it. Nothing is converted, rounded or added up.
//!
//! Requirements: FEE-043, FEE-044, PICK-002, PICK-042, PICK-053, WORD-011.

use laftly_core::api::{Cents, dollars};

use crate::intake::{Period, Price};

/// PICK-002, PICK-053: the type of quote in plain words, the names the card definitions use. An
/// hourly rate is named as one, whatever format its job type has.
pub(crate) const fn kind(price: &Price, es: bool) -> &'static str {
    let (en, sp) = match price {
        Price::Firm(_) => ("Firm price", "Precio fijo"),
        Price::Range { .. } => ("Price range", "Rango de precio"),
        Price::Monthly { .. } => ("Recurring price", "Servicio regular"),
        Price::Tiers(_) => ("Packages", "Paquetes"),
        Price::VisitFee(_) => ("Visit fee", "Cargo por revisión"),
        Price::Hourly { .. } => ("Hourly rate", "Tarifa por hora"),
    };
    if es { sp } else { en }
}

/// PICK-002: the two lines that say what a quote costs, "Type: Firm price" and "Amount: $245".
/// They are the accepted-quote email's own labels.
pub(crate) fn price_lines(price: &Price, es: bool) -> [String; 2] {
    let (type_label, amount_label) = if es {
        ("Tipo:", "Monto:")
    } else {
        ("Type:", "Amount:")
    };
    [
        format!("{type_label} {}", kind(price, es)),
        format!("{amount_label} {}", amount(price, es)),
    ]
}

/// The dollars of `cents`, whole when there are no cents: "$40", "$1,250", "$40.50".
pub(crate) fn money(cents: u64) -> String {
    dollars(cents, Cents::IfAny)
}

/// "per visit", "per week" ... in the reader's language.
fn per(period: Period, es: bool) -> &'static str {
    let (en, sp) = match period {
        Period::Visit => ("per visit", "por visita"),
        Period::Week => ("per week", "por semana"),
        Period::Month => ("per month", "por mes"),
        Period::Quarter => ("per quarter", "por trimestre"),
        Period::Year => ("per year", "por año"),
    };
    if es { sp } else { en }
}

/// PICK-002, WORD-011: the amount and period as the business stated them, nothing converted, rounded
/// or added. A tier's name is the business's own (it passed the PICK-007 bounce).
pub(crate) fn amount(price: &Price, es: bool) -> String {
    let (to, setup, site) = if es {
        (
            " a ",
            "más {} de instalación única",
            "rango por confirmar en el sitio",
        )
    } else {
        (
            " to ",
            "plus {} one-time setup",
            "Range to be confirmed on site",
        )
    };
    match price {
        Price::Firm(c) => money(*c),
        Price::Range { low, high, on_site } => {
            let base = format!("{}{to}{}", money(*low), money(*high));
            if *on_site {
                format!("{base}, {site}")
            } else {
                base
            }
        }
        Price::Monthly {
            cents,
            period,
            setup: s,
        } => {
            let base = format!("{} {}", money(*cents), per(*period, es));
            s.map_or(base.clone(), |s| {
                format!("{base}, {}", setup.replace("{}", &money(s)))
            })
        }
        Price::Tiers(t) => t
            .iter()
            .map(|(n, c)| format!("{n} {}", money(*c)))
            .collect::<Vec<_>>()
            .join("; "),
        Price::VisitFee(c) => format!(
            "{} {}",
            money(*c),
            if es { "por la visita" } else { "visit fee" }
        ),
        Price::Hourly { rate, hours } => hourly(*rate, *hours, es),
    }
}

/// An hourly rate with the hours the business estimated, if any (FEE-043).
fn hourly(rate: u64, hours: Option<(u32, u32)>, es: bool) -> String {
    let base = format!(
        "{} {}",
        money(rate),
        if es { "por hora" } else { "per hour" }
    );
    let (about, unit) = if es {
        ("unas", "horas")
    } else {
        ("about", "hours")
    };
    match hours {
        None => base,
        Some((lo, hi)) if lo == hi => format!("{base}, {about} {lo} {unit}"),
        Some((lo, hi)) => {
            let to = if es { "a" } else { "to" };
            format!("{base}, {about} {lo} {to} {hi} {unit}")
        }
    }
}
