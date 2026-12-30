//! Selects recipients and verified addresses for business notices.
//! Requirements: BIZ-007, BIZ-033, BIZ-040, BIZ-042, BIZ-043, BIZ-050, BIZ-055, JOB-006, SEC-024.

use super::*;

/// The mailboxes `task`'s email goes to, with `returned`'s gone mailbox: the payload's `to` or
/// `old`, the member's main address, or the owner's (BIZ-040, BIZ-055, SEC-024).
pub(super) async fn recipients(
    db: &mut PgConnection,
    task: &Claimed,
    team: &[TeamMember],
    owner: TeamMember,
) -> Result<(Vec<Uuid>, Option<Uuid>), HandlerError> {
    let kind = task.kind.as_str();
    let to = match kind {
        EMERGENCY_TEST_KIND => {
            let person = id(task, "member")?;
            let mine = team.iter().filter(|m| m.id == person);
            mine.map(|m| m.mailbox).collect()
        }
        RETURNED_KIND => return returned(db, task, owner).await,
        AFTER_HOURS_OFF_KIND | PHONE_LINKED_KIND | LICENSE_CHANGE_KIND | LICENSE_UNKNOWN_KIND => {
            vec![owner.mailbox]
        }
        BACKUP_CHANGED_KIND | SAMPLE_CARD_KIND | SAMPLE_PICK_KIND => ids(task, "to")?,
        CHANGED_KIND => vec![id(task, "old")?],
        _ => return Err(HandlerError("not a business event email kind")),
    };
    Ok((reachable(db, kind, owner, to).await?, None))
}

/// The kinds whose payload names their mailboxes (`to`, or the `old` address, SEC-024).
pub(super) fn listed(
    task: &Claimed,
    spanish: bool,
) -> Result<(&'static str, [String; 2]), HandlerError> {
    Ok(match task.kind.as_str() {
        BACKUP_CHANGED_KIND => ("business_backup_changed", backup_changed_words(spanish)),
        SAMPLE_CARD_KIND => ("business_sample_card", sample_card_words(spanish)),
        SAMPLE_PICK_KIND => ("business_sample_pick", sample_pick(task, spanish)?),
        CHANGED_KIND => (ADDRESS_CHANGED, address_changed_words(spanish)),
        _ => return Err(HandlerError("not a business event email kind")),
    })
}

/// BIZ-042: the sample pick's words with its `confirm_by` (Unix seconds) as Arizona clock time.
fn sample_pick(task: &Claimed, spanish: bool) -> Result<[String; 2], HandlerError> {
    let at = task.payload["confirm_by"].as_i64().ok_or(MALFORMED)?;
    let at = Timestamp::from_second(at).map_err(|_| MALFORMED)?;
    let time = arizona_time(at).strftime("%-I:%M %p").to_string();
    Ok(sample_pick_words(&time, spanish))
}

/// BIZ-007: the after-hours words for the payload's `reason`.
pub(super) fn after_hours<P: NoticeParts>(
    task: &Claimed,
    parts: &P,
    spanish: bool,
) -> Result<[String; 2], HandlerError> {
    match task.payload["reason"].as_str() {
        Some(OFF_REMOVED) => Ok(after_hours_off_words(spanish, false, &parts.retest_link())),
        Some(OFF_SUSPENDED) => Ok(after_hours_off_words(spanish, true, &parts.retest_link())),
        _ => Err(MALFORMED),
    }
}

/// BIZ-040: the returned-address email goes to the owner's main address (while it may
/// get notices) and the owner's verified backup, never to the returned (gone) mailbox.
pub(super) async fn returned(
    db: &mut PgConnection,
    task: &Claimed,
    owner: TeamMember,
) -> Result<(Vec<Uuid>, Option<Uuid>), HandlerError> {
    let gone = id(task, "mailbox")?;
    let mut to = owner_reachable(db, owner).await?;
    to.retain(|m| *m != gone);
    Ok((to, Some(gone)))
}

/// BIZ-040: the returned-address email naming the gone address read before the transaction;
/// `None` when no address is left to tell.
pub(super) fn returned_plan(
    to: Vec<Uuid>,
    gone: Option<Uuid>,
    addresses: &OnFile,
    spanish: bool,
) -> Result<Option<Planned>, HandlerError> {
    if to.is_empty() {
        return Ok(None);
    }
    let address = gone.and_then(|g| on_file(addresses, g));
    let address = address.ok_or(HandlerError("the returned address is not on file"))?;
    let words = returned_words(spanish, address.expose_secret());
    Ok(Some(Planned {
        spanish,
        template: "business_address_returned",
        to,
        words,
    }))
}

/// BIZ-040, BIZ-055: the mailboxes `kind` may go to. `emergency_test` keeps the
/// member's main address only while it may get notices (no fallback: a backup does not get it,
/// BIZ-043); `after_hours_off`, `phone_linked` and `license_change` go to the owner's main address
/// while it may get notices, else to the rest of [`owner_reachable`]; every other kind keeps `to`.
async fn reachable(
    db: &mut PgConnection,
    kind: &str,
    owner: TeamMember,
    to: Vec<Uuid>,
) -> Result<Vec<Uuid>, HandlerError> {
    match kind {
        EMERGENCY_TEST_KIND => {
            let mut kept = Vec::new();
            for mailbox in to {
                if may_get_notices(db, owner.business, mailbox)
                    .await
                    .map_err(|_| FAILED)?
                {
                    kept.push(mailbox);
                }
            }
            Ok(kept)
        }
        AFTER_HOURS_OFF_KIND | PHONE_LINKED_KIND | LICENSE_CHANGE_KIND | LICENSE_UNKNOWN_KIND => {
            let all = owner_reachable(db, owner).await?;
            Ok(if all.contains(&owner.mailbox) {
                vec![owner.mailbox]
            } else {
                all
            })
        }
        _ => Ok(to),
    }
}

/// BIZ-040, BIZ-055: the owner's addresses an account email may reach: the main one
/// while it may get notices and the verified backup, never a returned mailbox; empty when none is
/// left (the returned-address banner and the weekly digest still tell the owner).
async fn owner_reachable(
    db: &mut PgConnection,
    owner: TeamMember,
) -> Result<Vec<Uuid>, HandlerError> {
    let business = owner.business;
    let bad = returned_mailboxes(db, business).await.map_err(|_| FAILED)?;
    let mut to = Vec::new();
    for mailbox in owner_addresses(db, owner).await? {
        let main_ok = mailbox != owner.mailbox
            || may_get_notices(db, business, mailbox)
                .await
                .map_err(|_| FAILED)?;
        if !bad.contains(&mailbox) && main_ok {
            to.push(mailbox);
        }
    }
    Ok(to)
}

/// The owner's main mailbox and, when verified, the owner's backup: the backup follows its main
/// in [`crate::backup_address::notice_addresses`], before any other member's main mailbox.
async fn owner_addresses(
    db: &mut PgConnection,
    owner: TeamMember,
) -> Result<Vec<Uuid>, HandlerError> {
    let business = owner.business;
    let all = crate::backup_address::notice_addresses(db, business, NoticePurpose::Cards)
        .await
        .map_err(|_| FAILED)?;
    let mains: Vec<Uuid> = members(db, business)
        .await
        .map_err(|_| FAILED)?
        .iter()
        .map(|m| m.mailbox)
        .collect();
    let from = all
        .iter()
        .position(|m| *m == owner.mailbox)
        .unwrap_or(all.len());
    let backups = all.iter().skip(from + 1).take_while(|m| !mains.contains(m));
    Ok(std::iter::once(owner.mailbox)
        .chain(backups.copied())
        .collect())
}

/// BIZ-033, JOB-006: whether the phone `task` names still waits, with the number
/// it was queued for, and its linking member is still on the team. Not when it was approved,
/// declined or dropped with its member, nor when its number changed since: that one has its own
/// task, so an email held up for long never arrives stale.
pub(super) async fn waiting(
    db: &mut PgConnection,
    task: &Claimed,
    team: &[TeamMember],
) -> Result<bool, HandlerError> {
    let (business, member, line) = (
        id(task, "business")?,
        id(task, "member")?,
        id(task, "line")?,
    );
    let set_at = match task.payload.get("number_set_at") {
        Some(at) => Some(
            at.as_str()
                .and_then(|at| at.parse::<Timestamp>().ok())
                .ok_or(MALFORMED)?,
        ),
        None => None,
    };
    let phones = waiting_phones(db, business).await.map_err(|_| FAILED)?;
    let phone = phones.iter().find(|p| p.line == line);
    let current = phone.is_some_and(|p| set_at.is_none_or(|at| at == p.number_set_at));
    Ok(current && team.iter().any(|m| m.id == member))
}

/// BIZ-033: how the owner's email names the member who linked the phone and the business;
/// read once the email is certain to go.
pub(super) async fn named<E, P: NoticeParts>(
    db: &mut PgConnection,
    mailer: &AccountMailer<E, P>,
    (task, team, owner): (&Claimed, &[TeamMember], TeamMember),
) -> Result<Named, HandlerError> {
    let member = id(task, "member")?;
    let member = match team.iter().find(|m| m.id == member) {
        Some(m) => mailer.directory.member_name(db, m.mailbox).await?,
        None => None,
    };
    let names = business_names(db, owner.business).await;
    let names = names.map_err(|_| FAILED)?;
    let business = names.map(|n| n.trade_name.unwrap_or(n.business_name));
    Ok(Named { member, business })
}

/// BIZ-033, JOB-006: the phone-linked words with the names read before and the owner's Approve
/// link; `None` (nothing to send) when the phone is no longer [`waiting`].
pub(super) async fn linked<E, P: NoticeParts>(
    db: &mut PgConnection,
    mailer: &AccountMailer<E, P>,
    (task, team, owner): (&Claimed, &[TeamMember], TeamMember),
    (spanish, named): (bool, &Named),
) -> Result<Option<[String; 2]>, HandlerError> {
    if !waiting(db, task, team).await? {
        return Ok(None);
    }
    let (line, now) = (id(task, "line")?, mailer.clock.now());
    let target = (owner.business, owner.id, line);
    let link = mailer.directory.approve_link(db, target, now).await?;
    let names = (named.member.as_deref(), named.business.as_deref());
    let link = link.expose_secret();
    Ok(Some(phone_linked_words(spanish, names, link)))
}

/// BIZ-050: the license-change words from the payload's job type pairs, reason and pause.
pub(super) fn license(task: &Claimed, spanish: bool) -> Result<[String; 2], HandlerError> {
    let pairs = |field: &str| -> Result<Vec<JobTypeChoice>, HandlerError> {
        let list = task.payload[field].as_array().ok_or(MALFORMED)?;
        list.iter()
            .map(|p| match (p[0].as_str(), p[1].as_str()) {
                (Some(c), Some(t)) => Ok(JobTypeChoice::new(c, t)),
                _ => Err(MALFORMED),
            })
            .collect()
    };
    let dropped = task.payload["dropped_classes"]
        .as_array()
        .ok_or(MALFORMED)?;
    let dropped = dropped.iter().map(|class| class.as_str().ok_or(MALFORMED));
    let dropped = dropped.collect::<Result<Vec<&str>, HandlerError>>()?;
    let change = Reapplied {
        removed: pairs("removed")?,
        offered: pairs("offered")?,
        paused: task.payload["paused"].as_bool().ok_or(MALFORMED)?,
    };
    Ok(license_change_words(spanish, &change, &dropped))
}
