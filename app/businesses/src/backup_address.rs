//! Lets each person at a business add one backup address for their notices.
//!
//! Only that person or the owner may change it, within [`STEP_UP_LIFE`] of passing a code.
//! The backup gets nothing until the code emailed to it comes back ([`confirm_backup`]).
//! Then [`notice_addresses`] adds it after the main address, for all that person's notices
//! except account ones. So a release reaches a backup only when its person may see
//! releases. A change also emails the main address, and a removed member's backup gets
//! nothing more.
//!
//! Never store an address value here.
//!
//! Requirements: BIZ-043, PRIV-001, SEC-024, SEC-038.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::IdempotencyKey;
use laftly_core::api::database_failure;
use laftly_core::api::{NewTask, brand, enqueue};
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection, Postgres, Transaction};
use subtle::ConstantTimeEq;

use crate::email_verification::{
    CHECK_TRIES, CODE_LIFE, EmailCheckError, STEP_UP_LIFE, hold_business, log_notice_change,
};
use crate::team::{Acting, NoticePurpose, TeamError, lock_mailbox, members};

/// The task whose sender emails [`backup_changed_words`] to a person's main address (SEC-024).
pub const BACKUP_CHANGED_KIND: &str = "businesses.backup_changed";

/// SEC-024: the subject and body telling the main address its backup changed, in English
/// or the Spanish draft.
#[must_use]
pub fn backup_changed_words(spanish: bool) -> [String; 2] {
    if spanish {
        let b = brand().es().short_name();
        return [
            format!("{b}: Cambió su dirección de respaldo"),
            "Alguien agregó, cambió o quitó la dirección de respaldo para nuestros correos. Si no \
             fue usted, responda a este correo. Su respuesta nos llega directamente."
                .to_owned(),
        ];
    }
    [
        format!("{}: Your backup address changed", brand().short_name()),
        "Someone added, changed or removed the backup address for your emails from us. If it \
         wasn't you, reply to this email. Your reply comes straight to us."
            .to_owned(),
    ]
}
const CODE_ACTION: &str = "businesses.backup_code";
const FIELD: &str = "backup_mailbox_id";

#[track_caller]
fn db<T>(r: Result<T, sqlx::Error>) -> Result<T, EmailCheckError> {
    r.map_err(laftly_core::api::database_failure(
        EmailCheckError::Database,
    ))
}

fn code_of(secret: &SecretString, id: Uuid, sent: Timestamp) -> String {
    let parts = [id.to_string(), sent.as_second().to_string()];
    let key = IdempotencyKey::derive(secret, CODE_ACTION, &[&parts[0], &parts[1]]);
    let n = u64::from_str_radix(&key.as_str()[..12], 16).unwrap_or_default();
    format!("{:06}", n % 1_000_000)
}

/// BIZ-043, SEC-024, SEC-038: `by` may change `member`'s backup only as the owner or as that
/// member, with a Verify code no older than [`STEP_UP_LIFE`] and not from the future.
async fn allowed(
    conn: &mut PgConnection,
    by: Acting,
    member: Uuid,
    now: Timestamp,
) -> Result<(), EmailCheckError> {
    let q = sqlx::query!(
        "SELECT is_owner, step_up_at FROM businesses.team_member \
         WHERE id = $1 AND business_id = $2 AND removed_at IS NULL FOR NO KEY UPDATE",
        by.member,
        by.business
    );
    let me = db(q.fetch_optional(&mut *conn).await)?.ok_or(EmailCheckError::NotAllowed)?;
    if !me.is_owner && by.member != member {
        return Err(EmailCheckError::NotAllowed);
    }
    let at = me.step_up_at.map(|t| t.to_jiff());
    if at.is_none_or(|at| at > now || now.duration_since(at) > STEP_UP_LIFE) {
        return Err(EmailCheckError::NoFreshCode);
    }
    Ok(())
}

/// Runs the SEC-038 check and logs a refusal on `member` in its own committed transaction.
async fn checked(
    conn: &mut PgConnection,
    by: Acting,
    member: Uuid,
    now: Timestamp,
) -> Result<(), EmailCheckError> {
    let mut tx = db(conn.begin().await)?;
    let r = allowed(&mut tx, by, member, now).await;
    if r.is_err() {
        let who = (by.member, member);
        let action = ("businesses.backup_change_refused", FIELD);
        log_notice_change(&mut tx, by.business, who, action).await?;
    }
    db(tx.commit().await)?;
    r
}

/// SEC-024: queues the [`BACKUP_CHANGED_KIND`] email to `member`'s main address.
async fn tell_main(
    tx: &mut PgConnection,
    (business, member, row): (Uuid, Uuid, Uuid),
    now: Timestamp,
) -> Result<(), EmailCheckError> {
    let q = sqlx::query_scalar!(
        "SELECT mailbox_id FROM businesses.team_member WHERE id = $1 AND business_id = $2",
        member,
        business
    );
    let main = db(q.fetch_one(&mut *tx).await)?;
    let payload = json!({"business": business, "member": member, "to": [main]});
    let mut task = NewTask::new(BACKUP_CHANGED_KIND, payload, now);
    task.dedupe_key = Some(format!("{BACKUP_CHANGED_KIND}.{row}.{}", now.as_second()));
    enqueue(&mut *tx, &task)
        .await
        .map(|_| ())
        .map_err(|_| EmailCheckError::Database)
}

/// BIZ-043: whether `mailbox` is the main address of a current member of `business` (the person's
/// own or a teammate's); a backup there would list one mailbox twice for a notice.
async fn is_main_address(
    tx: &mut PgConnection,
    business: Uuid,
    mailbox: Uuid,
) -> Result<bool, EmailCheckError> {
    let q = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM businesses.team_member WHERE business_id = $1 \
         AND mailbox_id = $2 AND removed_at IS NULL) AS \"taken!\"",
        business,
        mailbox
    );
    db(q.fetch_one(&mut *tx).await)
}

/// BIZ-043, SEC-038: asks to make `mailbox` the backup of `member` and returns the code to email
/// to it; any older unverified request closes, and a verified backup keeps working until the new
/// one is confirmed. Refused unless `by` is the owner or `member` with a fresh Verify code, and
/// refused as [`EmailCheckError::NotAllowed`] when `mailbox` is the main address of any current
/// member of the business, the person's own included.
///
/// # Errors
/// [`EmailCheckError::NotAllowed`], [`EmailCheckError::NoFreshCode`],
/// [`EmailCheckError::UnknownMember`] or `Database`.
pub async fn request_backup(
    conn: &mut PgConnection,
    secret: &SecretString,
    by: Acting,
    (member, mailbox): (Uuid, Uuid),
    now: Timestamp,
) -> Result<String, EmailCheckError> {
    checked(conn, by, member, now).await?;
    let mut tx = db(conn.begin().await)?;
    if !may_request(&mut tx, by, (member, mailbox), now).await? {
        return Err(EmailCheckError::NotAllowed);
    }
    let q = sqlx::query!(
        "UPDATE businesses.backup_address SET removed_at = $3 \
         WHERE business_id = $1 AND member_id = $2 AND verified_at IS NULL AND removed_at IS NULL",
        by.business,
        member,
        now.to_sqlx() as _
    );
    db(q.execute(&mut *tx).await)?;
    let q = sqlx::query_scalar!(
        "INSERT INTO businesses.backup_address \
         (business_id, member_id, mailbox_id, requested_by, sent_at) \
         SELECT $1, id, $3, $4, $5 FROM businesses.team_member \
         WHERE id = $2 AND business_id = $1 AND removed_at IS NULL RETURNING id",
        by.business,
        member,
        mailbox,
        by.member,
        now.to_sqlx() as _
    );
    let id = db(q.fetch_optional(&mut *tx).await)?.ok_or(EmailCheckError::UnknownMember)?;
    let action = ("businesses.backup_change_requested", FIELD);
    log_notice_change(&mut tx, by.business, (by.member, member), action).await?;
    db(tx.commit().await)?;
    Ok(code_of(secret, id, now))
}

/// SEC-048, BIZ-040: the wrong tries that count against `mailbox`'s backup codes at `now`:
/// those on every request in the business sent within [`CODE_LIFE`], replaced and removed ones too,
/// except the ones a member made before their own right code for it. So a new code never brings new
/// tries, a teammate's right code clears only the teammate's, and the count ends by itself
/// [`CODE_LIFE`] after the sends the tries were made on. Read under `team::lock_mailbox`.
async fn wrong_tries(
    tx: &mut PgConnection,
    (business, mailbox): (Uuid, Uuid),
    now: Timestamp,
) -> Result<i64, EmailCheckError> {
    let since = now
        .checked_sub(CODE_LIFE)
        .map_err(|_| EmailCheckError::Database)?;
    let q = sqlx::query_scalar!(
        "SELECT COALESCE(sum(b.tries), 0) AS \"tries!\" FROM businesses.backup_address b \
         WHERE b.business_id = $1 AND b.mailbox_id = $2 AND b.sent_at >= $3 \
         AND NOT EXISTS (SELECT 1 FROM businesses.backup_address v WHERE v.business_id = $1 \
         AND v.mailbox_id = $2 AND v.member_id = b.member_id AND v.verified_at >= b.sent_at)",
        business,
        mailbox,
        since.to_sqlx() as _
    );
    db(q.fetch_one(tx).await)
}

/// BIZ-040: counts one wrong or late try on the request `id` and commits it.
async fn count_try(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    id: Uuid,
) -> Result<bool, EmailCheckError> {
    let q = sqlx::query!(
        "UPDATE businesses.backup_address SET tries = tries + 1 WHERE id = $1",
        id
    );
    db(q.execute(&mut *tx).await)?;
    db(tx.commit().await)?;
    Ok(false)
}

/// BIZ-043: makes request `id` `member`'s verified backup, removing an earlier verified one.
async fn verify(
    tx: &mut PgConnection,
    (business, member, id): (Uuid, Uuid, Uuid),
    now: Timestamp,
) -> Result<(), EmailCheckError> {
    let q = sqlx::query!(
        "UPDATE businesses.backup_address SET removed_at = $3 WHERE business_id = $1 \
         AND member_id = $2 AND verified_at IS NOT NULL AND removed_at IS NULL",
        business,
        member,
        now.to_sqlx() as _
    );
    db(q.execute(&mut *tx).await)?;
    let q = sqlx::query!(
        "UPDATE businesses.backup_address SET verified_at = $2 WHERE id = $1",
        id,
        now.to_sqlx() as _
    );
    db(q.execute(&mut *tx).await).map(|_| ())
}

/// BIZ-043, BIZ-040: takes the code emailed to `member`'s newest backup request. Right, within
/// [`CODE_LIFE`] and [`CHECK_TRIES`] over all the mailbox's codes, while the member is
/// current: the backup is verified, an earlier verified one is removed, the change is audit-logged
/// and the main address told, in one transaction. Returns whether the code was taken. A right code
/// is refused, nothing written, when the mailbox has meanwhile become the main address of a
/// current member (checked again under
/// `team::lock_mailbox`, so a racing `add_member` waits).
///
/// # Errors
/// [`EmailCheckError::NotAllowed`] or `Database`.
pub async fn confirm_backup(
    conn: &mut PgConnection,
    secret: &SecretString,
    (business, member): (Uuid, Uuid),
    code: &str,
    now: Timestamp,
) -> Result<bool, EmailCheckError> {
    let mut tx = db(conn.begin().await)?;
    let q = sqlx::query!(
        "SELECT b.id, b.mailbox_id, b.requested_by, b.sent_at \
         FROM businesses.backup_address b \
         JOIN businesses.team_member m ON m.id = b.member_id AND m.removed_at IS NULL \
         WHERE b.business_id = $1 AND b.member_id = $2 AND b.verified_at IS NULL \
         AND b.removed_at IS NULL FOR UPDATE OF b",
        business,
        member
    );
    let Some(row) = db(q.fetch_optional(&mut *tx).await)? else {
        return Ok(false);
    };
    let sent = row.sent_at.to_jiff();
    db(lock_mailbox(&mut tx, business, row.mailbox_id).await)?;
    if wrong_tries(&mut tx, (business, row.mailbox_id), now).await? >= i64::from(CHECK_TRIES) {
        return Ok(false);
    }
    let live = now.duration_since(sent) <= CODE_LIFE;
    let want = code_of(secret, row.id, sent);
    if !(live && bool::from(want.as_bytes().ct_eq(code.as_bytes()))) {
        return count_try(tx, row.id).await;
    }
    if is_main_address(&mut tx, business, row.mailbox_id).await? {
        return Err(EmailCheckError::NotAllowed);
    }
    verify(&mut tx, (business, member, row.id), now).await?;
    let action = ("businesses.backup_changed", FIELD);
    log_notice_change(&mut tx, business, (row.requested_by, member), action).await?;
    tell_main(&mut tx, (business, member, row.id), now).await?;
    db(tx.commit().await)?;
    Ok(true)
}

/// BIZ-043, SEC-024, SEC-038: removes `member`'s backup (verified or pending); the main address is
/// told when a verified one went, and either is audit-logged. Returns whether a verified backup was
/// removed.
///
/// # Errors
/// As [`request_backup`].
pub async fn remove_backup(
    conn: &mut PgConnection,
    by: Acting,
    member: Uuid,
    now: Timestamp,
) -> Result<bool, EmailCheckError> {
    let held = checked_tx(conn, by, member, now).await;
    let mut tx = held?;
    let q = sqlx::query_scalar!(
        "UPDATE businesses.backup_address SET removed_at = $3 WHERE business_id = $1 \
         AND member_id = $2 AND removed_at IS NULL RETURNING verified_at IS NOT NULL AS \"v!\"",
        by.business,
        member,
        now.to_sqlx() as _
    );
    let gone = db(q.fetch_all(&mut *tx).await)?;
    let removed = gone.contains(&true);
    if !gone.is_empty() {
        let action = ("businesses.backup_removed", FIELD);
        log_notice_change(&mut tx, by.business, (by.member, member), action).await?;
    }
    if removed {
        tell_main(&mut tx, (by.business, member, member), now).await?;
    }
    db(tx.commit().await)?;
    Ok(removed)
}

/// One mailbox a notice goes to, with the team member it belongs to: the member's own main
/// address or their verified backup (BIZ-043, SEC-025). The composition binds a per-person action
/// link to the mailbox only through this pairing, never by list position (PICK-037).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoticeMailbox {
    /// The opaque email ID.
    pub mailbox: Uuid,
    /// The team member whose main or backup address it is.
    pub member: Uuid,
}

/// BIZ-043, SEC-024. For notices without a mapped purpose, check the
/// current team and verified backups in one snapshot. Every current member
/// holds at least one of the cards or billing roles, so each can receive
/// some non-account notice at a backup. For a known purpose always use
/// [`notice_addresses`] to apply that purpose's narrower rules.
///
/// # Errors
///
/// [`TeamError::Database`] if the read fails.
pub async fn member_or_backup(
    conn: &mut PgConnection,
    business: Uuid,
    mailbox: Uuid,
) -> Result<bool, TeamError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
             SELECT 1 FROM businesses.team_member m
             WHERE m.business_id = $1 AND m.removed_at IS NULL
               AND (m.mailbox_id = $2 OR EXISTS (
                 SELECT 1 FROM businesses.backup_address b
                 WHERE b.business_id = m.business_id AND b.member_id = m.id
                   AND b.mailbox_id = $2 AND b.verified_at IS NOT NULL
                   AND b.removed_at IS NULL
               ))
           ) AS "eligible!""#,
        business,
        mailbox,
    )
    .fetch_one(conn)
    .await
    .map_err(database_failure(TeamError::Database))
}

/// BIZ-043, PICK-037: each mailbox a notice of `purpose` goes to, paired with its member:
/// the owner plus every current member whose roles fit it, the owner first, each followed by that
/// person's verified backup except for account notices. Each mailbox is listed once, where it
/// first comes, with the member of that first place. [`notice_addresses`] is its projection.
///
/// # Errors
///
/// [`TeamError::Database`].
pub async fn notice_mailboxes(
    conn: &mut PgConnection,
    business: Uuid,
    purpose: NoticePurpose,
) -> Result<Vec<NoticeMailbox>, TeamError> {
    let main = crate::team::notice_addresses(conn, business, purpose).await?;
    let people = members(conn, business).await?;
    let ids: Vec<Uuid> = people.iter().map(|m| m.id).collect();
    let q = sqlx::query!(
        "SELECT member_id, mailbox_id FROM businesses.backup_address WHERE business_id = $1 \
         AND member_id = ANY($2) AND verified_at IS NOT NULL AND removed_at IS NULL",
        business,
        &ids
    );
    let backups = q
        .fetch_all(conn)
        .await
        .map_err(database_failure(TeamError::Database))?;
    Ok(pair_addresses(
        main,
        people.into_iter().map(|m| (m.mailbox, m.id)),
        backups.into_iter().map(|b| (b.member_id, b.mailbox_id)),
        purpose,
    ))
}

/// The opaque email IDs a notice of `purpose` goes to: the mailboxes of
/// [`notice_mailboxes`], in its order: the owner plus every current member whose roles fit it,
/// the owner first, each followed by that person's verified backup (BIZ-043) except for account
/// notices. The release (`PicksAndRelease`) therefore reaches a backup only for the owner or a
/// "Confirm and billing" member. Each mailbox is listed once, where it first comes
/// (BIZ-043). `quotes`, `picks` and `businesses` call it before enqueuing a notice.
///
/// # Errors
///
/// [`TeamError::Database`].
pub async fn notice_addresses(
    conn: &mut PgConnection,
    business: Uuid,
    purpose: NoticePurpose,
) -> Result<Vec<Uuid>, TeamError> {
    let pairs = notice_mailboxes(conn, business, purpose).await?;
    Ok(pairs.into_iter().map(|p| p.mailbox).collect())
}

/// SEC-038, BIZ-043: the write's own transaction holds the business row, then (that order,
/// [`hold_business`]) checks [`allowed`] again, holding the acting member's row until it commits,
/// so a removal or a lapsed code committed after [`checked`] is still refused (that refusal is not
/// logged: the first check passed); then false when `mailbox` is a current member's main address
/// ([`is_main_address`]).
async fn may_request(
    tx: &mut PgConnection,
    by: Acting,
    (member, mailbox): (Uuid, Uuid),
    now: Timestamp,
) -> Result<bool, EmailCheckError> {
    hold_business(tx, by.business).await?;
    allowed(tx, by, member, now).await?;
    // Self changes already hold the member. For another member,
    // follow team management's owner-then-member order. Take the lock in
    // a separate statement so the pending-row update sees the prior commit.
    if by.member != member {
        let q = sqlx::query!(
            "SELECT id FROM businesses.team_member \
             WHERE id = $1 AND business_id = $2 AND removed_at IS NULL FOR NO KEY UPDATE",
            member,
            by.business
        );
        db(q.fetch_optional(&mut *tx).await)?.ok_or(EmailCheckError::UnknownMember)?;
    }
    Ok(!is_main_address(tx, by.business, mailbox).await?)
}

/// SEC-038: begins the write's transaction with [`allowed`] checked in it, the acting member's row
/// locked until it commits, so a removal or a lapsed code cannot land between the check and
/// the write; a refusal is logged on `member` and committed alone, as [`checked`] does.
async fn checked_tx(
    conn: &mut PgConnection,
    by: Acting,
    member: Uuid,
    now: Timestamp,
) -> Result<Transaction<'_, Postgres>, EmailCheckError> {
    let mut tx = db(conn.begin().await)?;
    let Err(refused) = allowed(&mut tx, by, member, now).await else {
        return Ok(tx);
    };
    let who = (by.member, member);
    let action = ("businesses.backup_change_refused", FIELD);
    log_notice_change(&mut tx, by.business, who, action).await?;
    db(tx.commit().await)?;
    Err(refused)
}

/// Keep delivery order in the main list. Each member has at most one verified live backup.
fn pair_addresses(
    main: Vec<Uuid>,
    people: impl IntoIterator<Item = (Uuid, Uuid)>,
    backups: impl IntoIterator<Item = (Uuid, Uuid)>,
    purpose: NoticePurpose,
) -> Vec<NoticeMailbox> {
    use std::collections::{HashMap, HashSet};

    let mut owners = HashMap::new();
    for (mailbox, member) in people {
        owners.entry(mailbox).or_insert(member);
    }
    let verified: HashMap<_, _> = if purpose == NoticePurpose::Account {
        HashMap::new()
    } else {
        backups.into_iter().collect()
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for address in main {
        let Some(&member) = owners.get(&address) else {
            continue;
        };
        for mailbox in std::iter::once(address).chain(verified.get(&member).copied()) {
            if seen.insert(mailbox) {
                out.push(NoticeMailbox { mailbox, member });
            }
        }
    }
    out
}

/// A backup that is also a later main keeps its first owner. The later backup still follows.
#[test]
fn shared_addresses_keep_the_first_pair_and_delivery_order() {
    let [a, b, c, x, y, z, unknown] = [1, 2, 3, 4, 5, 6, 7].map(Uuid::from_u128);
    let pairs = |purpose| {
        pair_addresses(
            vec![a, unknown, a, b],
            [(a, x), (a, z), (b, y)],
            [(y, c), (x, b)],
            purpose,
        )
    };
    let at = |mailbox, member| NoticeMailbox { mailbox, member };
    assert_eq!(pairs(NoticePurpose::Cards), [at(a, x), at(b, x), at(c, y)]);
    assert_eq!(pairs(NoticePurpose::Account), [at(a, x), at(b, y)]);
}
