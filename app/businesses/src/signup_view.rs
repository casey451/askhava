//! Shows how far a sign-up's identity check has got, without changing anything.
//!
//! [`signup_progress`] gives the step, whether the code was right and whether the email is
//! verified, so `server` checks a code only when one was sent. It takes no lock and uses up no try.
//! [`same_pending_signup`] recognises a form that was sent twice. No contact or flag is returned.
//! Requirements: BIZ-002, BIZ-016, BIZ-040, PRIV-016.

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::email_verification::signup_mailbox;
use crate::identity::Step;
use crate::join_date::join_facts;
use crate::links::{ReviewLinks, business_names, review_links};
use crate::models::{self, BusinessesError};
use crate::signup::SignUpForm;

/// The three facts the served sign-up steps check (BIZ-002, BIZ-016, BIZ-040). Its `Debug` shows
/// only these three facts (PRIV-016).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignupProgress {
    step: Option<Step>,
    code_done: bool,
    email_verified: bool,
}

impl SignupProgress {
    /// BIZ-002: the identity step a code or letter last went out on; `None` while none was sent.
    #[must_use]
    pub const fn step(&self) -> Option<Step> {
        self.step
    }

    /// BIZ-016: whether the identity code was completed.
    #[must_use]
    pub const fn code_done(&self) -> bool {
        self.code_done
    }

    /// BIZ-040: whether the sign-up's own email has a verified mailbox check.
    #[must_use]
    pub const fn email_verified(&self) -> bool {
        self.email_verified
    }
}

/// BIZ-002, BIZ-016, BIZ-040: read a sign-up's identity progress. One plain `SELECT`, no lock.
///
/// # Errors
/// [`BusinessesError::UnknownBusiness`] with no sign-up row; [`BusinessesError::Database`] on a
/// failed read or a stored step no [`Step`] names.
pub async fn signup_progress(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<SignupProgress, BusinessesError> {
    let q = sqlx::query!(
        "SELECT s.identity_step, s.code_done, EXISTS (SELECT 1 FROM businesses.mailbox_check c \
         WHERE c.business_id = s.business_id AND c.mailbox_id = s.mailbox_id \
         AND c.member_id IS NULL AND c.verified_at IS NOT NULL) AS \"email_verified!\" \
         FROM businesses.signup s WHERE s.business_id = $1",
        business
    );
    let row = models::db(q.fetch_optional(conn).await)?.ok_or(BusinessesError::UnknownBusiness)?;
    Ok(SignupProgress {
        step: row.identity_step.as_deref().map(step_of).transpose()?,
        code_done: row.code_done,
        email_verified: row.email_verified,
    })
}

/// The [`Step`] whose [`Step::code`] is the stored code; an unknown code is a database fault.
fn step_of(code: &str) -> Result<Step, BusinessesError> {
    [Step::Text, Step::Email, Step::Letter]
        .into_iter()
        .find(|s| s.code() == code)
        .ok_or(BusinessesError::Database)
}

/// BIZ-016: whether the sign-up's match passed or a flag is set. False after a form whose
/// record could not be read (or a license check that did not pass), so the next step records the
/// match again. It says nothing else of either (PRIV-016).
///
/// # Errors
/// [`BusinessesError::Database`], also for an unknown sign-up.
pub async fn match_recorded(
    conn: &mut PgConnection,
    business: Uuid,
) -> Result<bool, BusinessesError> {
    let q = sqlx::query_scalar!(
        "SELECT match_passed OR flag IS NOT NULL AS \"m!\" FROM businesses.signup \
         WHERE business_id = $1",
        business
    );
    models::db(q.fetch_one(conn).await)
}

/// `text` as names are compared: trimmed and in lower case; blank is none.
fn plain(text: Option<&str>) -> Option<String> {
    let text = text.map(str::trim).filter(|t| !t.is_empty());
    text.map(str::to_lowercase)
}

/// BIZ-001, BIZ-016, BIZ-052: whether `form` with `names` and
/// checked `links` is the sign-up `business` already is: still `Pending` or in review, with the same mailbox,
/// trades, names and links, and a linked phone only when `texts` were chosen (the caller checks it
/// is the same phone). Anything that differs is another sign-up, so no typed change is dropped. A
/// failed read is an error, never "no". The caller must first prove the browser made
/// `business`'s sign-up (SEC-019).
///
/// # Errors
/// [`BusinessesError::Database`].
pub async fn same_pending_signup(
    conn: &mut PgConnection,
    business: Uuid,
    (form, links, texts): (&SignUpForm, &ReviewLinks, bool),
    (name, trade_name, city_license): (&str, Option<&str>, Option<&str>),
) -> Result<bool, BusinessesError> {
    match models::read(conn, business).await {
        Ok(found) if found.status.takes_identity_code() => {}
        Ok(_) | Err(BusinessesError::UnknownBusiness) => return Ok(false),
        Err(error) => return Err(error),
    }
    let mailbox = signup_mailbox(conn, business).await;
    if form.mailbox_id != Some(mailbox.map_err(|_| BusinessesError::Database)?) {
        return Ok(false);
    }
    let mut trades = form.categories.clone();
    trades.sort_unstable();
    trades.dedup();
    let joined = join_facts(conn, business).await?;
    if joined.is_none_or(|j| j.trades() != trades) {
        return Ok(false);
    }
    let same_names = business_names(conn, business).await?.is_some_and(|n| {
        plain(Some(&n.business_name)) == plain(Some(name))
            && plain(n.trade_name.as_deref()) == plain(trade_name)
            && plain(n.city_license_number.as_deref()) == plain(city_license)
    });
    let same_links = review_links(conn, business).await? == *links;
    Ok(same_names && same_links && phone_linked(conn, business).await? == texts)
}

/// CALL-012: whether the sign-up linked a text phone. A pending business has no other.
async fn phone_linked(conn: &mut PgConnection, business: Uuid) -> Result<bool, BusinessesError> {
    let q = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM businesses.staff_phone WHERE business_id = $1) AS \"l!\"",
        business
    );
    models::db(q.fetch_one(conn).await)
}
