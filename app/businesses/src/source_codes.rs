//! The registry of laftly.com link `g` codes (T977; BIZ-053, INT-047, D-457, D-6342, D-6751).
//!
//! Table `businesses.source_code` (migration 0228) holds one row per code: an opaque generated
//! identifier for a group, partner or flyer set, never a person's name or phone digits, with an
//! `active` flag (a code is retired by clearing it; the app role cannot delete rows). No code is
//! seeded. [`register_source_code`] is the only writer here and takes no text: the code is
//! generated in the database. [`resolve_source_code`] is the exact-match read `intake` (on the
//! chat session and again when the request is created) and `site` (before the page carries the
//! code) call: an active registered code comes back as stored, anything else (missing, unknown,
//! retired, reserved `web`/`text`, a contact-shaped or ill-formed value) comes back as `web`.
//! The raw value is never stored, returned or logged.

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

use crate::models::BusinessesError;

/// INT-047: the source recorded for a web chat with no registered code.
pub const WEB_SOURCE: &str = "web";

/// INT-047, BIZ-053, D-6342: whether `code` (already lower case) has the stored code's shape:
/// 1 to 32 letters, digits, `-` or `_`, starting with a letter or digit, not a reserved source
/// and with fewer than seven digits (a phone-shaped value is never looked up).
fn code_shaped(code: &str) -> bool {
    (1..=32).contains(&code.len())
        && code.starts_with(|c: char| c.is_ascii_alphanumeric())
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && code != WEB_SOURCE
        && code != "text"
        && code.chars().filter(char::is_ascii_digit).count() < 7
}

/// INT-047, BIZ-053, D-6342: the source to record for the link value `g`: the stored code when
/// its normalized form (trimmed, lower case) is an active registered code, else [`WEB_SOURCE`].
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn resolve_source_code(
    db: &mut PgConnection,
    g: Option<&str>,
) -> Result<String, BusinessesError> {
    let code = g.map(|g| g.trim().to_ascii_lowercase()).unwrap_or_default();
    if !code_shaped(&code) {
        return Ok(WEB_SOURCE.to_owned());
    }
    let stored = sqlx::query_scalar!(
        "SELECT code FROM businesses.source_code WHERE code = $1 AND active",
        code
    )
    .fetch_optional(db)
    .await
    .map_err(|_| BusinessesError::Database)?;
    Ok(stored.unwrap_or_else(|| WEB_SOURCE.to_owned()))
}

/// BIZ-053, D-6342: registers a new active code and returns it: `g-` and twelve consonants
/// generated in the database (no vowels, no digits, so never a name or phone digits). Callers
/// guard who may provision (T981's owner portal); nothing here accepts a chosen value.
///
/// # Errors
///
/// [`BusinessesError::Database`].
pub async fn register_source_code(
    db: &mut PgConnection,
    now: Timestamp,
) -> Result<String, BusinessesError> {
    sqlx::query_scalar!(
        "INSERT INTO businesses.source_code (code, created_at) \
         VALUES ('g-' || translate(substr(md5(gen_random_uuid()::text), 1, 12), \
                 '0123456789abcdef', 'bcdfghjkmnpqrstv'), $1) RETURNING code",
        now.to_sqlx() as _
    )
    .fetch_one(db)
    .await
    .map_err(|_| BusinessesError::Database)
}

#[cfg(test)]
mod tests {
    use super::code_shaped;

    #[test]
    fn shape_refuses_reserved_phone_and_ill_formed_values() {
        for bad in [
            "",
            "web",
            "text",
            "19285550121",
            "928-555-0121",
            "-x",
            "a b",
            "a@b",
        ] {
            assert!(!code_shaped(bad), "{bad}");
        }
        assert!(!code_shaped(&"a".repeat(33)));
        for good in ["flyer-7", "g-bcdfghjkmnpq", "ab_123456", &"a".repeat(32)] {
            assert!(code_shaped(good), "{good}");
        }
    }
}
