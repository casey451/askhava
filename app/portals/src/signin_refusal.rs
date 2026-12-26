//! Records a refused business sign-in link as a security event, with the reason.
//!
//! The person sees one answer for every reason. The log says which it was.
//! Requirements: SEC-004, SEC-048.

use jiff::Timestamp;
use sqlx::PgPool;
use sqlx::types::Uuid;

use crate::business_auth::SIGNIN_LINK_ROUTE;
use crate::security::{SecurityEvent, SecurityEventKind, store_security_event};

/// Why a link that is known was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reason {
    /// A check that used one of the link's `CODE_TRIES` and did not pass. Only these count toward
    /// that cap (SEC-004).
    WrongCode,
    /// Its tries were already spent, so nothing was checked.
    TriesUsedUp,
    /// No code had gone, so nothing was checked and no try was used.
    NoCodeSent,
}

impl Reason {
    /// The fixed phrase logged, never a value (PRIV-016).
    const fn words(self) -> &'static str {
        match self {
            Self::WrongCode => "wrong code",
            Self::TriesUsedUp => "tries used up",
            Self::NoCodeSent => "no code sent",
        }
    }
}

/// Records one `auth_failed` event on the link route, naming the link's row ID when known (an
/// opaque record ID, never the token) with its [`Reason`] on a log line of its own (the stored
/// event has no field for one); `false` when that failed (SEC-048).
pub(crate) async fn auth_failed(
    pool: &PgPool,
    named: Option<(Uuid, Reason)>,
    now: Timestamp,
) -> bool {
    if let Some((link, reason)) = named {
        tracing::warn!(%link, reason = reason.words(), "sign-in link refused");
    }
    let Ok(mut db) = pool.acquire().await else {
        return false;
    };
    let event = SecurityEvent {
        kind: SecurityEventKind::AuthFailed,
        route: SIGNIN_LINK_ROUTE,
        request_id: None,
        actor_ref: named.map(|(link, _)| link),
    };
    store_security_event(&mut db, &event, now).await.is_ok()
}
