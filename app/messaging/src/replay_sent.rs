//! Matches texts of unknown outcome to Twilio's own log after a restore.
//!
//! `recovery` runs the replay but may not read the outbox or the vault. [`replay_window`] tells it
//! which numbers and times to list, and [`replay_match`] compares each listed text to our unsent
//! rows here, by recipient, sender, body digest and time. It answers row IDs only: no recipient's
//! number leaves this crate. [`mark_replayed_sent`] then marks a matched row as sent.
//! A text that fits a row but came from another number is for a person to check. Never count such a
//! row as unsent, or the homeowner could get the text twice. Nothing here sends.
//! Requirements: OPS-016, OPS-017.

use std::collections::{HashMap, HashSet, hash_map::Entry};
use std::sync::Arc;

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_ops::api::{Actor, AuditEntry, audit};
use laftly_privacy::api::{Field, Purpose, Reader, Vault, VaultError, read_contact};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::mode::Lines;

/// How far Twilio's clock may run behind the database's when a row was queued.
pub const CLOCK_SKEW: SignedDuration = SignedDuration::from_mins(5);
/// A redacted or dropped body matches only a send from [`CLOCK_SKEW`] before the row's claim (its
/// queue time when never claimed) to this long after it.
pub const NO_BODY_WINDOW: SignedDuration = SignedDuration::from_mins(10);
const UNSENT: [&str; 4] = ["queued", "sending", "unknown", "failed"];

/// One message from Twilio's sent log, as `recovery` listed it: its SID, `To`, `From`, body (none
/// or empty once redacted) and send time. `To` and the body are secrets, never logged (PRIV-016).
#[derive(Debug)]
pub struct ListedText {
    sid: String,
    to: SecretString,
    from: String,
    body: Option<SecretString>,
    sent_at: Timestamp,
}

impl ListedText {
    /// A listed message; `None` when `sid` is not a Twilio message SID (`SM` or `MM` and 32
    /// letters or digits), the form `messaging.outbox` stores.
    #[must_use]
    pub fn new(
        (sid, to, from): (&str, SecretString, &str),
        body: Option<SecretString>,
        sent_at: Timestamp,
    ) -> Option<Self> {
        let tail = sid.strip_prefix("SM").or_else(|| sid.strip_prefix("MM"))?;
        (tail.len() == 32 && tail.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| Self {
            sid: sid.to_owned(),
            to,
            from: from.to_owned(),
            body,
            sent_at,
        })
    }

    /// The message SID.
    #[must_use]
    pub fn sid(&self) -> &str {
        &self.sid
    }

    /// Highest numbered job in a sent template, if the provider still has its body.
    #[must_use]
    pub fn highest_job_number(&self) -> Option<i64> {
        highest_number(self.body.as_ref()?.expose_secret())
    }

    fn digest(&self) -> Option<[u8; 32]> {
        let body = self.body.as_ref().map(ExposeSecret::expose_secret);
        body.filter(|b| !b.is_empty()).map(sha256)
    }
}

// Match the English and Spanish job labels, never bare numbers or LINK codes.
fn highest_number(body: &str) -> Option<i64> {
    let mut highest = None;
    let mut expect_number = false;
    let mut list = false;
    for word in body.split_whitespace() {
        if expect_number {
            let digits = word.trim_end_matches([',', '.', ':', '?', '!']);
            if let Ok(n) = digits.parse::<i64>()
                && (1001..i64::MAX).contains(&n)
                && digits.bytes().all(|b| b.is_ascii_digit())
            {
                highest = highest.max(Some(n));
                expect_number = list && word.ends_with(',');
                continue;
            }
        }
        if list && matches!(word, "and" | "y") {
            expect_number = true;
            continue;
        }
        list = matches!(word, "Requests" | "requests" | "solicitudes");
        expect_number = list
            || matches!(
                word,
                "Request"
                    | "request"
                    | "Job"
                    | "job"
                    | "Trabajo"
                    | "trabajo"
                    | "solicitud"
                    | "CLOSE"
                    | "CERRAR"
                    | "LIST"
                    | "LISTA"
            );
    }
    highest
}

#[test]
fn only_labelled_job_numbers_count() {
    assert_eq!(highest_number("LINK 987654. Call 928-555-0112."), None);
    assert_eq!(
        highest_number("Requests 1098, 2010 and 3012. Code 555555"),
        Some(3012)
    );
    assert_eq!(highest_number("Trabajo 1042: LISTA 1080."), Some(1080));
}

/// What [`mark_replayed_sent`] did (OPS-017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaySent {
    /// The row is now `sent` with the listed SID, its body cleared.
    Marked,
    /// The row was already `sent`; nothing changed.
    AlreadySent,
    /// Nothing changed, for the reason given.
    Refused(ReplayRefusal),
}

/// Why [`mark_replayed_sent`] changed nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayRefusal {
    /// No such outbox row.
    NotFound,
    /// The row is `blocked` or `expired`: it must never count as sent.
    Closed,
    /// The SID is already stored on another outbox row.
    SidTaken,
    /// An earlier replay requires an operator decision.
    Held,
    /// The listed `To` is not the row's recipient, or the recipient cannot be read.
    WrongRecipient,
    /// The listed `From` is not one of Laftly's sending numbers.
    WrongSender,
}

/// [`replay_match`]'s answer for one unsent row; it names no number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplayMatch {
    /// Exactly one listed message is this row's: its SID.
    Matched(String),
    /// More than one could be, one could be but for its sending number, no sending number is set,
    /// or the recipient cannot be read: listed for the owner. Nothing holds the row yet: the
    /// ordinary sender takes a `queued` one once the restore's pause ends.
    Ambiguous,
    /// No listed message is this row's, whatever number it came from.
    Unmatched,
}

/// The rows not yet `sent`: the sending numbers now set and the span to list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayWindow {
    /// Laftly's configured sending numbers (no recipient); with none every row is
    /// [`ReplayMatch::Ambiguous`], so there is nothing to list.
    pub numbers: Vec<String>,
    /// The earliest queue time, less [`CLOCK_SKEW`].
    pub earliest: Timestamp,
    /// The latest queue or claim time; `recovery` lists from `earliest` through its own run time.
    pub latest: Timestamp,
}

/// The replay helpers' one error; it carries no value.
#[derive(Debug, thiserror::Error)]
pub enum ReplayError {
    /// The database (or the vault's audit write) failed; nothing was changed.
    #[error("replay database call failed")]
    Database,
}

fn sha256(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

#[track_caller]
fn db<T>(r: Result<T, sqlx::Error>) -> Result<T, ReplayError> {
    r.map_err(laftly_core::api::database_failure(ReplayError::Database))
}

fn numbers(lines: &Lines) -> Vec<String> {
    [&lines.homeowner.number, &lines.business.number]
        .into_iter()
        .flatten()
        .map(|n| n.as_str().to_owned())
        .collect()
}

/// OPS-017: the span and sending numbers of the unsent rows; `None` when there are none.
///
/// # Errors
/// [`ReplayError::Database`].
pub async fn replay_window(
    conn: &mut PgConnection,
    lines: &Lines,
) -> Result<Option<ReplayWindow>, ReplayError> {
    let row = db(sqlx::query!(
        "SELECT min(created_at) AS earliest, max(coalesce(sending_since, created_at)) AS latest \
         FROM messaging.outbox WHERE status = ANY($1)",
        &UNSENT.map(str::to_owned)[..]
    )
    .fetch_one(conn)
    .await)?;
    Ok(row.earliest.zip(row.latest).map(|(e, l)| ReplayWindow {
        numbers: numbers(lines),
        earliest: e
            .to_jiff()
            .saturating_sub(CLOCK_SKEW)
            .unwrap_or(e.to_jiff()),
        latest: l.to_jiff(),
    }))
}

/// A homeowner row's recipient phone, read as the sender reads it; `None` for a
/// business row or a contact whose phone can never be read.
async fn recipient_phone(
    conn: &mut PgConnection,
    vault: &Vault,
    (kind, recipient): (&str, Uuid),
) -> Result<Option<SecretString>, ReplayError> {
    if kind != "homeowner" {
        return Ok(None);
    }
    let grant = (Reader::Messaging, Purpose::Send);
    match read_contact(conn, vault, grant, recipient, &[Field::Phone]).await {
        Ok(contact) => Ok(contact.phone),
        Err(VaultError::NotFound | VaultError::BadPhone | VaultError::Sealed) => Ok(None),
        Err(_) => Err(ReplayError::Database),
    }
}

/// One unsent row as [`replay_match`] weighs it.
struct Unsent {
    held: bool,
    id: Uuid,
    phone: Option<Arc<SecretString>>,
    digest: Option<[u8; 32]>,
    queued: Timestamp,
    claimed: Timestamp,
}

impl Unsent {
    /// Whether `m` could be this row's text, whatever number it came from.
    fn fits(&self, m: &ListedText) -> bool {
        let to = self.phone.as_deref().map(ExposeSecret::expose_secret);
        let after = self
            .queued
            .saturating_sub(CLOCK_SKEW)
            .unwrap_or(self.queued);
        let open = self
            .claimed
            .saturating_sub(CLOCK_SKEW)
            .unwrap_or(self.claimed);
        let close = self
            .claimed
            .saturating_add(NO_BODY_WINDOW)
            .unwrap_or(self.claimed);
        let body = match (self.digest, m.digest()) {
            (Some(ours), Some(theirs)) => ours == theirs,
            _ => open <= m.sent_at && m.sent_at <= close,
        };
        to == Some(m.to.expose_secret()) && m.sent_at >= after && body
    }
}

/// OPS-017: each unsent row's match among `listed`, every message the
/// account sent, by row ID. A message whose SID an outbox row already holds matches nothing; a
/// message that fits more than one row makes each of them ambiguous, and so is a row that only a
/// message from a number not in `lines` fits, and every row when `lines` has no number. No number
/// is returned or logged.
///
/// # Errors
/// [`ReplayError::Database`].
pub async fn replay_match(
    conn: &mut PgConnection,
    (vault, lines): (&Vault, &Lines),
    listed: &[ListedText],
) -> Result<Vec<(Uuid, ReplayMatch)>, ReplayError> {
    let sids: Vec<String> = listed.iter().map(|m| m.sid.clone()).collect();
    let taken = db(sqlx::query_scalar!(
        r#"SELECT provider_sid AS "sid!" FROM messaging.outbox WHERE provider_sid = ANY($1)"#,
        &sids[..]
    )
    .fetch_all(&mut *conn)
    .await)?;
    let taken: HashSet<String> = taken.into_iter().collect();
    let from = numbers(lines);
    let (open, other): (Vec<&ListedText>, Vec<&ListedText>) = listed
        .iter()
        .filter(|m| !taken.contains(&m.sid))
        .partition(|m| from.contains(&m.from));
    let mut answers = Vec::new();
    let mut counts = HashMap::<&str, usize>::new();
    let mut after = None;
    loop {
        let page = unsent_page(conn, vault, after).await?;
        let Some(last) = page.last() else { break };
        after = Some((last.queued, last.id));
        for row in page {
            let mut candidate = None;
            let mut multiple = false;
            // Count even the candidates of an ambiguous row. They cannot
            // safely be given to another row on an earlier or later page.
            for m in open.iter().filter(|m| row.fits(m)) {
                *counts.entry(m.sid.as_str()).or_default() += 1;
                multiple |= candidate.replace(m.sid.as_str()).is_some();
            }
            let answer = match candidate {
                _ if row.held || row.phone.is_none() || from.is_empty() || multiple => {
                    ReplayMatch::Ambiguous
                }
                Some(sid) => ReplayMatch::Matched(sid.to_owned()),
                None if other.iter().any(|m| row.fits(m)) => ReplayMatch::Ambiguous,
                None => ReplayMatch::Unmatched,
            };
            answers.push((row.id, answer));
        }
    }
    for (_, answer) in &mut answers {
        if let ReplayMatch::Matched(sid) = answer
            && counts.get(sid.as_str()) != Some(&1)
        {
            *answer = ReplayMatch::Ambiguous;
        }
    }
    Ok(answers)
}

/// Keep at most one page of message bodies. Only the answers and SID counts
/// survive the page, so a phone is opened and audited once per homeowner on it.
async fn unsent_page(
    conn: &mut PgConnection,
    vault: &Vault,
    after: Option<(Timestamp, Uuid)>,
) -> Result<Vec<Unsent>, ReplayError> {
    let rows = db(sqlx::query!(
        "SELECT id, recipient_kind, recipient_id, body, created_at, sending_since, recovery_hold \
         FROM messaging.outbox WHERE status = ANY($1) \
         AND ($2::timestamptz IS NULL OR (created_at, id) > ($2, $3::uuid)) \
         ORDER BY created_at, id LIMIT 64",
        &UNSENT.map(str::to_owned)[..],
        after.map(|(at, _)| at.to_sqlx()) as _,
        after.map(|(_, id)| id)
    )
    .fetch_all(&mut *conn)
    .await)?;
    let mut phones: HashMap<_, Option<Arc<SecretString>>> = HashMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let queued = r.created_at.to_jiff();
        let key = (r.recipient_kind, r.recipient_id);
        let phone = match phones.entry(key) {
            Entry::Occupied(entry) => entry.get().clone(),
            Entry::Vacant(entry) => {
                let (kind, id) = entry.key();
                let phone = recipient_phone(conn, vault, (kind, *id))
                    .await?
                    .map(Arc::new);
                entry.insert(phone).clone()
            }
        };
        out.push(Unsent {
            held: r.recovery_hold,
            id: r.id,
            phone,
            digest: r.body.as_deref().map(sha256),
            queued,
            claimed: r.sending_since.map_or(queued, |t| t.to_jiff()),
        });
    }
    Ok(out)
}

/// Marks outbox row `row` sent with `listed`'s SID at `sent_at`, its body cleared, under the row's
/// lock, once, with one `ops` audit row of IDs only; it sends nothing. Only a `queued`, `sending`,
/// `unknown` or `failed` row moves; a sent row answers [`ReplaySent::AlreadySent`]. Refused: a
/// `blocked` or `expired` row, a SID another row holds, a `To` that is not the row's recipient
/// (read through `privacy::api` as the sender reads it), a `From` that is not a sending number of
/// `lines`. Only `recovery`'s replay may call it (OPS-017).
///
/// # Errors
/// [`ReplayError::Database`]; nothing was changed.
pub async fn mark_replayed_sent(
    conn: &mut PgConnection,
    (vault, lines): (&Vault, &Lines),
    row: Uuid,
    listed: &ListedText,
    sent_at: Timestamp,
) -> Result<ReplaySent, ReplayError> {
    let found = db(sqlx::query!(
        "SELECT recipient_kind, recipient_id, status FROM messaging.outbox WHERE id = $1",
        row
    )
    .fetch_optional(&mut *conn)
    .await)?;
    let Some(found) = found else {
        return Ok(ReplaySent::Refused(ReplayRefusal::NotFound));
    };
    if let Err(done) = unsent(&found.status) {
        return Ok(done);
    }
    if !numbers(lines).contains(&listed.from) {
        return Ok(ReplaySent::Refused(ReplayRefusal::WrongSender));
    }
    let phone = recipient_phone(conn, vault, (&found.recipient_kind, found.recipient_id)).await?;
    if phone.as_ref().map(ExposeSecret::expose_secret) != Some(listed.to.expose_secret()) {
        return Ok(ReplaySent::Refused(ReplayRefusal::WrongRecipient));
    }
    mark_locked(conn, row, &listed.sid, sent_at).await
}

/// An unsent row's status, or the answer for a row whose status already decides it: sent, or
/// never to count as sent. The stored text is parsed here, at the edge, and never kept as text (SEC-031).
fn unsent(stored: &str) -> Result<&'static str, ReplaySent> {
    match UNSENT.into_iter().find(|s| *s == stored) {
        Some(s) => Ok(s),
        None if stored == "sent" => Err(ReplaySent::AlreadySent),
        None => Err(ReplaySent::Refused(ReplayRefusal::Closed)),
    }
}

/// The locked half of [`mark_replayed_sent`]: the SID's advisory lock, then the row's, the checks
/// again, the update and its audit row in one transaction.
async fn mark_locked(
    conn: &mut PgConnection,
    row: Uuid,
    sid: &str,
    sent_at: Timestamp,
) -> Result<ReplaySent, ReplayError> {
    let mut tx = db(conn.begin().await)?;
    db(sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 481))",
        sid
    )
    .execute(&mut *tx)
    .await)?;
    let locked = db(sqlx::query!(
        "SELECT status, recovery_hold FROM messaging.outbox WHERE id = $1 FOR UPDATE",
        row
    )
    .fetch_one(&mut *tx)
    .await)?;
    if locked.recovery_hold {
        return Ok(ReplaySent::Refused(ReplayRefusal::Held));
    }
    let from = match unsent(&locked.status) {
        Ok(from) => from,
        Err(done) => return Ok(done),
    };
    let taken = db(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM messaging.outbox WHERE provider_sid = $1) AS "taken!""#,
        sid
    )
    .fetch_one(&mut *tx)
    .await)?;
    if taken {
        return Ok(ReplaySent::Refused(ReplayRefusal::SidTaken));
    }
    db(sqlx::query!(
        "UPDATE messaging.outbox SET status = 'sent', provider_sid = $2, sent_at = $3, body = NULL \
         WHERE id = $1",
        row,
        sid,
        sent_at.to_sqlx() as _
    )
    .execute(&mut *tx)
    .await)?;
    let entry = AuditEntry::status_change(Actor::System, ("messaging.outbox", row), from, "sent");
    audit(&mut tx, &entry)
        .await
        .map_err(|_| ReplayError::Database)?;
    crate::handlers::catch_up(&mut tx, row, sid, sent_at).await;
    db(tx.commit().await)?;
    Ok(ReplaySent::Marked)
}

/// Keep a doubtful send off every sender until an operator checks the carrier log.
/// Repeating replay does not duplicate the audit entry or move a terminal row.
///
/// # Errors
/// [`ReplayError::Database`] if the change and its audit cannot commit together.
pub async fn hold_for_recovery(conn: &mut PgConnection, row: Uuid) -> Result<(), ReplayError> {
    set_hold(conn, row, Actor::System, true).await
}

/// Release a hold only after the owner has confirmed the message was not sent.
/// This never queues a message or changes consent, timing or delivery status.
///
/// # Errors
/// [`ReplayError::Database`] if the change and its audit cannot commit together.
pub async fn confirm_not_sent(
    conn: &mut PgConnection,
    row: Uuid,
    owner: Uuid,
) -> Result<(), ReplayError> {
    set_hold(conn, row, Actor::Owner(owner), false).await
}

async fn set_hold(
    conn: &mut PgConnection,
    row: Uuid,
    actor: Actor,
    held: bool,
) -> Result<(), ReplayError> {
    let mut tx = db(conn.begin().await)?;
    let changed = db(sqlx::query!(
        "UPDATE messaging.outbox SET recovery_hold = $2 WHERE id = $1 AND recovery_hold <> $2 AND status = ANY($3)",
        row, held, &UNSENT.map(str::to_owned)[..]
    ).execute(&mut *tx).await)?;
    if changed.rows_affected() == 1 {
        let (before, after) = if held {
            ("clear", "held")
        } else {
            ("held", "clear")
        };
        let entry =
            AuditEntry::status_change(actor, ("messaging.recovery_hold", row), before, after);
        audit(&mut tx, &entry)
            .await
            .map_err(|_| ReplayError::Database)?;
    }
    db(tx.commit().await)
}

/// OPS-017. A later sender must skip held rows even when they would fill the page.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn held_messages_do_not_consume_sender_slots(pool: sqlx::PgPool) {
    use crate::api::{NewText, Relation, enqueue};
    use crate::models::{claim, due};
    let mut conn = pool.acquire().await.expect("connection");
    let key = SecretString::from("fake-sender-key-for-recovery".to_owned());
    let mut ids = Vec::new();
    for n in [1, 2] {
        let text = NewText {
            template_id: "first_quote",
            recipient: Uuid::from_u128(n),
            relation: Relation::OpenRequest,
            body: "Fake recovery message",
            subject: &[Uuid::from_u128(3)],
        };
        ids.push(enqueue(&mut conn, &key, &text).await.expect("queue").0);
    }
    let row = ids[0];
    for _ in 0..2 {
        hold_for_recovery(&mut conn, row).await.expect("hold");
    }
    let now = Timestamp::now() + SignedDuration::from_hours(24);
    let rows = due(&mut conn, now, (1, true)).await.expect("due");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, ids[1]);
    assert!(
        claim(&mut conn, row, "homeowner", Some(now))
            .await
            .expect("held")
            .is_none()
    );
    confirm_not_sent(&mut conn, row, Uuid::from_u128(4))
        .await
        .expect("owner release");
    assert!(
        claim(&mut conn, row, "homeowner", Some(now))
            .await
            .expect("released")
            .is_some()
    );
}
