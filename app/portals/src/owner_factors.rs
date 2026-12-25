//! The owner's "Sign-in methods" page: listing, adding and removing passkeys and authenticator apps
//! (SEC-005, SEC-006, SEC-007, SEC-043, SEC-048, D-098, D-1917; Hermes L-0437).
//!
//! Recovery codes work only while [`MIN_OWNER_FACTORS`] methods are registered (SEC-007), so the
//! page says so below that number, and [`remove_owner_factor`] never goes below it. Every change
//! needs a second factor from the last 5 minutes. An authenticator app counts only once a code
//! from it was typed: [`start_owner_totp`] keeps the sealed secret in a one-use, 5-minute
//! `portals.owner_challenge` row and [`confirm_owner_totp`] registers it. Each add and each remove
//! writes an audit row, raises a High alert and ends every other owner session, in its own
//! transaction ([`factor_changed`]). No route makes recovery codes: the app role cannot insert one.

use askama::Template;
use jiff::Timestamp;
use laftly_core::api::arizona_time;
use laftly_ops::api::{NewAlert, Severity, raise_alert};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{Connection, PgConnection};

use crate::models as m;
use crate::owner_auth::{
    CHALLENGE_LIFE, MIN_OWNER_FACTORS, OwnerAction, OwnerAuth, OwnerAuthError, OwnerPrincipal, db,
    owner_entry, record, refuse, require_owner_step_up,
};
use crate::owner_recovery::may_start_adding;
use crate::owner_totp::{MadeTotp, make_totp, register_totp};
use crate::security::SecurityEventKind;

/// The page's path.
pub const OWNER_SECURITY_ROUTE: &str = "/owner/security";
/// The `POST` that answers a passkey registration challenge as JSON for `static/passkey_add.ts`.
pub const OWNER_ADD_PASSKEY_OPTIONS_ROUTE: &str = "/owner/security/passkey/options";
/// The `POST` that registers the passkey the browser made.
pub const OWNER_ADD_PASSKEY_ROUTE: &str = "/owner/security/passkey";
/// The `POST` that makes an authenticator key and shows it once.
pub const OWNER_ADD_TOTP_ROUTE: &str = "/owner/security/authenticator";
/// The `POST` that registers the authenticator once a code from it is typed.
pub const OWNER_CONFIRM_TOTP_ROUTE: &str = "/owner/security/authenticator/confirm";
/// The `POST` that removes a method.
pub const OWNER_REMOVE_FACTOR_ROUTE: &str = "/owner/security/remove";
/// The High alert of a method added; its audit action has the same name.
pub const OWNER_FACTOR_ADDED: &str = "portals.owner_factor_added";
/// The High alert of a method removed; its audit action has the same name.
pub const OWNER_FACTOR_REMOVED: &str = "portals.owner_factor_removed";
/// The High alert of a method added after a recovery-code sign-in; its audit action has the same
/// name (D-7680).
pub const OWNER_FACTOR_RECOVERED: &str = "portals.owner_factor_added_by_recovery";
const FACTOR_SUBJECT: &str = "portals.owner_factor";

/// Which way the owner's sign-in methods changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FactorChange {
    /// One was registered.
    Added,
    /// One was removed.
    Removed,
    /// One was registered by a recovery session and waits a day (D-7680).
    Recovered,
}

impl FactorChange {
    fn name(self) -> &'static str {
        match self {
            Self::Added => OWNER_FACTOR_ADDED,
            Self::Removed => OWNER_FACTOR_REMOVED,
            Self::Recovered => OWNER_FACTOR_RECOVERED,
        }
    }
}

/// What the page says about the last press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactorNote {
    /// A method was registered.
    Added,
    /// A method was removed.
    Removed,
    /// A recovery session registered a method that starts to work in a day (D-7680).
    Waiting,
    /// The second paper code was wrong or already used (D-7680).
    WrongRecoveryCode,
    /// The code did not match the new key, or the key was too old or already used.
    WrongCode,
    /// The browser's passkey answer was not usable.
    PasskeyFailed,
    /// Removing it would leave fewer than [`MIN_OWNER_FACTORS`].
    KeepTwo,
    /// The method to remove is not registered.
    Gone,
    /// This server holds no vault keys, so it cannot keep an authenticator's key.
    NoVault,
}

impl FactorNote {
    /// Whether the press changed nothing, so the page is a refusal (A11Y-030).
    #[must_use]
    pub fn refused(self) -> bool {
        !matches!(self, Self::Added | Self::Removed | Self::Waiting)
    }

    /// The control the error summary links to, and its words.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Added => ("methods", "Added."),
            Self::Removed => ("methods", "Removed."),
            Self::Waiting => (
                "methods",
                "Added. It does not work yet: the list below says when it starts.",
            ),
            Self::WrongRecoveryCode => (
                "methods",
                "That recovery code didn't work. Nothing was added. Use a code you haven't used yet.",
            ),
            Self::WrongCode => (
                "add-authenticator",
                "That code didn't match, so that key no longer works. Delete it from your app and press \"Add an authenticator app\" to get a new one.",
            ),
            Self::PasskeyFailed => (
                "add-passkey",
                "The passkey wasn't added. Press \"Add a passkey\" to try again.",
            ),
            Self::KeepTwo => (
                "add-passkey",
                "Add another sign-in method before removing this one. You must keep at least two.",
            ),
            Self::Gone => (
                "methods",
                "That sign-in method was already removed. Check the list below.",
            ),
            Self::NoVault => (
                "add-passkey",
                "An authenticator app can't be added right now, because the server is missing its vault keys. You can still add a passkey.",
            ),
        }
    }
}

/// A new authenticator key, shown once: the challenge row that holds it sealed, and the key.
#[derive(Debug)]
pub struct NewAuthenticator {
    challenge: Uuid,
    key: SecretString,
}

/// Every method's row: its ID, whether it is a passkey, and when it was added.
struct FactorRow {
    id: Uuid,
    passkey: bool,
    added: String,
    /// When it starts to work, while that is ahead (D-7680).
    waits_until: Option<String>,
}

#[derive(Template)]
#[template(path = "owner_security.html")]
struct SecurityView<'a> {
    csrf: &'a str,
    factors: Vec<FactorRow>,
    codes_left: i64,
    note: Option<FactorNote>,
    recovery: bool,
}

impl SecurityView<'_> {
    fn too_few(&self) -> bool {
        self.working() < MIN_OWNER_FACTORS
    }

    /// How many methods work now.
    fn working(&self) -> i64 {
        working(&self.factors)
    }

    /// The summary's target and words after a refusal.
    fn error(&self) -> Option<(&'static str, &'static str)> {
        self.note.filter(|n| n.refused()).map(FactorNote::words)
    }

    /// The line after a change made.
    fn done(&self) -> Option<&'static str> {
        self.note.filter(|n| !n.refused()).map(|n| n.words().1)
    }
}

#[derive(Template)]
#[template(path = "owner_new_authenticator.html")]
struct KeyView<'a> {
    csrf: &'a str,
    challenge: Uuid,
    key: String,
    recovery: bool,
}

/// Records one change of the owner's methods inside the caller's transaction: every other owner
/// session ends, as after a password change, and the change has one audit row and one High alert
/// naming the method's row (SEC-006, SEC-043, OPS-035).
pub(crate) async fn factor_changed(
    tx: &mut PgConnection,
    principal: &OwnerPrincipal,
    (change, factor): (FactorChange, Uuid),
) -> Result<(), OwnerAuthError> {
    db(m::end_other_owner_sessions(tx, principal.session()).await)?;
    let subject = (FACTOR_SUBJECT, factor);
    record(tx, owner_entry(principal.owner(), change.name(), subject)).await?;
    let alert = NewAlert {
        kind: change.name(),
        severity: Severity::High,
        subject: Some(subject),
    };
    db(raise_alert(tx, &alert).await).map(|_| ())
}

/// Makes a key for another authenticator app and keeps it, sealed, for 5 minutes and one use. It
/// is no sign-in method until [`confirm_owner_totp`] sees a code from it, so a press alone never
/// brings the recovery codes to life (SEC-007, L-0437).
///
/// # Errors
///
/// [`OwnerAuthError::NeedsFreshFactor`], [`OwnerAuthError::Vault`] with no vault keys, or a random
/// or database failure.
pub async fn start_owner_totp(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (auth, route): (&OwnerAuth, &str),
    now: Timestamp,
) -> Result<NewAuthenticator, OwnerAuthError> {
    may_start_adding(conn, principal, route, now).await?;
    let vault = auth.vault().ok_or(OwnerAuthError::Vault)?;
    db(m::sweep_challenges(conn, now).await)?;
    let (made, secret) = make_totp(conn, vault, principal.owner()).await?;
    let state = db(serde_json::to_value(&made))?;
    let challenge = db(m::insert_challenge(conn, "register", state, now + CHALLENGE_LIFE).await)?;
    let key = SecretString::from(totp_rs::Secret::from(secret).to_base32());
    Ok(NewAuthenticator { challenge, key })
}

/// Registers the authenticator [`start_owner_totp`] made, when `code` is its code at `now`. The key
/// is used up whatever the code.
///
/// # Errors
///
/// [`OwnerAuthError::NeedsFreshFactor`]; [`OwnerAuthError::Refused`] for a wrong code or a key that
/// is used, older than 5 minutes or not an authenticator's; [`OwnerAuthError::Vault`]; or a
/// database failure. Nothing is registered then.
pub async fn confirm_owner_totp(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (auth, challenge, code, route): (&OwnerAuth, Uuid, &str, &str),
    now: Timestamp,
) -> Result<(), OwnerAuthError> {
    require_owner_step_up(conn, principal, (OwnerAction::Settings, route), now).await?;
    let vault = auth.vault().ok_or(OwnerAuthError::Vault)?;
    let state = db(m::take_challenge(conn, challenge, "register", now).await)?;
    let made = made_totp(state).ok_or(OwnerAuthError::Refused)?;
    let mut tx = db(conn.begin().await)?;
    if !register_totp(
        &mut tx,
        principal.owner(),
        (vault, &made, code),
        (now, None),
    )
    .await?
    {
        return Err(OwnerAuthError::Refused);
    }
    factor_changed(&mut tx, principal, (FactorChange::Added, made.factor)).await?;
    db(tx.commit().await)
}

/// The authenticator a challenge's `state` holds, or `None` for none or another kind's.
pub(crate) fn made_totp(state: Option<serde_json::Value>) -> Option<MadeTotp> {
    serde_json::from_value(state?).ok()
}

/// Removes method `factor`, never below [`MIN_OWNER_FACTORS`]: a lost one is replaced first. One
/// that does not work yet counts for nothing, so it can always go (D-7680). The
/// owner's row is locked over the count, so two removes at once cannot both pass it.
///
/// # Errors
///
/// [`OwnerAuthError::NeedsFreshFactor`], or a database failure. The [`FactorNote`] says what
/// happened: `Removed`, `KeepTwo` (one `authz_denied` event, SEC-048) or `Gone`.
pub async fn remove_owner_factor(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (factor, route): (Uuid, &str),
    now: Timestamp,
) -> Result<FactorNote, OwnerAuthError> {
    require_owner_step_up(conn, principal, (OwnerAction::Settings, route), now).await?;
    let mut tx = db(conn.begin().await)?;
    db(lock_owner(&mut tx, principal.owner()).await)?;
    let factors = db(factor_rows(&mut tx, principal.owner(), now).await)?;
    let Some(row) = factors.iter().find(|f| f.id == factor) else {
        return Ok(FactorNote::Gone);
    };
    if row.waits_until.is_none() && working(&factors) <= MIN_OWNER_FACTORS {
        db(tx.rollback().await)?;
        let why = (
            SecurityEventKind::AuthzDenied,
            route,
            Some(principal.session()),
        );
        refuse(conn, why, OwnerAuthError::Refused, now).await?;
        return Ok(FactorNote::KeepTwo);
    }
    db(delete_factor(&mut tx, factor).await)?;
    factor_changed(&mut tx, principal, (FactorChange::Removed, factor)).await?;
    db(tx.commit().await)?;
    Ok(FactorNote::Removed)
}

/// Whether the owner has exactly one method, so the owner home warns him (SEC-007).
pub(crate) async fn only_one_factor(
    conn: &mut PgConnection,
    now: Timestamp,
) -> Result<bool, OwnerAuthError> {
    let Some((owner, _)) = db(m::owner_password(conn).await)? else {
        return Ok(false);
    };
    Ok(db(m::factor_count(conn, owner, now).await)? == 1)
}

/// The page for `principal`: every method by kind and date, never a secret or credential ID, how
/// many paper recovery codes are left, and what the last press did.
///
/// # Errors
///
/// [`OwnerAuthError::Database`], also when the page cannot render.
pub async fn owner_security_page(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (csrf, note): (&str, Option<FactorNote>),
    now: Timestamp,
) -> Result<String, OwnerAuthError> {
    let view = SecurityView {
        csrf,
        factors: db(factor_rows(conn, principal.owner(), now).await)?,
        codes_left: db(codes_left(conn, principal.owner()).await)?,
        note,
        recovery: principal.recovery_open(now),
    };
    db(view.render())
}

/// The page that shows `new`'s key, once, and takes the first code from it, with a second paper code
/// too for a `recovery` session (D-7680).
///
/// # Errors
///
/// [`OwnerAuthError::Database`] when the page cannot render.
pub fn new_authenticator_page(
    csrf: &str,
    new: &NewAuthenticator,
    recovery: bool,
) -> Result<String, OwnerAuthError> {
    let plain = new.key.expose_secret().as_bytes();
    let groups: Vec<String> = plain
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect();
    let view = KeyView {
        csrf,
        challenge: new.challenge,
        key: groups.join(" "),
        recovery,
    };
    db(view.render())
}

/// Locks the owner's row until the caller's transaction ends.
pub(crate) async fn lock_owner(tx: &mut PgConnection, owner: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT id FROM portals.owner WHERE id = $1 FOR UPDATE",
        owner
    )
    .fetch_optional(tx)
    .await
    .map(|_| ())
}

/// How many of `factors` work now.
fn working(factors: &[FactorRow]) -> i64 {
    let ready = factors.iter().filter(|f| f.waits_until.is_none());
    ready.count() as i64
}

/// The owner's methods, oldest first.
async fn factor_rows(
    conn: &mut PgConnection,
    owner: Uuid,
    now: Timestamp,
) -> Result<Vec<FactorRow>, sqlx::Error> {
    let rows = sqlx::query!(
        "SELECT id, kind = 'passkey' AS \"passkey!\", created_at, usable_from \
         FROM portals.owner_factor \
         WHERE owner_id = $1 ORDER BY created_at, id",
        owner
    )
    .fetch_all(conn)
    .await?;
    let row = rows.into_iter().map(|r| FactorRow {
        id: r.id,
        passkey: r.passkey,
        added: arizona_time(r.created_at.to_jiff())
            .strftime("%b %-d, %Y")
            .to_string(),
        waits_until: r
            .usable_from
            .map(|t| t.to_jiff())
            .filter(|t| *t > now)
            .map(|t| arizona_time(t).strftime("%b %-d at %-I:%M %P").to_string()),
    });
    Ok(row.collect())
}

/// How many of the owner's paper recovery codes are unused.
async fn codes_left(conn: &mut PgConnection, owner: Uuid) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM portals.owner_recovery_code \
         WHERE owner_id = $1 AND used_at IS NULL",
        owner
    )
    .fetch_one(conn)
    .await
}

async fn delete_factor(tx: &mut PgConnection, factor: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM portals.owner_factor WHERE id = $1", factor)
        .execute(tx)
        .await
        .map(|_| ())
}
