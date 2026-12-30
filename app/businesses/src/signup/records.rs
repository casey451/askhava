//! Checks prior contacts and resumes sign-up when a license record arrives.
//! Requirements: BIZ-026, BIZ-046, PRIV-001.

use super::*;

/// The kind of record contact a code would go to (BIZ-026).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    /// A record phone that gets texts.
    Mobile,
    /// A record phone that is a landline: never called (BIZ-046).
    Landline,
    /// The record email.
    Email,
    /// The record mailing address.
    MailingAddress,
}

impl ContactKind {
    /// The words the screen uses for the kind.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Mobile => "mobile phone",
            Self::Landline => "landline",
            Self::Email => "email",
            Self::MailingAddress => "mailing address",
        }
    }
}

/// A record contact as sign-up shows it before any code (BIZ-026): its kind and a masked value.
/// It holds no full contact: a phone shows its last 4 digits, an email its first letter and
/// domain, an address its town and ZIP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskedContact {
    pub(super) kind: ContactKind,
    pub(super) shown: String,
}

impl MaskedContact {
    /// BIZ-026: the record contact the chain's `step` sends to; `place` is the record address's
    /// town and ZIP. `None` when the record has no contact for the step.
    #[must_use]
    pub fn for_step(record: &RecordContacts, step: Step, place: (&str, &str)) -> Option<Self> {
        match step {
            Step::Text => record.texting_phone.as_ref().map(|p| Self::phone(p, false)),
            Step::Email => record.email.as_ref().map(Self::email),
            Step::Letter => record.has_address.then(|| Self {
                kind: ContactKind::MailingAddress,
                shown: format!("{} {}", place.0, place.1),
            }),
        }
    }

    /// BIZ-026, BIZ-046: a record phone, masked; `landline` marks one that is never texted or called.
    #[must_use]
    pub fn phone(value: &SecretString, landline: bool) -> Self {
        let digits: Vec<char> = value
            .expose_secret()
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        let last: String = digits[digits.len().saturating_sub(4)..].iter().collect();
        let kind = if landline {
            ContactKind::Landline
        } else {
            ContactKind::Mobile
        };
        Self {
            kind,
            shown: format!("(•••) •••-{last}"),
        }
    }

    pub(super) fn email(value: &SecretString) -> Self {
        let v = value.expose_secret();
        let shown = match (v.chars().next(), v.rsplit_once('@')) {
            (Some(first), Some((_, domain))) => format!("{first}•••@{domain}"),
            _ => "•••".to_owned(),
        };
        Self {
            kind: ContactKind::Email,
            shown,
        }
    }

    /// The contact's kind.
    #[must_use]
    pub const fn kind(&self) -> ContactKind {
        self.kind
    }

    /// The masked value.
    #[must_use]
    pub fn shown(&self) -> &str {
        &self.shown
    }

    /// BIZ-026: the line shown before a code; a landline is never called, so its line
    /// points to the email or letter step instead.
    #[must_use]
    pub fn line(&self) -> String {
        match self.kind {
            ContactKind::Landline => format!(
                "The phone on your record, {}, is a landline, so we can't text it, and we never \
call. Your code goes to the email on your record, or by letter if there's no email.",
                self.shown
            ),
            ContactKind::MailingAddress => format!(
                "We'll mail a letter with your 6-digit code to the address on your record in {}.",
                self.shown
            ),
            ContactKind::Mobile => format!(
                "We'll text your 6-digit code to the mobile phone on your ROC or city license \
record: {}.",
                self.shown
            ),
            ContactKind::Email => format!(
                "We'll email your 6-digit code to the address on your ROC or city license record: \
{}.",
                self.shown
            ),
        }
    }
}

/// BIZ-026: the "That number is old" and "Stop, I'll fix my record first" explanation,
/// with the typical delay (a setting) before the daily list shows a change.
#[must_use]
pub fn fix_record_lines(delay_days: u32) -> [String; 3] {
    [
        "To change it, update your contact details with the Arizona Registrar of Contractors \
(ROC). If you only have a city business license, update it with the city."
            .to_owned(),
        format!("Changes usually reach us about {delay_days} days after you make them."),
        "Once we see the change, we'll email you a link to finish. Your code will go to your new \
number or email."
            .to_owned(),
    ]
}

/// The record contacts a daily list shows, with the record's mailing address, so a change to any
/// of the three is seen (BIZ-026). `address` is the full record address as `licensing` reads it.
#[derive(Debug, Clone, Copy)]
pub struct RecordSeen<'a> {
    /// The texting phone and email from the record.
    pub contacts: &'a RecordContacts,
    /// The record's mailing address, if any.
    pub address: Option<&'a SecretString>,
}

/// The keyed digests of the record's phone, email and address, in chain order, so a change is
/// seen with no contact stored (PRIV-001). A missing contact digests as empty.
pub(super) fn contact_keys(
    secret: &SecretString,
    business: Uuid,
    seen: RecordSeen<'_>,
) -> [String; 3] {
    let c = seen.contacts;
    let id = business.to_string();
    let values = [
        ("phone", c.texting_phone.as_ref()),
        ("email", c.email.as_ref()),
        ("address", seen.address),
    ];
    values.map(|(kind, value)| {
        let value = value.map(ExposeSecret::expose_secret).unwrap_or_default();
        let parts = [
            secret.expose_secret(),
            "businesses.record_contacts",
            &id,
            kind,
            value,
        ];
        let mut hash = Sha256::new();
        for part in parts {
            hash.update((part.len() as u64).to_be_bytes());
            hash.update(part.as_bytes());
        }
        hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
    })
}

/// BIZ-026: "That number is old": saves the sign-up as waiting on its record, keyed to the
/// record contacts it said were old. Only a sign-up whose code is not yet done waits.
///
/// # Errors
/// [`BusinessesError::Refused`] for no such waiting sign-up; [`BusinessesError::Database`].
pub async fn number_is_old(
    conn: &mut PgConnection,
    secret: &SecretString,
    (business, seen): (Uuid, RecordSeen<'_>),
    now: Timestamp,
) -> Result<(), BusinessesError> {
    let [phone, email, address] = contact_keys(secret, business, seen);
    let q = sqlx::query!(
        "UPDATE businesses.signup SET waiting_on_record_since = $2, old_text_key = $3, \
         old_mail_key = $4, old_letter_key = $5 WHERE business_id = $1 AND NOT code_done",
        business,
        jiff_sqlx::ToSqlx::to_sqlx(now) as _,
        phone,
        email,
        address
    );
    let done = db(q.execute(conn).await)?;
    if done.rows_affected() == 1 {
        Ok(())
    } else {
        Err(BusinessesError::Refused)
    }
}

/// BIZ-026: the first chain step whose record contact is present and differs from the one
/// the business said was old, or `None` when no present contact changed.
pub(super) fn first_changed(
    seen: RecordSeen<'_>,
    old: &[String; 3],
    new: &[String; 3],
) -> Option<Step> {
    let present = [
        (Step::Text, seen.contacts.texting_phone.is_some()),
        (Step::Email, seen.contacts.email.is_some()),
        (Step::Letter, seen.address.is_some()),
    ];
    present
        .into_iter()
        .zip(old.iter().zip(new))
        .find(|((_, there), (o, n))| *there && o != n)
        .map(|((step, _), _)| step)
}

/// Used only by tests: `record_resume` does this in production, through [`resume_wait`]. Run for a
/// waiting sign-up when a daily list is read (BIZ-026). When a present record contact differs from
/// the one it said was old, the wait ends and the identity chain restarts at the first changed
/// contact (an email-only change resumes at the email step, an address-only change at the letter),
/// so the next `send_code` goes to the new record contact, never to the old one or a typed one; the
/// caller then sends [`RECORD_UPDATED_TEMPLATE`]. Returns whether it resumed.
///
/// # Errors
/// [`BusinessesError::Database`].
pub async fn resume_on_new_record(
    conn: &mut PgConnection,
    secret: &SecretString,
    (business, seen): (Uuid, RecordSeen<'_>),
) -> Result<bool, BusinessesError> {
    let Some(wait) = record_wait(conn, business).await? else {
        return Ok(false);
    };
    resume_wait(conn, secret, &wait, seen).await
}

/// BIZ-026: snapshot the wait before looking up the record. The three contact
/// keys and the start time stay in memory until the guarded restart.
/// No transaction or row lock spans the external lookup.
pub(crate) async fn record_wait(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<Option<RecordWait>, BusinessesError> {
    let q = sqlx::query!(
        r#"SELECT old_text_key AS "p!", old_mail_key AS "e!", old_letter_key AS "a!",
           waiting_on_record_since AS "since!: jiff_sqlx::Timestamp"
           FROM businesses.signup WHERE business_id = $1
             AND waiting_on_record_since IS NOT NULL AND NOT code_done"#,
        business
    );
    let row = db(q.fetch_optional(conn).await)?;
    Ok(row.map(|row| RecordWait {
        business,
        since: row.since,
        keys: [row.p, row.e, row.a],
    }))
}

/// BIZ-026: whether the sign-up is waiting on its record.
///
/// # Errors
/// [`BusinessesError::Database`].
pub async fn waiting_on_record(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<bool, BusinessesError> {
    let q = sqlx::query_scalar!(
        "SELECT waiting_on_record_since IS NOT NULL AS \"w!\" FROM businesses.signup \
         WHERE business_id = $1",
        business
    );
    Ok(db(q.fetch_optional(conn).await)?.unwrap_or(false))
}
