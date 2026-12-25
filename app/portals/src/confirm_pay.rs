//! The business's Confirm review step: what the page shows and what a press answers (PICK-021,
//! FEE-014, FEE-015, FEE-016, FEE-045, FEE-047, CON-029; T224, D-1479 to D-1481).
//!
//! [`confirm_page`] renders `templates/confirm_pay.html` from the server's [`ConfirmFacts`]: the
//! job number, the introduction fee by job size with its tier and how its basis was set, the
//! refund line, the terms version, "Go back", "Can't take it" (PICK-050) and one button, "Confirm
//! and pay $<fee>", or "Confirm" alone when no fee is due (a free first win, a repeat customer,
//! or a fee-free job type, which also says "No introduction fee for this job.", FEE-045). A paid
//! Confirm carries the Stripe Elements card field and the unticked "Save this card for next
//! time" box with the FEE-015 authorization text beside it (FEE-014, FEE-015); a $0 Confirm
//! carries the box with "Next time it's one tap." (D-465). Only this page loads Stripe.js, from
//! `js.stripe.com` (TD-SEC-04); `static/confirm_pay.ts` mounts Elements, posts the `pm_…` with the
//! form's one-time press ID and shows each [`PressReply`] at once; the form's `data-paid="no"` on a
//! $0 Confirm makes it post no card unless the save box is ticked. A job paused by the homeowner
//! (CON-029) gets the refusal instead of the form: no button, so no charge and no release.
//! The fee comes from the server (`payments::api::fee_at_pick`), never from the browser.
//!
//! [`press_reply`] turns `payments::api::confirm_and_pay`'s [`ChargeOutcome`] into what the page
//! shows: a decline at once, with a new press ID so the next press is the next attempt key
//! (`pick-<id>-try2`, FEE-016); a bank approval as the in-page 3-D Secure step, with the
//! PaymentIntent's client secret the route passes in; an over-limit end with [`PORTAL_LINK`]
//! (FEE-041); success as
//! "waiting for Stripe's confirmation", because details are released only from the verified
//! webhook (`payments::api::stripe_webhook_routes`, PICK-022), never from this answer.
//! The route that reads the facts, opens the pick's one PaymentIntent on the first load
//! (`open_intent`, FEE-047) and charges is wired once its readers exist (D-1480).
//!
//! [`may_confirm`] scopes that route to the signed-in principal: only the owner or a "Confirm and
//! billing" member of the picked business may see the page or press (PICK-033, SEC-019, D-492,
//! T084); the route calls it before reading any fact, and anyone else gets the denial.
//!
//! T440 (PICK-021, PICK-053, D-2332, D-3627): [`confirm_page_with_tier`] adds, for a pick of a
//! tiers quote, the package the homeowner chose and its price above the fee line, whose basis
//! line then reads that price; [`confirm_page_with_code`] is it with no package.
//!
//! T541 (SEC-038, FEE-014, FEE-015, FEE-048, D-4710): a ticked save box stores the card only
//! from Stripe's own answers: a paid press whose card will be stored (no saved card yet, or a
//! step-up from the last 5 minutes) confirms through [`ApprovalSecret::confirm_saving`]
//! (`setup_future_usage=off_session`) and, once succeeded, stores the answered `pm_…` with
//! [`ApprovalSecret::read_card`]'s type, brand and last four; a $0 Confirm uses
//! [`ApprovalSecret::set_up_card`]. A change without a fresh code saves nothing and links the
//! step-up page under [`SAVE_CODE_LABEL`]; the `pm_…` is never shown or logged.
//!
//! T810 (SEC-027, SEC-014, SEC-020, D-5313, D-5443): while the person's inbox is marked shared
//! every press asks for its own fresh code. The `GET` shows the code step whenever
//! [`confirm_code_needed`] says one is owed; `POST` [`CONFIRM_SEND_ROUTE`] ("Text me a code")
//! texts one through [`send_confirm_code`] and shows the page again, changing nothing of the pick
//! and opening no PaymentIntent; the press checks the posted `code` with [`check_confirm_code`]
//! before its transaction opens, and only [`CodeCheck::Right`] lets it go on. The codes come from
//! [`confirm_routes_with`]'s [`PressCodes`]; with none nothing is sent and a press that owes a
//! code gets the shared-inbox line, as before.
//!
//! T871 (SEC-004, SEC-027, TXT-038, D-5315, D-5971): the Confirm link's own code, beside the press
//! path's. [`send_link_code`] and [`check_link_code`] send and check by text to the person's own
//! phone as the press functions do, or, for a person with no phone that gets texts, by email to
//! their sign-in address ([`CodeSent::Emailed`]); never while their inbox is marked shared
//! (that answer is [`CodeSent::NoPhone`]), never to an empty address and never by a call. The
//! address is never logged or shown and is dropped after the send.

use std::net::IpAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use askama::Template;
use axum::Extension;
use axum::Router;
use axum::extract::{FromRef, Path, State};
use axum::http::header::{ACCEPT, VARY};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Json, Response};
use axum::routing::{get, post};
use axum_extra::extract::CookieJar;
use jiff::Timestamp;
use laftly_adapters::api::{
    AdapterError, CardFacts, CardRead, Charge, CodeChannel, ConfirmedIntent, IdempotencyKey,
    ListedIntent, PaymentIntent, PaymentsAdapter, SetUpIntent, VerifyAdapter,
};
use laftly_businesses::api::{ConfirmTerms, members, record_confirm_terms};
use laftly_core::api::{Clock, Environment};
use laftly_intake::api::{Admission, job_homeowner, jobs_of_contact, paused_by_homeowner};
use laftly_jobs::api::job_number;
use laftly_messaging::api::{NoticeKind, notice_log, record_first_open};
use laftly_ops::api::Actor;
use laftly_payments::api::{
    AUTHORIZATION_TEXT, ChargeError, ChargeOutcome, ConfirmError, Fee, FeeJob, FeeMode, FeeQuote,
    FreeWinError, IntentStripe, PeriodJob, PickNow, PickedFee, Press, RecurringCap, ReleaseSink,
    SavedCard, Service, SetupIntentRequest, StoredPickFee, StripeRefund, StripeWebhook, Tier,
    VisitTier, Waiver, accept_authorization, confirm_and_pay, end_intent_unless_charging,
    ensure_customer, fee_at_pick, fee_terms_in_force, may_confirm as fee_terms_accepted,
    open_intent, pick_fee, record_card_fingerprint, save_card, saved_cards,
};
use laftly_picks::api::{Backup, ChosenTier, cant_take_job, end_for_fee_terms};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::action_links::{ActionKind, fresh_code_needed};
use crate::business_auth::{
    BusinessPrincipal, CodeAddress, CodeFuture, CodeTo, Need, SIGNIN_ROUTE, business_principal,
};
use crate::business_portal::{
    SensitiveChange, StepUpError, change_saved_card, inbox_shared, require_step_up,
};
use crate::code_challenge::{
    ConfirmCodeProof, Purpose, open_confirm_challenge, reserve_confirm_try,
};
use crate::confirm_moves::{Pressed, Stop, press_move, recheck};
use crate::confirm_waiver::{
    ConfirmFee, ConfirmWaiverError, ConfirmedPick, decide_at_confirm, release_no_fee,
};
use crate::limits::{admit_code_send, admit_code_try};
use crate::pick_flow::VERIFY_DAILY_THRESHOLD;
use crate::security::RequestSite as Site;
use crate::security::{
    CsrfField, CsrfForm, SecurityEvent, SecurityEventKind, StripeConfirmCsp, WebSecurity,
    admit_security_event, no_store, note_request_site, record_security_event, refuse_cross_site,
};
use crate::session::{PortalsError, csrf_token};
use crate::step_up_page::BUSINESS_STEP_UP_ROUTE;

/// The one refund line every Confirm page shows (PICK-021).
pub const REFUND_LINE: &str = "Refund if you can't reach them: 2 call attempts at least 3 hours \
apart, inside their window, within 72 hours. They can be on different days.";

/// The FEE-045 line of a fee-free job type's Confirm page.
pub const FEE_FREE_LINE: &str = "No introduction fee for this job.";

/// Why no fee is due on a $0 Confirm (PICK-021, FEE-010, FEE-013, FEE-045).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoFee {
    /// The business's free first win (FEE-010).
    FreeFirstWin,
    /// The same homeowner hired this business before (FEE-013).
    RepeatCustomer,
}

/// What the server knows about one pick when its Confirm page loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmFacts {
    /// The pick.
    pub pick: Uuid,
    /// The job's request number.
    pub job_number: i64,
    /// The fee fixed at the pick (FEE-005).
    pub fee: Fee,
    /// A waiver already decided for this business and job, if any (FEE-010, FEE-013).
    pub waived: Option<NoFee>,
    /// The business terms version the business accepted (FEE-007, FEE-015).
    pub terms_version: i32,
    /// The job is paused by the homeowner (CON-029).
    pub paused: bool,
    /// The form's one-time press ID (FEE-016).
    pub press: Uuid,
    /// The form's CSRF token (SEC-042).
    pub csrf: String,
    /// Stripe's publishable key for this mode (`pk_test_…` or `pk_live_…`; public by design).
    pub stripe_key: String,
}

#[derive(Template)]
#[template(path = "confirm_pay.html")]
struct ConfirmView<'a> {
    pick: Uuid,
    job_number: i64,
    paused: bool,
    fee_dollars: u64,
    basis: String,
    no_fee_line: &'static str,
    button: String,
    paid: bool,
    authorization: &'static str,
    refund: &'static str,
    terms: PageTerms,
    press: Uuid,
    csrf: &'a str,
    stripe_key: &'a str,
    code: Option<CodeStep>,
    package: Option<String>,
    card_off: Option<&'static str>,
    answers: &'a [(String, String)],
}

/// The page's name for the tier (FEE-001).
const fn tier_name(tier: Tier) -> &'static str {
    match tier {
        Tier::Small => "small job",
        Tier::Medium => "medium job",
        Tier::Large => "large job",
    }
}

/// `$1,234.56` for `cents`; the one formatter of the portals' money pages (the receipt's "Why
/// was I charged?" page uses it too).
pub(crate) fn money(cents: u64) -> String {
    let dollars = (cents / 100).to_string();
    let mut grouped = String::new();
    for (i, digit) in dollars.chars().enumerate() {
        if i > 0 && (dollars.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("${grouped}.{:02}", cents % 100)
}

/// How the basis was set, in the page's words (PICK-021, FEE-003, FEE-004).
fn basis_line(basis: Option<u64>, tier: &str) -> String {
    basis.map_or_else(
        || format!("The price gets set on site, so the fee goes by this trade's usual visit fee: the {tier}."),
        |cents| format!("Your {} quote makes this a {tier}.", money(cents)),
    )
}

/// The page for `facts` (PICK-021, FEE-014, FEE-015, FEE-045, CON-029); see the module docs.
///
/// # Errors
/// The template's render error.
pub fn confirm_page(facts: &ConfirmFacts) -> Result<String, askama::Error> {
    confirm_page_with_code(facts, None)
}

/// The page for `facts` with SEC-027's code step when `code` is given (the route gives it when
/// [`confirm_code_needed`]); PICK-050's "Can't take it" stays on every page with a form.
///
/// # Errors
/// The template's render error.
pub fn confirm_page_with_code(
    facts: &ConfirmFacts,
    code: Option<CodeStep>,
) -> Result<String, askama::Error> {
    confirm_page_with_tier(facts, code, None)
}

/// [`confirm_page_with_code`] for a pick of a tiers quote: `package` is the package the homeowner
/// chose (`picks.pick`'s stored package), shown as "The homeowner chose: <name>, $<price>." beside the
/// fee and its basis (PICK-021, PICK-053, D-2332); `None` shows no package line.
///
/// # Errors
/// The template's render error.
pub fn confirm_page_with_tier(
    facts: &ConfirmFacts,
    code: Option<CodeStep>,
    package: Option<&ChosenTier>,
) -> Result<String, askama::Error> {
    render_page((facts, facts.into()), (code, package), None, &[])
}

/// The page, with `card_off` (the served route's [`CARD_OFF_LINE`] or [`FEE_TERMS_LINE`], D-3813)
/// shown in place of the card section and both scripts dropped.
fn render_page(
    (facts, terms): (&ConfirmFacts, PageTerms),
    (code, package): (Option<CodeStep>, Option<&ChosenTier>),
    card_off: Option<&'static str>,
    answers: &[(String, String)],
) -> Result<String, askama::Error> {
    let (tier, no_fee_line) = match (facts.fee, facts.waived) {
        (Fee::FeeFree { .. }, _) => ("", FEE_FREE_LINE),
        (Fee::Charged { tier, .. }, None) => (tier_name(tier), ""),
        (Fee::Charged { tier, .. }, Some(_)) => (tier_name(tier), "No fee is due for this job."),
    };
    let paid = no_fee_line.is_empty();
    let fee_dollars = if paid { facts.fee.cents() / 100 } else { 0 };
    let button = if paid {
        format!("Confirm and pay ${fee_dollars}")
    } else {
        "Confirm".to_owned()
    };
    ConfirmView {
        pick: facts.pick,
        job_number: facts.job_number,
        paused: facts.paused,
        fee_dollars,
        basis: basis_line(facts.fee.basis(), tier),
        no_fee_line,
        button,
        paid,
        authorization: AUTHORIZATION_TEXT,
        refund: REFUND_LINE,
        terms,
        press: facts.press,
        csrf: &facts.csrf,
        stripe_key: &facts.stripe_key,
        code,
        package: package.map(|p| format!("The homeowner chose: {}, {}.", p.name, money(p.cents))),
        card_off,
        answers,
    }
    .render()
}

/// Where the business changes its monthly fee limit: its portal (FEE-041).
pub const PORTAL_LINK: &str = "/b";

/// What one press answers to the page script (FEE-016, FEE-018, FEE-020, FEE-041, PICK-022).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PressReply {
    /// `waiting`, `declined`, `approve`, `try_later`, `ended` or `paid`.
    pub state: &'static str,
    /// The words shown in the page's live region.
    pub message: &'static str,
    /// The press ID the next press must use: new after a decline, so it is the next attempt.
    pub next_press: Option<Uuid>,
    /// The PaymentIntent's client secret for Stripe's in-page 3-D Secure step, only on `approve`
    /// (FEE-014); it is Stripe's browser-side handle, not an API key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<String>,
    /// The portal link shown with an over-limit answer (FEE-041).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<&'static str>,
    /// SEC-038, T541: the link's own words; none is "Go to your portal".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_label: Option<&'static str>,
}

/// The state, words and whether a new press ID goes back, for `outcome` (FEE-016, FEE-041).
fn words(outcome: &ChargeOutcome) -> (&'static str, &'static str, bool) {
    match outcome {
        ChargeOutcome::Succeeded(_) | ChargeOutcome::Pending => (
            "waiting",
            "Payment sent. You'll get the homeowner's details as soon as Stripe confirms it.",
            false,
        ),
        ChargeOutcome::Declined(_) => (
            "declined",
            "Your card was declined. Nothing was charged. Try again or use another card.",
            true,
        ),
        ChargeOutcome::NeedsApproval(_) => (
            "approve",
            "Your bank wants to check this payment. Follow the steps in the window it opens.",
            false,
        ),
        ChargeOutcome::StripeDown | ChargeOutcome::Paused => (
            "try_later",
            "We can't take payments right now. Nothing was charged. Try again in a few minutes.",
            true,
        ),
        ChargeOutcome::OverLimit => (
            "ended",
            "This would go over your monthly fee limit, so nothing was charged and the pick has ended. You can change the limit in your portal.",
            false,
        ),
        ChargeOutcome::MovedOn => (
            "ended",
            "This pick can't be confirmed anymore. Nothing was charged.",
            false,
        ),
        ChargeOutcome::AlreadyPaid => ("paid", "This pick is already paid.", false),
    }
}

/// The page's answer to `outcome`; `fresh` is a new press ID for the next attempt (FEE-016);
/// `client_secret` is the pick's PaymentIntent's, passed on only for a bank approval (FEE-014);
/// an over-limit answer carries [`PORTAL_LINK`] (FEE-041).
#[must_use]
pub fn press_reply(
    outcome: &ChargeOutcome,
    fresh: Uuid,
    client_secret: Option<String>,
) -> PressReply {
    let (state, message, next) = words(outcome);
    PressReply {
        state,
        message,
        next_press: next.then_some(fresh),
        client_secret: client_secret.filter(|_| matches!(outcome, ChargeOutcome::NeedsApproval(_))),
        link: matches!(outcome, ChargeOutcome::OverLimit).then_some(PORTAL_LINK),
        link_label: None,
    }
}

/// Whether `principal` may open or press the Confirm of a pick of `picked_business`: a signed-in
/// owner or "Confirm and billing" member of that business only; no session, another business or
/// a "Cards and quotes" member alone may not (PICK-033, SEC-019, D-492).
#[must_use]
pub fn may_confirm(principal: Option<&BusinessPrincipal>, picked_business: Uuid) -> bool {
    principal.is_some_and(|p| p.may(picked_business, Need::ConfirmAndBilling))
}

/// SEC-027's code step on the Confirm page: the line about the last send and the code field's
/// error (A11Y-011, A11Y-012). `Default` is the step before any code was asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CodeStep {
    /// What the last "Text me a code" did ([`CodeSent::line`]).
    pub line: Option<&'static str>,
    /// Why the code field failed ([`CodeCheck::error`]); the page then says "Error: " first.
    pub error: Option<&'static str>,
}

/// SEC-027, D-2410: whether `member`'s Confirm needs a fresh Verify code: with "This inbox is
/// shared" on, even inside a live session (`signed_in`), by T199's `fresh_code_needed`.
///
/// # Errors
/// [`PortalsError::Database`].
pub async fn confirm_code_needed(
    db: &mut PgConnection,
    member: Uuid,
    signed_in: bool,
) -> Result<bool, PortalsError> {
    let shared = inbox_shared(db, member)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok(fresh_code_needed(ActionKind::Confirm, signed_in, shared))
}

/// OPS-037, D-2412: the Confirm page's `GET` stamps the first opening of the pick notice that
/// went to `member`'s own address for `job` (the latest one), once, through
/// `messaging::api::record_first_open`; a later opening, another business's notice or a person
/// with no pick notice changes nothing. True when this opening was the first.
///
/// # Errors
/// [`PortalsError::Database`].
pub async fn open_confirm_page(
    db: &mut PgConnection,
    (business, job, member): (Uuid, Uuid, Uuid),
    now: Timestamp,
) -> Result<bool, PortalsError> {
    let people = members(db, business)
        .await
        .map_err(|_| PortalsError::Database)?;
    let Some(person) = people.into_iter().find(|m| m.id == member) else {
        return Ok(false);
    };
    let log = notice_log(db, business, job)
        .await
        .map_err(|_| PortalsError::Database)?;
    let pick = log
        .iter()
        .rev()
        .find(|e| e.kind == NoticeKind::Pick && e.mailbox == person.mailbox);
    match pick {
        Some(entry) => record_first_open(db, entry.id, now)
            .await
            .map_err(|_| PortalsError::Database),
        None => Ok(false),
    }
}

/// The Confirm code's parts (SEC-027, TXT-038): the same Verify, [`CodeAddress`] and key secret
/// [`crate::business_auth::DeviceCodes`] is built from; never the outbox.
pub struct ConfirmCodes<V> {
    verify: V,
    to: Box<dyn CodeAddress>,
    key: SecretString,
}

impl<V: VerifyAdapter + Send + Sync> ConfirmCodes<V> {
    /// Codes sent and checked by `verify`, to the phone `to` names, keyed with `key`.
    pub fn new(verify: V, to: impl CodeAddress, key: SecretString) -> Self {
        Self {
            verify,
            to: Box::new(to),
            key,
        }
    }

    /// SEC-004, SEC-027, D-5315: where the Confirm link's code goes: the person's own texting
    /// phone, else their sign-in address while their inbox is not marked shared; `None` for an
    /// empty address or a shared inbox, so nothing is sent. The connection is dropped before
    /// Verify is asked (PT-04).
    async fn link_to(&self, pool: &PgPool, person: Uuid) -> Result<Option<CodeTo>, PortalsError> {
        let mut conn = pool.acquire().await.map_err(|_| PortalsError::Database)?;
        let to = self.to.code_to(&mut conn, person).await?;
        if matches!(&to, CodeTo::Email(address) if address.expose_secret().is_empty()) {
            return Ok(None);
        }
        if matches!(to, CodeTo::Phone(_)) {
            return Ok(Some(to));
        }
        let shared = inbox_shared(&mut conn, person).await;
        let shared = shared.map_err(|_| PortalsError::Database)?;
        Ok((!shared).then_some(to))
    }

    /// The person's own linked phone that takes texts; none for an email-only person.
    async fn phone(&self, pool: &PgPool, person: Uuid) -> Result<Option<String>, PortalsError> {
        let mut conn = pool.acquire().await.map_err(|_| PortalsError::Database)?;
        Ok(match self.to.code_to(&mut conn, person).await? {
            CodeTo::Phone(phone) => Some(phone.expose_secret().to_owned()),
            CodeTo::Email(_) => None,
        })
    }
}

/// What one "Text me a code" or link code send did (SEC-014, SEC-027, SEC-004).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeSent {
    /// Verify texted a code to the person's own phone.
    Sent,
    /// Verify emailed a code to the person's own sign-in address (SEC-004, D-5315; link only).
    Emailed,
    /// The person has no phone that takes texts, so nothing was sent.
    NoPhone,
    /// A SEC-014 send limit refused it; nothing was sent.
    Limited,
    /// Verify did not take it.
    Failed,
    /// The live challenge has no tries left. No new code was sent.
    Exhausted,
}

impl CodeSent {
    /// The line the page shows after the send.
    #[must_use]
    pub const fn line(self) -> &'static str {
        match self {
            Self::Exhausted => "No tries left. Wait 10 minutes before asking for a new code.",
            Self::Sent => "We texted a code to your phone. Type it below.",
            Self::Emailed => "We emailed a code to your sign-in address. Type it below.",
            Self::NoPhone => {
                "We can't text you a code, so you can't confirm yet. In your portal, link a phone that gets texts."
            }
            Self::Limited => {
                "You've asked for too many codes. Try again in an hour, or tomorrow if you see this again."
            }
            Self::Failed => "We couldn't send the code. Press \"Text me a code\" again.",
        }
    }
}

/// SEC-027, SEC-014, TXT-038: texts `person` a Confirm code for `pick` through Verify, to
/// their own phone only, after `admit_code_send` (per IP, 5 a day per person, the global
/// `threshold`) admits it. The phone is looked up first, so an email-only person (`NoPhone`)
/// spends no send. No connection is held across Verify (PT-04).
/// A live challenge without tries returns [`CodeSent::Exhausted`] before Verify.
///
/// # Errors
/// [`PortalsError::Database`] when a limit or the phone lookup fails.
pub async fn send_confirm_code<V: VerifyAdapter + Send + Sync>(
    codes: &ConfirmCodes<V>,
    pool: &PgPool,
    (ip, person, pick): (IpAddr, Uuid, Uuid),
    (now, threshold): (Timestamp, i32),
) -> Result<CodeSent, PortalsError> {
    let Some(phone) = codes.phone(pool, person).await? else {
        return Ok(CodeSent::NoPhone);
    };
    let request = (ip, person, pick);
    if let Some(stop) =
        confirm_send_stop(pool, Purpose::ConfirmPress, request, (now, threshold)).await?
    {
        return Ok(stop);
    }
    let parts = [pick.to_string(), person.to_string(), now.to_string()];
    let key = IdempotencyKey::derive(
        &codes.key,
        "verify.confirm_code",
        &parts.each_ref().map(String::as_str),
    );
    let sent = codes.verify.send_code(&key, &phone, CodeChannel::Sms).await;
    Ok(if sent.is_ok() {
        CodeSent::Sent
    } else {
        CodeSent::Failed
    })
}

/// What one Confirm code try answered (SEC-014, SEC-020, SEC-027).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeCheck {
    /// Verify accepted a reserved challenge: consume the bound proof with the action.
    Right(ConfirmCodeProof),
    /// Not 6 digits: no try was spent.
    Missing,
    /// Verify said no.
    Wrong,
    /// Verify ended the code (its 5 checks, its 10 minutes), or the person has no phone.
    Ended,
    /// Verify was not reached or gave no answer (a network failure): the code may still be good.
    Unchecked,
    /// A SEC-020 try limit refused it; Verify was not asked.
    Limited,
}

impl CodeCheck {
    /// The code field's error, none when it was right.
    #[must_use]
    pub const fn error(self) -> Option<&'static str> {
        match self {
            Self::Right(_) => None,
            Self::Missing => Some("Type the 6-digit code from our text."),
            Self::Wrong => Some("That code isn't right. Check the text and type it again."),
            Self::Ended => Some("That code has run out. Press \"Text me a code\" for a new one."),
            Self::Unchecked => Some("We couldn't check the code. Type it again, then confirm."),
            Self::Limited => Some(
                "Too many wrong codes. Wait an hour, then press \"Text me a code\" for a new one.",
            ),
        }
    }
}

/// SEC-027, SEC-020, SEC-055: checks `code` for the explicit pick and actor, after
/// `admit_code_try` (per IP and per `business`, 20 an hour each) admits the try. No
/// `portals.code_try` row is written (a Confirm code has no sign-in link) and no connection is
/// held across Verify. A missing local challenge returns Wrong before Verify. A Verify 4xx
/// (its 5-check cap 60202, an expired or unknown code) ends it; no answer, a 5xx or an unreadable answer is [`CodeCheck::Unchecked`].
///
/// # Errors
/// [`PortalsError::Database`] when a limit or the phone lookup fails.
pub async fn check_confirm_code<V: VerifyAdapter + Send + Sync>(
    codes: &ConfirmCodes<V>,
    pool: &PgPool,
    (ip, person, business, pick): (IpAddr, Uuid, Uuid, Uuid),
    code: &str,
    now: Timestamp,
) -> Result<CodeCheck, PortalsError> {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(CodeCheck::Missing);
    }
    let admitted = admit_code_try(pool, (ip, Some(business)), now).await;
    if matches!(
        admitted.map_err(|_| PortalsError::Database)?,
        Admission::Refused(_)
    ) {
        return Ok(CodeCheck::Limited);
    }
    let Some(id) = reserve_confirm_try(pool, Purpose::ConfirmPress, (pick, person), now)
        .await
        .map_err(|_| PortalsError::Database)?
    else {
        return Ok(CodeCheck::Wrong);
    };
    let Some(phone) = codes.phone(pool, person).await? else {
        return Ok(CodeCheck::Ended);
    };
    Ok(verdict(
        codes.verify.check_code(&phone, code).await,
        (id, Purpose::ConfirmPress, pick, person),
    ))
}

/// TXT-038: the number or address Verify is given for `to` (`CodeTo::address` is private to
/// `business_auth`). Never logged or shown.
fn link_address(to: &CodeTo) -> &str {
    match to {
        CodeTo::Phone(to) | CodeTo::Email(to) => to.expose_secret(),
    }
}

/// SEC-004, SEC-027, SEC-014, TXT-038, BIZ-046, D-5315: the Confirm link's code send. It texts
/// `person`'s own phone as [`send_confirm_code`] does, or, for a person with no phone that gets
/// texts, emails their sign-in address ([`CodeSent::Emailed`]); never by a call. An empty
/// address or an inbox marked "This inbox is shared" answers [`CodeSent::NoPhone`] and spends no
/// send. Otherwise `admit_code_send` (per IP, 5 a day per person, the global `threshold`) must
/// admit it, as for a text. The address is dropped after the send; no connection is held
/// across Verify (PT-04).
///
/// SEC-055: the same challenge applies to both channels for this pick and person.
/// A resend keeps its original expiry and try count. Once those tries are spent,
/// [`CodeSent::Exhausted`] tells the person to wait before requesting a new code.
///
/// # Errors
/// [`PortalsError::Database`] when a limit, the address or the shared-inbox lookup fails.
pub async fn send_link_code<V: VerifyAdapter + Send + Sync>(
    codes: &ConfirmCodes<V>,
    pool: &PgPool,
    (ip, person, pick): (IpAddr, Uuid, Uuid),
    (now, threshold): (Timestamp, i32),
) -> Result<CodeSent, PortalsError> {
    let Some(to) = codes.link_to(pool, person).await? else {
        return Ok(CodeSent::NoPhone);
    };
    let request = (ip, person, pick);
    if let Some(stop) =
        confirm_send_stop(pool, Purpose::ConfirmLink, request, (now, threshold)).await?
    {
        return Ok(stop);
    }
    let parts = [pick.to_string(), person.to_string(), now.to_string()];
    let key = IdempotencyKey::derive(
        &codes.key,
        "verify.link_code",
        &parts.each_ref().map(String::as_str),
    );
    let emailed = matches!(to, CodeTo::Email(_));
    let sent = codes
        .verify
        .send_code(&key, link_address(&to), to.channel())
        .await;
    drop(to);
    Ok(match (sent.is_ok(), emailed) {
        (false, _) => CodeSent::Failed,
        (true, true) => CodeSent::Emailed,
        (true, false) => CodeSent::Sent,
    })
}

/// SEC-020: Verify's answer to one code check, as [`check_confirm_code`] reads it: a 4xx ends
/// the code; no answer, a 5xx or an unreadable answer is [`CodeCheck::Unchecked`].
fn verdict(
    answer: Result<bool, AdapterError>,
    (id, purpose, pick, person): (i64, Purpose, Uuid, Uuid),
) -> CodeCheck {
    match answer {
        Ok(true) => CodeCheck::Right(ConfirmCodeProof::verified(id, purpose, (pick, person))),
        Ok(false) => CodeCheck::Wrong,
        Err(AdapterError::Vendor { status, .. }) if status < 500 => CodeCheck::Ended,
        Err(_) => CodeCheck::Unchecked,
    }
}

/// SEC-004, SEC-027, SEC-020, SEC-055, TXT-038, D-5315: the bound Confirm link code check,
/// against the same phone or sign-in address [`send_link_code`] used, after `admit_code_try` (per IP and per
/// `business`, 20 an hour each) admits the try. An empty address or a shared inbox is
/// [`CodeCheck::Ended`] if a challenge exists; an absent live challenge returns Wrong. No
/// `portals.code_try` row is written and no connection is held across Verify.
///
/// # Errors
/// [`PortalsError::Database`] when a limit, the address or the shared-inbox lookup fails.
pub async fn check_link_code<V: VerifyAdapter + Send + Sync>(
    codes: &ConfirmCodes<V>,
    pool: &PgPool,
    (ip, person, business, pick): (IpAddr, Uuid, Uuid, Uuid),
    code: &str,
    now: Timestamp,
) -> Result<CodeCheck, PortalsError> {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(CodeCheck::Missing);
    }
    let admitted = admit_code_try(pool, (ip, Some(business)), now).await;
    if matches!(
        admitted.map_err(|_| PortalsError::Database)?,
        Admission::Refused(_)
    ) {
        return Ok(CodeCheck::Limited);
    }
    let Some(id) = reserve_confirm_try(pool, Purpose::ConfirmLink, (pick, person), now)
        .await
        .map_err(|_| PortalsError::Database)?
    else {
        return Ok(CodeCheck::Wrong);
    };
    let Some(to) = codes.link_to(pool, person).await? else {
        return Ok(CodeCheck::Ended);
    };
    Ok(verdict(
        codes.verify.check_code(link_address(&to), code).await,
        (id, Purpose::ConfirmLink, pick, person),
    ))
}

/// SEC-055: consume a successful Confirm-link check with the same pick and actor in the
/// caller's transaction. A false result requires rollback, including any link consumption.
///
/// # Errors
/// [`PortalsError::Database`] when the challenge store fails.
pub async fn consume_confirm_link_code(
    tx: &mut PgConnection,
    proof: ConfirmCodeProof,
    who: (Uuid, Uuid),
    now: Timestamp,
) -> Result<bool, PortalsError> {
    proof
        .consume(tx, Purpose::ConfirmLink, who, now)
        .await
        .map_err(|_| PortalsError::Database)
}

/// The send and check of one [`ConfirmCodes`], whatever its Verify (SEC-027): `VerifyAdapter`
/// answers with `impl Future`, so the served route holds its codes behind this.
trait CodeDoor: Send + Sync {
    /// [`send_confirm_code`].
    fn send<'a>(
        &'a self,
        pool: &'a PgPool,
        to: (IpAddr, Uuid, Uuid),
        at: (Timestamp, i32),
    ) -> CodeFuture<'a, Result<CodeSent, PortalsError>>;

    /// [`check_confirm_code`].
    fn check<'a>(
        &'a self,
        pool: &'a PgPool,
        who: (IpAddr, Uuid, Uuid, Uuid),
        code: &'a str,
        now: Timestamp,
    ) -> CodeFuture<'a, Result<CodeCheck, PortalsError>>;
}

impl<V: VerifyAdapter + Send + Sync + 'static> CodeDoor for ConfirmCodes<V> {
    fn send<'a>(
        &'a self,
        pool: &'a PgPool,
        to: (IpAddr, Uuid, Uuid),
        at: (Timestamp, i32),
    ) -> CodeFuture<'a, Result<CodeSent, PortalsError>> {
        Box::pin(send_confirm_code(self, pool, to, at))
    }

    fn check<'a>(
        &'a self,
        pool: &'a PgPool,
        who: (IpAddr, Uuid, Uuid, Uuid),
        code: &'a str,
        now: Timestamp,
    ) -> CodeFuture<'a, Result<CodeCheck, PortalsError>> {
        Box::pin(check_confirm_code(self, pool, who, code, now))
    }
}

/// The served Confirm route's shared-inbox codes (SEC-027, D-5313): one [`ConfirmCodes`], whatever
/// its Verify, given to [`confirm_routes_with`].
#[derive(Clone)]
pub struct PressCodes(Arc<dyn CodeDoor>);

impl PressCodes {
    /// The route's codes from `codes`.
    #[must_use]
    pub fn new<V: VerifyAdapter + Send + Sync + 'static>(codes: ConfirmCodes<V>) -> Self {
        Self(Arc::new(codes))
    }
}

/// The served Confirm route (D-1480, D-3813, T261): the page, its `Accept: application/json`
/// state and the press.
pub const CONFIRM_ROUTE: &str = "/b/picks/{pick}/confirm";

/// SEC-027, D-5313: the Confirm page's "Text me a code" (T810).
pub const CONFIRM_SEND_ROUTE: &str = "/b/picks/{pick}/confirm/code";

/// D-3813: shown in place of the card form when the route has no settings part (dev and CI
/// without the keys, the door tests); a press then charges nothing.
pub const CARD_OFF_LINE: &str = "Card payments can't be taken right now.";

/// D-1871, D-3722: shown in place of the card form when the fee mode in force differs from the
/// one the pick's fee was fixed under; no PaymentIntent is opened.
pub const FEE_TERMS_LINE: &str = "The fee terms changed after the homeowner picked you, so you \
can't confirm this one. Nothing was charged.";

/// CON-029: the press reply for a job the homeowner paused, said only when no charge attempt
/// can still succeed.
const PAUSED_LINE: &str =
    "The homeowner has paused this job, so it can't be confirmed now. Nothing was charged.";

/// D-1871, D-3722: the press reply when the fee terms changed: the pick ended with no fee.
const FEE_TERMS_ENDED: &str = "The fee terms changed after the homeowner picked you, so you \
can't confirm this one. Nothing was charged and this pick is now closed.";

/// D-3813: the press reply without the settings part.
const CARD_OFF_REPLY: &str =
    "Card payments can't be taken right now. Nothing was charged. Try again later.";

/// SEC-027, D-3717: a shared inbox needs a fresh code, which this page can't send yet.
const CODE_LINE: &str = "This inbox is shared, so you need a code sent to your own phone to \
confirm. This page can't send that code. Nothing was charged.";

/// FEE-014: a paid press that carried no card.
const NO_CARD_LINE: &str =
    "Enter a card, then press \"Confirm and pay\" again. Nothing was charged.";

/// FEE-016: the attempt's state when nothing is charging and the pick still waits.
const NOT_CHARGED_LINE: &str = "Nothing was charged. Check your card and try again.";

/// FEE-012, PICK-022: a $0 Confirm, released through the production sink.
const CONFIRMED_LINE: &str =
    "Confirmed. No fee is due. The homeowner's details are in your portal.";

/// SEC-038, T541: the label of the step-up link a card change without a fresh code gets.
pub const SAVE_CODE_LABEL: &str = "Enter a code to save this card";

/// FEE-014, T541: a paid press whose card could not be stored.
const PAID_NOT_SAVED_LINE: &str = "Payment sent, but we couldn't save your card. You'll get the \
homeowner's details as soon as Stripe confirms the payment.";

/// SEC-038, T541: a paid press changing the saved card without a fresh code.
const PAID_CODE_LINE: &str = "Payment sent. You already have a saved card, so we kept it. \
Changing it needs a code we sent to your phone or email in the last 5 minutes. You'll get the \
homeowner's details as soon as Stripe confirms the payment.";

/// FEE-014, T541: a press with the save box ticked that needs the bank's approval.
const APPROVE_NOT_SAVED_LINE: &str = "Your bank wants to check this payment. Follow the steps in \
the window your bank opens. We don't save a card that needs a bank check.";

/// FEE-048, T541: a $0 Confirm whose card was set up and stored.
const CONFIRMED_SAVED_LINE: &str = "Confirmed. No fee is due. Your card is saved for next time. \
The homeowner's details are in your portal.";

/// FEE-048, T541: a $0 Confirm whose card could not be set up or stored.
const CONFIRMED_NOT_SAVED_LINE: &str = "Confirmed. No fee is due, but we couldn't save your \
card. The homeowner's details are in your portal.";

/// SEC-038, T541: a $0 Confirm changing the saved card without a fresh code.
const CONFIRMED_CODE_LINE: &str = "Confirmed. No fee is due. You already have a saved card, so \
we kept it. Changing it needs a code we sent to your phone or email in the last 5 minutes. The \
homeowner's details are in your portal.";

/// The served route's settings part (D-3813, D-3717): Stripe's publishable key, the launch
/// instant and `LAFTLY_ID_SECRET` (the idempotency and entity-key secret), which `main` builds.
#[derive(Clone)]
pub struct ConfirmSettings {
    /// `pk_test_…` or `pk_live_…`, public by design.
    pub publishable_key: String,
    /// The launch instant of FEE-010's launch window.
    pub launch: Timestamp,
    /// `LAFTLY_ID_SECRET`.
    pub secret: SecretString,
}

/// What [`ApprovalSecret::confirm_keeping_secret`] answers: the intent after the confirm and,
/// only while the bank must approve, its client secret.
pub type SecretAnswer<'a> = Pin<
    Box<
        dyn Future<Output = Result<(PaymentIntent, Option<SecretString>), AdapterError>>
            + Send
            + 'a,
    >,
>;

/// FEE-014, FEE-016, D-2076, D-3717, D-3719: one attempt's confirm with the client secret Stripe
/// answers it with, which `IntentStripe::confirm_intent` drops; `server` posts it (only `server`
/// may name the Stripe client). The secret comes from that confirm's own answer, never from
/// replaying the pick's PaymentIntent create, whose key Stripe forgets after about 24 hours (a
/// weekend's Confirm window), so a bank approval never makes a second PaymentIntent.
///
/// T541 (FEE-014, FEE-048, D-3892): the three calls of a card saved from the save box have
/// default bodies that save nothing: [`Self::confirm_saving`] confirms as
/// [`Self::confirm_keeping_secret`] (no `pm_…` comes back), and [`Self::read_card`] and
/// [`Self::set_up_card`] answer unavailable; `server`'s Stripe client overrides all three.
pub trait ApprovalSecret: Send + Sync {
    /// Confirms `intent` on-session with `payment_method` under one attempt's `key`.
    fn confirm_keeping_secret<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        intent: &'a str,
        payment_method: &'a str,
    ) -> SecretAnswer<'a>;

    /// FEE-048: the confirm with `setup_future_usage=off_session`, answering Stripe's own
    /// `payment_method` beside the intent; by default the plain confirm, naming no card.
    fn confirm_saving<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        intent: &'a str,
        payment_method: &'a str,
    ) -> Answer<'a, ConfirmedIntent> {
        Box::pin(async move {
            let (intent, client_secret) = self
                .confirm_keeping_secret(key, intent, payment_method)
                .await?;
            Ok(ConfirmedIntent {
                intent,
                client_secret,
                payment_method: None,
            })
        })
    }

    /// FEE-014: the type, brand and last four Stripe reports for a charge `ch_…` or a
    /// `pm_…`; by default unavailable.
    fn read_card<'a>(&'a self, _id: &'a str) -> Answer<'a, CardFacts> {
        Box::pin(async { Err(AdapterError::NotSent) })
    }

    /// FEE-011, D-6225 (T929): [`Self::read_card`] with Stripe's card fingerprint; by default
    /// that read with no fingerprint (no key recorded). `server`'s Stripe client overrides it.
    fn read_card_with_fingerprint<'a>(&'a self, id: &'a str) -> Answer<'a, CardRead> {
        Box::pin(async move {
            let facts = self.read_card(id).await?;
            Ok(CardRead {
                facts,
                fingerprint: None,
            })
        })
    }

    /// FEE-048: creates and confirms a $0 Confirm's SetupIntent from `form` with
    /// `payment_method`; by default unavailable.
    fn set_up_card<'a>(
        &'a self,
        _key: &'a IdempotencyKey,
        _form: &'a [(&'a str, &'a str)],
        _payment_method: &'a str,
    ) -> Answer<'a, SetUpIntent> {
        Box::pin(async { Err(AdapterError::NotSent) })
    }
}

/// What a saved-card call of [`ApprovalSecret`] answers (T541).
pub type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, AdapterError>> + Send + 'a>>;

/// FEE-014, D-3719: the Stripe client one press charges through: `stripe` for every call but the
/// confirm, which goes through `approval`, keeping its answer and client secret (L-3202).
/// With `saving` (FEE-048, T541) the confirm goes through [`ApprovalSecret::confirm_saving`] and
/// a succeeded answer's `pm_…` and `latest_charge` are `kept`.
struct Catching<'a, S> {
    stripe: &'a S,
    approval: &'a dyn ApprovalSecret,
    answered: Mutex<Option<(PaymentIntent, Option<SecretString>)>>,
    saving: bool,
    kept: Mutex<Option<(String, String)>>,
}

impl<S: PaymentsAdapter + Sync> PaymentsAdapter for Catching<'_, S> {
    async fn create_customer(
        &self,
        key: &IdempotencyKey,
        business_id: &str,
    ) -> Result<String, AdapterError> {
        self.stripe.create_customer(key, business_id).await
    }

    async fn create_payment_intent(
        &self,
        key: &IdempotencyKey,
        charge: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        self.stripe.create_payment_intent(key, charge).await
    }

    async fn fetch_payment_intent(&self, id: &str) -> Result<PaymentIntent, AdapterError> {
        self.stripe.fetch_payment_intent(id).await
    }

    async fn create_refund(
        &self,
        key: &IdempotencyKey,
        intent: &str,
    ) -> Result<String, AdapterError> {
        self.stripe.create_refund(key, intent).await
    }

    async fn send_refund(
        &self,
        key: &IdempotencyKey,
        intent: &str,
    ) -> Result<StripeRefund, AdapterError> {
        self.stripe.send_refund(key, intent).await
    }

    async fn read_refund(&self, id: &str) -> Result<StripeRefund, AdapterError> {
        self.stripe.read_refund(id).await
    }
}

impl<S: IntentStripe + Sync> IntentStripe for Catching<'_, S> {
    async fn create_intent(
        &self,
        key: &IdempotencyKey,
        customer: &str,
        amount_cents: u32,
        pick_id: &str,
    ) -> Result<String, AdapterError> {
        self.stripe
            .create_intent(key, customer, amount_cents, pick_id)
            .await
    }

    async fn customer_intents(
        &self,
        customer: &str,
        since: Timestamp,
    ) -> Result<Vec<ListedIntent>, AdapterError> {
        self.stripe.customer_intents(customer, since).await
    }

    async fn confirm_intent(
        &self,
        key: &IdempotencyKey,
        intent: &str,
        payment_method: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        let approval = self.approval;
        let answer = if self.saving {
            approval.confirm_saving(key, intent, payment_method).await?
        } else {
            let (intent, client_secret) = approval
                .confirm_keeping_secret(key, intent, payment_method)
                .await?;
            ConfirmedIntent {
                intent,
                client_secret,
                payment_method: None,
            }
        };
        let paid = answer.intent.status == "succeeded";
        let charge = answer.intent.latest_charge.clone().filter(|_| paid);
        if let (Some(method), Some(charge)) = (answer.payment_method, charge) {
            keep(&self.kept, (method, charge));
        }
        // Kept, so a later database failure never loses Stripe's answer (L-3202).
        Ok(self.caught(answer.intent, answer.client_secret))
    }
}

/// The Confirm route uses Stripe webhook hooks and optional settings (D-3744, D-3813).
pub struct ConfirmRoute<S, R> {
    /// The Stripe webhook's state.
    pub hooks: Arc<StripeWebhook<S, R>>,
    /// `main`'s settings part; none serves the page with [`CARD_OFF_LINE`] and charges nothing.
    pub settings: Option<ConfirmSettings>,
    /// Each attempt's confirm, keeping a bank approval's client secret from its own answer.
    pub approval: Arc<dyn ApprovalSecret>,
}

struct Served<S, R> {
    route: Arc<ConfirmRoute<S, R>>,
    security: WebSecurity,
    codes: Option<PressCodes>,
    terms: Option<ConfirmTerms<'static, &'static str>>,
}

impl<S, R> Clone for Served<S, R> {
    fn clone(&self) -> Self {
        Self {
            route: Arc::clone(&self.route),
            security: self.security.clone(),
            codes: self.codes.clone(),
            terms: self.terms,
        }
    }
}

impl<S, R> FromRef<Served<S, R>> for WebSecurity {
    fn from_ref(served: &Served<S, R>) -> Self {
        served.security.clone()
    }
}

/// PICK-021, FEE-016, SEC-012, SEC-019, SEC-034, SEC-042, D-3813: `GET` and `POST`
/// [`CONFIRM_ROUTE`] behind `no-store` and the cross-site refusal; only the page carries
/// [`StripeConfirmCsp`]. [`confirm_routes_with`] with no codes: a press that owes a shared-inbox
/// code is refused and "Text me a code" sends none.
pub fn confirm_routes<S, R>(route: ConfirmRoute<S, R>) -> Router
where
    S: IntentStripe + Send + Sync + 'static,
    R: ReleaseSink,
{
    confirm_routes_with(route, None)
}

/// SEC-027, SEC-014, D-5313: [`confirm_routes`] with the shared-inbox `codes`, and
/// `POST` [`CONFIRM_SEND_ROUTE`] behind the same layers.
pub fn confirm_routes_for_env<S, R>(
    (route, codes): (ConfirmRoute<S, R>, Option<PressCodes>),
    environment: Environment,
) -> Router
where
    S: IntentStripe + Send + Sync + 'static,
    R: ReleaseSink,
{
    let security = WebSecurity::new(route.hooks.pool.clone(), Arc::clone(&route.hooks.clock));
    let terms = ConfirmTerms::served(environment, route.hooks.mode);
    let state = Served::new(route, security.clone(), codes, terms);
    Router::new()
        .route(CONFIRM_ROUTE, get(load::<S, R>).post(press::<S, R>))
        .route(CONFIRM_SEND_ROUTE, post(send_code::<S, R>))
        .route_layer(from_fn(note_request_site))
        .with_state(state)
        .layer(from_fn(no_store))
        .layer(from_fn_with_state(security, refuse_cross_site))
}

/// FEE-011, D-151, D-6225 (T929): records `fingerprint` as the pick's business's entity key
/// through `payments::api::record_card_fingerprint` (digest only, a shared card after a free win
/// flagged for owner review there); `true` when recorded or when Stripe gave none.
async fn card_key(
    db: &mut PgConnection,
    secret: &SecretString,
    mine: &Mine,
    fingerprint: Option<&SecretString>,
) -> bool {
    let Some(fingerprint) = fingerprint else {
        return true;
    };
    let recorded = record_card_fingerprint(db, secret, mine.fee.business, fingerprint).await;
    if recorded.is_err() {
        tracing::warn!("saved card: card key not recorded");
    }
    recorded.is_ok()
}

/// SEC-019, SEC-048: [`not_found`] for the signed-in `who`, recorded as an `authz_denied` event
/// on [`CONFIRM_ROUTE`] under the per-client cap; a failure to record is logged once and never
/// changes the answer.
async fn denied(
    db: &mut PgConnection,
    site: Site,
    who: &BusinessPrincipal,
    now: Timestamp,
) -> Response {
    let kind = SecurityEventKind::AuthzDenied;
    if admit_security_event(kind, site.client, CONFIRM_ROUTE, now) {
        let event = SecurityEvent {
            kind,
            route: CONFIRM_ROUTE,
            request_id: site.request_id,
            actor_ref: Some(who.member()),
        };
        if let Err(error) = record_security_event(db, &event, now).await {
            event.log_failure(&error);
        }
    }
    not_found()
}

/// SEC-004: the answer to a request with no business person: 401, a link to sign in, no detail;
/// `server`'s business portal routes answer with this one copy (T517).
#[must_use]
pub fn signed_out() -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><title>Sign in</title></head><body><main>\
         <h1>Sign in to your business account</h1><p><a href=\"{SIGNIN_ROUTE}\">Sign in</a> to \
         see this page.</p></main></body></html>"
    );
    (StatusCode::UNAUTHORIZED, Html(page)).into_response()
}

/// SEC-019: the one not-found answer for another business's, a "Cards and quotes" member's or an
/// unknown pick.
fn not_found() -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><title>Page not found</title></head><body><main>\
         <h1>We can't find that page</h1><p>The link may be old, or it may be for a different \
         business account. <a href=\"{PORTAL_LINK}\">Go to your business home</a>.</p>\
         </main></body></html>"
    );
    (StatusCode::NOT_FOUND, Html(page)).into_response()
}

/// A failed read or write: a bare 500, logged once without values (R5).
fn failed() -> Response {
    tracing::warn!("confirm route failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// The pick as its own business sees it: the person and the fee fixed at the pick.
struct Mine {
    who: BusinessPrincipal,
    pick: Uuid,
    fee: StoredPickFee,
}

/// PICK-033, SEC-004, SEC-019, SEC-048: the signed-in owner or "Confirm and billing" member of
/// `pick`'s business, else the answer to send; a signed-in person's refusal is an `authz_denied`
/// event. The session and the event cap read `clock.real_now()`, never a test-control advance
/// (D-5836).
async fn mine(
    pool: &PgPool,
    jar: &CookieJar,
    (pick, site): (&str, Site),
    clock: &dyn Clock,
) -> Result<Mine, Box<Response>> {
    let real = clock.real_now();
    let mut db = pool.acquire().await.map_err(|_| Box::new(failed()))?;
    let who = match business_principal(&mut db, jar, real).await {
        Ok(Some(who)) => who,
        Ok(None) => return Err(Box::new(signed_out())),
        Err(_) => return Err(Box::new(failed())),
    };
    let Ok(pick) = Uuid::try_parse(pick) else {
        return Err(Box::new(denied(&mut db, site, &who, real).await));
    };
    let fee = pick_fee(&mut db, pick)
        .await
        .map_err(|_| Box::new(failed()))?;
    match fee.filter(|f| may_confirm(Some(&who), f.business.0)) {
        Some(fee) => Ok(Mine { who, pick, fee }),
        None => Err(Box::new(denied(&mut db, site, &who, real).await)),
    }
}

/// FEE-017, CON-029: in `tx`, the pick's job while it waits for Confirm (row locked) and whether
/// the homeowner paused it; `None` once it moved on.
async fn waiting(tx: &mut PgConnection, mine: &Mine) -> Result<Option<(Uuid, bool)>, ()> {
    let job = cant_take_job(tx, mine.pick, mine.fee.business.0).await;
    let Some(job) = job.map_err(|_| ())? else {
        return Ok(None);
    };
    let paused = paused_by_homeowner(tx, job).await.map_err(|_| ())?;
    Ok(Some((job, paused)))
}

/// A reply with no new press ID and no client secret.
const fn said(
    state: &'static str,
    message: &'static str,
    link: Option<&'static str>,
) -> PressReply {
    PressReply {
        state,
        message,
        next_press: None,
        client_secret: None,
        link,
        link_label: None,
    }
}

/// FEE-016, CON-029, D-3813: the attempt's state with no new attempt, in `tx`, which the caller
/// rolls back: `end_intent_unless_charging` locks the pick's PaymentIntent row and re-reads its
/// attempts, so "Nothing was charged" is said only while no attempt can still succeed.
async fn attempt_state(
    tx: &mut PgConnection,
    pick: Uuid,
    at: (Option<(Uuid, bool)>, Timestamp),
) -> Result<PressReply, ()> {
    let idle = end_intent_unless_charging(tx, pick, at.1).await;
    let fresh = Uuid::new_v4();
    Ok(match (idle.map_err(|_| ())?, at.0) {
        (false, _) => press_reply(&ChargeOutcome::Pending, fresh, None),
        (true, Some((_, true))) => said("ended", PAUSED_LINE, None),
        (true, Some((_, false))) => PressReply {
            next_press: Some(fresh),
            ..said("declined", NOT_CHARGED_LINE, None)
        },
        (true, None) => press_reply(&ChargeOutcome::MovedOn, fresh, None),
    })
}

/// Whether the request asks for the attempt's state as JSON (D-3813).
fn wants_json(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("application/json"))
}

/// `GET` [`CONFIRM_ROUTE`] (PICK-021, CON-029, FEE-047, OPS-037, D-3813): the page, or with
/// `Accept: application/json` the attempt's state, which opens nothing and stores nothing.
async fn load<S, R>(
    State(served): State<Served<S, R>>,
    jar: CookieJar,
    headers: HeaderMap,
    Extension(site): Extension<Site>,
    Path(pick): Path<String>,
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
    let answer = if wants_json(&headers) {
        state_json(&route.hooks.pool, &mine, now).await
    } else {
        page(&served, &mine, &jar, now, Visit::OPENING).await
    };
    let mut response = answer.unwrap_or_else(|()| failed());
    response
        .headers_mut()
        .insert(VARY, HeaderValue::from_static("accept"));
    response
}

/// D-3813: the attempt's state in the press reply's shape, never a client secret; every write
/// of the read is rolled back.
async fn state_json(pool: &PgPool, mine: &Mine, now: Timestamp) -> Result<Response, ()> {
    let mut tx = pool.begin().await.map_err(|_| ())?;
    let at = waiting(&mut tx, mine).await?;
    let reply = attempt_state(&mut tx, mine.pick, (at, now)).await?;
    tx.rollback().await.map_err(|_| ())?;
    Ok(Json(reply).into_response())
}

/// What the page shows beside the facts: the line in place of the card section and a waiver.
type Shown = (Option<&'static str>, Option<NoFee>);

/// One showing of the page (D-5313): whether it is the `GET`, which stamps the opening and opens
/// the PaymentIntent, and the last "Text me a code" line for the code step.
#[derive(Clone, Copy)]
struct Visit {
    opening: bool,
    sent: Option<&'static str>,
}

impl Visit {
    /// The `GET`: it stamps and opens, and no code was asked for yet.
    const OPENING: Self = Self {
        opening: true,
        sent: None,
    };
}

/// The page for `mine` (PICK-021, CON-029, OPS-037, SEC-027): on the `GET` a waiting pick stamps
/// the pick notice's first opening; a paused one gets the refusal; one that moved on shows the
/// attempt's state; the code step shows whenever [`confirm_code_needed`] says a code is owed.
async fn page<S, R>(
    served: &Served<S, R>,
    mine: &Mine,
    jar: &CookieJar,
    now: Timestamp,
    visit: Visit,
) -> Result<Response, ()>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let (route, terms) = (&served.route, served.terms.ok_or(())?);
    let mut tx = route.hooks.pool.begin().await.map_err(|_| ())?;
    let at = waiting(&mut tx, mine).await?;
    let (shown, paused) = match at {
        Some((job, false)) => {
            if visit.opening {
                let member = mine.who.member();
                let opened = open_confirm_page(&mut tx, (mine.fee.business.0, job, member), now);
                opened.await.map_err(|_| ())?;
            }
            tx.commit().await.map_err(|_| ())?;
            (card_section(route, mine, now, visit.opening).await?, false)
        }
        Some((_, true)) => {
            // L-0244: ends the job's lock and gives the connection back before the next one.
            tx.rollback().await.map_err(|_| ())?;
            ((None, None), true)
        }
        None => {
            let reply = attempt_state(&mut tx, mine.pick, (None, now)).await?;
            tx.rollback().await.map_err(|_| ())?;
            ((Some(reply.message), None), false)
        }
    };
    let mut db = route.hooks.pool.acquire().await.map_err(|_| ())?;
    let number = job_number(&mut db, mine.fee.job).await.map_err(|_| ())?;
    let owed = confirm_code_needed(&mut db, mine.who.member(), true).await;
    let code = owed.map_err(|_| ())?.then_some(CodeStep {
        line: visit.sent,
        error: None,
    });
    let key = route.settings.as_ref().map(|s| s.publishable_key.clone());
    let csrf = csrf_token(jar).ok_or(())?;
    let csrf_key = (csrf, key.unwrap_or_default(), PageTerms::from(terms));
    let answers = bank_answer_pairs(&mut db, mine.fee.job)
        .await
        .map_err(|_| ())?;
    served_page(mine, (number, paused, code), shown, csrf_key, &answers)
}

/// The tier a stored fee of `cents` is (FEE-001).
fn tier_of(cents: u64) -> Option<Tier> {
    [Tier::Small, Tier::Medium, Tier::Large]
        .into_iter()
        .find(|t| t.cents() == cents)
}

/// FEE-005, D-1871: the fee fixed at the pick, as the page shows it; no stored basis exists, so
/// the page shows none (D-3717).
fn shown_fee(fee: &StoredPickFee) -> Fee {
    match tier_of(fee.cents).filter(|_| fee.charged) {
        Some(tier) => Fee::Charged { basis: None, tier },
        None => Fee::FeeFree { basis: None },
    }
}

/// FEE-005, D-3717: the stored fee as the [`PickedFee`] `waive_at_confirm` reads (its amount
/// only), rebuilt through `fee_at_pick` with the stored tier as a flat edit.
fn picked_fee(fee: &StoredPickFee) -> Option<PickedFee> {
    let job = PeriodJob {
        job: FeeJob {
            diagnostic_visit: false,
            visit_tier: VisitTier::DEFAULT,
            fee_free: !fee.charged,
        },
        service: Service::NotRecurring,
        cap: RecurringCap::DEFAULT,
    };
    let tier = tier_of(fee.cents);
    if fee.charged && tier.is_none() {
        return None;
    }
    fee_at_pick(FeeQuote::Fixed(fee.cents), None, job, FeeMode::Flat, tier).ok()
}

/// Renders the served page with the Confirm route's CSP marker (SEC-012, D-3813).
fn served_page(
    mine: &Mine,
    (job_number, paused, code): (i64, bool, Option<CodeStep>),
    (card_off, waived): Shown,
    (csrf, stripe_key, terms): (String, String, PageTerms),
    answers: &[(String, String)],
) -> Result<Response, ()> {
    let facts = ConfirmFacts {
        pick: mine.pick,
        job_number,
        fee: shown_fee(&mine.fee),
        waived,
        terms_version: mine.fee.terms_version,
        paused,
        press: Uuid::new_v4(),
        csrf,
        stripe_key,
    };
    let html = render_page((&facts, terms), (code, None), card_off, answers).map_err(|_| ())?;
    Ok((StripeConfirmCsp, Html(html)).into_response())
}

/// D-1871, D-3722, D-3813, FEE-047: the fee-terms line when the mode in force differs from the
/// pick's (no PaymentIntent), the card-off line without settings or when Stripe can't be
/// reached; else the $0 decision as it stands (rolled back) and, for a fee, the pick's one
/// PaymentIntent opened when `opening` (the `GET`; "Text me a code" opens nothing, D-5313).
async fn card_section<S, R>(
    route: &ConfirmRoute<S, R>,
    mine: &Mine,
    now: Timestamp,
    opening: bool,
) -> Result<Shown, ()>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let pool = &route.hooks.pool;
    let mut db = pool.acquire().await.map_err(|_| ())?;
    let terms = fee_terms_in_force(&mut db).await.map_err(|_| ())?;
    let emergency = laftly_jobs::api::current(&mut db, mine.fee.job)
        .await
        .map_err(|_| ())?
        .emergency;
    drop(db);
    if terms.mode() != mine.fee.mode {
        return Ok((Some(FEE_TERMS_LINE), None));
    }
    let Some(settings) = &route.settings else {
        return Ok((Some(CARD_OFF_LINE), None));
    };
    let waived = waiver_now(pool, mine, settings).await?;
    if waived.is_some() || !mine.fee.charged || !opening {
        return Ok((None, waived));
    }
    let press = press_of(mine, "", Uuid::nil(), emergency).ok_or(())?;
    let (stripe, secret) = (&route.hooks.stripe, &settings.secret);
    let opened = match ensure_customer(pool, stripe, secret, mine.fee.business).await {
        Ok(_) => open_intent(pool, stripe, secret, &press, now).await.is_ok(),
        Err(_) => false,
    };
    Ok((if opened { None } else { Some(CARD_OFF_LINE) }, None))
}

/// FEE-010, FEE-013: the waiver a press would record now, decided in a rolled-back transaction.
async fn waiver_now(
    pool: &PgPool,
    mine: &Mine,
    settings: &ConfirmSettings,
) -> Result<Option<NoFee>, ()> {
    let picked = picked_fee(&mine.fee).ok_or(())?;
    let mut tx = pool.begin().await.map_err(|_| ())?;
    let jobs = her_jobs(&mut tx, mine.fee.job).await?;
    let decided = decide_at_confirm(
        &mut tx,
        &settings.secret,
        confirmed(mine, &picked, &jobs),
        Some(settings.launch),
    );
    let decided = decided.await;
    tx.rollback().await.map_err(|_| ())?;
    Ok(match decided {
        Ok(ConfirmFee::NoFee(Waiver::FreeFirstWin { .. })) => Some(NoFee::FreeFirstWin),
        Ok(ConfirmFee::NoFee(Waiver::Repeat(_))) => Some(NoFee::RepeatCustomer),
        Ok(_) | Err(ConfirmWaiverError::FreeWin(FreeWinError::Race)) => None,
        Err(_) => return Err(()),
    })
}

/// FEE-013, D-3719: the jobs of the homeowner who made the pick (her vault contact's, read
/// through `intake::api::job_homeowner` and `jobs_of_contact`), so `confirm_waiver` finds a
/// repeat customer; none when no open request opened the job. Intake includes ALSO-reply jobs
/// (INT-032, D-5319).
async fn her_jobs(conn: &mut PgConnection, job: Uuid) -> Result<Vec<Uuid>, ()> {
    let Some(her) = job_homeowner(conn, job).await.map_err(|_| ())? else {
        return Ok(Vec::new());
    };
    jobs_of_contact(conn, her.contact).await.map_err(|_| ())
}

/// FEE-013: the pick for `confirm_waiver`: its own business and job, and `jobs`, the homeowner's
/// jobs from [`her_jobs`].
const fn confirmed<'a>(mine: &Mine, picked: &'a PickedFee, jobs: &'a [Uuid]) -> ConfirmedPick<'a> {
    ConfirmedPick {
        pick: mine.pick,
        business: mine.fee.business,
        job: mine.fee.job,
        picked,
        same_customer_jobs: jobs,
    }
}

/// FEE-005, FEE-016, D-1871: the press of exactly the stored fee, with `card` and press `id`.
fn press_of<'a>(mine: &Mine, card: &'a str, id: Uuid, emergency: bool) -> Option<Press<'a>> {
    Some(Press {
        pick: mine.pick,
        business: mine.fee.business,
        job: mine.fee.job,
        amount_cents: u32::try_from(mine.fee.cents).ok()?,
        payment_method: card,
        press: id,
        emergency,
        now: PickNow::Payable,
    })
}

/// The Confirm form's fields (FEE-016, SEC-042); an unknown field is a 422 (SEC-010).
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
struct PressForm {
    csrf: String,
    press: String,
    payment_method: String,
    code: String,
    save_card: String,
    terms_hash: String,
    /// The $0 form sets this flag so that a saved card is never used to pay
    /// after the fee changes. It can only stop a charge. The amount and
    /// eligibility still come from the server on every submission.
    free_preview: bool,
}

/// "Text me a code"'s one field (SEC-042); an unknown field is a 422 (SEC-010).
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CodeForm {
    #[serde(default)]
    csrf: String,
}

impl CsrfField for CodeForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// One press: its ID, the posted card (used only for the charge or the $0 SetupIntent, never
/// stored), whether the save box was ticked (FEE-014, FEE-015) and the time.
#[derive(Clone, Copy)]
struct Attempt<'a> {
    terms: ConfirmTerms<'static, &'static str>,
    id: Uuid,
    card: &'a str,
    save: bool,
    /// The page offered a no-fee confirmation.
    free_preview: bool,
    now: Timestamp,
    /// The business has a Stripe customer (asked before the press's transaction, D-4349).
    customer: bool,
    /// This press's own shared-inbox code was checked right (SEC-027, D-5313).
    code_passed: Option<ConfirmCodeProof>,
}

impl CsrfField for PressForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// `POST` [`CONFIRM_ROUTE`] (FEE-014, FEE-016, FEE-041, CON-029, SEC-027, TERMS-033, D-3813):
/// one press, answered as JSON; without the settings part nothing is charged.
async fn press<S, R>(
    State(served): State<Served<S, R>>,
    jar: CookieJar,
    Extension(site): Extension<Site>,
    Path(pick): Path<String>,
    CsrfForm(form): CsrfForm<PressForm>,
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
    let Ok(id) = Uuid::try_parse(&form.press) else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let Some(settings) = &route.settings else {
        return Json(said("try_later", CARD_OFF_REPLY, None)).into_response();
    };
    let Some(terms) = served.terms.filter(|t| t.digest() == form.terms_hash) else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let code_passed = match code_gate(&served, &mine, (site, &form.code)).await {
        Ok(Ok(passed)) => passed,
        Ok(Err(reply)) => return Json(reply).into_response(),
        Err(()) => return failed(),
    };
    let card = form.payment_method.as_str();
    let customer = match customer_for(route, &settings.secret, &mine, card).await {
        Ok(Some(customer)) => customer,
        Ok(None) => return Json(said("try_later", CARD_OFF_REPLY, None)).into_response(),
        Err(()) => return failed(),
    };
    let attempt = Attempt {
        terms,
        id,
        card,
        save: form.save_card == "yes",
        free_preview: form.free_preview,
        now,
        customer,
        code_passed,
    };
    match pressed(route, settings, &mine, attempt).await {
        Ok(reply) => Json(reply).into_response(),
        Err(()) => failed(),
    }
}

/// FEE-014, FEE-015, FEE-036, D-4349, D-6725: before the press's transaction opens, the
/// business's Stripe customer is made (`ensure_customer`, outside any transaction) when the press
/// carries a card or the business still owes the current card authorization, which
/// `payments.card_authorization` can only hold for a business with a customer. `None` (the
/// try-later reply; nothing recorded or charged) when the authorization is owed and Stripe
/// failed; else whether a card press has its customer.
async fn customer_for<S, R>(
    route: &ConfirmRoute<S, R>,
    secret: &SecretString,
    mine: &Mine,
    card: &str,
) -> Result<Option<bool>, ()>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let hooks = &route.hooks;
    let paid = card.starts_with("pm_");
    let mut db = hooks.pool.acquire().await.map_err(|_| ())?;
    let checked = fee_terms_accepted(&mut db, mine.fee.business, mine.pick).await;
    drop(db);
    let owed = matches!(checked, Err(ConfirmError::NewAuthorizationNeeded));
    if !owed && !paid {
        return Ok(Some(false));
    }
    let made = ensure_customer(&hooks.pool, &hooks.stripe, secret, mine.fee.business).await;
    let made = made.is_ok();
    Ok((made || !owed).then_some(paid && made))
}

/// SEC-027, SEC-020, D-5313, PT-04: before the press's transaction opens and before any Stripe
/// call, the press's own code when one is owed: `Ok(None)` when none is owed, a bound proof when
/// Verify answered [`CodeCheck::Right`]; else the reply that charges nothing: that answer's
/// error, or with no codes configured the shared-inbox line. No connection is held across Verify.
/// The try admission counts at the route clock's `real_now()` (D-5836).
async fn code_gate<S, R>(
    served: &Served<S, R>,
    mine: &Mine,
    (site, code): (Site, &str),
) -> Result<Result<Option<ConfirmCodeProof>, PressReply>, ()> {
    let pool = &served.route.hooks.pool;
    let mut db = pool.acquire().await.map_err(|_| ())?;
    let owed = confirm_code_needed(&mut db, mine.who.member(), true).await;
    drop(db);
    if !owed.map_err(|_| ())? {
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
        .map_err(|_| ())?;
    Ok(match checked {
        CodeCheck::Right(proof) => Ok(Some(proof)),
        wrong => Err(said("declined", wrong.error().unwrap_or(CODE_LINE), None)),
    })
}

/// `POST` [`CONFIRM_SEND_ROUTE`] (SEC-027, SEC-014, SEC-042, D-5313): "Text me a code". Behind
/// the press's session, ownership, cross-site and CSRF checks, it texts a code only while one is
/// owed and the person may Confirm, then shows the page again with the code step and the send's
/// line; it changes nothing of the pick and opens no PaymentIntent.
async fn send_code<S, R>(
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
        return failed();
    }
    let Ok(sent) = code_sent(&served, &mine, site.client, route.hooks.clock.real_now()).await
    else {
        return failed();
    };
    let visit = Visit::after_code(sent);
    let page = page(&served, &mine, &jar, now, visit).await;
    page.unwrap_or_else(|()| failed())
}

/// SEC-027, SEC-014: texts `mine`'s person a code from `client` when one is owed and they may
/// Confirm, under the sign-in code's global threshold, and gives the send's line; with no codes
/// configured nothing is sent and the line says so; with none owed, nothing and no line.
async fn code_sent<S, R>(
    served: &Served<S, R>,
    mine: &Mine,
    client: IpAddr,
    now: Timestamp,
) -> Result<Option<&'static str>, ()> {
    let pool = &served.route.hooks.pool;
    let mut db = pool.acquire().await.map_err(|_| ())?;
    let owed = confirm_code_needed(&mut db, mine.who.member(), true).await;
    drop(db);
    let business = mine.fee.business.0;
    if !owed.map_err(|_| ())? || !mine.who.may(business, Need::ConfirmAndBilling) {
        return Ok(None);
    }
    let Some(PressCodes(codes)) = &served.codes else {
        return Ok(Some(CodeSent::Failed.line()));
    };
    let threshold = i32::try_from(VERIFY_DAILY_THRESHOLD).unwrap_or(i32::MAX);
    let to = (client, mine.who.member(), mine.pick);
    let sent = codes.send(pool, to, (now, threshold)).await;
    Ok(Some(sent.map_err(|_| ())?.line()))
}

/// The press after the route's checks, all in one transaction until the charge: the pick still
/// waits and is not paused (CON-029, else the attempt's state), no shared-inbox code is owed
/// unless this press's own code passed (SEC-027, D-5313), [`authorized`] passes (FEE-007, FEE-015;
/// a fee-mode switch ends the pick, D-3722), the license and account re-check passes (PICK-020, `confirm_moves::recheck`, which
/// ends the pick on a refusal), the terms row is stored (TERMS-033), then the $0 decision or the
/// charge.
async fn pressed<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    attempt: Attempt<'_>,
) -> Result<PressReply, ()>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let now = attempt.now;
    let mut tx = route.hooks.pool.begin().await.map_err(|_| ())?;
    let at = waiting(&mut tx, mine).await?;
    let Some((job, false)) = at else {
        let reply = attempt_state(&mut tx, mine.pick, (at, now)).await?;
        tx.rollback().await.map_err(|_| ())?;
        return Ok(reply);
    };
    if !consume_press_code(
        &mut tx,
        mine,
        attempt.code_passed,
        route.hooks.clock.real_now(),
    )
    .await
    .map_err(|_| ())?
    {
        return Ok(said("ended", CODE_LINE, None));
    }
    match authorized(&mut tx, mine, now).await {
        Ok(()) => {}
        Err(ConfirmError::FeeModeChanged) => return fee_terms_changed(tx, mine, job, now).await,
        Err(_) => return Err(()),
    }
    let mut tx = match recheck(tx, pressed_of(mine, job, now)).await? {
        Ok(tx) => tx,
        Err(outcome) => return Ok(press_reply(&outcome, Uuid::new_v4(), None)),
    };
    let people = (mine.fee.business.0, mine.who.member());
    let stored = record_confirm_terms(&mut tx, people, mine.pick, attempt.terms, now).await;
    stored.map_err(|_| ())?;
    decide_and_pay(route, settings, mine, tx, attempt).await
}

/// FEE-007, FEE-015, FEE-036, D-6725: `payments::api::may_confirm` for the press, paid or $0. Only
/// when it answers `NewAuthorizationNeeded` does the press record, in its own transaction, the
/// acceptance of the [`AUTHORIZATION_TEXT`] this page renders above its button, at the version
/// of the terms in force and the press time (`accept_authorization`), then check again; a
/// refusal after accepting is [`ConfirmError::Database`]. `FeeModeChanged` is answered first.
async fn authorized(
    tx: &mut PgConnection,
    mine: &Mine,
    now: Timestamp,
) -> Result<(), ConfirmError> {
    let (business, pick) = (mine.fee.business, mine.pick);
    match fee_terms_accepted(tx, business, pick).await {
        Err(ConfirmError::NewAuthorizationNeeded) => {}
        other => return other.map(|_| ()),
    }
    let terms = fee_terms_in_force(tx).await;
    let terms = terms.map_err(|_| ConfirmError::Database)?;
    let accepted = accept_authorization(tx, business, terms, AUTHORIZATION_TEXT, now).await;
    accepted.map_err(|_| ConfirmError::Database)?;
    let again = fee_terms_accepted(tx, business, pick).await;
    again.map(|_| ()).map_err(|_| ConfirmError::Database)
}

/// SEC-027, SEC-055: the shared-inbox gate and the one-use proof share the press transaction.
async fn consume_press_code(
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
            .map_err(|_| PortalsError::Database),
        None => Ok(!confirm_code_needed(tx, mine.who.member(), true).await?),
    }
}

/// The press of `mine`'s pick on `job` at `now`, for `confirm_moves`.
const fn pressed_of(mine: &Mine, job: Uuid, now: Timestamp) -> Pressed {
    Pressed {
        pick: mine.pick,
        job,
        business: mine.fee.business.0,
        now,
    }
}

/// D-4349: the answer to a press `confirm_moves::press_move` stopped, each as before the move
/// existed: the no-card line, "try later" for a pause (OPS-024) or no Stripe customer, and
/// "ended" for a job that moved on.
fn stopped(stop: Stop) -> PressReply {
    let outcome = match stop {
        Stop::NoCard => return said("declined", NO_CARD_LINE, None),
        Stop::Paused => ChargeOutcome::Paused,
        Stop::NoCustomer => ChargeOutcome::StripeDown,
        Stop::Ended => ChargeOutcome::MovedOn,
    };
    press_reply(&outcome, Uuid::new_v4(), None)
}

/// D-1871, D-3722, PICK-050: the fee mode changed after the pick: nothing is charged and the pick
/// ends at once with no fee through `end_for_fee_terms`, which queues her PICK-046 text when no
/// backup takes it; a `Backup::Done` ends nothing and answers the attempt's state.
async fn fee_terms_changed(
    mut tx: sqlx::Transaction<'static, sqlx::Postgres>,
    mine: &Mine,
    job: Uuid,
    now: Timestamp,
) -> Result<PressReply, ()> {
    let by = (Actor::Business(mine.fee.business.0), now);
    let ended = end_for_fee_terms(&mut tx, (mine.pick, job), false, by).await;
    if matches!(ended.map_err(|_| ())?, Backup::Done) {
        let reply = attempt_state(&mut tx, mine.pick, (Some((job, false)), now)).await?;
        tx.rollback().await.map_err(|_| ())?;
        return Ok(reply);
    }
    tx.commit().await.map_err(|_| ())?;
    Ok(said("ended", FEE_TERMS_ENDED, None))
}

/// FEE-010, FEE-013, FEE-016, PICK-022, D-4763, D-5158: a $0 decision ends the PaymentIntent the
/// page read opened, in the press's transaction and with no Stripe call (the intent is
/// unconfirmed and holds no funds), so `no_fee_release` clears the pick. `false` when a charge of
/// it may still succeed: the caller rolls the $0 row back, so no pick is both charged and waived.
async fn intent_ended(tx: &mut PgConnection, pick: Uuid, now: Timestamp) -> Result<bool, ()> {
    let ended = end_intent_unless_charging(tx, pick, now).await;
    ended.map_err(|_| ())
}

/// FEE-010 to FEE-013, FEE-016, FEE-045, PICK-022, D-3813, D-4349, D-4763: the $0 decision in the
/// press's transaction and the end of any PaymentIntent the page read opened ([`intent_ended`];
/// a charge in flight rolls the decision back and answers the attempt's state), then the job's move to Payment pending before it commits
/// (`confirm_moves::press_move`: always on a $0 Confirm, on a paid one only when a charge will be
/// attempted, JOB-014, OPS-024); after the commit, a $0 pick's one release through the
/// production sink, else the charge.
async fn decide_and_pay<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    mut tx: sqlx::Transaction<'static, sqlx::Postgres>,
    attempt: Attempt<'_>,
) -> Result<PressReply, ()>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let picked = picked_fee(&mine.fee).ok_or(())?;
    let jobs = her_jobs(&mut tx, mine.fee.job).await?;
    let pick = confirmed(mine, &picked, &jobs);
    let decided = decide_at_confirm(&mut tx, &settings.secret, pick, Some(settings.launch)).await;
    let paid = match decided {
        Ok(ConfirmFee::NoFee(_)) => None,
        // A card entered to save on a $0 page is not a paid confirmation.
        Ok(ConfirmFee::Charge) if attempt.free_preview => return Ok(review_fee()),
        Ok(ConfirmFee::Charge) => Some((attempt.card, attempt.customer)),
        Err(ConfirmWaiverError::FreeWin(FreeWinError::Race)) => return Ok(review_fee()),
        Err(_) => return Err(()),
    };
    if paid.is_none() && !intent_ended(&mut tx, mine.pick, attempt.now).await? {
        let reply = attempt_state(&mut tx, mine.pick, (None, attempt.now)).await?;
        tx.rollback().await.map_err(|_| ())?;
        return Ok(reply);
    }
    let pressed = pressed_of(mine, mine.fee.job, attempt.now);
    if let Some(stop) = press_move(tx, &route.hooks.pool, pressed, paid).await? {
        return Ok(stopped(stop));
    }
    if paid.is_some() {
        return charge(route, settings, mine, attempt).await;
    }
    let mut db = route.hooks.pool.acquire().await.map_err(|_| ())?;
    let released = release_no_fee(&mut db, &route.hooks.sink, pick).await;
    released.map_err(|_| ())?;
    drop(db);
    let (plan, saved) = plan_and_save_unpaid(route, settings, mine, attempt).await;
    let reply = said("confirmed", CONFIRMED_LINE, Some(PORTAL_LINK));
    Ok(with_save(reply, plan, saved))
}

/// FEE-014, FEE-016, FEE-041, FEE-047: one charge attempt of the stored fee through
/// `confirm_and_pay`, for a press with a card and a Stripe customer (`press_move` answered the
/// others); a bank approval carries the client secret of that confirm's own answer (D-3719),
/// nothing else does. A ticked save box whose card will be stored (T541, SEC-038, FEE-048)
/// confirms with `setup_future_usage=off_session` and, once paid, stores the card.
async fn charge<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    attempt: Attempt<'_>,
) -> Result<PressReply, ()>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let pool = &route.hooks.pool;
    let plan = save_plan(pool, mine, attempt).await;
    let (outcome, client, kept) = confirm_once(route, settings, mine, (plan, attempt)).await?;
    let saved = match (&outcome, kept) {
        (ChargeOutcome::Succeeded(_), Some((method, charge))) => {
            store_reported(
                route,
                mine,
                plan,
                (&method, &charge),
                (attempt.now, &settings.secret),
            )
            .await
        }
        _ => false,
    };
    let fresh = Uuid::new_v4();
    Ok(with_save(press_reply(&outcome, fresh, client), plan, saved))
}

/// What one confirm left: the outcome, a bank approval's client secret, and the paid card's
/// `pm_…` and charge as Stripe's answer named them (only when saving).
type Confirmed = (ChargeOutcome, Option<String>, Option<(String, String)>);

/// FEE-014, FEE-016, FEE-048: `confirm_and_pay` through [`Catching`], saving per `plan`.
async fn confirm_once<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    (plan, attempt): (SavePlan, Attempt<'_>),
) -> Result<Confirmed, ()>
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let emergency = {
        let mut db = route.hooks.pool.acquire().await.map_err(|_| ())?;
        laftly_jobs::api::current(&mut db, mine.fee.job)
            .await
            .map_err(|_| ())?
            .emergency
    };
    let press = press_of(mine, attempt.card, attempt.id, emergency).ok_or(())?;
    let catching = Catching {
        stripe: &route.hooks.stripe,
        approval: route.approval.as_ref(),
        answered: Mutex::new(None),
        saving: plan.stores(),
        kept: Mutex::new(None),
    };
    let paid = confirm_and_pay(
        &route.hooks.pool,
        &catching,
        &settings.secret,
        &press,
        attempt.now,
    );
    let paid = paid.await;
    let reconciled = reconcile_twice(&route.hooks.pool, mine.pick, attempt.now).await;
    let (intent, secret) = taken(catching.answered).unzip();
    let paid = stripes_answer(paid, intent.map(|i| (i.status, i.id)));
    let outcome = press_outcome(paid, reconciled)?;
    let client = secret.flatten().map(|kept| kept.expose_secret().to_owned());
    Ok((outcome, client, taken(catching.kept)))
}

use crate::models::lock_first_card;
use laftly_payments::api::{AttemptStatus, BusinessId};

/// Puts `value` in a [`Catching`] slot.
fn keep<T>(slot: &Mutex<Option<T>>, value: T) {
    *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(value);
}

impl<S> Catching<'_, S> {
    /// Keeps the confirm's own answer and any client secret; the answer goes on to the caller.
    fn caught(&self, intent: PaymentIntent, secret: Option<SecretString>) -> PaymentIntent {
        keep(&self.answered, (intent.clone(), secret));
        intent
    }
}

/// What a [`Catching`] slot caught.
fn taken<T>(slot: Mutex<Option<T>>) -> Option<T> {
    slot.into_inner().unwrap_or_else(PoisonError::into_inner)
}

/// FEE-014, FEE-016, FEE-037 (L-3202, L-3204): the press's result when the database failed after
/// Stripe `answered` this press's confirm with a status and its PaymentIntent: a payment sent, or
/// one waiting for the bank, keeps Stripe's answer. Its attempt stays stored as sent, so the webhook
/// or the next question to Stripe settles it and nothing here releases the pick. Every other error,
/// a decline and a failure before the confirm stay as they are.
fn stripes_answer(
    paid: Result<ChargeOutcome, ChargeError>,
    answered: Option<(String, String)>,
) -> Result<ChargeOutcome, ChargeError> {
    let answered = answered.map(|(status, intent)| (AttemptStatus::from_intent(&status), intent));
    match (paid, answered) {
        (Err(ChargeError::Database), Some((status, intent))) if status.sent_or_waiting() => {
            tracing::warn!("confirm press answered; storing Stripe's answer failed");
            Ok(status.outcome(None, &intent))
        }
        (paid, _) => paid,
    }
}

/// FEE-020, FEE-021, PICK-044 (L-0252): what the press came to is Stripe's answer, decided first.
/// The reconcile of a pick ended during the press runs after the money step
/// ([`reconcile_twice`]); its failure is logged and never drops that answer, so a bank approval
/// keeps its client secret and a success its reply. A success on a pick that ended is still
/// settled when its verified event reaches `server`'s release sink, which finds the pick left and
/// queues its one late-success refund (FEE-021, D-1547).
fn press_outcome(
    paid: Result<ChargeOutcome, ChargeError>,
    reconciled: Result<(), ()>,
) -> Result<ChargeOutcome, ()> {
    let outcome = match paid {
        Ok(outcome) => outcome,
        Err(ChargeError::Stripe) => ChargeOutcome::StripeDown,
        Err(_) => return Err(()),
    };
    if reconciled.is_err() {
        tracing::warn!("confirm press answered; the ended-pick reconcile after it failed");
    }
    Ok(outcome)
}

/// [`reconcile_ended_press`], tried once more when it fails (L-0252).
async fn reconcile_twice(pool: &PgPool, pick: Uuid, at: Timestamp) -> Result<(), ()> {
    match reconcile_ended_press(pool, pick, at).await {
        Err(()) => reconcile_ended_press(pool, pick, at).await,
        done => done,
    }
}

/// FEE-021, FEE-020, PICK-044: reconcile a pick ended during the Confirm press.
async fn reconcile_ended_press(pool: &PgPool, pick: Uuid, at: Timestamp) -> Result<(), ()> {
    let mut tx = pool.begin().await.map_err(|_| ())?;
    laftly_picks::api::end_intent_if_ended(&mut tx, pick, at)
        .await
        .map_err(|_| ())?;
    tx.commit().await.map_err(|_| ())
}

/// What a ticked save box does on this press (FEE-014, FEE-015, SEC-038, T541).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SavePlan {
    /// The box was not ticked.
    Not,
    /// No saved card yet: [`save_first_card`].
    New,
    /// A saved card exists and a step-up passed in the last 5 minutes: `change_saved_card`.
    Change,
    /// A saved card exists and no step-up passed: nothing is sent for saving.
    NeedsCode,
    /// The box's own reads failed (L-0251): nothing is sent for saving.
    Unread,
}

impl SavePlan {
    /// Whether the card is sent for saving (`setup_future_usage` or the $0 SetupIntent).
    const fn stores(self) -> bool {
        matches!(self, Self::New | Self::Change)
    }
}

/// SEC-038, FEE-014, FEE-048 (L-0251): the plan for `attempt`'s save box. It is read after the
/// press has moved the job, so a database error here, logged once, is [`SavePlan::Unread`] and
/// never stops the payment or the $0 answer; the reply says the card was not saved.
async fn save_plan(pool: &PgPool, mine: &Mine, attempt: Attempt<'_>) -> SavePlan {
    read_save_plan(pool, mine, attempt)
        .await
        .unwrap_or_else(|()| {
            tracing::warn!("saved card: the save box could not be checked");
            SavePlan::Unread
        })
}

/// [`save_plan`]'s reads; a change of a saved card without a fresh code is refused and logged by
/// `require_step_up` (an `authz_denied` event, kept apart from any transaction), and the payment
/// still goes ahead.
async fn read_save_plan(pool: &PgPool, mine: &Mine, attempt: Attempt<'_>) -> Result<SavePlan, ()> {
    if !attempt.save {
        return Ok(SavePlan::Not);
    }
    let mut db = pool.acquire().await.map_err(|_| ())?;
    let cards = saved_cards(&mut db, mine.fee.business.0).await;
    if cards.map_err(|_| ())?.is_empty() {
        return Ok(SavePlan::New);
    }
    let step = (SensitiveChange::SavedCard, CONFIRM_ROUTE);
    match require_step_up(&mut db, &mine.who, step, attempt.now).await {
        Ok(()) => Ok(SavePlan::Change),
        Err(StepUpError::NeedsCode) => Ok(SavePlan::NeedsCode),
        Err(StepUpError::Database) => Err(()),
    }
}

/// FEE-048, SEC-038, T541: a released $0 Confirm's save plan and whether its card was stored.
async fn plan_and_save_unpaid<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    attempt: Attempt<'_>,
) -> (SavePlan, bool)
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    let plan = save_plan(&route.hooks.pool, mine, attempt).await;
    let saved = save_unpaid(route, settings, mine, (plan, attempt)).await;
    (plan, saved)
}

/// FEE-048, FEE-036: a $0 Confirm's card set up through an off-session SetupIntent; the card
/// stored is the `pm_…` the SetupIntent names once `succeeded`, never the posted one, and a
/// `requires_action` answer saves nothing.
async fn save_unpaid<S, R>(
    route: &ConfirmRoute<S, R>,
    settings: &ConfirmSettings,
    mine: &Mine,
    (plan, attempt): (SavePlan, Attempt<'_>),
) -> bool
where
    S: IntentStripe + Send + Sync,
    R: ReleaseSink,
{
    if !plan.stores() || !attempt.card.starts_with("pm_") {
        return false;
    }
    let (pool, stripe, secret) = (&route.hooks.pool, &route.hooks.stripe, &settings.secret);
    let Ok(customer) = ensure_customer(pool, stripe, secret, mine.fee.business).await else {
        return false;
    };
    let request = SetupIntentRequest::for_customer(customer);
    let ids = [mine.pick.to_string(), attempt.id.to_string()];
    let key = IdempotencyKey::derive(secret, "confirm.save_card", &[&ids[0], &ids[1]]);
    let form = request.form();
    let set = route.approval.set_up_card(&key, &form, attempt.card).await;
    let Some(method) = set
        .ok()
        .filter(|set| set.status == "succeeded")
        .and_then(|set| set.payment_method)
    else {
        return false;
    };
    store_reported(route, mine, plan, (&method, &method), (attempt.now, secret)).await
}

/// FEE-014, FEE-015, SEC-038, D-073: stores `method` from Stripe's own report read for `read`
/// (the charge, or the method itself), with the FEE-015 authorization accepted `now`; a non-card
/// method, a bad field or a failed read stores nothing. The `pm_…` is never logged.
///
/// FEE-011, D-6225 (T929): a new or changed card's Stripe fingerprint is recorded first as the
/// business's `card-fingerprint` entity key ([`card_key`]); a card whose key cannot be recorded
/// is not stored, so no saved card is ever missing its key.
async fn store_reported<S, R>(
    route: &ConfirmRoute<S, R>,
    mine: &Mine,
    plan: SavePlan,
    (method, read): (&str, &str),
    (now, secret): (Timestamp, &SecretString),
) -> bool {
    let Ok(read) = route.approval.read_card_with_fingerprint(read).await else {
        tracing::warn!("saved card: Stripe's card read failed");
        return false;
    };
    let facts = &read.facts;
    let Ok(card) = SavedCard::new(method, &facts.method_type, &facts.brand, &facts.last4) else {
        return false;
    };
    let Ok(mut db) = route.hooks.pool.acquire().await else {
        return false;
    };
    let keyed = !plan.stores() || card_key(&mut db, secret, mine, read.fingerprint.as_ref()).await;
    let stored = keyed
        && match plan {
            SavePlan::New => save_first_card(&mut db, &mine.who, &card, now).await,
            SavePlan::Change => change_saved_card(&mut db, &mine.who, &card, now)
                .await
                .is_ok(),
            SavePlan::Not | SavePlan::NeedsCode | SavePlan::Unread => false,
        };
    if !stored {
        tracing::warn!("saved card: not stored");
    }
    stored
}

/// SEC-038, FEE-014, L-0253: stores `card` as the business's first saved card. The plan was made
/// before the Stripe call, so the saved cards are read again under the business's first-card lock:
/// once another press has saved one, this is a change of a saved card and needs its fresh code.
async fn save_first_card(
    db: &mut PgConnection,
    who: &BusinessPrincipal,
    card: &SavedCard,
    now: Timestamp,
) -> bool {
    let business = who.business();
    let Ok(mut tx) = sqlx::Connection::begin(&mut *db).await else {
        return false;
    };
    if lock_first_card(&mut tx, business).await.is_err() {
        return false;
    }
    let Ok(cards) = saved_cards(&mut tx, business).await else {
        return false;
    };
    if cards.is_empty() {
        let saved = save_card(&mut tx, BusinessId(business), card, now).await;
        return saved.is_ok() && tx.commit().await.is_ok();
    }
    tx.rollback().await.is_ok() && change_saved_card(db, who, card, now).await.is_ok()
}

/// T541 (FEE-014, SEC-038): `reply` with what became of a ticked save box: saved, not saved, or
/// not saved for want of a code (with the step-up page under [`SAVE_CODE_LABEL`]); a decline,
/// an end, an unticked box or a paid press whose card was stored keeps its words (TD-FEE-45's
/// journey pins a paid press's line, D-4711).
fn with_save(reply: PressReply, plan: SavePlan, saved: bool) -> PressReply {
    let code = plan == SavePlan::NeedsCode;
    let message = match (reply.state, plan, saved) {
        (_, SavePlan::Not, _) | ("waiting", _, true) => return reply,
        ("waiting", _, false) if code => PAID_CODE_LINE,
        ("waiting", _, false) => PAID_NOT_SAVED_LINE,
        ("approve", _, _) => APPROVE_NOT_SAVED_LINE,
        ("confirmed", _, true) => CONFIRMED_SAVED_LINE,
        ("confirmed", _, false) if code => CONFIRMED_CODE_LINE,
        ("confirmed", _, false) => CONFIRMED_NOT_SAVED_LINE,
        _ => return reply,
    };
    let to_code = code && !saved && reply.state != "approve";
    PressReply {
        message,
        link: if to_code {
            Some(BUSINESS_STEP_UP_ROUTE)
        } else {
            reply.link
        },
        link_label: to_code.then_some(SAVE_CODE_LABEL),
        ..reply
    }
}

/// CARD-023, PICK-022, PRIV-001: render only catalog wording for the job's own category.
/// Raw input and contact questions are never rendered.
///
/// # Errors
/// Returns an error when the job, bank or intake answers cannot be read.
pub async fn bank_answer_pairs(
    db: &mut sqlx::PgConnection,
    job: sqlx::types::Uuid,
) -> Result<Vec<(String, String)>, PortalsError> {
    let Some(facts) = laftly_jobs::api::job_facts(db, job)
        .await
        .map_err(|_| PortalsError::Database)?
    else {
        return Ok(Vec::new());
    };
    let bank = laftly_catalog::api::question_bank().map_err(|_| PortalsError::Database)?;
    let Some(set) = bank.sets.get(&facts.category) else {
        return Ok(Vec::new());
    };
    let answers = laftly_intake::api::job_answers(db, job)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok(set
        .questions
        .iter()
        .filter_map(|q| {
            let stored = answers.iter().find(|a| a.question == q.id)?;
            let wording = match stored.value.as_str() {
                "not_sure" => "Not sure",
                "text" if q.options_en.is_none() => "Typed an answer. The words aren't kept.",
                code => {
                    let index = code.parse::<usize>().ok()?.checked_sub(1)?;
                    q.options_en.as_ref()?.get(index)?.as_str()
                }
            };
            Some((
                laftly_quotes::api::final_gate(&q.en),
                laftly_quotes::api::final_gate(wording),
            ))
        })
        .collect())
}

/// SEC-027: standalone development router. The server supplies its environment
/// explicitly through [`confirm_routes_for_env`]. Only stand-ins may render a draft.
pub fn confirm_routes_with<S, R>(route: ConfirmRoute<S, R>, codes: Option<PressCodes>) -> Router
where
    S: IntentStripe + Send + Sync + 'static,
    R: ReleaseSink,
{
    confirm_routes_for_env((route, codes), Environment::Dev)
}

impl<S, R> Served<S, R> {
    fn new(
        route: ConfirmRoute<S, R>,
        security: WebSecurity,
        codes: Option<PressCodes>,
        terms: Option<ConfirmTerms<'static, &'static str>>,
    ) -> Self {
        Self {
            route: Arc::new(route),
            security,
            codes,
            terms,
        }
    }
}

impl Visit {
    fn after_code(sent: Option<&'static str>) -> Self {
        Self {
            opening: false,
            sent,
        }
    }
}

/// TERMS-033: the real route supplies the linked document. Standalone page previews
/// retain their caller's numeric version and have no submit-ready document digest.
struct PageTerms {
    version: String,
    digest: String,
}

impl From<&ConfirmFacts> for PageTerms {
    fn from(facts: &ConfirmFacts) -> Self {
        Self {
            version: facts.terms_version.to_string(),
            digest: String::new(),
        }
    }
}

impl From<ConfirmTerms<'static, &'static str>> for PageTerms {
    fn from(terms: ConfirmTerms<'static, &'static str>) -> Self {
        Self {
            version: terms.version.to_owned(),
            digest: terms.digest(),
        }
    }
}

/// FEE-010, FEE-011, L-0249: reload this pick to see the current decision.
fn review_fee() -> PressReply {
    let message = "Nothing was charged. Check the introduction fee again before confirming.";
    PressReply {
        next_press: Some(Uuid::new_v4()),
        link_label: Some("Review the fee"),
        ..said("try_later", message, Some("./confirm"))
    }
}

/// Both Confirm flows enforce the same send limits before opening a challenge.
/// A refused request never creates a row, and a spent challenge keeps its expiry.
async fn confirm_send_stop(
    pool: &PgPool,
    purpose: Purpose,
    (ip, person, pick): (IpAddr, Uuid, Uuid),
    (now, threshold): (Timestamp, i32),
) -> Result<Option<CodeSent>, PortalsError> {
    let admitted = admit_code_send(pool, (ip, Some(person)), (now, threshold)).await;
    if matches!(
        admitted.map_err(|_| PortalsError::Database)?,
        Admission::Refused(_)
    ) {
        return Ok(Some(CodeSent::Limited));
    }
    let available = open_confirm_challenge(pool, purpose, (pick, person), now)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok((!available).then_some(CodeSent::Exhausted))
}

#[cfg(test)]
mod tests {
    //! TD-FEE-25, TD-FEE-37, TD-FEE-40 and TD-PICK-08 page cases (fake data only).
    use laftly_payments::api::{ChargeOutcome, Fee, Tier};
    use sqlx::types::Uuid;

    use super::*;

    /// L-0249: a waiver conflict requires review, not an outage warning.
    #[test]
    fn a_lost_waiver_rechecks_the_fee_without_claiming_an_outage() {
        let retry = review_fee();
        let outage = stopped(Stop::NoCustomer);
        assert_eq!(retry.state, "try_later");
        assert!(retry.next_press.is_some());
        assert_eq!(retry.client_secret, None);
        assert_eq!(retry.link, Some("./confirm"));
        assert_eq!(retry.link_label, Some("Review the fee"));
        assert!(retry.message.contains("Nothing was charged"));
        assert!(retry.message.contains("Check the introduction fee again"));
        assert!(!retry.message.contains("minutes"));
        assert!(outage.message.contains("can't take payments"));
        assert_eq!(outage.link, None);
    }

    /// L-0252: Stripe's answer is the press's outcome even when the reconcile of a pick ended
    /// during the press fails after it: a bank approval keeps its approve reply (and so its
    /// client secret), a success stays a success; only Stripe's own failure answers change.
    #[test]
    fn a_failed_reconcile_never_drops_stripes_answer() {
        let by = Some(Timestamp::from_second(1_794_700_000).expect("time"));
        let answers = [
            ChargeOutcome::NeedsApproval(by),
            ChargeOutcome::Succeeded("pi_FakeL252".to_owned()),
            ChargeOutcome::Declined(by),
            ChargeOutcome::Pending,
        ];
        for answer in answers {
            let kept = press_outcome(Ok(answer.clone()), Err(()));
            assert_eq!(kept, Ok(answer));
        }
        let down = press_outcome(Err(ChargeError::Stripe), Err(()));
        assert_eq!(down, Ok(ChargeOutcome::StripeDown));
        assert_eq!(press_outcome(Err(ChargeError::Database), Ok(())), Err(()));
    }

    /// L-3202, L-3204: only a database failure after Stripe answered takes Stripe's word, and only
    /// for money sent or waiting for the bank.
    #[test]
    fn l3202_only_a_failure_after_stripe_takes_stripes_answer() {
        let after = |stripe: &str| {
            let answered = Some((stripe.to_owned(), "pi_FakeL3202".to_owned()));
            stripes_answer(Err(ChargeError::Database), answered)
        };
        let paid = ChargeOutcome::Succeeded("pi_FakeL3202".to_owned());
        assert_eq!(after("succeeded"), Ok(paid));
        assert_eq!(after("processing"), Ok(ChargeOutcome::Pending));
        let waits = ChargeOutcome::NeedsApproval(None);
        assert_eq!(after("requires_action"), Ok(waits));
        let lost = Err(ChargeError::Database);
        assert_eq!(after("requires_payment_method"), lost);
        assert_eq!(stripes_answer(Err(ChargeError::Database), None), lost);
        let answered = Some(("succeeded".to_owned(), "pi_FakeL3202".to_owned()));
        let other = stripes_answer(Err(ChargeError::FeeMismatch), answered);
        assert_eq!(other, Err(ChargeError::FeeMismatch));
    }

    fn facts(fee: Fee) -> ConfirmFacts {
        ConfirmFacts {
            pick: Uuid::from_u128(7),
            job_number: 1042,
            fee,
            waived: None,
            terms_version: 3,
            paused: false,
            press: Uuid::from_u128(9),
            csrf: "fake-csrf".to_owned(),
            stripe_key: "pk_test_fake".to_owned(),
        }
    }

    fn medium() -> Fee {
        Fee::Charged {
            basis: Some(100_000),
            tier: Tier::Medium,
        }
    }

    fn page(facts: &ConfirmFacts) -> String {
        confirm_page(facts).expect("the page renders")
    }

    #[test]
    fn td_fee_25_pick_021_the_page_shows_everything_before_one_pay_button() {
        let html = page(&facts(medium()));
        assert!(html.contains("Confirm job 1042"));
        assert!(html.contains(
            "Introduction fee by job size: $75. Your $1,000.00 quote makes this a medium job."
        ));
        assert!(html.contains(&REFUND_LINE.replace('\'', "&#39;")));
        assert!(html.contains("You're agreeing to business terms version 3."));
        assert_eq!(html.matches("<button").count(), 1);
        assert!(html.contains(">Confirm and pay $75</button>"));
        assert!(html.contains("data-paid=\"yes\""));
        assert!(html.contains("Go back"));
        assert!(html.contains("Can't take it"));
        assert!(!html.contains(FEE_FREE_LINE));
    }

    #[test]
    fn td_fee_40_the_save_box_is_unticked_with_its_authorization_text() {
        let html = page(&facts(medium()));
        let input = html.split("id=\"save-card\"").nth(1).expect("a save box");
        let tag = input.split('>').next().expect("the tag");
        assert!(!tag.contains("checked"));
        assert!(html.contains("<label for=\"save-card\">Save this card for next time</label>"));
        let end = AUTHORIZATION_TEXT
            .find(" for introduction fees.")
            .expect("FEE-015's wording");
        let line = &AUTHORIZATION_TEXT[..end];
        assert!(
            line.starts_with("I authorize ") && line.ends_with(" to save this card with Stripe")
        );
        assert!(html.contains(line));
    }

    #[test]
    fn td_fee_40_a_free_first_win_says_one_tap_and_confirms_without_a_fee() {
        let mut free = facts(medium());
        free.waived = Some(NoFee::FreeFirstWin);
        let html = page(&free);
        assert!(html.contains(">Confirm</button>"));
        assert!(!html.contains(">Confirm and pay"));
        assert!(html.contains("Next time it's one tap."));
        assert!(
            html.contains("data-paid=\"no\""),
            "the script posts no card unless saving"
        );
        assert!(
            !html
                .split("id=\"save-card\"")
                .nth(1)
                .expect("a save box")
                .split('>')
                .next()
                .expect("the tag")
                .contains("checked")
        );
    }

    #[test]
    fn td_fee_37_a_fee_free_job_type_says_no_introduction_fee() {
        let html = page(&facts(Fee::FeeFree {
            basis: Some(40_000),
        }));
        assert!(html.contains(FEE_FREE_LINE));
        assert!(html.contains(">Confirm</button>"));
        assert!(!html.contains(">Confirm and pay"));
        assert!(!html.contains("$0"));
    }

    #[test]
    fn td_fee_37_a_paused_job_refuses_confirm_with_no_form() {
        let mut paused = facts(medium());
        paused.paused = true;
        let html = page(&paused);
        assert!(html.contains("paused this job, so it can't be confirmed now"));
        assert!(!html.contains("<form"));
        assert!(!html.contains("<button"));
        assert!(!html.contains("js.stripe.com"));
    }

    #[test]
    fn td_sec_04_stripe_js_loads_from_stripe_only_on_this_page() {
        let html = page(&facts(medium()));
        assert!(html.contains("<script src=\"https://js.stripe.com/v3/\"></script>"));
        assert!(html.contains("/static/portals/confirm_pay.js"));
    }

    #[test]
    fn a_diagnostic_visit_names_the_visit_fee_size() {
        let html = page(&facts(Fee::Charged {
            basis: None,
            tier: Tier::Small,
        }));
        assert!(html.contains("$25. The price gets set on site, so the fee goes by this trade&#39;s usual visit fee: the small job."));
        let large = page(&facts(Fee::Charged {
            basis: Some(250_000),
            tier: Tier::Large,
        }));
        assert!(large.contains("$199. Your $2,500.00 quote makes this a large job."));
    }

    #[test]
    fn td_fee_25_a_decline_shows_at_once_and_the_next_press_is_a_new_attempt() {
        let fresh = Uuid::from_u128(11);
        let declined = press_reply(&ChargeOutcome::Declined(None), fresh, None);
        assert_eq!(declined.state, "declined");
        assert!(declined.message.starts_with("Your card was declined."));
        assert_eq!(declined.next_press, Some(fresh));
        let approve = press_reply(&ChargeOutcome::NeedsApproval(None), fresh, None);
        assert_eq!((approve.state, approve.next_press), ("approve", None));
    }

    #[test]
    fn fee_014_a_bank_approval_carries_the_client_secret_and_nothing_else_does() {
        let fresh = Uuid::from_u128(11);
        let secret = || Some("pi_fake_secret_fake".to_owned());
        let approve = press_reply(&ChargeOutcome::NeedsApproval(None), fresh, secret());
        assert_eq!(
            approve.client_secret.as_deref(),
            Some("pi_fake_secret_fake")
        );
        let declined = press_reply(&ChargeOutcome::Declined(None), fresh, secret());
        assert_eq!(declined.client_secret, None);
        let waiting = press_reply(&ChargeOutcome::Pending, fresh, secret());
        assert_eq!(waiting.client_secret, None);
    }

    #[test]
    fn fee_041_an_over_limit_answer_carries_the_portal_link() {
        let fresh = Uuid::from_u128(11);
        let over = press_reply(&ChargeOutcome::OverLimit, fresh, None);
        assert_eq!(over.link, Some(PORTAL_LINK));
        assert!(over.message.contains("change the limit in your portal"));
        assert_eq!(press_reply(&ChargeOutcome::MovedOn, fresh, None).link, None);
    }

    #[test]
    fn pick_022_a_success_answer_releases_nothing_by_itself() {
        let fresh = Uuid::from_u128(11);
        for outcome in [
            ChargeOutcome::Succeeded("pi_fake".to_owned()),
            ChargeOutcome::Pending,
        ] {
            let reply = press_reply(&outcome, fresh, None);
            assert_eq!(reply.state, "waiting");
            assert_eq!(reply.next_press, None);
        }
        let states: Vec<&str> = [
            ChargeOutcome::StripeDown,
            ChargeOutcome::Paused,
            ChargeOutcome::OverLimit,
            ChargeOutcome::MovedOn,
            ChargeOutcome::AlreadyPaid,
        ]
        .iter()
        .map(|o| press_reply(o, fresh, None).state)
        .collect();
        assert_eq!(states, ["try_later", "try_later", "ended", "ended", "paid"]);
    }

    /// TD-SEC-70 (SEC-038, FEE-014, T541, L-0255): each save outcome's words; only a change
    /// without a code links the step-up page, under its own label; a linkless reply stays
    /// linkless except that step-up exception; an existing portal link is kept otherwise;
    /// an unticked box, a decline or an end keep their words.
    #[test]
    fn td_sec_70_the_reply_says_what_became_of_the_card() {
        let cases = [
            ("waiting", SavePlan::New, true, "before"),
            ("waiting", SavePlan::NeedsCode, false, PAID_CODE_LINE),
            ("waiting", SavePlan::Change, false, PAID_NOT_SAVED_LINE),
            ("waiting", SavePlan::Unread, false, PAID_NOT_SAVED_LINE),
            (
                "approve",
                SavePlan::NeedsCode,
                false,
                APPROVE_NOT_SAVED_LINE,
            ),
            ("confirmed", SavePlan::Change, true, CONFIRMED_SAVED_LINE),
            ("confirmed", SavePlan::NeedsCode, false, CONFIRMED_CODE_LINE),
            ("confirmed", SavePlan::New, false, CONFIRMED_NOT_SAVED_LINE),
            ("declined", SavePlan::New, false, "before"),
            ("waiting", SavePlan::Not, false, "before"),
        ];
        for seeded in [None, Some(PORTAL_LINK)] {
            for (at, plan, saved, words) in cases {
                assert_save_words_and_link(at, plan, saved, words, seeded);
            }
            assert_an_end_keeps_its_words(seeded);
        }
        assert!(SavePlan::New.stores() && SavePlan::Change.stores());
        assert!(!SavePlan::Not.stores() && !SavePlan::NeedsCode.stores());
        assert!(!SavePlan::Unread.stores());
    }

    /// L-0304: an end's own words, such as "change the limit", survive every plan.
    fn assert_an_end_keeps_its_words(seeded: Option<&'static str>) {
        for at in ["ended", "try_later", "paid", "declined"] {
            for plan in [SavePlan::New, SavePlan::Change, SavePlan::NeedsCode] {
                assert_save_words_and_link(at, plan, true, "before", seeded);
                assert_save_words_and_link(at, plan, false, "before", seeded);
            }
        }
    }

    /// L-0255: `with_save` keeps a missing link missing, except the documented step-up exception.
    fn assert_save_words_and_link(
        at: &'static str,
        plan: SavePlan,
        saved: bool,
        words: &'static str,
        seeded: Option<&'static str>,
    ) {
        let reply = with_save(said(at, "before", seeded), plan, saved);
        assert_eq!(reply.message, words, "{at} {plan:?} {seeded:?}");
        let coded = plan == SavePlan::NeedsCode && matches!(at, "waiting" | "confirmed");
        let link = if coded {
            Some(BUSINESS_STEP_UP_ROUTE)
        } else {
            seeded
        };
        assert_eq!(reply.link, link, "{at} {plan:?} {seeded:?}");
        assert_eq!(
            reply.link_label,
            coded.then_some(SAVE_CODE_LABEL),
            "{at} {plan:?}"
        );
    }

    #[test]
    fn money_groups_thousands() {
        assert_eq!(money(123_456_789), "$1,234,567.89");
        assert_eq!(money(5), "$0.05");
    }

    fn person(business: u128, owner: bool, roles: (bool, bool)) -> BusinessPrincipal {
        BusinessPrincipal {
            member: Uuid::from_u128(0xb0),
            business: Uuid::from_u128(business),
            owner,
            roles,
            session: Uuid::new_v4(),
        }
    }

    /// TD-SEC-01, PICK-033: only the owner or a "Confirm and billing" member of the picked
    /// business may Confirm; a "Cards and quotes" member, another business or no session may not.
    #[test]
    fn only_owner_or_confirm_and_billing_of_the_picked_business_confirms() {
        let picked = Uuid::from_u128(0xb1);
        assert!(may_confirm(Some(&person(0xb1, true, (true, true))), picked));
        assert!(may_confirm(
            Some(&person(0xb1, false, (false, true))),
            picked
        ));
        assert!(!may_confirm(
            Some(&person(0xb1, false, (true, false))),
            picked
        ));
        assert!(!may_confirm(
            Some(&person(0xb2, true, (true, true))),
            picked
        ));
        assert!(!may_confirm(None, picked));
    }

    /// SEC-004 (T517): the one signed-out answer the confirm route and `server`'s business portal
    /// share is a 401 whose page links to sign-in.
    #[tokio::test]
    async fn signed_out_is_a_401_linking_to_sign_in_with_no_detail() {
        let answer = signed_out();
        assert_eq!(answer.status(), StatusCode::UNAUTHORIZED);
        let bytes = axum::body::to_bytes(answer.into_body(), usize::MAX)
            .await
            .expect("body");
        let page = String::from_utf8(bytes.to_vec()).expect("utf-8");
        assert!(page.contains(&format!("<a href=\"{SIGNIN_ROUTE}\">Sign in</a>")));
    }
}

#[cfg(test)]
pub(crate) mod real_time_tests {
    //! D-5836: the Confirm route reads its session at `real_now()` under an advanced
    //! test-control clock. Fake values only.

    use jiff::SignedDuration;
    use laftly_businesses::api::{add_owner, create};

    use super::*;
    use crate::business_auth::BUSINESS_SESSION_LIFE;
    use crate::models::insert_business_session;
    use crate::session::{Realm, current_session, start_session};

    /// `real_now()` stopped at the given instant and `now()` 40 days ahead of it, as the
    /// test-control offset clock (`ManualClock`'s `real_now()` equals its `now()`). Stopped, so no
    /// hour ends while a test runs (D-7661).
    pub(crate) struct Ahead(pub(crate) Timestamp);

    impl Clock for Ahead {
        fn now(&self) -> Timestamp {
            self.0
                .saturating_add(SignedDuration::from_hours(960))
                .unwrap_or(self.0)
        }

        fn real_now(&self) -> Timestamp {
            self.0
        }
    }

    /// SEC-004: a 30-day session started at real time still signs its owner in on a clock
    /// whose `now()` is past its end, so an unknown pick is the signed-in not-found answer.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn a_session_issued_at_real_time_is_still_accepted(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        let at = Timestamp::now();
        let business = create(&mut db, false, at).await.expect("business");
        let owner = add_owner(&mut db, business, Uuid::new_v4(), at).await;
        let login = (Realm::Business, owner.expect("owner"));
        let jar = start_session(&mut db, CookieJar::new(), login, BUSINESS_SESSION_LIFE, at).await;
        let jar = jar.expect("session");
        let session = current_session(&mut db, &jar, at).await.expect("read");
        let session = session.expect("live").id();
        insert_business_session(&mut db, session, business)
            .await
            .expect("named");
        drop(db);
        let site = Site {
            request_id: None,
            client: IpAddr::from([192, 0, 2, 8]),
        };
        let answer = mine(&pool, &jar, ("not-a-pick", site), &Ahead(at)).await;
        let status = answer.err().map(|r| r.status());
        assert_eq!(status, Some(StatusCode::NOT_FOUND));
    }
}
