//! Acknowledges web approval and displays the worker's saved delivery notice without another answer.
//!
//! Requirements: INT-041, TXT-032, TXT-034.

use super::{
    RenderEffects, WebTurn, append_notices, commit_render_effects, finish, lock_page_turn,
};
use crate::handlers::{PageReply, page_reply};
use crate::models::IntakeError;
use crate::rules::Settings;
use crate::service::request_language;
use jiff::Timestamp;
use laftly_core::api::database_failure as dberr;
use laftly_messaging::api::render;
use secrecy::SecretString;
use sqlx::{Connection, PgConnection, types::Uuid};

/// Acknowledges approval alone. Only the worker knows the actual delivery count.
pub const PAGE_APPROVED: &str = "card_approved_web";

pub(crate) async fn approval_receipt(
    db: &mut PgConnection,
    ids: (Uuid, Uuid),
    settings: Settings,
) -> Result<PageReply, IntakeError> {
    let language = request_language(db, ids.0).await?;
    let line = render(
        PAGE_APPROVED,
        language,
        settings.spanish_conversations_on,
        &[],
    )
    .map_err(|_| IntakeError::Template)?;
    page_reply(db, ids, (PAGE_APPROVED, line.body)).await
}

/// Render the worker's delivery result under a fresh session check, without
/// replaying the homeowner's answer. Nothing is consumed if rendering fails.
///
/// # Errors
/// Unauthorized page, failed read, failed render or failed commit.
pub async fn render_page_notices<R>(
    db: &mut PgConnection,
    (session, request, contact): (Uuid, Uuid, Uuid),
    (secret, now, settings): (&SecretString, Timestamp, Settings),
    render_page: impl FnOnce(&WebTurn) -> Result<R, IntakeError>,
) -> Result<Option<R>, IntakeError> {
    let mut tx = db.begin().await.map_err(dberr(IntakeError::Database))?;
    let ids = (session, request);
    lock_page_turn(&mut tx, ids, contact).await?;
    let mut effects = RenderEffects::default();
    let mut lines = Vec::new();
    append_notices(
        &mut tx,
        ids,
        secret,
        now,
        (&mut lines, &mut effects),
        settings,
    )
    .await?;
    if lines.is_empty() {
        tx.commit().await.map_err(dberr(IntakeError::Database))?;
        return Ok(None);
    }
    let replies = finish(&mut tx, (request, session), lines, settings).await?;
    let turn = WebTurn {
        conversation: request,
        replies,
        photo: None,
    };
    let html = render_page(&turn)?;
    commit_render_effects(&mut tx, ids, effects, now).await?;
    tx.commit().await.map_err(dberr(IntakeError::Database))?;
    Ok(Some(html))
}
