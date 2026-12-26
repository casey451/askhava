//! The owner's "Change your password" page (SEC-005, SEC-006, SEC-043, SEC-048, D-7686).
//!
//! A change needs a second factor from the last 5 minutes and the current password. The checks on
//! the new password ([`new_password_problem`]) read only what was typed, so they come first and cost
//! no try; the caller counts a try under `admit_owner_step_up` before [`change_owner_password`]. A
//! change ends every other owner session, writes an audit row and raises a High alert in one
//! transaction. A forgotten password has no way back yet, and the page says so.

use askama::Template;
use jiff::Timestamp;
use laftly_ops::api::{NewAlert, Severity, raise_alert};
use secrecy::SecretString;
use sqlx::{Connection, PgConnection};

use crate::models as m;
use crate::owner_auth::{
    MIN_OWNER_PASSWORD_CHARS, OwnerAction, OwnerAuthError, OwnerPrincipal, PasswordProblem, db,
    hash_password, owner_entry, password_matches, password_problem, record, refuse,
    require_owner_step_up,
};
use crate::owner_factors::lock_owner;
use crate::security::SecurityEventKind;

/// The page and its `POST`.
pub const OWNER_PASSWORD_ROUTE: &str = "/owner/security/password";
/// The High alert of a changed password; its audit action has the same name.
pub const OWNER_PASSWORD_CHANGED: &str = "portals.owner_password_changed";

/// What the page says about the last press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordNote {
    /// The password was changed.
    Changed,
    /// The current password was wrong.
    WrongCurrent,
    /// The two new passwords differ.
    Mismatch,
    /// The new password breaks SEC-043's rules.
    Weak(PasswordProblem),
    /// The new password is the current one.
    Same,
}

impl PasswordNote {
    /// The field the error summary links to, and its words; `None` after a change.
    fn error(self) -> Option<(&'static str, &'static str)> {
        Some(match self {
            Self::Changed => return None,
            Self::WrongCurrent => (
                "current",
                "The current password is wrong. Nothing was changed.",
            ),
            Self::Mismatch => ("again", "The two new passwords don't match."),
            Self::Weak(PasswordProblem::TooShort) => (
                "new",
                "The new password is too short. Use at least 15 characters.",
            ),
            Self::Weak(PasswordProblem::Breached) => (
                "new",
                "That password is on a list of leaked passwords. Choose another.",
            ),
            Self::Same => ("new", "That is your current password. Choose a new one."),
        })
    }
}

#[derive(Template)]
#[template(path = "owner_password.html")]
struct PasswordView<'a> {
    csrf: &'a str,
    note: Option<PasswordNote>,
    recovery: bool,
    min_chars: usize,
}

impl PasswordView<'_> {
    fn error(&self) -> Option<(&'static str, &'static str)> {
        self.note.and_then(PasswordNote::error)
    }

    /// Whether the error is about `field`, for its `aria-invalid`.
    fn wrong(&self, field: &str) -> bool {
        self.error().is_some_and(|(at, _)| at == field)
    }
}

/// The page, saying `note`; a session a recovery code started gets the explanation and no form
/// (`recovery`, D-7680).
///
/// # Errors
///
/// When the page cannot render.
pub fn owner_password_page(
    csrf: &str,
    note: Option<PasswordNote>,
    recovery: bool,
) -> Result<String, askama::Error> {
    PasswordView {
        csrf,
        note,
        recovery,
        min_chars: MIN_OWNER_PASSWORD_CHARS,
    }
    .render()
}

/// What is wrong with `new` and its repeat before any stored value is read.
#[must_use]
pub fn new_password_problem(new: &str, again: &str) -> Option<PasswordNote> {
    if new != again {
        return Some(PasswordNote::Mismatch);
    }
    password_problem(new).map(PasswordNote::Weak)
}

/// Changes the owner password from `current` to `new` (SEC-043): needs a fresh second factor, then
/// [`password_problem`], then the right current password; stores the new argon2id hash and ends
/// every other owner session (this one stays) with an audit row and a High alert, in one
/// transaction. Of two changes at once the second is refused, since its current password is old.
///
/// # Errors
///
/// [`OwnerAuthError::NeedsFreshFactor`], [`OwnerAuthError::WeakPassword`],
/// [`OwnerAuthError::Refused`] for a wrong current password (one `auth_failed` event),
/// [`OwnerAuthError::SamePassword`], or a hash or database failure. Nothing is changed then.
pub async fn change_owner_password(
    conn: &mut PgConnection,
    principal: &OwnerPrincipal,
    (current, new, route): (&str, &str, &str),
    now: Timestamp,
) -> Result<(), OwnerAuthError> {
    require_owner_step_up(conn, principal, (OwnerAction::Settings, route), now).await?;
    if let Some(problem) = password_problem(new) {
        return Err(OwnerAuthError::WeakPassword(problem));
    }
    let stored = db(m::owner_password(conn).await)?.map(|(_, hash)| hash);
    let old = stored.clone().unwrap_or_default();
    let typed = SecretString::from(current);
    let hashed = run_change_hash(new, move |new| changed_hash((&typed, &old), new)).await;
    let mut tx = db(conn.begin().await)?;
    db(lock_owner(&mut tx, principal.owner()).await)?;
    let same_row = db(m::owner_password(&mut tx).await)?.map(|(_, hash)| hash) == stored;
    let hash = match hashed {
        Ok(hash) if same_row => hash,
        Ok(_) | Err(OwnerAuthError::Refused) => {
            db(tx.rollback().await)?;
            let why = (
                SecurityEventKind::AuthFailed,
                route,
                Some(principal.session()),
            );
            return Err(refuse(conn, why, OwnerAuthError::Refused, now).await?);
        }
        Err(error) => return Err(error),
    };
    db(m::set_owner_password(&mut tx, principal.owner(), &hash).await)?;
    db(m::end_other_owner_sessions(&mut tx, principal.session()).await)?;
    let subject = ("portals.owner", principal.owner());
    let entry = owner_entry(principal.owner(), OWNER_PASSWORD_CHANGED, subject);
    record(&mut tx, entry).await?;
    let alert = NewAlert {
        kind: OWNER_PASSWORD_CHANGED,
        severity: Severity::High,
        subject: Some(subject),
    };
    db(raise_alert(&mut tx, &alert).await)?;
    db(tx.commit().await)
}

/// The hash to store for `new` once `current` is proven against the stored hash.
fn changed_hash(
    (current, stored): (&SecretString, &str),
    new: &str,
) -> Result<String, OwnerAuthError> {
    use secrecy::ExposeSecret;
    let current = current.expose_secret();
    if !password_matches(current, stored) {
        return Err(OwnerAuthError::Refused);
    }
    if current == new {
        return Err(OwnerAuthError::SamePassword);
    }
    hash_password(new)
}

/// SEC-043, L-0441: bound password change work to one blocking task per process.
/// The task holds the permit even if the request stops awaiting it.
async fn run_change_hash(
    password: &str,
    hash: impl FnOnce(&str) -> Result<String, OwnerAuthError> + Send + 'static,
) -> Result<String, OwnerAuthError> {
    use secrecy::ExposeSecret;
    static SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
    let permit = SLOT.acquire().await.map_err(|_| OwnerAuthError::Hash)?;
    let password = SecretString::from(password);
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        hash(password.expose_secret())
    })
    .await
    .map_err(|_| OwnerAuthError::Hash)?
}

/// L-0441: a single-thread runtime can keep polling while the hash runs.
/// The fake computation waits for an unrelated async task to answer.
#[tokio::test(flavor = "current_thread")]
async fn password_change_keeps_the_runtime_responsive() {
    let runtime = std::thread::current().id();
    let (started, ready) = tokio::sync::oneshot::channel();
    let (reply, waiting) = std::sync::mpsc::channel();
    let responder = tokio::spawn(async move {
        ready.await.expect("hash started");
        reply.send(()).expect("hash waiting");
    });
    let result = run_change_hash("fake input", move |_| {
        assert_ne!(std::thread::current().id(), runtime);
        started.send(()).expect("responder");
        waiting
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("async task made progress");
        Ok("fake result".to_owned())
    })
    .await;
    responder.await.expect("response");
    assert_eq!(result.as_deref(), Ok("fake result"));
}
