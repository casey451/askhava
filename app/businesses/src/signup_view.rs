//! The read-only view of a sign-up's identity progress for the served sign-up steps (T485,
//! D-3779; BIZ-002, BIZ-016, BIZ-040).
//!
//! [`signup_progress`] answers [`SignupProgress`]: the stored identity step, whether the identity
//! code was completed and whether the sign-up's own mailbox (`businesses.signup.mailbox_id`, the
//! `mailbox_check` row with no member) is verified. `server` calls it before each identity and
//! email step so it calls `check_code` only once a step exists (D-3641). It writes nothing, takes
//! no lock, uses no code try and calls no Verify; it carries no contact, mailbox ID, record value,
//! flag or count (PRIV-016).
//!
//! [`same_pending_signup`] tells `server` that a form posted again is a sign-up already stored
//! (L-3318, D-7581). It only reads.

use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::email_verification::signup_mailbox;
use crate::identity::Step;
use crate::join_date::join_facts;
use crate::links::business_names;
use crate::models::{self, BusinessesError};
use crate::sign_in_lines::sign_in_lines;
use crate::signup::SignUpForm;
use crate::status::AccountStatus;
use crate::team::members;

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

/// `text` as names are compared: trimmed and in lower case; blank is none.
fn plain(text: Option<&str>) -> Option<String> {
    let text = text.map(str::trim).filter(|t| !t.is_empty());
    text.map(str::to_lowercase)
}

/// L-3318, D-7581 (BIZ-001, BIZ-016, D-1725): whether `form` with `names`, posted without a text
/// phone, is the sign-up `business` already is: still `Pending`, with the same mailbox, trades and
/// names, and no text box ticked. Anything that differs is another sign-up, so no typed change is
/// dropped. A failed read is an error, never "no" (D-7412). The caller must first prove the
/// browser made `business`'s sign-up (SEC-019).
///
/// # Errors
/// [`BusinessesError::Database`].
pub async fn same_pending_signup(
    conn: &mut PgConnection,
    business: Uuid,
    form: &SignUpForm,
    (name, trade_name, city_license): (&str, Option<&str>, Option<&str>),
) -> Result<bool, BusinessesError> {
    match models::read(conn, business).await {
        Ok(found) if found.status == AccountStatus::Pending => {}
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
    Ok(same_names && !texts_ticked(conn, business).await?)
}

/// CON-019: whether a current member of `business` has a line with a text box ticked.
async fn texts_ticked(conn: &mut PgConnection, business: Uuid) -> Result<bool, BusinessesError> {
    let team = members(conn, business).await;
    for member in team.map_err(|_| BusinessesError::Database)? {
        let lines = sign_in_lines(conn, member.id).await?;
        if lines.is_some_and(|l| !l.texting_lines.is_empty()) {
            return Ok(true);
        }
    }
    Ok(false)
}
