//! Where a business gets its notices, and whether by email, text or both.
//!
//! It lists the checked addresses, those still waiting for a code, and any marked as returning our
//! emails (nothing marks one yet, see `docs/status.md`). Text is on offer only while business
//! texting is switched on.
//! Never break: only the owner can change the channel, and each try is audited with who made it.
//! The addresses come from the vault through `server`; this file reads none.
//! Requirements: BIZ-036, BIZ-040, SEC-024, SEC-038.

use askama::Template;
use jiff::Timestamp;
use laftly_businesses::api::{
    ChannelError, NoticeChannel, log_notice_change, returned_line, set_notice_channel,
};
use laftly_core::api::database_failure;
use sqlx::{Connection, PgConnection};

use crate::business_auth::BusinessPrincipal;

/// The page's path in the business portal.
pub const NOTICE_SETTINGS_ROUTE: &str = "/b/notices";

/// One notice address as the composition read it from the vault, with its BIZ-040 state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeAddress {
    /// The address shown to the signed-in person of this business.
    pub shown: String,
    /// Verified and not returned (`businesses::api::may_get_notices`).
    pub verified: bool,
    /// Returned by a bounce or a complaint (BIZ-040).
    pub returned: bool,
}

/// What the page shows besides the addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelFacts {
    /// The stored channel preference (BIZ-036).
    pub channel: NoticeChannel,
    /// The business-texting switch (TXT-035).
    pub texting_on: bool,
}

/// One channel choice on the page.
struct Choice {
    code: &'static str,
    label: &'static str,
    checked: bool,
}

#[derive(Template)]
#[template(path = "notice_settings.html")]
struct NoticeSettingsView<'a> {
    verified: Vec<&'a str>,
    waiting: Vec<&'a str>,
    banners: Vec<String>,
    choices: Vec<Choice>,
    owner: bool,
    texting_on: bool,
    csrf: &'a str,
}

/// BIZ-036, TXT-035: the channels offered: email alone while business texting is off.
#[must_use]
pub fn channel_choices(texting_on: bool) -> Vec<NoticeChannel> {
    if texting_on {
        vec![
            NoticeChannel::Email,
            NoticeChannel::Text,
            NoticeChannel::Both,
        ]
    } else {
        vec![NoticeChannel::Email]
    }
}

fn choice(channel: NoticeChannel, current: NoticeChannel) -> Choice {
    let (code, label) = match channel {
        NoticeChannel::Email => ("email", "Email"),
        NoticeChannel::Text => ("text", "Text"),
        NoticeChannel::Both => ("both", "Email and text"),
    };
    let checked = channel == current;
    Choice {
        code,
        label,
        checked,
    }
}

/// TD-BIZ-13 (BIZ-036, BIZ-040, SEC-024): the page for `principal`, with the CSRF token `csrf`.
///
/// # Errors
/// [`askama::Error`] when the template fails.
pub fn notice_settings_page(
    principal: &BusinessPrincipal,
    addresses: &[NoticeAddress],
    facts: ChannelFacts,
    csrf: &str,
) -> Result<String, askama::Error> {
    let current = if facts.texting_on {
        facts.channel
    } else {
        NoticeChannel::Email
    };
    let pick = |ok: bool| {
        addresses
            .iter()
            .filter(move |a| a.verified == ok && !a.returned)
    };
    let view = NoticeSettingsView {
        verified: pick(true).map(|a| a.shown.as_str()).collect(),
        waiting: pick(false).map(|a| a.shown.as_str()).collect(),
        banners: addresses
            .iter()
            .filter(|a| a.returned)
            .map(|a| returned_line(&a.shown))
            .collect(),
        choices: channel_choices(facts.texting_on)
            .into_iter()
            .map(|c| choice(c, current))
            .collect(),
        owner: principal.owner,
        texting_on: facts.texting_on,
        csrf,
    };
    view.render()
}

/// Why a channel change was not stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ChannelChangeError {
    /// Only the owner changes the preference (BIZ-036, SEC-024).
    #[error("only the owner changes the notice channel")]
    NotOwner,
    /// Text or both while business texting is off (TXT-035).
    #[error("text is offered only while business texting is on")]
    TextingOff,
    /// A database call failed.
    #[error("notice channel database call failed")]
    Database,
}

/// BIZ-036, SEC-024: stores `channel` for the signed-in owner's business with its audit rows
/// (`businesses.notice_channel_changed` and the acting member) in one transaction; any
/// other person is refused and the refusal logged as `businesses.notice_channel_refused`.
///
/// # Errors
/// [`ChannelChangeError`].
pub async fn change_channel(
    db: &mut PgConnection,
    principal: &BusinessPrincipal,
    facts: ChannelFacts,
    now: Timestamp,
) -> Result<(), ChannelChangeError> {
    let mut tx = db
        .begin()
        .await
        .map_err(database_failure(ChannelChangeError::Database))?;
    let (business, member) = (principal.business, principal.member);
    let owner = principal.owner;
    let action = if owner {
        "businesses.notice_channel_changed"
    } else {
        "businesses.notice_channel_refused"
    };
    if owner {
        let set = (facts.channel, facts.texting_on);
        match set_notice_channel(&mut tx, business, set, now).await {
            Ok(()) => {}
            Err(ChannelError::TextingOff) => return Err(ChannelChangeError::TextingOff),
            Err(ChannelError::Database) => return Err(ChannelChangeError::Database),
        }
    }
    log_notice_change(&mut tx, business, (member, member), (action, "channel"))
        .await
        .map_err(|_| ChannelChangeError::Database)?;
    tx.commit()
        .await
        .map_err(database_failure(ChannelChangeError::Database))?;
    if owner {
        Ok(())
    } else {
        Err(ChannelChangeError::NotOwner)
    }
}
