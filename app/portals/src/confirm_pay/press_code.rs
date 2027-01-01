//! The one-time code on the Confirm page: "Text me a code", and the check at a press.
//!
//! A code is owed only while the person's inbox is marked shared.
//! Never break: a press that owes a code reaches neither Stripe nor the pick without a right one,
//! and a right code works once.
//! Requirements: SEC-010, SEC-014, SEC-020, SEC-027, SEC-042, SEC-055.

use std::net::IpAddr;

use axum::Extension;
use axum::extract::{Path, State};
use axum::response::Response;
use axum_extra::extract::CookieJar;
use jiff::Timestamp;
use laftly_core::api::database_failure;
use laftly_payments::api::{IntentStripe, ReleaseSink};
use sqlx::PgConnection;

use super::access::{Mine, confirm_code_needed, failed, mine};
use super::codes::{CodeCheck, CodeSent, PressCodes};
use super::press_reply::{PressReply, said};
use super::routes::Served;
use super::show_page::{Visit, page};
use super::wording::CODE_LINE;
use super::{ConfirmFailure, database};
use crate::business_auth::Need;
use crate::code_challenge::{ConfirmCodeProof, Purpose};
use crate::pick_flow::VERIFY_DAILY_THRESHOLD;
use crate::security::{CsrfField, CsrfForm, RequestSite as Site};
use crate::session::PortalsError;

/// "Text me a code"'s one field (SEC-042); an unknown field is a 422 (SEC-010).
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CodeForm {
    #[serde(default)]
    csrf: String,
}

impl CsrfField for CodeForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// Checks the press's own code when one is owed, before any transaction or Stripe call. `Ok(None)`
/// when none is owed, a proof bound to this pick and person when the code is right, else the reply
/// to show. Nothing is charged on that reply (SEC-020, SEC-027).
pub(super) async fn code_gate<S, R>(
    served: &Served<S, R>,
    mine: &Mine,
    (site, code): (Site, &str),
) -> Result<Result<Option<ConfirmCodeProof>, PressReply>, ConfirmFailure> {
    let pool = &served.route.hooks.pool;
    let mut db = pool.acquire().await.map_err(database())?;
    let owed = confirm_code_needed(&mut db, mine.who.member(), true).await;
    drop(db);
    if !owed.map_err(|_| ConfirmFailure::Code)? {
        return Ok(Ok(None));
    }
    let Some(PressCodes(codes)) = &served.codes else {
        return Ok(Err(said("ended", CODE_LINE, None)));
    };
    let who = (
        site.client,
        mine.who.member(),
        mine.fee.business.0,
        mine.pick,
    );
    let checked = codes
        .check(pool, who, code, served.route.hooks.clock.real_now())
        .await
        .map_err(|_| ConfirmFailure::Code)?;
    Ok(match checked {
        CodeCheck::Right(proof) => Ok(Some(proof)),
        wrong => Err(said("declined", wrong.error().unwrap_or(CODE_LINE), None)),
    })
}

/// Uses up the code proof in the press's transaction, or, with no proof, checks again that none is
/// owed. A proof works once (SEC-027, SEC-055).
pub(super) async fn consume_press_code(
    tx: &mut PgConnection,
    mine: &Mine,
    proof: Option<ConfirmCodeProof>,
    real: Timestamp,
) -> Result<bool, PortalsError> {
    match proof {
        Some(proof) => proof
            .consume(
                tx,
                Purpose::ConfirmPress,
                (mine.pick, mine.who.member()),
                real,
            )
            .await
            .map_err(database_failure(PortalsError::Database)),
        None => Ok(!confirm_code_needed(tx, mine.who.member(), true).await?),
    }
}

/// Answers "Text me a code". It sends only while a code is owed, then shows the page again with
/// what happened. It changes nothing of the pick and opens no PaymentIntent (SEC-014, SEC-027,
/// SEC-042).
pub(super) async fn send_code<S, R>(
    State(served): State<Served<S, R>>,
    jar: CookieJar,
    Extension(site): Extension<Site>,
    Path(pick): Path<String>,
    CsrfForm(_form): CsrfForm<CodeForm>,
) -> Response
where
    S: IntentStripe + Send + Sync + 'static,
    R: ReleaseSink,
{
    let route = &served.route;
    let now = route.hooks.clock.now();
    let mine = match mine(&route.hooks.pool, &jar, (&pick, site), &*route.hooks.clock).await {
        Ok(mine) => mine,
        Err(answer) => return *answer,
    };
    if served.terms.is_none() {
        return failed(ConfirmFailure::Terms);
    }
    let sent = match code_sent(&served, &mine, site.client, route.hooks.clock.real_now()).await {
        Ok(sent) => sent,
        Err(reason) => return failed(reason),
    };
    let visit = Visit::after_code(sent);
    let page = page(&served, &mine, &jar, now, visit).await;
    page.unwrap_or_else(failed)
}

/// Texts a code from `client` when one is owed, under the daily limit shared with sign-in codes,
/// and gives the line to show. None owed sends nothing and gives no line (SEC-014, SEC-027).
async fn code_sent<S, R>(
    served: &Served<S, R>,
    mine: &Mine,
    client: IpAddr,
    now: Timestamp,
) -> Result<Option<&'static str>, ConfirmFailure> {
    let pool = &served.route.hooks.pool;
    let mut db = pool.acquire().await.map_err(database())?;
    let owed = confirm_code_needed(&mut db, mine.who.member(), true).await;
    drop(db);
    let business = mine.fee.business.0;
    if !owed.map_err(|_| ConfirmFailure::Code)? || !mine.who.may(business, Need::ConfirmAndBilling)
    {
        return Ok(None);
    }
    let Some(PressCodes(codes)) = &served.codes else {
        return Ok(Some(CodeSent::Failed.line()));
    };
    let threshold = i32::try_from(VERIFY_DAILY_THRESHOLD).unwrap_or(i32::MAX);
    let to = (client, mine.who.member(), mine.pick);
    let sent = codes.send(pool, to, (now, threshold)).await;
    Ok(Some(sent.map_err(|_| ConfirmFailure::Code)?.line()))
}
