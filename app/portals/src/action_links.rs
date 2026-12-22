//! Secure email action links for every former text keyword (T148; BIZ-038, SEC-025, SEC-026,
//! BIZ-028, BIZ-032, BIZ-033, CALL-011, A11Y-023, D-309, D-333).
//!
//! An action link is single-purpose, signed, bound to one person and one object, used once and
//! expiring (SEC-025). Its token is 256 OS-random bits; only the SHA256 of
//! `action:<kind>:<object>:<token>` is stored, in `portals.login_link` beside sign-in links (D-1955),
//! so a token for one kind or object never opens another, a token is never a sign-in link, and
//! removing a member voids their action links with their sign-in links (`run_member_removed`,
//! SEC-024). The row's `created_at` is set [`LINK_LIFE`] back so action links never count toward
//! the sign-in link limit (as D-1776's markers). Opening a link (`GET`) only reads
//! ([`open_action_link`]); only the page's button (`POST`) uses it ([`use_action_link`]), which
//! re-reads the member's roles in the caller's transaction. Quote and Hold act through the link
//! alone, Confirm through the link and a Verify code, every other action through a signed-in
//! session ([`UseBy`]). The token never reaches a log: the minted link is a [`SecretString`].
//! T199 (SEC-027): [`fresh_code_needed`] says when a Confirm press needs a fresh code (no
//! session, or "This inbox is shared" on); Quote and Hold never do.
//! T399 (D-3744): [`ActionGrant::issued_at`] gives the minting time back (`created_at` plus
//! [`LINK_LIFE`]), so the Approve route can refuse a link older than the phone's number.
//! T457 (SEC-004, SEC-027, D-3675, D-3889): [`confirm_link_code_page`] is the Confirm link's code
//! step (`confirm_link_code.html`), and [`confirm_link_session`] signs the link's own person in on
//! that device once their code was right, in the transaction that uses the link.
//! T714 (SEC-004, PICK-033, D-4425): [`mint_text_confirm_link`] makes the Confirm link sent by
//! text, stored under `action-text:confirm:<object>:<token>` (a prefix no path can produce), so
//! its grant is [`ActionGrant::text_started`] and [`confirm_link_session`] gives it
//! [`TEXT_CONFIRM_SESSION_LIFE`]. Every reader first refuses a token that is not 64 lower-case
//! hex characters, before anything is read or hashed.
//! T814 (SEC-026, D-5316): [`used_action_link`] names a used link's person, business and object
//! within its window while its member still has the role and its business has not left
//! (D-5758), reading only; [`action_done_page`] is
//! the "already used" page (`action_done.html`) a repeated press of most kinds shows.

use askama::Template;
use askhava_businesses::api::rules::next;
use askhava_businesses::api::{Event, Roles, business as business_record, members};
use askhava_core::api::brand;
use askhava_picks::api::{HoldAsk, hold_allowed};
use axum_extra::extract::cookie::CookieJar;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use secrecy::SecretString;
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::business_auth::{
    BUSINESS_SESSION_LIFE, BusinessPrincipal, LINK_LIFE, business_principal, well_formed,
};
use crate::confirm_pay::CodeStep;
use crate::models;
use crate::session::{PortalsError, Realm, current_session, start_session};

/// SEC-004, PICK-033, D-4425: a session started from a Confirm link sent by text lasts 30
/// minutes, not [`BUSINESS_SESSION_LIFE`].
pub const TEXT_CONFIRM_SESSION_LIFE: SignedDuration = SignedDuration::from_mins(30);

/// The route every action link opens; `GET` shows the page, `POST` acts (not served yet, D-1955).
pub const ACTION_ROUTE: &str = "/b/a/{kind}/{object}/{token}";

/// BIZ-038, D-333: the line every email with action links carries.
pub const OPEN_IN_BROWSER_LINE: &str =
    "If a link asks you to sign in, open it in your phone's browser (tap ⋯, then Open in browser).";

/// One business action a text keyword or reply could do (BIZ-038).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    /// The quote form for one job (PICK-040).
    Quote,
    /// The PICK-021 review step for one pick.
    Confirm,
    /// "Hold for 2 more hours" on one pick (PICK-043).
    Hold,
    /// "Away until" (BIZ-034).
    Away,
    /// "Pause job cards" (BIZ-028).
    Pause,
    /// "Resume" job cards (BIZ-028).
    Resume,
    /// "Busy for <n> days" (BIZ-028).
    Busy,
    /// "Link this phone" after a blocked call (CALL-011).
    LinkPhone,
    /// "Approve" a phone a member linked (BIZ-033).
    Approve,
    /// "Ask about a charge" (BIZ-032).
    AskCharge,
}

/// What an action link needs besides the link itself (BIZ-038, SEC-004).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseBy {
    /// The link alone acts: Quote (until the card's window ends) and Hold (until Confirm's).
    LinkAlone,
    /// The link plus a Verify code to that person's own phone or sign-in email: Confirm.
    LinkAndCode,
    /// A signed-in business session: every pause, busy setting, link, approval and question.
    Session,
}

impl ActionKind {
    /// Every action, in the BIZ-038 order.
    pub const ALL: [Self; 10] = [
        Self::Quote,
        Self::Confirm,
        Self::Hold,
        Self::Away,
        Self::Pause,
        Self::Resume,
        Self::Busy,
        Self::LinkPhone,
        Self::Approve,
        Self::AskCharge,
    ];

    /// The path segment naming the action in [`ACTION_ROUTE`].
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Quote => "quote",
            Self::Confirm => "confirm",
            Self::Hold => "hold",
            Self::Away => "away",
            Self::Pause => "pause",
            Self::Resume => "resume",
            Self::Busy => "busy",
            Self::LinkPhone => "link-phone",
            Self::Approve => "approve",
            Self::AskCharge => "ask-charge",
        }
    }

    /// The action a path segment names, or `None`.
    #[must_use]
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.slug() == slug)
    }

    /// BIZ-038, SEC-004, SEC-025: what besides the link the action needs.
    #[must_use]
    pub const fn use_by(self) -> UseBy {
        match self {
            Self::Quote | Self::Hold => UseBy::LinkAlone,
            Self::Confirm => UseBy::LinkAndCode,
            _ => UseBy::Session,
        }
    }

    /// BIZ-023, BIZ-028, BIZ-033, CALL-011, PICK-033, PICK-043: whether a person (the owner or a
    /// member with `roles`) may get and use this action. Quote needs "Cards and quotes"; Approve
    /// is the owner's alone; every other action needs "Confirm and billing", so a "Cards and
    /// quotes" member gets no Hold, Confirm or Pause link.
    #[must_use]
    pub fn allowed(self, owner: bool, roles: Roles) -> bool {
        match self {
            Self::Quote => owner || roles.cards_and_quotes(),
            Self::Approve => owner,
            _ => owner || roles.confirm_and_billing(),
        }
    }

    /// A11Y-023: link text naming the action and the job ("Confirm job 1042"), never "click here".
    #[must_use]
    pub fn link_text(self, job_number: &str) -> String {
        match self {
            Self::Quote => format!("Quote job {job_number}"),
            Self::Confirm => format!("Confirm job {job_number}"),
            Self::Hold => format!("Hold job {job_number} for 2 more business hours"),
            Self::Away => "Set the time you're back".to_owned(),
            Self::Pause => "Pause job cards".to_owned(),
            Self::Resume => "Resume job cards".to_owned(),
            Self::Busy => "Set Busy for 1 to 60 days".to_owned(),
            Self::LinkPhone => "Link this phone".to_owned(),
            Self::Approve => "Approve this phone".to_owned(),
            Self::AskCharge => format!("Ask about the charge for job {job_number}"),
        }
    }
}

/// The one person and one object a link is for (SEC-025).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionTarget {
    /// The action.
    pub kind: ActionKind,
    /// The object it acts on: the job (Quote), pick (Confirm, Hold), charge (Ask about a charge),
    /// phone link (Link this phone, Approve) or business (Away, Pause, Resume, Busy).
    pub object: Uuid,
    /// The team member the email goes to.
    pub member: Uuid,
    /// That member's business.
    pub business: Uuid,
}

/// The person a usable link was made for (SEC-025). Only [`use_action_link`] makes one, and it is
/// neither `Clone` nor `Copy`, so one used link gives one grant (rust-production R7).
#[derive(Debug, PartialEq, Eq)]
pub struct ActionGrant {
    member: Uuid,
    business: Uuid,
    issued_at: Timestamp,
    text_started: bool,
}

impl ActionGrant {
    /// The team member the link was emailed to.
    #[must_use]
    pub const fn member(&self) -> Uuid {
        self.member
    }

    /// Their business.
    #[must_use]
    pub const fn business(&self) -> Uuid {
        self.business
    }

    /// BIZ-033, D-3081, D-3744: when the link was minted (its stored `created_at` plus
    /// [`LINK_LIFE`], undoing the backdating that keeps it out of the sign-in link limits).
    #[must_use]
    pub const fn issued_at(&self) -> Timestamp {
        self.issued_at
    }

    /// SEC-004, PICK-033, D-4425: whether the link was minted by [`mint_text_confirm_link`] (true
    /// only when the token matched the text binding).
    #[must_use]
    pub const fn text_started(&self) -> bool {
        self.text_started
    }

    /// SEC-025: a signed-in person may act through a link only when it was emailed to them.
    #[must_use]
    pub fn same_person(&self, principal: &BusinessPrincipal) -> bool {
        self.member == principal.member() && self.business == principal.business()
    }
}

/// Why no link was made or a link did not work. No variant carries the token.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ActionLinkError {
    /// The person is not a current member, or their role doesn't allow the action.
    #[error("the person may not take this action")]
    NotAllowed,
    /// A Hold on an emergency job, an already-held pick or an Away-delayed one (PICK-043), at
    /// minting or at use.
    #[error("this pick can't be held")]
    NoHold,
    /// The link is unknown, used, voided, for another action or object, or past its end.
    #[error("the link has ended")]
    Ended,
    /// No token could be made or stored.
    #[error("the link store failed")]
    Store(#[from] PortalsError),
}

/// PICK-043, D-1956: a Hold needs the pick's current facts and `hold_allowed` to pass with
/// `roles`; every other action passes.
fn hold_ok(kind: ActionKind, hold: Option<HoldAsk>, roles: Roles) -> Result<(), ActionLinkError> {
    if kind != ActionKind::Hold {
        return Ok(());
    }
    let ask = hold.ok_or(ActionLinkError::NoHold)?;
    hold_allowed(HoldAsk { by: roles, ..ask }).map_err(|_| ActionLinkError::NoHold)
}

/// How a link was sent, which picks its stored binding's prefix (D-4425).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sent {
    /// By email: `action:<kind>:<object>:<token>`.
    Email,
    /// A Confirm link by text: `action-text:confirm:<object>:<token>`, a prefix no path makes.
    Text,
}

fn binding(kind: ActionKind, object: Uuid, token: &str, sent: Sent) -> String {
    let prefix = match sent {
        Sent::Email => "action",
        Sent::Text => "action-text",
    };
    format!("{prefix}:{}:{object}:{token}", kind.slug())
}

/// SEC-004, D-4425: the bindings a `kind` token may match, the email one first; only Confirm
/// has a text one.
const fn sends(kind: ActionKind) -> &'static [Sent] {
    match kind {
        ActionKind::Confirm => &[Sent::Email, Sent::Text],
        _ => &[Sent::Email],
    }
}

async fn current_roles(
    db: &mut PgConnection,
    member: Uuid,
    business: Uuid,
) -> Result<Option<(bool, Roles)>, ActionLinkError> {
    let team = members(db, business)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok(team
        .into_iter()
        .find(|m| m.id == member)
        .map(|m| (m.owner, m.roles)))
}

/// SEC-025, BIZ-038, PICK-043: makes the link for `target`, working until `ends`, as
/// `https://<domain>/b/a/<kind>/<object>/<token>`. A Hold link is made only when `hold` (the pick's
/// facts, with the member's roles) passes `picks::api::hold_allowed`.
///
/// # Errors
///
/// [`ActionLinkError::NotAllowed`] for a removed member or a role without the action,
/// [`ActionLinkError::NoHold`], [`ActionLinkError::Ended`] when `ends` is not after `now`, or
/// [`ActionLinkError::Store`].
pub async fn mint_action_link(
    db: &mut PgConnection,
    target: ActionTarget,
    hold: Option<HoldAsk>,
    span: (Timestamp, Timestamp),
) -> Result<SecretString, ActionLinkError> {
    mint(db, target, hold, span, Sent::Email).await
}

/// SEC-004, PICK-033, D-4425: makes the Confirm link sent by text for `target`, working until
/// `ends`, at the same `https://<domain>/b/a/confirm/<object>/<token>` as an emailed one, with
/// [`mint_action_link`]'s member, role and time checks, stored under the text binding so its
/// grant is [`ActionGrant::text_started`].
///
/// # Errors
///
/// [`ActionLinkError::NotAllowed`] for any kind but Confirm, a removed member or a role without
/// Confirm, [`ActionLinkError::Ended`] when `ends` is not after `now`, or
/// [`ActionLinkError::Store`].
pub async fn mint_text_confirm_link(
    db: &mut PgConnection,
    target: ActionTarget,
    span: (Timestamp, Timestamp),
) -> Result<SecretString, ActionLinkError> {
    if target.kind != ActionKind::Confirm {
        return Err(ActionLinkError::NotAllowed);
    }
    mint(db, target, None, span, Sent::Text).await
}

async fn mint(
    db: &mut PgConnection,
    target: ActionTarget,
    hold: Option<HoldAsk>,
    (now, ends): (Timestamp, Timestamp),
    sent: Sent,
) -> Result<SecretString, ActionLinkError> {
    let Some((owner, roles)) = current_roles(db, target.member, target.business).await? else {
        return Err(ActionLinkError::NotAllowed);
    };
    if !target.kind.allowed(owner, roles) {
        return Err(ActionLinkError::NotAllowed);
    }
    hold_ok(target.kind, hold, roles)?;
    if ends <= now {
        return Err(ActionLinkError::Ended);
    }
    let made = now
        .checked_sub(LINK_LIFE)
        .map_err(|_| PortalsError::BadLifetime)?;
    let token = models::new_link_token()?;
    let stored = binding(target.kind, target.object, &token, sent);
    let who = (target.member, target.business);
    models::insert_link(db, &stored, who, (made, ends)).await?;
    let (kind, object) = (target.kind.slug(), target.object);
    let domain = brand().domain();
    Ok(SecretString::from(format!(
        "https://{domain}/b/a/{kind}/{object}/{token}"
    )))
}

/// SEC-026: whether the `kind` link `token` for `object` is unused and unexpired at `now`. Reads
/// only: opening a link never acts or uses it up.
///
/// # Errors
///
/// [`ActionLinkError::Ended`] for any link that would not work; [`ActionLinkError::Store`].
pub async fn open_action_link(
    db: &mut PgConnection,
    (kind, object): (ActionKind, Uuid),
    token: &str,
    now: Timestamp,
) -> Result<(), ActionLinkError> {
    if !well_formed(token) {
        return Err(ActionLinkError::Ended);
    }
    for &sent in sends(kind) {
        if models::link_open(db, &binding(kind, object, token, sent), now).await? {
            return Ok(());
        }
    }
    Err(ActionLinkError::Ended)
}

/// SEC-026, OPS-037: the business of the unused, unexpired `kind` link `token` for `object` at
/// `now`; reads only, like [`open_action_link`]. The quote form checks with it that the notice it
/// stamps is that business's own (D-2412).
///
/// # Errors
///
/// [`ActionLinkError::Ended`] for any link that would not work; [`ActionLinkError::Store`].
pub(crate) async fn action_link_business(
    db: &mut PgConnection,
    (kind, object): (ActionKind, Uuid),
    token: &str,
    now: Timestamp,
) -> Result<Uuid, ActionLinkError> {
    Ok(unused_target(db, (kind, object), token, now)
        .await?
        .business)
}

/// SEC-014, SEC-025, SEC-026: identifies a live Quote link for admission without consuming it
/// or locking its row. Only [`use_action_link`] in the later submission transaction grants use.
///
/// # Errors
///
/// [`ActionLinkError::Ended`] for an invalid link, [`ActionLinkError::NotAllowed`] for a
/// member no longer allowed to quote, or [`ActionLinkError::Store`] for a failed read.
pub async fn quote_link_target(
    db: &mut PgConnection,
    job: Uuid,
    token: &str,
    now: Timestamp,
) -> Result<ActionTarget, ActionLinkError> {
    let target = unused_target(db, (ActionKind::Quote, job), token, now).await?;
    match current_roles(db, target.member, target.business).await? {
        Some((owner, roles)) if target.kind.allowed(owner, roles) => Ok(target),
        _ => Err(ActionLinkError::NotAllowed),
    }
}

/// The identity bound to an unused, unexpired link, before checking current roles.
async fn unused_target(
    db: &mut PgConnection,
    (kind, object): (ActionKind, Uuid),
    token: &str,
    now: Timestamp,
) -> Result<ActionTarget, ActionLinkError> {
    if !well_formed(token) {
        return Err(ActionLinkError::Ended);
    }
    for &sent in sends(kind) {
        let hash = Sha256::digest(binding(kind, object, token, sent).as_bytes()).to_vec();
        let row = sqlx::query!(
            "SELECT member_id, business_id FROM portals.login_link \
             WHERE token_sha256 = $1 AND used_at IS NULL AND expires_at > $2",
            hash,
            now.to_sqlx(),
        )
        .fetch_optional(&mut *db)
        .await
        .map_err(|_| PortalsError::Database)?;
        if let Some(row) = row {
            return Ok(ActionTarget {
                kind,
                object,
                member: row.member_id,
                business: row.business_id,
            });
        }
    }
    Err(ActionLinkError::Ended)
}

/// SEC-026, SEC-025, D-5316: the person, business and object of the `kind` link `token` for
/// `object` when it was already used and is still within its original window at `now`, its
/// member is still on the team, their business has not left (BIZ-051, D-5758) and their current
/// roles still allow `kind` (as [`use_action_link`] checks). It reads only and changes nothing; the server asks it on a bare
/// connection after a refused use rolled back, to answer a repeated press with its result.
///
/// # Errors
///
/// [`ActionLinkError::Ended`] for an unknown, unused, expired, wrong-kind or wrong-object token or
/// a member removed or without the role, or a business that left; [`ActionLinkError::Store`].
pub async fn used_action_link(
    db: &mut PgConnection,
    (kind, object): (ActionKind, Uuid),
    token: &str,
    now: Timestamp,
) -> Result<ActionTarget, ActionLinkError> {
    if !well_formed(token) {
        return Err(ActionLinkError::Ended);
    }
    for &sent in sends(kind) {
        let hash = Sha256::digest(binding(kind, object, token, sent).as_bytes()).to_vec();
        let row = sqlx::query!(
            "SELECT member_id, business_id FROM portals.login_link \
             WHERE token_sha256 = $1 AND used_at IS NOT NULL AND expires_at > $2",
            hash,
            now.to_sqlx(),
        )
        .fetch_optional(&mut *db)
        .await
        .map_err(|_| PortalsError::Database)?;
        let Some(row) = row else { continue };
        let (member, business) = (row.member_id, row.business_id);
        if has_left(db, business).await? {
            return Err(ActionLinkError::Ended);
        }
        return match current_roles(db, member, business).await? {
            Some((owner, roles)) if kind.allowed(owner, roles) => Ok(ActionTarget {
                kind,
                object,
                member,
                business,
            }),
            _ => Err(ActionLinkError::Ended),
        };
    }
    Err(ActionLinkError::Ended)
}

/// BIZ-051, BIZ-009, SEC-026, D-5758: whether `business` left (status `removed`, the one status
/// the BIZ-009 rules refuse a leave from). Leaving sets `used_at` on
/// every unused link of the business (`business_left::end_sessions`) without pressing it, so
/// [`used_action_link`] treats a left business's links as cancelled, never "already used".
async fn has_left(db: &mut PgConnection, business: Uuid) -> Result<bool, ActionLinkError> {
    let record = business_record(db, business)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok(next(record.status, Event::Remove).is_err())
}

#[derive(Template)]
#[template(path = "action_done.html")]
struct ActionDone<'a> {
    portal: &'a str,
}

/// SEC-026, BIZ-038, D-5316: the page a used link's second press shows for every kind but Quote
/// and Confirm: "This link was already used" and a link to the business portal home, with nothing
/// of the job, the amount or the person.
///
/// # Errors
///
/// The template's render error.
pub fn action_done_page() -> Result<String, askama::Error> {
    ActionDone {
        portal: crate::business_portal::BUSINESS_HOME_ROUTE,
    }
    .render()
}

/// SEC-025, SEC-026, PICK-043: uses the `kind` link `token` for `object` at `now` (the page's
/// button): for a Hold, `hold` (the pick's facts read now, in this transaction) must still pass
/// `hold_allowed` before the link is touched, so a pick held, made an emergency or Away-delayed
/// since the email never gets a second hold and the link stays unused (D-1956); then one guarded
/// update, so of two presses only one gets the grant, then the member's current roles are
/// checked. Run it in the transaction that performs the action and roll back on any error, so a
/// refused or failed action leaves the link unused (a Quote link is used up only by the
/// submitted quote).
///
/// # Errors
///
/// [`ActionLinkError::NoHold`], [`ActionLinkError::Ended`], [`ActionLinkError::NotAllowed`] (the
/// member was removed or lost the role) or [`ActionLinkError::Store`].
pub async fn use_action_link(
    db: &mut PgConnection,
    (kind, object): (ActionKind, Uuid),
    token: &str,
    hold: Option<HoldAsk>,
    now: Timestamp,
) -> Result<ActionGrant, ActionLinkError> {
    if !well_formed(token) {
        return Err(ActionLinkError::Ended);
    }
    hold_ok(kind, hold, Roles::BOTH)?;
    let (used, sent) = use_row(db, (kind, object), token, now).await?;
    let models::UsedLink {
        member,
        business,
        created_at,
    } = used;
    let issued_at = created_at
        .checked_add(LINK_LIFE)
        .map_err(|_| PortalsError::BadLifetime)?;
    match current_roles(db, member, business).await? {
        Some((owner, roles)) if kind.allowed(owner, roles) => Ok(ActionGrant {
            member,
            business,
            issued_at,
            text_started: sent == Sent::Text,
        }),
        _ => Err(ActionLinkError::NotAllowed),
    }
}

/// SEC-026, D-4425: uses the row of the first binding `token` matches, each a single guarded
/// update, so a token is used at most once; which binding it was says how the link was sent.
async fn use_row(
    db: &mut PgConnection,
    (kind, object): (ActionKind, Uuid),
    token: &str,
    now: Timestamp,
) -> Result<(models::UsedLink, Sent), ActionLinkError> {
    for &sent in sends(kind) {
        let stored = binding(kind, object, token, sent);
        if let Some(used) = models::use_action_row(db, &stored, now).await? {
            return Ok((used, sent));
        }
    }
    Err(ActionLinkError::Ended)
}

/// SEC-004, SEC-027, BIZ-038, D-333: whether pressing `kind`'s button needs a fresh Verify code
/// to the person's own phone. Confirm needs one without a live session, and always while the
/// person's notice inbox is marked shared (`business_portal::inbox_shared`); Quote and Hold keep
/// working by the link alone whatever the switch says, and the session actions never need one.
/// The Confirm page applies it (T232).
#[must_use]
pub const fn fresh_code_needed(kind: ActionKind, signed_in: bool, inbox_shared: bool) -> bool {
    matches!(kind, ActionKind::Confirm) && (!signed_in || inbox_shared)
}

/// SEC-004, BIZ-038, D-3675: signs the person a used Confirm link was emailed to in on this
/// device, as `business_auth::start` does: a fresh business session in `jar`, of
/// [`TEXT_CONFIRM_SESSION_LIFE`] for a text-started grant (PICK-033, D-4425) and
/// [`BUSINESS_SESSION_LIFE`] otherwise, then its `portals.business_session` row. A live session
/// `jar` already holds for the grant's own person (signed in, inbox marked shared) is kept as
/// it is, never shortened or lengthened, and `jar` comes back unchanged (D-5630). Call it only
/// after that person's Verify code was right, in the transaction that used the link, so a
/// failure leaves the link unused and nobody signed in.
///
/// # Errors
///
/// [`PortalsError::NoRandom`] or [`PortalsError::Database`].
pub async fn confirm_link_session(
    tx: &mut PgConnection,
    jar: CookieJar,
    grant: &ActionGrant,
    now: Timestamp,
) -> Result<CookieJar, PortalsError> {
    let held = business_principal(tx, &jar, now).await?;
    if held.is_some_and(|p| grant.same_person(&p)) {
        return Ok(jar);
    }
    let login = (Realm::Business, grant.member);
    let life = if grant.text_started {
        TEXT_CONFIRM_SESSION_LIFE
    } else {
        BUSINESS_SESSION_LIFE
    };
    let jar = start_session(tx, jar, login, life, now).await?;
    let session = current_session(tx, &jar, now).await?;
    let session = session.ok_or(PortalsError::Database)?;
    models::insert_business_session(tx, session.id(), grant.business).await?;
    Ok(jar)
}

#[derive(Template)]
#[template(path = "confirm_link_code.html")]
struct ConfirmLinkCode<'a> {
    csrf: &'a str,
    step: CodeStep,
}

/// SEC-004, SEC-027, A11Y-011, A11Y-012, A11Y-030: the Confirm link's code step: `step`'s line
/// about the last send, the one code field with its label, hint and error (also in a focused
/// summary and the title), and "Text me a code" as its own form. Both forms post to the link's
/// own path with `csrf`.
///
/// # Errors
///
/// The template's render error.
pub fn confirm_link_code_page(csrf: &str, step: CodeStep) -> Result<String, askama::Error> {
    ConfirmLinkCode { csrf, step }.render()
}

/// BIZ-038, SEC-004: whether a signed-in `principal` may take `kind` for `business` in the
/// portal (Approve is the owner's alone).
#[must_use]
pub fn session_may(principal: &BusinessPrincipal, kind: ActionKind, business: Uuid) -> bool {
    let roles = if principal.owner {
        Some(Roles::BOTH)
    } else {
        Roles::new(principal.roles.0, principal.roles.1)
    };
    principal.business == business && roles.is_some_and(|r| kind.allowed(principal.owner, r))
}

/// How an email reply to an Ask Hava email is handled (BIZ-032, BIZ-038, TXT-037): never as a
/// command, only as the automatic reply, a help request or the latest charge's details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmailReply {
    /// A question mark or a problem word: the reply also opens a help request (OPS-036).
    pub opens_help: bool,
    /// A charge word or "$": the reply carries the latest charge's details (FEE-031).
    pub charge_details: bool,
}

const HELP_WORDS: [&str; 10] = [
    "charge",
    "refund",
    "wrong",
    "problem",
    "cargo",
    "cobro",
    "reembolso",
    "mal",
    "error",
    "problema",
];
const CHARGE_WORDS: [&str; 7] = [
    "charge",
    "fee",
    "refund",
    "cargo",
    "cobro",
    "tarifa",
    "reembolso",
];

/// The most bytes of an email reply body [`email_reply`] reads. A longer body gets no flags,
/// so token inspection stays bounded.
pub const MAX_EMAIL_REPLY_BYTES: usize = 64 * 1024;

/// BIZ-032, BIZ-038: how the email reply `body` is handled. No word in it, "CONFIRM 1042" or
/// "HOLD" included, ever performs an action. Bodies past [`MAX_EMAIL_REPLY_BYTES`] get no flags;
/// the scan keeps no lowercase copy or token list.
#[must_use]
pub fn email_reply(body: &str) -> EmailReply {
    if body.len() > MAX_EMAIL_REPLY_BYTES {
        return EmailReply {
            opens_help: false,
            charge_details: false,
        };
    }
    let mut reply = EmailReply {
        opens_help: false,
        charge_details: false,
    };
    let mut start = None;
    for (index, ch) in body.char_indices() {
        if ch == '?' {
            reply.opens_help = true;
        }
        if ch == '$' {
            reply.charge_details = true;
        }
        if ch.is_alphanumeric() {
            if start.is_none() {
                start = Some(index);
            }
        } else if let Some(begin) = start.take() {
            mark_word(&body[begin..index], &mut reply);
        }
        if reply.opens_help && reply.charge_details {
            return reply;
        }
    }
    if let Some(begin) = start {
        mark_word(&body[begin..], &mut reply);
    }
    reply
}

/// Sets the flags a single token `word` asks for, ignoring ASCII case.
fn mark_word(word: &str, reply: &mut EmailReply) {
    let matches = |list: &[&str]| list.iter().any(|w| word.eq_ignore_ascii_case(w));
    reply.opens_help |= matches(&HELP_WORDS);
    reply.charge_details |= matches(&CHARGE_WORDS);
}
