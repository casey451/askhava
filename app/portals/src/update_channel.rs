//! The homeowner's choice of updates by text, by email or by both, on the quote page.
//!
//! Texts are the default. Links go to a new address before it is confirmed, so a mistyped one may
//! hand them to a stranger.
//! Never break: replacing the address therefore replaces every link of theirs in the same
//! transaction, and `moved_link` takes their own browser to the new one. The update address is
//! never the one that pick codes go to.
//! Requirements: TXT-018, CON-035, PICK-029, PRIV-001, A11Y-030, SEC-026, SEC-037, SEC-042.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum_extra::extract::cookie::CookieJar;
use laftly_core::api::{IdSecret, LinkKind, LinkToken, link_token};
use laftly_intake::api::{job_homeowner, lock_homeowner_of, replace_quote_links};
use laftly_messaging::api::{UpdateChannel, set_update_channel, update_channel};
use laftly_privacy::api::{
    UpdateAddress, UpdateStatus, Vault, confirm_update_address, replaces_update_address,
    store_update_address, update_status,
};
use sqlx::types::Uuid;
use sqlx::{Acquire, PgConnection};

use crate::moved_link::browser;
use crate::quote_page::{Asked, PageError, QuotePage, load, open_job, respond};
use crate::security::{CsrfField, CsrfForm};
use crate::session::csrf_token;

/// The update choice's route (TXT-018): the two choices, the address and "text only".
pub const UPDATES_ROUTE: &str = "/q/{token}/updates";

/// The update address's confirm route (TXT-018).
pub const UPDATES_CONFIRM_ROUTE: &str = "/q/{token}/updates/confirm";

/// The line after a second malformed address (TXT-018).
const KEPT_TEXT: &str = "That email still doesn't look right, so your updates stay by text.";

/// The line after a confirm (TXT-018).
const CONFIRMED: &str = "Thanks. That email is confirmed, and your updates will go there.";

/// The vault that seals the address and the ID secret that makes its confirm token (SEC-037).
pub(crate) struct UpdateKeys {
    pub(crate) vault: Vault,
    pub(crate) secret: Arc<IdSecret>,
}

/// The confirm token of update address `status`: what the first email's link
/// carries, `/q/{token}?confirm=<this>`.
fn confirm_token(secret: &IdSecret, status: &UpdateStatus) -> LinkToken {
    link_token(secret, LinkKind::Action, status.row, &status.salt)
}

/// The address question as the page asks it (TXT-018, A11Y-030). No `Debug`: it holds her typed
/// address (PRIV-016).
#[derive(Default)]
pub(crate) struct Ask {
    /// The chosen channel's form value, `email` or `both`.
    pub(crate) choice: &'static str,
    /// What she typed, kept after an error (A11Y-030).
    pub(crate) value: String,
    /// The address was malformed once, so the error shows and the next miss keeps text.
    pub(crate) error: bool,
}

/// What a request adds to the update section: the question, a note, the `?confirm=` token.
#[derive(Default)]
pub(crate) struct Said {
    pub(crate) ask: Option<Ask>,
    pub(crate) note: Option<&'static str>,
    pub(crate) confirm: Option<LinkToken>,
}

/// The page's update section (TXT-018). No `Debug` (it may hold her typed address).
pub(crate) struct Updates {
    /// `/q/<token>/updates`.
    pub(crate) action: String,
    /// `/q/<token>/updates/confirm`.
    pub(crate) confirm_action: String,
    channel: UpdateChannel,
    status: Option<UpdateStatus>,
    /// A valid confirm token for her current address, carried by the confirm form.
    pub(crate) confirm: Option<String>,
    /// The address question, when asked.
    pub(crate) ask: Option<Ask>,
    /// A line about what just happened.
    pub(crate) note: Option<&'static str>,
}

impl Updates {
    /// Updates go by email, alone or with text.
    pub(crate) fn by_email(&self) -> bool {
        self.channel != UpdateChannel::Text
    }

    /// Which channel the page names.
    pub(crate) fn channel_line(&self) -> &'static str {
        match self.channel {
            UpdateChannel::Both => "Your quote updates come by text and email.",
            UpdateChannel::Email => "Your quote updates come by email.",
            UpdateChannel::Text => "Your quote updates come by text.",
        }
    }

    /// Her address waits for its confirm link.
    pub(crate) fn waiting(&self) -> bool {
        self.status.is_some_and(|s| !s.confirmed)
    }

    /// The address bounced and updates went back to text.
    pub(crate) fn bounced(&self) -> bool {
        self.channel == UpdateChannel::Text && self.status.is_some_and(|s| s.bounced)
    }

    /// The address question shows its A11Y-030 error.
    pub(crate) fn error(&self) -> bool {
        self.ask.as_ref().is_some_and(|a| a.error)
    }
}

/// TXT-018: the update section of `job`'s page at `token`, or `None` for a job
/// no longer `live` or with no homeowner; the `?confirm=` token is kept only when it is her
/// current, unconfirmed address's.
pub(crate) async fn updates_view(
    db: &mut PgConnection,
    (keys, job, token, live): (Option<&UpdateKeys>, Uuid, &LinkToken, bool),
    said: Said,
) -> Result<Option<Updates>, PageError> {
    if !live {
        return Ok(None);
    }
    let Some(owner) = job_homeowner(db, job).await.map_err(|_| PageError::Read)? else {
        return Ok(None);
    };
    let channel = update_channel(db, owner.contact)
        .await
        .map_err(|_| PageError::Read)?;
    let status = update_status(db, owner.contact)
        .await
        .map_err(|_| PageError::Read)?;
    let valid = |t: &LinkToken| match (keys, status) {
        (Some(keys), Some(s)) => !s.confirmed && confirm_token(&keys.secret, &s) == *t,
        _ => false,
    };
    let confirm = said.confirm.filter(valid).map(|t| t.as_str().to_owned());
    Ok(Some(Updates {
        action: UPDATES_ROUTE.replace("{token}", token.as_str()),
        confirm_action: UPDATES_CONFIRM_ROUTE.replace("{token}", token.as_str()),
        channel,
        status,
        confirm,
        ask: said.ask,
        note: said.note,
    }))
}

/// The `confirm=<token>` of the page's query, if well formed.
pub(crate) fn confirm_query(query: Option<&str>) -> Option<LinkToken> {
    let pairs = query.unwrap_or_default().split('&');
    pairs
        .filter_map(|pair| pair.strip_prefix("confirm="))
        .find_map(|raw| LinkToken::parse(raw).ok())
}

/// The posted update choice. No `Debug`: it carries her typed address (PRIV-016). An unknown
/// field is refused (SEC-010) and every field may be missing, so a bare post shows the
/// page again.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdatesForm {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    choice: String,
    email: Option<String>,
    #[serde(default)]
    tries: String,
    /// Read by nothing: `tests/security/tests/auth_matrix.rs` posts `quote=1` to every link route.
    #[serde(default, rename = "quote")]
    _quote: String,
}

impl CsrfField for UpdatesForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The posted confirm form: its CSRF token and the confirm token. An unknown field is
/// refused (SEC-010).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConfirmForm {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    confirm: String,
    /// Read by nothing: `tests/security/tests/auth_matrix.rs` posts `quote=1` to every link route.
    #[serde(default, rename = "quote")]
    _quote: String,
}

impl CsrfField for ConfirmForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// `POST /q/{token}/updates` (TXT-018, SEC-042): CSRF first (`CsrfForm`), then the token (a bare
/// 404 when it opens nothing), then the choice; the answer is the page.
pub(crate) async fn post_updates(
    State(page): State<QuotePage>,
    Path(raw): Path<String>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<UpdatesForm>,
) -> Response {
    let Ok(token) = LinkToken::parse(&raw) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let said = answer_choice(&page, &token, &form).await;
    show_after(&page, &token, jar, said).await
}

/// `POST /q/{token}/updates/confirm` (TXT-018, SEC-026, SEC-042): CSRF, the token, then
/// `confirmed_at` set once, only for her current address's confirm token.
pub(crate) async fn post_confirm(
    State(page): State<QuotePage>,
    Path(raw): Path<String>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<ConfirmForm>,
) -> Response {
    let Ok(token) = LinkToken::parse(&raw) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let said = answer_confirm(&page, &token, &form.confirm).await;
    show_after(&page, &token, jar, said).await
}

/// The page after a `POST`, with what it said; a bare 404 when the token opens nothing.
async fn show_after(
    page: &QuotePage,
    token: &LinkToken,
    jar: CookieJar,
    said: Result<Option<Said>, PageError>,
) -> Response {
    let mut asked = Asked::plain(csrf_token(&jar).unwrap_or_default());
    let shown = match said {
        Ok(Some(said)) => {
            asked.said = said;
            load(page, token, asked).await
        }
        Ok(None) => Ok(None),
        Err(err) => Err(err),
    };
    respond(jar, shown)
}

/// Her contact, while `token` opens a live job with a homeowner; `None` for a token that opens
/// nothing, and `Some(None)` when there is nothing to change.
async fn live_contact(
    db: &mut PgConnection,
    page: &QuotePage,
    token: &LinkToken,
) -> Result<Option<Option<Uuid>>, PageError> {
    let Some((job, status)) = open_job(db, page, token).await? else {
        return Ok(None);
    };
    if status.is_final() {
        return Ok(Some(None));
    }
    let owner = job_homeowner(db, job).await.map_err(|_| PageError::Read)?;
    Ok(Some(owner.map(|o| o.contact)))
}

/// TXT-018: what the choice does. `text` sets text back; `email` or `both` with no address asks,
/// with a malformed one asks again with the error, then keeps text; with a good one stores it and
/// the channel. Without keys nothing is stored.
async fn answer_choice(
    page: &QuotePage,
    token: &LinkToken,
    form: &UpdatesForm,
) -> Result<Option<Said>, PageError> {
    let mut db = page.pool.acquire().await.map_err(|_| PageError::Read)?;
    let Some(contact) = live_contact(&mut db, page, token).await? else {
        return Ok(None);
    };
    let Some(contact) = contact else {
        return Ok(Some(Said::default()));
    };
    let (channel, choice) = match form.choice.as_str() {
        "email" => (UpdateChannel::Email, "email"),
        "both" => (UpdateChannel::Both, "both"),
        "text" => {
            set_text(&mut db, page, (contact, &form.csrf)).await?;
            return Ok(Some(Said::default()));
        }
        _ => return Ok(Some(Said::default())),
    };
    let Some(typed) = form.email.as_deref() else {
        let ask = Ask {
            choice,
            ..Ask::default()
        };
        return Ok(Some(Said {
            ask: Some(ask),
            ..Said::default()
        }));
    };
    let Some(address) = UpdateAddress::parse(typed) else {
        return Ok(Some(malformed(choice, typed, &form.tries)));
    };
    store(&mut db, page, (contact, channel), (&address, &form.csrf)).await?;
    Ok(Some(Said::default()))
}

/// TXT-018, A11Y-030: the first malformed address is asked again with the error and her value
/// kept; a second (`tries` 1) keeps text and says so.
fn malformed(choice: &'static str, typed: &str, tries: &str) -> Said {
    if tries == "1" {
        return Said {
            note: Some(KEPT_TEXT),
            ..Said::default()
        };
    }
    let ask = Ask {
        choice,
        value: typed.to_owned(),
        error: true,
    };
    Said {
        ask: Some(ask),
        ..Said::default()
    }
}

/// TXT-018: "Get updates by text only" sets `Text` (with keys only). SEC-037: leaving an
/// address she never confirmed also replaces her live quote links, as [`store`] does, in the same
/// transaction.
async fn set_text(
    db: &mut PgConnection,
    page: &QuotePage,
    (contact, csrf): (Uuid, &str),
) -> Result<(), PageError> {
    let Some(keys) = page.keys.as_deref() else {
        return Ok(());
    };
    let now = page.clock.now();
    let mut tx = db.begin().await.map_err(|_| PageError::Update)?;
    // First, as in `store` (`jobs`' `quote_token` states the lock order).
    lock_homeowner_of(&mut tx, contact)
        .await
        .map_err(|_| PageError::Update)?;
    let status = update_status(&mut tx, contact)
        .await
        .map_err(|_| PageError::Update)?;
    if status.is_some_and(|s| !s.confirmed) {
        replace_quote_links(&mut tx, &keys.secret, (contact, &browser(csrf)), now)
            .await
            .map_err(|_| PageError::Update)?;
    }
    set_update_channel(&mut tx, contact, UpdateChannel::Text, now)
        .await
        .map_err(|_| PageError::Update)?;
    tx.commit().await.map_err(|_| PageError::Update)
}

/// TXT-018, PRIV-001: seals `address` as her update address and sets `channel`, in one
/// transaction (with keys only). SEC-037: replacing a different address also replaces her
/// live quote links there, for the browser of the CSRF token `csrf`.
async fn store(
    db: &mut PgConnection,
    page: &QuotePage,
    (contact, channel): (Uuid, UpdateChannel),
    (address, csrf): (&UpdateAddress, &str),
) -> Result<(), PageError> {
    let Some(keys) = page.keys.as_deref() else {
        return Ok(());
    };
    let now = page.clock.now();
    let mut tx = db.begin().await.map_err(|_| PageError::Update)?;
    // First, as her pick in another tab does (`jobs`' `quote_token` states the lock order).
    lock_homeowner_of(&mut tx, contact)
        .await
        .map_err(|_| PageError::Update)?;
    let replaced = replaces_update_address(&mut tx, &keys.vault, contact, address)
        .await
        .map_err(|_| PageError::Update)?;
    if replaced {
        replace_quote_links(&mut tx, &keys.secret, (contact, &browser(csrf)), now)
            .await
            .map_err(|_| PageError::Update)?;
    }
    store_update_address(&mut tx, &keys.vault, contact, address, now)
        .await
        .map_err(|_| PageError::Update)?;
    set_update_channel(&mut tx, contact, channel, now)
        .await
        .map_err(|_| PageError::Update)?;
    tx.commit().await.map_err(|_| PageError::Update)
}

/// TXT-018: sets `confirmed_at` once when `posted` is her current, unconfirmed
/// address's confirm token; anything else sets nothing.
async fn answer_confirm(
    page: &QuotePage,
    token: &LinkToken,
    posted: &str,
) -> Result<Option<Said>, PageError> {
    let mut db = page.pool.acquire().await.map_err(|_| PageError::Read)?;
    let Some(contact) = live_contact(&mut db, page, token).await? else {
        return Ok(None);
    };
    let (Some(contact), Some(keys), Ok(posted)) =
        (contact, page.keys.as_deref(), LinkToken::parse(posted))
    else {
        return Ok(Some(Said::default()));
    };
    let status = update_status(&mut db, contact)
        .await
        .map_err(|_| PageError::Read)?;
    let Some(status) = status.filter(|s| confirm_token(&keys.secret, s) == posted) else {
        return Ok(Some(Said::default()));
    };
    let done = confirm_update_address(&mut db, status.row, page.clock.now())
        .await
        .map_err(|_| PageError::Update)?;
    Ok(Some(Said {
        note: done.then_some(CONFIRMED),
        ..Said::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::{ConfirmForm, UpdatesForm};

    /// The form `T` read from JSON, which applies the same `deny_unknown_fields` as a posted form.
    fn parse<T: serde::de::DeserializeOwned>(body: &str) -> Option<T> {
        serde_json::from_str(body).ok()
    }

    /// SEC-010: the update form takes its own fields, a bare post, and refuses an unknown one.
    #[test]
    fn sec_010_updates_form_refuses_an_unknown_field() {
        let form = parse::<UpdatesForm>(
            r#"{"csrf":"c","choice":"email","email":"a@example.com","tries":"0"}"#,
        );
        assert!(form.is_some_and(|f| f.choice == "email" && f.email.is_some()));
        assert!(parse::<UpdatesForm>("{}").is_some());
        assert!(parse::<UpdatesForm>(r#"{"csrf":"c","choice":"email","extra":"1"}"#).is_none());
    }

    /// SEC-010: the confirm form takes its own fields and refuses an unknown one.
    #[test]
    fn sec_010_confirm_form_refuses_an_unknown_field() {
        assert!(
            parse::<ConfirmForm>(r#"{"csrf":"c","confirm":"t"}"#).is_some_and(|f| f.confirm == "t")
        );
        assert!(parse::<ConfirmForm>(r#"{"csrf":"c","confirm":"t","extra":"1"}"#).is_none());
    }
}
