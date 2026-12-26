//! Decides, at send time, whether a queued business email may still go and to which address.
//!
//! An email can wait in the queue while a member is removed or the business leaves, so the right to
//! get it is checked again here. It goes only to a current member whose role still fits its
//! purpose, or to that member's verified backup. The one exception is the notice to an old address
//! that it was changed. Without this check a removed member could get a live sign-in link. Never
//! store or log an address here.
//! Requirements: BIZ-019, BIZ-037, BIZ-043, BIZ-051, OPS-041, PRIV-003, PRIV-004, PRIV-016,
//! SEC-024.

use std::sync::Arc;

use laftly_businesses::api::{
    Business, BusinessesError, NoticePurpose, PHONE_STOPPED_EMAIL, WELCOME_EMAIL, business,
    members, notice_addresses,
};
use laftly_calls::api::{CANCELLED_TEMPLATE, LINK_TEMPLATE};
use laftly_core::api::HandlerError;
use laftly_messaging::api::{
    BusinessAddresses, DueAddress, DueBusiness, JOB_CARD_TEMPLATE, OWNER_INBOX, RECEIPT_TEMPLATE,
};
use laftly_picks::api::{
    CARD_APPROVAL_TEMPLATE, CARD_FIX_TEMPLATE, DECISION_TEMPLATES, HOLD_END_TEMPLATE,
    INACTIVE_TEMPLATE, LIVE_PICK_TEMPLATE, LOST_HIGHER_TEMPLATE, LOST_LOWER_TEMPLATE,
    LOST_OTHER_TYPE_TEMPLATE, LOST_SAME_TEMPLATE, LOST_SEVERAL_HIGHER_TEMPLATE,
    LOST_SEVERAL_LOWER_TEMPLATE, LOST_SEVERAL_SAME_TEMPLATE, LOST_TEMPLATE,
    PICK_NOTICE_EMERGENCY_TEMPLATE, PICK_NOTICE_TEMPLATE, RELEASE_TEMPLATE,
    REMINDER_EMAIL_TEMPLATE, REMINDER_TEMPLATE, WITHDRAWN_TEMPLATE, find_pick_business,
};
use laftly_privacy::api::{BusinessContactError, BusinessPurpose, Vault, read_business_mailbox};
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

/// The fixed error text of a failed read; the task is tried again.
const FAILED: HandlerError = HandlerError("the notice address could not be read");
/// SEC-024: the email telling a member's old address its notice address changed. It goes
/// to a mailbox no member has any more and holds no sign-in link, so the drain sends it while its
/// business has not left, without the current-mailbox check.
const ADDRESS_CHANGED_EMAIL: &str = "business_address_changed";
/// The notice purposes a backup may receive (account notices go to main addresses only).
const BACKUP_PURPOSES: [NoticePurpose; 3] = [
    NoticePurpose::Cards,
    NoticePurpose::PicksAndRelease,
    NoticePurpose::Money,
];
/// The suffix of a notice's no-time variant (`messaging`'s business notices, FEE-038): such a row
/// has its timed template's purpose.
const UNTIMED: &str = "_untimed";

/// The purpose a queued business email's `template` was addressed for. It decides who may still get
/// the email when it is about to go, since roles can change while it waits:
///
/// - `Cards`: anyone who works with job cards and quotes.
/// - `PicksAndRelease` and `Money`: the owner and members with the role for it, so an email queued
///   before a member lost "Confirm and billing" is dropped.
/// - `Account`: the owner's main address only, never a backup.
///
/// A receipt's row names only the pick, so its business is found from that. The owner's own
/// coverage notice has no purpose here: it goes to the owner's inbox setting (OPS-041).
///
/// It must match the code that queued the email, which chose its
/// recipients with `notice_addresses` or `notice_recipients`. `None` for a template not listed
/// here, which keeps the membership check and is never silently dropped (BIZ-037).
fn purpose_of(template: &str) -> Option<NoticePurpose> {
    let base = template.strip_suffix(UNTIMED).unwrap_or(template);
    match base {
        JOB_CARD_TEMPLATE
        | LOST_TEMPLATE
        | LOST_LOWER_TEMPLATE
        | LOST_SAME_TEMPLATE
        | LOST_HIGHER_TEMPLATE
        | LOST_SEVERAL_LOWER_TEMPLATE
        | LOST_SEVERAL_SAME_TEMPLATE
        | LOST_SEVERAL_HIGHER_TEMPLATE
        | LOST_OTHER_TYPE_TEMPLATE
        | INACTIVE_TEMPLATE
        | LIVE_PICK_TEMPLATE => Some(NoticePurpose::Cards),
        PICK_NOTICE_TEMPLATE
        | PICK_NOTICE_EMERGENCY_TEMPLATE
        | RELEASE_TEMPLATE
        | HOLD_END_TEMPLATE
        | WITHDRAWN_TEMPLATE
        | CANCELLED_TEMPLATE
        | LINK_TEMPLATE => Some(NoticePurpose::PicksAndRelease),
        CARD_FIX_TEMPLATE
        | CARD_APPROVAL_TEMPLATE
        | RECEIPT_TEMPLATE
        | REMINDER_TEMPLATE
        | REMINDER_EMAIL_TEMPLATE => Some(NoticePurpose::Money),
        // `picks::api::decision_template`'s 96-hour refund decisions, queued under `Money`.
        base if DECISION_TEMPLATES.contains(&base) => Some(NoticePurpose::Money),
        WELCOME_EMAIL | PHONE_STOPPED_EMAIL => Some(NoticePurpose::Account),
        _ => None,
    }
}

/// The drain's business address reads over the one vault and the owner inbox. No `Debug`.
pub struct NoticeAddresses {
    vault: Arc<Vault>,
    owner_inbox: Option<SecretString>,
}

impl NoticeAddresses {
    /// The resolver reading mailboxes in `vault`; `owner_inbox` is the OPS-041 address setting.
    #[must_use]
    pub fn new(vault: Arc<Vault>, owner_inbox: Option<SecretString>) -> Self {
        Self { vault, owner_inbox }
    }
}

impl BusinessAddresses for NoticeAddresses {
    /// The owner inbox for its rows, else the mailbox's address while it is one of a named
    /// business's that has not left (for the address-changed email, the old one, while a named
    /// business has not left), else `Gone` (BIZ-051, SEC-024, BIZ-043).
    async fn address(
        &self,
        db: &mut PgConnection,
        row: DueBusiness<'_>,
    ) -> Result<DueAddress, HandlerError> {
        if row.recipient == OWNER_INBOX {
            return self
                .owner_inbox
                .clone()
                .map(DueAddress::To)
                .ok_or(HandlerError("no owner inbox address is set"));
        }
        let kept = if row.template == ADDRESS_CHANGED_EMAIL {
            !open_businesses(db, row.subjects).await?.is_empty()
        } else {
            current(db, (row.recipient, row.template), row.subjects).await?
        };
        if !kept {
            return Ok(DueAddress::Gone);
        }
        let purpose = BusinessPurpose::Notice;
        match read_business_mailbox(db, &self.vault, purpose, row.recipient).await {
            Ok(address) => Ok(DueAddress::To(address)),
            Err(BusinessContactError::NotFound) => Ok(DueAddress::Gone),
            Err(_) => Err(FAILED),
        }
    }
}

/// Whether `mailbox` may still get a `template` row for a business the row names that has not left.
/// For a mapped template ([`purpose_of`]) it must be one of that purpose's addresses now (an account
/// notice: the owner's main address only), else a current member's main address or verified backup
/// (BIZ-037, BIZ-043, BIZ-051, SEC-024).
async fn current(
    db: &mut PgConnection,
    (mailbox, template): (Uuid, &str),
    subjects: &[Uuid],
) -> Result<bool, HandlerError> {
    let purpose = purpose_of(template);
    for named in open_businesses(db, subjects).await? {
        let kept = match purpose {
            Some(purpose) => fits(db, named.id, purpose, mailbox).await?,
            None => member_or_backup(db, named.id, mailbox).await?,
        };
        if kept {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `mailbox` is one of `business`'s addresses for `purpose` now (BIZ-037, BIZ-043).
async fn fits(
    db: &mut PgConnection,
    business: Uuid,
    purpose: NoticePurpose,
    mailbox: Uuid,
) -> Result<bool, HandlerError> {
    let to = notice_addresses(db, business, purpose)
        .await
        .map_err(|_| FAILED)?;
    Ok(to.contains(&mailbox))
}

/// Whether `mailbox` is a current member's main address or a current member's verified backup for
/// any purpose a backup gets (an unmapped template's check) (SEC-024, BIZ-043).
async fn member_or_backup(
    db: &mut PgConnection,
    business: Uuid,
    mailbox: Uuid,
) -> Result<bool, HandlerError> {
    let team = members(db, business).await.map_err(|_| FAILED)?;
    if team.iter().any(|m| m.mailbox == mailbox) {
        return Ok(true);
    }
    for purpose in BACKUP_PURPOSES {
        if fits(db, business, purpose, mailbox).await? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// BIZ-051: the businesses a row names that have not left.
async fn open_businesses(
    db: &mut PgConnection,
    subjects: &[Uuid],
) -> Result<Vec<Business>, HandlerError> {
    let mut named = named_businesses(db, subjects).await?;
    // BIZ-051: `removed` is the status leaving sets; compared by code (SEC-031).
    named.retain(|b| b.status.code() != "removed");
    Ok(named)
}

/// The businesses a row names: each subject ID that is a business (a business notice names its
/// own first) or, when none is, the business of each subject ID that is a pick (a receipt names
/// only its pick, FEE-031). A failed read of either is an error, so the drain backs the row off;
/// only an ID that is neither is skipped.
async fn named_businesses(
    db: &mut PgConnection,
    subjects: &[Uuid],
) -> Result<Vec<Business>, HandlerError> {
    let mut named = Vec::new();
    for &id in subjects {
        match business(db, id).await {
            Ok(found) => named.push(found),
            Err(BusinessesError::UnknownBusiness) => {}
            Err(_) => return Err(FAILED),
        }
    }
    if named.is_empty() {
        for &id in subjects {
            if let Some(owner) = find_pick_business(db, id).await.map_err(|_| FAILED)? {
                named.push(business(db, owner).await.map_err(|_| FAILED)?);
            }
        }
    }
    Ok(named)
}

#[cfg(test)]
mod tests {
    use laftly_payments::api::{RefundDecision, RefundReason, Unmet};
    use laftly_picks::api::{DECISION_TEMPLATES, decision_template};

    use super::*;

    #[test]
    fn every_refund_decision_template_is_a_money_notice() {
        let paid = RefundDecision::Refund(RefundReason::Unreachable);
        let decisions = [
            paid,
            RefundDecision::NoRefund(Unmet::Talked),
            RefundDecision::NoRefund(Unmet::TooFewAttempts(0)),
            RefundDecision::NoRefund(Unmet::TooFewAttempts(1)),
            RefundDecision::NoRefund(Unmet::AttemptsTooClose),
            RefundDecision::NoRefund(Unmet::NoMissedCallNotice),
            RefundDecision::NoRefund(Unmet::DoneOrProblemReply),
            RefundDecision::NoRefund(Unmet::EmailedAndAgreed),
            RefundDecision::NotYet,
            RefundDecision::NoRefund(Unmet::AlreadyRefunded),
            RefundDecision::NoRefund(Unmet::NothingCharged),
        ];
        let mut seen = Vec::new();
        for decision in decisions {
            let Some(template) = decision_template(decision) else {
                continue;
            };
            assert_eq!(
                purpose_of(template),
                Some(NoticePurpose::Money),
                "{template}"
            );
            seen.push(template);
        }
        assert_eq!(seen.as_slice(), DECISION_TEMPLATES);
    }
}
