//! The sign-up form posted again by the browser that made the sign-up.
//! Requirements: BIZ-001, BIZ-016, BIZ-026, BIZ-058, SEC-019.
//! Decisions: D-3262, D-7581, D-7642, D-7682.
//!
//! `Form::minted` mints the typed address's mailbox in the sign-up's transaction, unless the form
//! is the sign-up this browser's binding cookie names: then nothing new is stored and
//! `Form::resumed` shows that sign-up's stored step. `Form::own_record` is the one read of a
//! sign-up's public record, binding first an ROC number typed before any list was imported.

use axum::response::Response;
use jiff::Timestamp;
use laftly_businesses::api::{
    BusinessesError, ReviewLinks, SignUpForm, SignupRecord, bind_typed_roc,
    business as stored_business, same_pending_signup, service_area, signup_progress,
    signup_record_pooled, signup_roc_number, waiting_on_record,
};
use laftly_licensing::api::{normalise_license_number, same_typed_licenses};
use laftly_messaging::api::{OutboxError, sender_line};
use laftly_portals::api::{AreaEntered, CookieJar, Entered, PHONE_ON_SIGN_UP, Screen};
use laftly_privacy::api::Vault;
use secrecy::{ExposeSecret, SecretString};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use super::{
    Asked, Form, Posted, Records, bound_signup, failure, shown, try_again, typed_licenses,
};

/// How a sign-up form arrived: the page asked for, the browser's cookies and when.
pub(super) type Visit<'a> = (Asked<'a>, CookieJar, Timestamp);
pub(super) type SignupTx = sqlx::Transaction<'static, sqlx::Postgres>;
pub(super) type SignupMailbox = (SignupTx, Option<Uuid>);

/// What the form typed besides its fields: the checked review links and the chosen text phone.
type Typed<'a> = (&'a ReviewLinks, Option<&'a SecretString>);

/// L-3318, D-7581, D-7642: whether `posted` is the stored sign-up `business`
/// ([`same_pending_signup`]) under the same ROC number, pest attestation, agency numbers, review
/// links and text phone. All are stored with the sign-up or not at all, so anything that differs
/// is another sign-up and its license is checked. A failed read is an error (D-7412).
async fn posted_again(
    db: &mut PgConnection,
    vault: &Vault,
    business: Uuid,
    (posted, form): (&Posted<'_>, &SignUpForm),
    (links, phone): Typed<'_>,
) -> Result<bool, ()> {
    let trade_name = posted.given("trade_name");
    let city = posted.given("city_license_number");
    let names = (posted.get("business_name"), trade_name, city);
    let typed = (form, links, phone.is_some());
    let same = same_pending_signup(db, business, typed, names).await;
    if !same.map_err(|_| ())? {
        return Ok(false);
    }
    let number = signup_roc_number(db, business).await.map_err(|_| ())?;
    if number != posted.given("roc_number").map(normalise_license_number) {
        return Ok(false);
    }
    let (pest, agencies) = typed_licenses(posted);
    let same = same_typed_licenses(db, business, (pest.as_ref(), &agencies)).await;
    match phone.filter(|_| same == Ok(true)) {
        Some(phone) => own_phone(db, vault, business, phone).await,
        None => same.map_err(|_| ()),
    }
}

/// CALL-012: whether `phone` is the text phone the sign-up `business` linked.
async fn own_phone(
    db: &mut PgConnection,
    vault: &Vault,
    business: Uuid,
    phone: &SecretString,
) -> Result<bool, ()> {
    match sender_line(db, vault, phone.expose_secret()).await {
        Ok(line) => Ok(line.is_some_and(|(owner, _)| owner == business)),
        Err(OutboxError::BadPhone) => Ok(false),
        Err(_) => Err(()),
    }
}

impl Form {
    /// D-3262: `form` with the typed address's mailbox, minted in the transaction the sign-up is
    /// stored in, unless [`Self::new_only`] answers. A changed form with the earlier sign-up's own
    /// text phone, which one business holds, is shown again saying so (D-7682).
    pub(super) async fn minted(
        &self,
        vault: &Vault,
        (posted, form, entered): (&Posted<'_>, &mut SignUpForm, &Entered<'_>),
        typed: Typed<'_>,
        (csrf, jar, now): Visit<'_>,
    ) -> Result<SignupTx, Box<Response>> {
        let Some((mut tx, mailbox_id)) = self.mailbox(vault, posted.get("email")).await else {
            return Err(Box::new(failure("mailbox")));
        };
        form.mailbox_id = mailbox_id;
        let Some(business) = bound_signup(&jar, &self.secret) else {
            return Ok(tx);
        };
        let again = posted_again(&mut tx, vault, business, (posted, &*form), typed).await;
        let own = match (again, typed.1) {
            (Ok(false), Some(phone)) => own_phone(&mut tx, vault, business, phone).await,
            _ => Ok(false),
        };
        match own {
            Ok(false) => {}
            Ok(true) => {
                drop(tx);
                let problem = Some(("text_phone", PHONE_ON_SIGN_UP));
                let changed = Entered {
                    problem,
                    ..*entered
                };
                return Err(Box::new(self.again(&changed, csrf).await));
            }
            Err(()) => return Err(Box::new(failure("text phone read"))),
        }
        self.new_only(tx, (business, again), (csrf, now)).await
    }

    /// BIZ-016, LIC-007, LIC-008, SEC-019, D-7682: the public record of the cookie's own sign-up
    /// `business`, once the ROC number its form typed before any list was imported is bound
    /// (Hermes L-3452). No connection is held during the outside lookup (L-3184).
    pub(super) async fn own_record(&self, business: Uuid) -> Result<SignupRecord, BusinessesError> {
        let db = self.pool.acquire().await;
        let mut db = db.map_err(|_| BusinessesError::Database)?;
        bind_typed_roc(&mut db, business).await?;
        drop(db);
        let records = Records(self.start.records.as_ref());
        signup_record_pooled(&self.pool, &records, business).await
    }

    /// L-3318, D-7581, SEC-019: `tx` back for a new sign-up, else the answer: the stored step of
    /// the browser's own sign-up `business` when it posted the same form `again`, or the bare
    /// failure when a read failed. Either way `tx` rolls back and nothing new is stored.
    async fn new_only(
        &self,
        tx: SignupTx,
        (business, again): (Uuid, Result<bool, ()>),
        (csrf, now): (Asked<'_>, Timestamp),
    ) -> Result<SignupTx, Box<Response>> {
        match again {
            Ok(false) => return Ok(tx),
            Ok(true) => {}
            Err(()) => return Err(Box::new(failure("earlier sign-up read"))),
        }
        drop(tx);
        Err(Box::new(self.resumed(business, csrf, now).await))
    }

    /// BIZ-016, BIZ-026, BIZ-058, D-7581: the screen of the open sign-up `business`'s stored step,
    /// sending nothing. Before any code it is the contact screen as the first post showed it, its
    /// match read from the stored license check and never from a new one. One in review is only
    /// read (D-7642): the step still open, which the owner's approval needs, or the review screen
    /// when none is.
    async fn resumed(&self, business: Uuid, csrf: Asked<'_>, now: Timestamp) -> Response {
        let Ok(mut db) = self.pool.acquire().await else {
            return failure("database");
        };
        let Ok(at) = signup_progress(&mut db, business).await else {
            return failure("sign-up progress");
        };
        let review = match stored_business(&mut db, business).await {
            Ok(found) => !found.status.sign_up_open(),
            Err(_) => return failure("business"),
        };
        if at.email_verified() {
            return shown(self.page(Screen::Review, csrf));
        }
        if at.code_done() {
            return match service_area(&mut db, business).await {
                Ok(Some(_)) => shown(self.page(Screen::EmailCode(None), csrf)),
                Ok(None) => shown(self.page(Screen::ServiceArea(&AreaEntered::default()), csrf)),
                Err(_) => failure("service area"),
            };
        }
        match waiting_on_record(&mut db, business).await {
            Ok(true) => return shown(self.saved(csrf)),
            Ok(false) => {}
            Err(_) => return failure("waiting on record"),
        }
        drop(db);
        if at.step().is_none() && !review {
            return self.contact(business, csrf, now).await;
        }
        match self.own_record(business).await {
            Ok(SignupRecord::Read(found)) => {
                self.screen((&found, csrf), None, at.step().map(|step| (step, None)))
            }
            Ok(SignupRecord::NoContact) if review => shown(self.page(Screen::Review, csrf)),
            Ok(SignupRecord::NoContact) => shown(self.saved(csrf)),
            Ok(SignupRecord::Unreadable | SignupRecord::Unbound) => try_again(),
            Err(_) => failure("sign-up record"),
        }
    }
}
