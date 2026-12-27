//! Answers a business charge question with its latest receipt, only on a billing phone.
//!
//! Requirements: BIZ-032, BIZ-037, CON-019, FEE-031, TXT-035, TXT-036, TXT-037.

use laftly_businesses::api::{AUTO_REPLY_TEMPLATE, billing_phone, may_text};
use laftly_core::api::{Cents, dollars};
use laftly_messaging::api::{
    CHARGE_REPLY_TEMPLATE, Language, Text, WHY_CHARGED_PREFIX, load_lines, render,
};
use laftly_payments::api::{ChargeReceipt, MoneyEventError, Tier, latest_receipt};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use super::{Halt, Step, consent_halt, mode_halt, variant};

/// Keep the ordinary answer for a non-billing line or a business with no charges.
/// Only read a receipt after checking the channel, current role and consent.
pub(super) async fn answer(
    db: &mut PgConnection,
    business: Uuid,
    line: Uuid,
    words: &str,
) -> Step<Text> {
    if laftly_portals::api::email_reply(words).charge_details
        && load_lines(db, (None, None))
            .await
            .map_err(mode_halt)?
            .business
            .texting_on
        && billing_phone(db, business, line)
            .await
            .map_err(|_| Halt::Database)?
        && may_text(db, business, line).await.map_err(consent_halt)?
    {
        match latest_receipt(db, business, None).await {
            Ok(Some(receipt)) => match laftly_jobs::api::job_number(db, receipt.job).await {
                Ok(job) => return charge_text(&receipt, job),
                Err(laftly_jobs::api::JobsError::Database) => return Err(Halt::Database),
                Err(_) => {}
            },
            Err(MoneyEventError::Database) => return Err(Halt::Database),
            Ok(None) | Err(_) => {}
        }
    }
    render(AUTO_REPLY_TEMPLATE, Language::En, false, &[])
        .map_err(|e| Halt::Failed("auto_reply", variant(&e)))
}

/// Use the recorded fee and omit a tier we can no longer identify. As for other business
/// notices, the language is English until the per-person setting is connected.
fn charge_text(receipt: &ChargeReceipt, job: i64) -> Step<Text> {
    let tier = match receipt.tier {
        Some(Tier::Small) => " (small job)",
        Some(Tier::Medium) => " (medium job)",
        Some(Tier::Large) => " (large job)",
        None => "",
    };
    let fee = dollars(receipt.fee_cents, Cents::Always);
    let link = format!("{WHY_CHARGED_PREFIX}{}", receipt.pick);
    render(
        CHARGE_REPLY_TEMPLATE,
        Language::En,
        false,
        &[
            ("job", &job.to_string()),
            ("fee", &format!("{fee}{tier}")),
            ("link", &link),
        ],
    )
    .map_err(|e| Halt::Failed("charge_reply", variant(&e)))
}
