//! The business step-up code page and its code (SEC-038, SEC-004, SEC-020; T364, D-2636,
//! D-3744, D-4045).
//!
//! A guarded change (`business_portal::require_step_up`) passes only within 5 minutes of
//! `businesses::api::record_step_up`; this page is where a member earns it. [`send_step_up_code`]
//! sends one Verify code to the member's own phone or email (the composition's [`CodeAddress`]);
//! [`check_step_up_code`] checks it. `server::business_step_up` serves both behind the business
//! session, CSRF and the SEC-014 limits; [`business_step_up_page`] renders
//! `templates/business_step_up.html`.
//!
//! The step-up record is a `portals.login_link` row whose stored hash is the plain SHA256 of
//! `step_up:<member>:<session>:<floor(unix seconds / 300)>` (no random part), so reuse is decided
//! on the server per member, portal session and 5-minute bucket, never from the request (D-6246):
//! a session has at most one record per bucket, it lives [`CODE_LIFE`] and its `created_at` is
//! backdated by `LINK_LIFE`, as action links are, so it never counts toward the sign-in link
//! limits. A send shows Fresh only when `has_fresh_step_up` holds for this session; a record minted
//! before the member's later pass in any session is stale (it took Verify's pending code, D-5665;
//! a pass is ordered after every record it sees); a send reuses a live unused fresh record of this
//! bucket or the two before it (its tries continue); a live record used up by [`CODE_TRIES`] wrong
//! tries (no `right` try row) refuses until it expires (Verify still holds that code, D-2348); a
//! session that already has this bucket's record but nothing usable (stale, or displaced after its
//! own pass) gets the Wait screen until the next bucket; otherwise it mints this bucket's record
//! with `ON CONFLICT DO NOTHING` and reads again, so of two racing sends the loser reuses the
//! winner's record and its one send (`portals.code_send`).
//! A check reaches Verify only for a live unused fresh record whose code was sent, reserves one of
//! [`CODE_TRIES`] tries first, uses the record up at the fifth unsuccessful one, and uses it for a right
//! code in the same transaction as `record_session_step_up`, so a code confirms one step-up once.

use askama::Template;
use askhava_adapters::api::{CodeChannel, IdempotencyKey, VerifyAdapter};
use askhava_businesses::api::{Acting, has_fresh_step_up, record_session_step_up, step_up_record};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::business_auth::{
    BusinessPrincipal, CODE_TRIES, CodeAddress, CodeFuture, CodeTo, LINK_LIFE,
};
use crate::business_portal::BUSINESS_HOME_ROUTE;
use crate::models;
use crate::session::PortalsError;

/// `GET`: the step-up page (SEC-038).
pub const BUSINESS_STEP_UP_ROUTE: &str = "/b/step-up";
/// `POST`: send the member a step-up code (SEC-004, SEC-014).
pub const BUSINESS_STEP_UP_SEND_ROUTE: &str = "/b/step-up/send";
/// `POST`: check the member's step-up code (SEC-020, SEC-038).
pub const BUSINESS_STEP_UP_CHECK_ROUTE: &str = "/b/step-up/check";
/// A step-up record lives as long as the Verify code it carries.
pub const CODE_LIFE: SignedDuration = SignedDuration::from_mins(10);
/// A reservation a crash left `pending` is retaken after this (as business sign-in's).
const SEND_STALE: SignedDuration = SignedDuration::from_secs(75);
/// The reuse bucket, as long as a step-up lasts.
const BUCKET_SECONDS: i64 = 300;

/// Which state of the step-up page to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusinessStepUpScreen {
    /// The "Send me a code" button.
    Ask,
    /// A code went (or had gone): the code field.
    Sent,
    /// The code was wrong: the code field with its error summary.
    Wrong,
    /// A code was passed in the last few minutes; nothing was sent.
    Fresh,
    /// The code was right: the change can go ahead now.
    Done,
    /// Too many codes or tries: nothing was sent or checked.
    Refused,
    /// A code could not be sent or checked (address or Verify unavailable).
    Unavailable,
    /// Another session of the member passed a code in this bucket after this one's record was
    /// made: nothing is sent or checked until the next bucket (D-6246).
    Wait,
}

/// A same-site path to go back to after the step-up (R1: parsed once at the edge).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnPath(String);

impl ReturnPath {
    /// SEC-038: `raw` when it is a same-site path (`/` then letters, digits, `/`, `-`, `_`, `.`;
    /// never `//`), else the portal home.
    #[must_use]
    pub fn parse(raw: Option<&str>) -> Self {
        let safe = |p: &&str| {
            p.len() <= 200
                && p.starts_with('/')
                && !p.starts_with("//")
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/-_.".contains(&b))
        };
        Self(raw.filter(safe).unwrap_or(BUSINESS_HOME_ROUTE).to_owned())
    }

    /// The path.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Template)]
#[template(path = "business_step_up.html")]
struct StepUpView<'a> {
    csrf: &'a str,
    back: &'a str,
    screen: BusinessStepUpScreen,
    code_form: bool,
    send_route: &'a str,
    check_route: &'a str,
}

/// The step-up page for `screen`, its forms carrying `csrf` and `back` (SEC-038, SEC-042).
///
/// # Errors
///
/// The template's render error.
pub fn business_step_up_page(
    csrf: &str,
    screen: BusinessStepUpScreen,
    back: &ReturnPath,
) -> Result<String, askama::Error> {
    StepUpView {
        csrf,
        back: back.as_str(),
        screen,
        code_form: matches!(
            screen,
            BusinessStepUpScreen::Sent | BusinessStepUpScreen::Wrong
        ),
        send_route: BUSINESS_STEP_UP_SEND_ROUTE,
        check_route: BUSINESS_STEP_UP_CHECK_ROUTE,
    }
    .render()
}

/// Verify behind `dyn`: send (`false` when it failed) and check (`None` when it failed).
trait StepUpVerify: Send + Sync {
    fn send<'a>(&'a self, key: &'a IdempotencyKey, to: &'a CodeTo) -> CodeFuture<'a, bool>;
    fn check<'a>(&'a self, to: &'a CodeTo, code: &'a str) -> CodeFuture<'a, Option<bool>>;
}

fn address(to: &CodeTo) -> &str {
    match to {
        CodeTo::Phone(a) | CodeTo::Email(a) => a.expose_secret(),
    }
}

impl<V: VerifyAdapter + Send + Sync + 'static> StepUpVerify for V {
    fn send<'a>(&'a self, key: &'a IdempotencyKey, to: &'a CodeTo) -> CodeFuture<'a, bool> {
        let channel: CodeChannel = to.channel();
        Box::pin(async move { self.send_code(key, address(to), channel).await.is_ok() })
    }

    fn check<'a>(&'a self, to: &'a CodeTo, code: &'a str) -> CodeFuture<'a, Option<bool>> {
        Box::pin(async move { self.check_code(address(to), code).await.ok() })
    }
}

/// The step-up code's parts: Verify, where a member's code goes, and the idempotency key secret
/// (SEC-004, SEC-018).
pub struct StepUpCodes {
    verify: Box<dyn StepUpVerify>,
    to: Box<dyn CodeAddress>,
    key: SecretString,
}

impl StepUpCodes {
    /// Codes through `verify` to the address `to` finds, keyed with `key` (`ASKHAVA_ID_SECRET`).
    #[must_use]
    pub fn new<V, A>(verify: V, to: A, key: SecretString) -> Self
    where
        V: VerifyAdapter + Send + Sync + 'static,
        A: CodeAddress,
    {
        Self {
            verify: Box::new(verify),
            to: Box::new(to),
            key,
        }
    }
}

/// One live step-up record of the session.
struct Record {
    id: Uuid,
    bucket: i64,
    used: bool,
    right: bool,
    /// Made before another session's later pass (D-6246): never reused or checked.
    stale: bool,
}

fn db<T>(result: Result<T, sqlx::Error>) -> Result<T, PortalsError> {
    result.map_err(|_| PortalsError::Database)
}

fn bucket(now: Timestamp) -> i64 {
    now.as_second().div_euclid(BUCKET_SECONDS)
}

fn token(who: &BusinessPrincipal, bucket: i64) -> String {
    format!("step_up:{}:{}:{bucket}", who.member, who.session)
}

fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// SEC-038, D-5314, D-6246: whether `who`'s own session is fresh (`has_fresh_step_up`), and when
/// the member last passed a code in any session, this one included (Hermes L-0557).
async fn standing(
    pool: &PgPool,
    who: &BusinessPrincipal,
    now: Timestamp,
) -> Result<(bool, Option<Timestamp>), PortalsError> {
    let mut conn = db(pool.acquire().await)?;
    let by = Acting {
        business: who.business,
        member: who.member,
    };
    let fresh = has_fresh_step_up(&mut conn, by, who.session, now).await;
    let fresh = fresh.map_err(|_| PortalsError::Database)?;
    let (at, _) = step_up_record(&mut conn, by)
        .await
        .map_err(|_| PortalsError::Database)?;
    Ok((fresh, at))
}

/// D-3744 (a), D-6246: `who`'s session's live records of this bucket and the two before it,
/// newest first, each marked stale when made before `other` (the member's last pass, any session).
async fn records(
    pool: &PgPool,
    who: &BusinessPrincipal,
    other: Option<Timestamp>,
    now: Timestamp,
) -> Result<Vec<Record>, PortalsError> {
    let current = bucket(now);
    let buckets = [current, current - 1, current - 2];
    let hashes: Vec<Vec<u8>> = buckets.iter().map(|b| digest(&token(who, *b))).collect();
    let rows = db(sqlx::query!(
        r#"SELECT l.id, l.token_sha256, l.expires_at, l.used_at IS NOT NULL AS "used!",
           EXISTS (SELECT 1 FROM portals.code_try t
                   WHERE t.link_id = l.id AND t.outcome = 'right') AS "right!"
           FROM portals.login_link l
           WHERE l.token_sha256 = ANY($1) AND l.member_id = $2 AND l.expires_at > $3"#,
        &hashes,
        who.member,
        now.to_sqlx(),
    )
    .fetch_all(pool)
    .await)?;
    let made = |ends: Timestamp| ends.checked_sub(CODE_LIFE).unwrap_or(ends);
    let mut found: Vec<Record> = rows
        .into_iter()
        .filter_map(|r| {
            let at = hashes.iter().position(|h| *h == r.token_sha256)?;
            Some(Record {
                id: r.id,
                bucket: buckets[at],
                used: r.used,
                right: r.right,
                stale: other.is_some_and(|p| made(r.expires_at.to_jiff()) < p),
            })
        })
        .collect();
    found.sort_by_key(|r| -r.bucket);
    Ok(found)
}

/// What a send or check finds.
enum Found {
    Fresh,
    /// A live unused record: its ID and bucket.
    Reuse(Uuid, i64),
    Locked,
    Wait,
    Nothing,
}

/// SEC-038, D-6246: Fresh only for a fresh session; stale records are skipped; a bucket whose
/// record exists but is unusable waits (a mint there would change nothing).
fn decide(found: &[Record], fresh: bool, now: Timestamp) -> Found {
    if fresh {
        return Found::Fresh;
    }
    let mut live = found.iter().filter(|r| !r.stale);
    if let Some(r) = live.clone().find(|r| !r.used) {
        return Found::Reuse(r.id, r.bucket);
    }
    if live.any(|r| r.used && !r.right) {
        return Found::Locked;
    }
    if found.iter().any(|r| r.bucket == bucket(now)) {
        return Found::Wait;
    }
    Found::Nothing
}

/// D-6246: what `who`'s session finds now.
async fn find(
    pool: &PgPool,
    who: &BusinessPrincipal,
    now: Timestamp,
) -> Result<Found, PortalsError> {
    let (fresh, other) = standing(pool, who, now).await?;
    Ok(decide(&records(pool, who, other, now).await?, fresh, now))
}

/// D-3744 (a): mints this bucket's record for `who`, a racing mint changing nothing.
async fn mint(pool: &PgPool, who: &BusinessPrincipal, now: Timestamp) -> Result<(), PortalsError> {
    let made = now
        .checked_sub(LINK_LIFE)
        .map_err(|_| PortalsError::BadLifetime)?;
    let ends = now
        .checked_add(CODE_LIFE)
        .map_err(|_| PortalsError::BadLifetime)?;
    db(sqlx::query!(
        "INSERT INTO portals.login_link \
         (token_sha256, member_id, business_id, created_at, expires_at) \
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (token_sha256) DO NOTHING",
        digest(&token(who, bucket(now))),
        who.member,
        who.business,
        made.to_sqlx(),
        ends.to_sqlx(),
    )
    .execute(pool)
    .await)
    .map(|_| ())
}

/// SEC-004, SEC-038, D-3744 (a), D-6246: sends `who`'s session one step-up code, reusing a live
/// record (and its one send and its tries) or minting this bucket's; Fresh only when this session
/// is fresh, Wait when this bucket's record is stale or displaced. The caller has passed the
/// SEC-014 limits. Without `codes` nothing is minted or sent.
///
/// # Errors
///
/// [`PortalsError`] from a database call or the time.
pub async fn send_step_up_code(
    pool: &PgPool,
    codes: Option<&StepUpCodes>,
    who: &BusinessPrincipal,
    now: Timestamp,
) -> Result<BusinessStepUpScreen, PortalsError> {
    let Some(codes) = codes else {
        return Ok(BusinessStepUpScreen::Unavailable);
    };
    let mut found = find(pool, who, now).await?;
    if matches!(found, Found::Nothing) {
        mint(pool, who, now).await?;
        found = find(pool, who, now).await?;
    }
    match found {
        Found::Fresh => Ok(BusinessStepUpScreen::Fresh),
        Found::Locked => Ok(BusinessStepUpScreen::Refused),
        Found::Wait => Ok(BusinessStepUpScreen::Wait),
        Found::Nothing => Err(PortalsError::Database),
        Found::Reuse(link, _) => send_once(pool, codes, (link, who.member), now).await,
    }
}

/// SEC-004, SEC-018: `link`'s one Verify send, reserved first, so a reused or racing send whose
/// code went sends nothing again; no connection is held across Verify.
async fn send_once(
    pool: &PgPool,
    codes: &StepUpCodes,
    (link, member): (Uuid, Uuid),
    now: Timestamp,
) -> Result<BusinessStepUpScreen, PortalsError> {
    let stale = now
        .checked_sub(SEND_STALE)
        .map_err(|_| PortalsError::BadLifetime)?;
    if !models::reserve_code_send(pool, link, (now, stale)).await? {
        return Ok(BusinessStepUpScreen::Sent);
    }
    let to = {
        let mut conn = db(pool.acquire().await)?;
        codes.to.code_to(&mut conn, member).await
    };
    let sent = match &to {
        Ok(to) => {
            let key =
                IdempotencyKey::derive(&codes.key, "verify.step_up_code", &[&link.to_string()]);
            codes.verify.send(&key, to).await
        }
        Err(_) => false,
    };
    models::finish_code_send(pool, (link, now), sent).await?;
    Ok(if sent {
        BusinessStepUpScreen::Sent
    } else {
        BusinessStepUpScreen::Unavailable
    })
}

/// SEC-020, SEC-038, D-3744 (b) to (d), D-6246: checks `code` for `who`'s session's live unused
/// fresh record whose code was sent (else no Verify call; a stale or displaced bucket waits),
/// after reserving one of [`CODE_TRIES`] tries. A wrong or abandoned fifth try uses the record up.
/// An inconclusive check shows Unavailable while tries remain.
/// A right code uses the record in the same transaction as `record_session_step_up`,
/// bound to `who`'s session (D-5314). The caller has passed the SEC-014 try limit.
///
/// # Errors
///
/// [`PortalsError`] from a database call.
pub async fn check_step_up_code(
    pool: &PgPool,
    codes: Option<&StepUpCodes>,
    who: &BusinessPrincipal,
    code: &str,
    now: Timestamp,
) -> Result<BusinessStepUpScreen, PortalsError> {
    let (id, record_bucket) = match find(pool, who, now).await? {
        Found::Reuse(id, record_bucket) => (id, record_bucket),
        Found::Locked => return Ok(BusinessStepUpScreen::Refused),
        Found::Wait => return Ok(BusinessStepUpScreen::Wait),
        Found::Fresh | Found::Nothing => return Ok(BusinessStepUpScreen::Ask),
    };
    let Some(codes) = codes else {
        return Ok(BusinessStepUpScreen::Unavailable);
    };
    if !models::code_sent(pool, id).await? {
        return Ok(BusinessStepUpScreen::Ask);
    }
    let Some(try_no) = models::reserve_try(pool, id, now, CODE_TRIES).await? else {
        models::use_up_link(pool, id, now).await?;
        return Ok(BusinessStepUpScreen::Refused);
    };
    let checked = verify_try(pool, codes, who.member, code.trim()).await?;
    let outcome = match checked {
        Some(true) => "right",
        Some(false) => "wrong",
        None => "abandoned",
    };
    models::finish_try(pool, (id, try_no), outcome).await?;
    if checked == Some(true) {
        return confirm(pool, who, record_bucket, now).await;
    }
    if i64::from(try_no) >= CODE_TRIES {
        models::use_up_link(pool, id, now).await?;
        return Ok(BusinessStepUpScreen::Refused);
    }
    Ok(if checked.is_none() {
        BusinessStepUpScreen::Unavailable
    } else {
        BusinessStepUpScreen::Wrong
    })
}

/// Verify's answer for a 6-digit `code` to `member`'s address; any other shape is wrong unasked.
async fn verify_try(
    pool: &PgPool,
    codes: &StepUpCodes,
    member: Uuid,
    code: &str,
) -> Result<Option<bool>, PortalsError> {
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(Some(false));
    }
    let to = {
        let mut conn = db(pool.acquire().await)?;
        codes.to.code_to(&mut conn, member).await
    };
    Ok(match to {
        Ok(to) => codes.verify.check(&to, code).await,
        Err(_) => None,
    })
}

/// D-3744 (d), D-5314: uses the record and records the step-up, bound to `who`'s session, in one
/// transaction, once.
async fn confirm(
    pool: &PgPool,
    who: &BusinessPrincipal,
    record_bucket: i64,
    now: Timestamp,
) -> Result<BusinessStepUpScreen, PortalsError> {
    let mut tx = db(pool.begin().await)?;
    let used = models::use_link(&mut tx, &token(who, record_bucket), now).await?;
    if used != Some((who.member, who.business)) {
        return Ok(BusinessStepUpScreen::Refused);
    }
    let by = Acting {
        business: who.business,
        member: who.member,
    };
    let at = pass_time(&mut tx, who, record_bucket, now).await?;
    record_session_step_up(&mut tx, by, who.session, at)
        .await
        .map_err(|_| PortalsError::Database)?;
    db(tx.commit().await)?;
    Ok(BusinessStepUpScreen::Done)
}

/// D-5665, D-6255 (Hermes L-0558): the pass's time: `now`, or just after the newest other live
/// unused step-up record of the member (any of its business sessions, this bucket or the two before)
/// that this transaction sees, so a record made before the pass commits is stale even when its
/// request's clock ran ahead of this check's.
async fn pass_time(
    tx: &mut PgConnection,
    who: &BusinessPrincipal,
    used: i64,
    now: Timestamp,
) -> Result<Timestamp, PortalsError> {
    let current = bucket(now);
    let ends = db(sqlx::query_scalar!(
        r#"SELECT max(l.expires_at) AS "ends"
           FROM portals.session s
           CROSS JOIN unnest($3::bigint[]) AS b(n)
           JOIN portals.login_link l ON l.token_sha256 = sha256(convert_to(
               'step_up:' || $1::uuid::text || ':' || s.id::text || ':' || b.n::text, 'UTF8'))
           WHERE s.realm = 'business' AND s.actor_id = $1 AND l.member_id = $1
             AND l.expires_at > $2 AND l.used_at IS NULL AND l.token_sha256 <> $4"#,
        who.member,
        now.to_sqlx(),
        &[current, current - 1, current - 2][..],
        digest(&token(who, used)),
    )
    .fetch_one(&mut *tx)
    .await)?;
    let after = ends
        .map(|e| e.to_jiff())
        .and_then(|e| e.checked_sub(CODE_LIFE).ok())
        .and_then(|made| made.checked_add(SignedDuration::from_micros(1)).ok());
    Ok(after.filter(|made| *made > now).unwrap_or(now))
}

#[cfg(test)]
mod tests {
    //! The page's screens and the return path's parse (SEC-038).

    use super::*;

    #[test]
    fn only_a_same_site_path_is_kept() {
        for bad in [
            "//evil.example",
            "https://evil.example",
            "/a b",
            "/x?y=1",
            "b/x",
        ] {
            assert_eq!(
                ReturnPath::parse(Some(bad)).as_str(),
                BUSINESS_HOME_ROUTE,
                "{bad}"
            );
        }
        assert_eq!(ReturnPath::parse(Some("/b/team")).as_str(), "/b/team");
        assert_eq!(ReturnPath::parse(None).as_str(), BUSINESS_HOME_ROUTE);
    }

    #[test]
    fn each_screen_renders_with_the_token_and_the_way_back() {
        use BusinessStepUpScreen as S;
        let back = ReturnPath::parse(Some("/b/team"));
        for screen in [
            S::Ask,
            S::Sent,
            S::Wrong,
            S::Fresh,
            S::Done,
            S::Refused,
            S::Unavailable,
            S::Wait,
        ] {
            let page = business_step_up_page("tok123", screen, &back).expect("page");
            assert!(page.contains("/b/team"), "{screen:?}");
            assert!(page.contains("data-get-help"), "{screen:?}");
        }
        let wrong = business_step_up_page("t", S::Wrong, &back).expect("page");
        assert!(wrong.contains("error-summary") && wrong.contains("aria-invalid"));
        let unavailable = business_step_up_page("t", S::Unavailable, &back).expect("page");
        assert!(unavailable.contains("step-up-unavailable"));
        assert!(!unavailable.contains("error-summary") && !unavailable.contains("aria-invalid"));
        let sent = business_step_up_page("t", S::Sent, &back).expect("page");
        assert!(sent.contains("one-time-code") && !sent.contains("error-summary"));
    }
}

#[cfg(test)]
mod confirm_tests {
    //! A right code's step-up is stored with its session (SEC-038, D-5314).

    use askhava_businesses::api::{add_owner, create, step_up_record};

    use super::*;

    /// SEC-038, D-5314: confirming the record stores the time and the principal's session.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn sec_038_a_right_code_stores_its_session(pool: PgPool) {
        let now = Timestamp::from_second(1_790_000_000).expect("time");
        let who = {
            let mut db = pool.acquire().await.expect("conn");
            let business = create(&mut db, false, now).await.expect("business");
            let member = add_owner(&mut db, business, Uuid::from_u128(0xd1), now).await;
            BusinessPrincipal {
                member: member.expect("owner"),
                business,
                owner: true,
                roles: (true, true),
                session: Uuid::from_u128(0x5e55),
            }
        };
        mint(&pool, &who, now).await.expect("mint");
        let done = confirm(&pool, &who, bucket(now), now)
            .await
            .expect("confirm");
        assert_eq!(done, BusinessStepUpScreen::Done);
        let mut db = pool.acquire().await.expect("conn");
        let by = Acting {
            business: who.business,
            member: who.member,
        };
        let stored = step_up_record(&mut db, by).await.expect("read");
        assert_eq!(stored, (Some(now), Some(who.session)));
    }
}
