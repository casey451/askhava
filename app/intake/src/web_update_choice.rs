//! Asks a web homeowner, once per request, how to send quote updates.
//!
//! Everything here answers on the page. No text goes out.
//! Requirements: CON-025, INT-050, TXT-018.
use crate::handlers::{PageReply, page_reply};
use crate::models::IntakeError;
use crate::replies::RawReply;
use crate::rules::Settings;
use crate::service::{TextIn, request_language};
use crate::web_update_store::{
    WebUpdateMark as Mark, has_web_update_mark, mark_web_update, store_web_update_address,
};
use laftly_messaging::api::{
    CONFIRMATION_TEMPLATE, Detected, Language, RevokeChannel, UpdateChannel, render,
    suppress_indexed, update_channel,
};
use laftly_privacy::api::{phone_digests, update_status};
use secrecy::ExposeSecret;
use sqlx::{PgConnection, types::Uuid};

/// INT-050: verified request, raw input only for the email store, and resolved public number.
pub(crate) struct Choice<'a> {
    pub(crate) ids: (Uuid, Uuid), // session, request
    pub(crate) msg: &'a TextIn<'a>,
    pub(crate) raw: Option<RawReply<'a>>,
    pub(crate) number: Option<&'a str>,
    pub(crate) settings: Settings,
}

impl Choice<'_> {
    async fn has(&self, db: &mut PgConnection, mark: Mark) -> Result<bool, IntakeError> {
        has_web_update_mark(db, self.ids.1, mark).await
    }

    async fn mark(&self, db: &mut PgConnection, mark: Mark) -> Result<bool, IntakeError> {
        mark_web_update(db, self.ids.1, mark, self.msg.received_at).await
    }

    async fn line(
        &self,
        db: &mut PgConnection,
        key: &'static str,
    ) -> Result<PageReply, IntakeError> {
        let language = request_language(db, self.ids.1).await?;
        let values = self.number.map(|n| [("number", n)]);
        let args = if key == "web_updates_text_how" {
            values.as_ref().ok_or(IntakeError::Template)?.as_slice()
        } else {
            &[]
        };
        let body = render(key, language, self.settings.spanish_conversations_on, args)
            .map_err(|_| IntakeError::Template)?
            .body;
        page_reply(db, (self.ids.1, self.ids.0), (key, body)).await
    }

    async fn open(&self, db: &mut PgConnection) -> Result<bool, IntakeError> {
        Ok(self.has(db, Mark::Asked).await? && !self.has(db, Mark::Closed).await?)
    }

    /// INT-050: close on a stop without setting any channel.
    pub(crate) async fn close(&self, db: &mut PgConnection) -> Result<(), IntakeError> {
        if self.open(db).await? {
            self.mark(db, Mark::Closed).await?;
        }
        Ok(())
    }

    /// CON-009, CON-035, INT-050: the verified page's existing indexed suppression primitives.
    pub(crate) async fn opt_out(
        &self,
        db: &mut PgConnection,
        how: Detected,
    ) -> Result<Vec<PageReply>, IntakeError> {
        let digests = phone_digests(db, self.msg.contact)
            .await
            .map_err(|_| IntakeError::Vault)?;
        if digests.is_empty() {
            return Err(IntakeError::Vault);
        }
        suppress_indexed(
            db,
            &digests,
            (RevokeChannel::WebChat, &how.label()),
            self.msg.received_at,
        )
        .await
        .map_err(|_| IntakeError::Outbox)?;
        let language = request_language(db, self.ids.1).await?;
        let language = if how.spanish() || language == Language::Es {
            Language::Es
        } else {
            Language::En
        };
        let body = render(CONFIRMATION_TEMPLATE, language, false, &[])
            .map_err(|_| IntakeError::Template)?
            .body;
        Ok(vec![
            page_reply(db, (self.ids.1, self.ids.0), (CONFIRMATION_TEMPLATE, body)).await?,
        ])
    }

    /// INT-050: append after the initial card, or the emergency address reply.
    pub(crate) async fn ask(
        &self,
        db: &mut PgConnection,
    ) -> Result<Option<PageReply>, IntakeError> {
        if self.mark(db, Mark::Asked).await? {
            return Ok(Some(self.line(db, "web_updates_ask").await?));
        }
        Ok(None)
    }

    /// INT-050: None means the normal card/page handler must see the original reply.
    pub(crate) async fn answer(
        &self,
        db: &mut PgConnection,
    ) -> Result<Option<Vec<PageReply>>, IntakeError> {
        if !self.open(db).await? {
            return Ok(None);
        }
        let words = self
            .raw
            .map_or(self.msg.inbound.words, |raw| raw.raw.expose_secret());
        let cmd = words
            .trim()
            .trim_end_matches(['.', '!', '?', ',', ';', ':'])
            .trim_end();
        if cmd.eq_ignore_ascii_case("SKIP") {
            return self.skip(db).await.map(Some);
        }
        if crate::summary_step::card_reply(self.msg.inbound.words).is_some() {
            self.close(db).await?;
            return Ok(None);
        }
        if self.has(db, Mark::ForBoth).await? {
            return self.email(db, UpdateChannel::Both).await.map(Some);
        }
        if self.has(db, Mark::ForEmail).await? {
            return self.email(db, UpdateChannel::Email).await.map(Some);
        }
        if self.has(db, Mark::TextUnavailable).await? && cmd != "1" {
            self.close(db).await?;
            return Ok(None);
        }
        match cmd {
            "1" => self.prompt(db, Mark::ForEmail).await.map(Some),
            "3" => self.prompt(db, Mark::ForBoth).await.map(Some),
            "2" => self.text(db).await.map(Some),
            _ => {
                if self.save(db, UpdateChannel::Email).await? {
                    return self.saved(db, UpdateChannel::Email).await.map(Some);
                }
                self.close(db).await?;
                Ok(None)
            }
        }
    }

    async fn prompt(
        &self,
        db: &mut PgConnection,
        mark: Mark,
    ) -> Result<Vec<PageReply>, IntakeError> {
        self.mark(db, mark).await?;
        Ok(vec![self.line(db, "web_updates_email_ask").await?])
    }

    async fn save(
        &self,
        db: &mut PgConnection,
        channel: UpdateChannel,
    ) -> Result<bool, IntakeError> {
        let Some(raw) = self.raw else {
            return Ok(false);
        };
        let typed = raw.raw.expose_secret();
        let address = typed.trim();
        if store_web_update_address(
            db,
            raw.vault,
            self.msg.contact,
            address,
            channel,
            self.msg.received_at,
        )
        .await?
        {
            return Ok(true);
        }
        let trimmed = address.trim_end_matches(['.', '!', '?', ',', ';', ':']);
        if trimmed == address {
            return Ok(false);
        }
        store_web_update_address(
            db,
            raw.vault,
            self.msg.contact,
            trimmed,
            channel,
            self.msg.received_at,
        )
        .await
    }

    async fn saved(
        &self,
        db: &mut PgConnection,
        channel: UpdateChannel,
    ) -> Result<Vec<PageReply>, IntakeError> {
        self.close(db).await?;
        let mut replies = vec![self.line(db, "web_updates_saved").await?];
        if channel == UpdateChannel::Both {
            let key = if self.number.is_some() {
                "web_updates_text_how"
            } else {
                "web_updates_texts_not_yet"
            };
            replies.push(self.line(db, key).await?);
        }
        Ok(replies)
    }

    async fn email(
        &self,
        db: &mut PgConnection,
        channel: UpdateChannel,
    ) -> Result<Vec<PageReply>, IntakeError> {
        if self.save(db, channel).await? {
            return self.saved(db, channel).await;
        }
        if self.mark(db, Mark::BadAddress).await? {
            return Ok(vec![self.line(db, "web_updates_email_bad").await?]);
        }
        self.close(db).await?;
        Ok(vec![
            self.line(db, "web_updates_email_dropped").await?,
            self.line(db, "web_updates_skip").await?,
        ])
    }

    async fn email_now(
        &self,
        db: &mut PgConnection,
        replies: &mut Vec<PageReply>,
    ) -> Result<(), IntakeError> {
        let contact = self.msg.contact;
        let channel = update_channel(db, contact)
            .await
            .map_err(|_| IntakeError::Database)?;
        if matches!(channel, UpdateChannel::Email | UpdateChannel::Both)
            && update_status(db, contact)
                .await
                .map_err(|_| IntakeError::Vault)?
                .is_some_and(|s| !s.bounced)
        {
            replies.push(self.line(db, "web_updates_email_now").await?);
        }
        Ok(())
    }

    async fn skip(&self, db: &mut PgConnection) -> Result<Vec<PageReply>, IntakeError> {
        self.close(db).await?;
        let mut replies = vec![self.line(db, "web_updates_skip").await?];
        self.email_now(db, &mut replies).await?;
        Ok(replies)
    }

    async fn text(&self, db: &mut PgConnection) -> Result<Vec<PageReply>, IntakeError> {
        let key = if self.number.is_some() {
            self.close(db).await?;
            "web_updates_text_how"
        } else {
            self.mark(db, Mark::TextUnavailable).await?;
            "web_updates_text_unavailable"
        };
        let mut replies = vec![self.line(db, key).await?];
        self.email_now(db, &mut replies).await?;
        Ok(replies)
    }
}
