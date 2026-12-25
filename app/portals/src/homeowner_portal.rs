//! The homeowner portal: sign-in by phone and texted code, her own record, the texts-off switch
//! and the forms of "Download my data" (SEC-008, PRIV-012, PRIV-021, PRIV-031, SEC-046, CON-035,
//! A11Y-032; T087, D-1934 to D-1939).
//!
//! [`send_sign_in_code`] texts a Verify code only to a number on file and answers the same either
//! way (a failed vault read is logged and is an error, never "not on file"); the code page carries
//! the typed number back to [`HOMEOWNER_CODE_ROUTE`], where [`finish_sign_in`] starts the 30-day
//! homeowner session only after Verify says the code is right (a wrong code is an `auth_failed`
//! event). Both keep the code bound to sign-in by her contact's local challenge
//! (`crate::code_challenge`, SEC-055, T346): a check with no live challenge or no try left never
//! reaches Verify, and both take the pool and hold no connection across Verify. Her record is read only through [`OnFile::read`],
//! which takes her session's `HomeownerSessionProof` and opens her own contact alone (SEC-046).
//! [`turn_texts_off`] puts her number on the one suppression list at once, logged with channel
//! `portal` and the time, and [`TEXTS_OFF_LINE`] confirms it on screen, never by text (CON-035).
//! [`homeowner_page`] renders every screen of `templates/homeowner_home.html`, which asks for no
//! SSN, driver's license or tax ID image and has no file field (PRIV-012). [`HomeFacts::read`]
//! reads the home's facts through her own proof alone, with `texts_on` from `messaging`'s
//! suppression reader (D-4025). `server::homeowner_portal` serves the sign-in, home and texts-off
//! routes (T307); the data routes wait on T561; address and language changes wait on a vault update
//! and a stored language (D-1935).

use std::fmt;

use askama::Template;
use axum_extra::extract::cookie::CookieJar;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{CodeChannel, IdempotencyKey, VerifyAdapter};
use laftly_messaging::api::{RevokeChannel, suppress, texts_on};
use laftly_picks::api::rules::parse_code;
use laftly_privacy::api::{
    Field, HomeownerSessionProof, UsPhone, Vault, VaultError, find_by_phone, keep_typed_contact,
    read_own_contact,
};
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::code_challenge::{Purpose, open_challenge, reserve_try, use_challenge};
use crate::data_download::DataRequestKind;
use crate::security::{SecurityEvent, SecurityEventKind, store_security_event};
use crate::session::{Realm, start_session};

/// The portal home's path (served by `server::homeowner_portal`, T307).
pub const HOMEOWNER_HOME_ROUTE: &str = "/h";

/// The sign-in page's path (served by `server::homeowner_portal`, T307).
pub const HOMEOWNER_SIGNIN_ROUTE: &str = "/h/sign-in";

/// The sign-in code step's path: the code page posts the code and the typed number here (served
/// by `server::homeowner_portal`, T307).
pub const HOMEOWNER_CODE_ROUTE: &str = "/h/sign-in/code";

/// The texts-off switch's path (served by `server::homeowner_portal`, T307).
pub const TEXTS_OFF_ROUTE: &str = "/h/texts-off";

/// A homeowner session lasts 30 days on its device (SEC-008).
pub const HOMEOWNER_SESSION_LIFE: SignedDuration = SignedDuration::from_hours(30 * 24);

/// The on-screen confirmation of the texts-off switch (CON-035: never by text).
pub const TEXTS_OFF_LINE: &str = "Texts are off. We won't text you again unless you text START.";

/// Her contact ID and the number on file, from her own realm-checked read (SEC-046). `Debug`
/// prints no phone (PRIV-016).
#[derive(Debug)]
pub struct OnFile {
    contact: Uuid,
    phone: SecretString,
}

impl OnFile {
    /// PRIV-021, SEC-046: reads the number on file of the contact `proof` names, and nothing else.
    ///
    /// # Errors
    /// `None` when the contact has no phone; a [`laftly_privacy::api::VaultError`] when the read
    /// is refused or fails.
    pub async fn read(
        db: &mut PgConnection,
        vault: &Vault,
        proof: &HomeownerSessionProof,
    ) -> Result<Option<Self>, laftly_privacy::api::VaultError> {
        let own = read_own_contact(db, vault, proof, &[Field::Phone]).await?;
        Ok(own.phone.map(|phone| Self {
            contact: own.id,
            phone,
        }))
    }

    #[cfg(test)]
    pub(crate) fn new(contact: Uuid, phone: &str) -> Self {
        let phone = SecretString::from(phone.to_owned());
        Self { contact, phone }
    }

    /// Her vault contact ID.
    #[must_use]
    pub fn contact(&self) -> Uuid {
        self.contact
    }

    pub(crate) fn phone(&self) -> &SecretString {
        &self.phone
    }
}

/// Why a sign-in or switch did nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HomeownerError {
    /// A wrong or unreadable code, or a number not on file; the page says only "try again".
    #[error("sign-in refused")]
    Refused,
    /// Verify could not send or check the code.
    #[error("the code could not be sent or checked")]
    Verify,
    /// A database or vault call failed.
    #[error("homeowner portal database call failed")]
    Database,
}

/// The contact holding `phone`: `None` when none does; a failed read is logged once, without the
/// number, and is [`HomeownerError::Database`] (R5).
async fn contact_of(
    db: &mut PgConnection,
    vault: &Vault,
    phone: &UsPhone,
) -> Result<Option<Uuid>, HomeownerError> {
    match find_by_phone(db, vault, phone.e164()).await {
        Ok(contact) => Ok(contact),
        Err(VaultError::BadPhone) => Ok(None),
        Err(error) => {
            tracing::error!(%error, "homeowner sign-in vault lookup failed");
            Err(HomeownerError::Database)
        }
    }
}

/// The contact holding `phone`, on a connection held only for the read.
async fn contact_on_file(
    pool: &PgPool,
    vault: &Vault,
    phone: &UsPhone,
) -> Result<Option<Uuid>, HomeownerError> {
    let mut db = pool.acquire().await.map_err(|_| HomeownerError::Database)?;
    contact_of(&mut db, vault, phone).await
}

/// SEC-008, SEC-055: texts a Verify code to `phone` when it is a homeowner number on file; a
/// number not on file gets nothing and the same answer, so the page never says whether it is on
/// file. The sign-in challenge of her contact is opened or reused and committed first
/// ([`open_challenge`]); the send key is that challenge. No connection is held across Verify.
/// L-0107, D-7402: `phone` is read once ([`UsPhone`]), so the number that finds her contact is
/// the one Verify texts.
///
/// # Errors
/// [`HomeownerError::Verify`] or [`HomeownerError::Database`].
pub async fn send_sign_in_code<V: VerifyAdapter>(
    pool: &PgPool,
    (vault, verify, key): (&Vault, &V, &SecretString),
    phone: &UsPhone,
    now: Timestamp,
) -> Result<(), HomeownerError> {
    let Some(contact) = contact_on_file(pool, vault, phone).await? else {
        return Ok(());
    };
    let subject = (Purpose::HomeownerSignin, contact);
    let challenge = open_challenge(pool, subject, now)
        .await
        .map_err(|_| HomeownerError::Database)?;
    let ids = [contact.to_string(), challenge.to_string()];
    let idem = IdempotencyKey::derive(key, "verify.homeowner_signin", &[&ids[0], &ids[1]]);
    verify
        .send_code(&idem, phone.e164(), CodeChannel::Sms)
        .await
        .map(|_| ())
        .map_err(|_| HomeownerError::Verify)
}

/// SEC-008, SEC-042, SEC-055: starts the 30-day homeowner session on her contact only after a try
/// is reserved against her live sign-in challenge ([`reserve_try`]; none, and Verify is never
/// called) and Verify says `code` is the one sent to `phone`; the challenge is used in the
/// session's transaction, so two right checks start one session. Anything else is
/// [`HomeownerError::Refused`], logged as an `auth_failed` event with the contact's ID (never the
/// phone) when the number is on file. No connection is held across Verify. L-0107, D-7402: Verify
/// checks the same [`UsPhone`] that found her contact.
///
/// # Errors
/// [`HomeownerError`].
pub async fn finish_sign_in<V: VerifyAdapter>(
    pool: &PgPool,
    (vault, verify): (&Vault, &V),
    (jar, phone, code): (CookieJar, &UsPhone, &str),
    now: Timestamp,
) -> Result<CookieJar, HomeownerError> {
    let Some(contact) = contact_on_file(pool, vault, phone).await? else {
        return Err(HomeownerError::Refused);
    };
    let Some(code) = parse_code(code) else {
        return Err(refuse(pool, contact, now).await);
    };
    let subject = (Purpose::HomeownerSignin, contact);
    let reserved = reserve_try(pool, subject, now).await;
    let Some(challenge) = reserved.map_err(|_| HomeownerError::Database)? else {
        return Err(refuse(pool, contact, now).await);
    };
    match verify.check_code(phone.e164(), code.digits()).await {
        Ok(true) => start(pool, (jar, contact, challenge), now).await,
        Ok(false) => Err(refuse(pool, contact, now).await),
        Err(_) => Err(HomeownerError::Verify),
    }
}

/// SEC-055: uses `challenge` and starts her session in one transaction; a challenge another
/// right check used first rolls back and is [`HomeownerError::Refused`].
async fn start(
    pool: &PgPool,
    (jar, contact, challenge): (CookieJar, Uuid, i64),
    now: Timestamp,
) -> Result<CookieJar, HomeownerError> {
    let db = |_| HomeownerError::Database;
    let mut tx = pool.begin().await.map_err(db)?;
    if !use_challenge(&mut tx, challenge, now).await.map_err(db)? {
        return Err(HomeownerError::Refused);
    }
    let login = (Realm::Homeowner, contact);
    let jar = start_session(&mut tx, jar, login, HOMEOWNER_SESSION_LIFE, now)
        .await
        .map_err(|_| HomeownerError::Database)?;
    // PRIV-032: a number typed in the web chat is proven here, whatever became of that chat.
    keep_typed_contact(&mut tx, contact)
        .await
        .map_err(|_| HomeownerError::Database)?;
    tx.commit().await.map_err(db)?;
    Ok(jar)
}

async fn refuse(pool: &PgPool, contact: Uuid, now: Timestamp) -> HomeownerError {
    let event = SecurityEvent {
        kind: SecurityEventKind::AuthFailed,
        route: HOMEOWNER_SIGNIN_ROUTE,
        request_id: None,
        actor_ref: Some(contact),
    };
    let Ok(mut db) = pool.acquire().await else {
        return HomeownerError::Database;
    };
    match store_security_event(&mut db, &event, now).await {
        Ok(()) => HomeownerError::Refused,
        Err(_) => HomeownerError::Database,
    }
}

/// PRIV-021, CON-035, TD-CON-28: puts her number on the suppression list at once, logged with
/// channel `portal` and `now`; the caller shows [`TEXTS_OFF_LINE`] and sends no text. Returns
/// whether the number was newly listed.
///
/// # Errors
/// [`HomeownerError::Database`].
pub async fn turn_texts_off(
    db: &mut PgConnection,
    vault: &Vault,
    on_file: &OnFile,
    now: Timestamp,
) -> Result<bool, HomeownerError> {
    let how = (RevokeChannel::Portal, "portal:switch");
    suppress(db, vault, on_file.phone.expose_secret(), how, now)
        .await
        .map_err(|_| HomeownerError::Database)
}

/// What the portal home shows of her own record (PRIV-021). `Debug` prints no contact value
/// (PRIV-016).
#[derive(Clone, PartialEq, Eq)]
pub struct HomeFacts {
    /// The last four digits of the number on file.
    pub phone_last4: String,
    /// Her property address, as read from her own record.
    pub address: Option<String>,
    /// Texts come in Spanish.
    pub spanish: bool,
    /// Her number is not on the suppression list.
    pub texts_on: bool,
}

impl HomeFacts {
    /// PRIV-021, SEC-046, CON-035, D-4025: the home's facts of the contact `proof` names, and of
    /// no other: her phone and address through `read_own_contact` alone, `phone_last4` the
    /// number's last four digits, `texts_on` whether `messaging` finds the number off the
    /// suppression list, and `spanish` as the caller read it from her latest request.
    ///
    /// # Errors
    /// `None` when the contact has no phone; a [`VaultError`] when the read is refused or fails,
    /// or [`VaultError::Database`] when the suppression list cannot be read (never "texts on").
    pub async fn read(
        db: &mut PgConnection,
        vault: &Vault,
        proof: &HomeownerSessionProof,
        spanish: bool,
    ) -> Result<Option<Self>, VaultError> {
        let fields = [Field::Phone, Field::Address];
        let own = read_own_contact(db, vault, proof, &fields).await?;
        let Some(phone) = own.phone else {
            return Ok(None);
        };
        let phone = phone.expose_secret();
        let texts_on = texts_on(db, vault, phone).await;
        let digits: Vec<char> = phone.chars().filter(char::is_ascii_digit).collect();
        let last4 = digits[digits.len().saturating_sub(4)..].iter().collect();
        Ok(Some(Self {
            phone_last4: last4,
            address: own.address.map(|a| a.expose_secret().to_owned()),
            spanish,
            texts_on: texts_on.map_err(|_| VaultError::Database)?,
        }))
    }
}

impl fmt::Debug for HomeFacts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HomeFacts")
            .field("phone_last4", &"[redacted]")
            .field("address", &self.address.as_ref().map(|_| "[redacted]"))
            .field("spanish", &self.spanish)
            .field("texts_on", &self.texts_on)
            .finish()
    }
}

/// One screen of the homeowner portal. `Debug` prints no number (the phone is a [`SecretString`]).
#[derive(Debug)]
pub enum PortalScreen {
    /// The phone field; `failed` after a refused number, which is shown again as typed (A11Y-030).
    SignIn {
        /// The number as typed, kept on a failed submit (empty at first).
        phone: SecretString,
        /// Show the error summary and the field's message.
        failed: bool,
    },
    /// The code field after a send (A11Y-032), carrying the typed number to the code step.
    Code {
        /// The number the code was sent to, as typed.
        phone: SecretString,
        /// Show the error summary and the field's message.
        failed: bool,
    },
    /// The home with her record and switches.
    Home(HomeFacts),
    /// The code step of an open delete or copy request (PRIV-031).
    Request {
        /// Copy or delete.
        kind: DataRequestKind,
        /// The request's ID ([`crate::data_download::DataRequest::id`]).
        request: i64,
        /// Show the error summary and the field's message.
        failed: bool,
    },
}

#[derive(Template)]
#[template(path = "homeowner_home.html")]
struct HomeView<'a> {
    screen: &'a str,
    failed: bool,
    facts: Option<&'a HomeFacts>,
    phone: &'a str,
    request: i64,
    delete: bool,
    texts_off_line: &'a str,
    csrf: &'a str,
}

/// PRIV-012, PRIV-021, PRIV-031, A11Y-030, A11Y-032: renders `screen` with the CSRF token `csrf`;
/// the sign-in and code screens print the typed number back into the form only (a `no_store`
/// page, SEC-034).
///
/// # Errors
/// [`askama::Error`] when the template fails.
pub fn homeowner_page(screen: &PortalScreen, csrf: &str) -> Result<String, askama::Error> {
    let (name, failed, facts, phone) = match screen {
        PortalScreen::SignIn { phone, failed } => ("signin", *failed, None, Some(phone)),
        PortalScreen::Code { phone, failed } => ("code", *failed, None, Some(phone)),
        PortalScreen::Home(facts) => ("home", false, Some(facts), None),
        PortalScreen::Request { failed, .. } => ("request", *failed, None, None),
    };
    let (request, delete) = match screen {
        PortalScreen::Request { kind, request, .. } => (*request, *kind == DataRequestKind::Delete),
        _ => (0, false),
    };
    let view = HomeView {
        screen: name,
        failed,
        facts,
        phone: phone.map_or("", |p| p.expose_secret()),
        request,
        delete,
        texts_off_line: TEXTS_OFF_LINE,
        csrf,
    };
    view.render()
}

#[cfg(test)]
mod tests {
    //! TD-PRIV-05, TD-CON-28, TD-A11Y-02, TD-SEC-25 (homeowner sign-in): the pages, the switch
    //! and the code-gated sign-in. Fake data only.

    use axum_extra::extract::cookie::CookieJar;
    use jiff::Timestamp;
    use laftly_adapters::api::{AdapterError, CodeChannel, IdempotencyKey, VerifyAdapter};
    use laftly_messaging::api::optout_records;
    use laftly_privacy::api::{NewContact, UsPhone, Vault, store_contact, store_typed_contact};
    use secrecy::SecretString;
    use sqlx::PgPool;

    use super::{
        HomeFacts, HomeownerError, OnFile, PortalScreen, finish_sign_in, homeowner_page,
        send_sign_in_code, turn_texts_off,
    };
    use crate::data_download::DataRequestKind;
    use crate::session::{Realm, current_session};

    const PHONE: &str = "+19285550100";
    const TEMPLATE: &str = include_str!("../templates/homeowner_home.html");

    struct FakeVerify;

    impl VerifyAdapter for FakeVerify {
        async fn send_code(
            &self,
            _: &IdempotencyKey,
            _: &str,
            _: CodeChannel,
        ) -> Result<String, AdapterError> {
            Ok("VEfake".to_owned())
        }
        async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
            Ok(code == "123456")
        }
    }

    fn vault() -> Vault {
        let key = |k: &str| SecretString::from(format!("1:{k}"));
        let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
        let (seal, index) = ("UlJS".repeat(10) + "UlI=", "YmJi".repeat(10) + "YmI=");
        Vault::new(&key(&seal), &key(&index), &url).expect("vault")
    }

    fn facts(texts_on: bool) -> HomeFacts {
        HomeFacts {
            phone_last4: "0100".to_owned(),
            address: Some("12 Example Way".to_owned()),
            spanish: false,
            texts_on,
        }
    }

    /// TD-PRIV-05 (PRIV-012): no field for an SSN, a driver's license or a tax ID image.
    #[test]
    fn no_page_asks_for_an_ssn_license_or_tax_id() {
        let lower = TEMPLATE.to_lowercase();
        for banned in [
            "ssn",
            "social security",
            "driver",
            "license",
            "tax id",
            "type=\"file\"",
        ] {
            assert!(!lower.contains(banned), "{banned}");
        }
    }

    /// TD-A11Y-02 (A11Y-030, A11Y-032): one paste-friendly one-time-code field; a failed submit
    /// is titled "Error: " with a focused summary first.
    #[test]
    fn code_fields_take_a_pasted_code_and_errors_lead() {
        let request = PortalScreen::Request {
            kind: DataRequestKind::Delete,
            request: 41,
            failed: true,
        };
        for screen in [code_screen(true), request] {
            let page = homeowner_page(&screen, "t").expect("page");
            assert_eq!(page.matches("autocomplete=\"one-time-code\"").count(), 1);
            assert!(page.contains("inputmode=\"numeric\""));
            assert!(page.contains("<title>Error: ") && page.contains("role=\"alert\""));
            assert!(!page.contains("disabled") && !page.contains("maxlength"));
            assert!(page.contains("id=\"code-error\">Error: Type the 6-digit code"));
            assert!(page.contains("code-hint code-error\" aria-invalid=\"true\""));
            let heading = page.find("<h1>").expect("heading must be present");
            let alert = page.find("role=\"alert\"").expect("alert must be present");
            let form = page.find("<form").expect("form must be present");
            assert!(heading < alert, "heading must precede the alert");
            assert!(alert < form, "alert must precede the form");
        }
    }

    fn code_screen(failed: bool) -> PortalScreen {
        let phone = SecretString::from(PHONE.to_owned());
        PortalScreen::Code { phone, failed }
    }

    /// TD-A11Y-02 (A11Y-030): a refused number is shown again as typed, marked invalid, with the
    /// summary's words by the field; `Debug` of the screen prints no number.
    #[test]
    fn a_failed_sign_in_keeps_the_number_and_marks_the_field() {
        let phone = SecretString::from("928 555 01".to_owned());
        let screen = PortalScreen::SignIn {
            phone,
            failed: true,
        };
        let page = homeowner_page(&screen, "t").expect("page");
        assert!(page.contains("value=\"928 555 01\"") && page.contains("aria-invalid=\"true\""));
        assert!(page.contains("id=\"phone-error\">Error: Check your mobile number and try again"));
        let heading = page.find("<h1>").expect("heading must be present");
        let alert = page.find("role=\"alert\"").expect("alert must be present");
        assert!(heading < alert, "heading must precede the alert");
        assert!(!format!("{screen:?}").contains("555"));
    }

    /// SEC-008, PRIV-031: the code page carries the typed number to the code step, and a
    /// request's code page carries its ID to its own route; the delete page promises no wait.
    #[test]
    fn each_code_page_posts_what_its_step_needs() {
        let code = homeowner_page(&code_screen(false), "t").expect("page");
        assert!(code.contains("action=\"/h/sign-in/code\""));
        assert!(code.contains(&format!("name=\"phone\" value=\"{PHONE}\"")));
        let screen = |kind| PortalScreen::Request {
            kind,
            request: 41,
            failed: false,
        };
        let delete = homeowner_page(&screen(DataRequestKind::Delete), "t").expect("page");
        assert!(delete.contains("action=\"/h/my-data/code\""));
        assert!(delete.contains("name=\"request\" value=\"41\""));
        assert!(delete.contains("right away") && !delete.contains("30 days"));
        let copy = homeowner_page(&screen(DataRequestKind::Copy), "t").expect("page");
        assert!(copy.contains("Download my copy") && !copy.contains("Send"));
    }

    /// TD-PRIV-05 (PRIV-021, PRIV-031): the home shows her record, the switch while texts are on
    /// and the download; with texts off it says how to turn them back on.
    #[test]
    fn the_home_shows_her_record_and_switch() {
        let on = homeowner_page(&PortalScreen::Home(facts(true)), "t").expect("page");
        assert!(on.contains("12 Example Way") && on.contains("0100"));
        assert!(on.contains("action=\"/h/texts-off\"") && on.contains("Download my data"));
        let off = homeowner_page(&PortalScreen::Home(facts(false)), "t").expect("page");
        assert!(!off.contains("action=\"/h/texts-off\"") && off.contains("START"));
        let debug = format!("{:?}", facts(true));
        assert!(!debug.contains("0100") && !debug.contains("Example Way"));
    }

    /// TD-CON-28 (CON-035): the switch lists her number at once, once.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn texts_off_lists_the_number_at_once(pool: PgPool) {
        let (mut db, vault) = (pool.acquire().await.expect("db"), vault());
        let phone = Some(SecretString::from(PHONE.to_owned()));
        let new = NewContact {
            phone,
            ..NewContact::default()
        };
        let id = store_contact(&mut db, &vault, &new).await.expect("contact");
        let her = OnFile::new(id, PHONE);
        // After the database's own clock made her contact: an earlier opt-out isn't hers.
        let now = Timestamp::from_second(Timestamp::now().as_second() + 60).expect("time");
        assert_eq!(turn_texts_off(&mut db, &vault, &her, now).await, Ok(true));
        let logged = optout_records(&mut db, id).await.expect("records");
        let logged: Vec<_> = logged
            .iter()
            .map(|r| (r.start, r.channel.as_str(), r.at))
            .collect();
        assert_eq!(logged, [(false, "portal", now)]);
        assert_eq!(turn_texts_off(&mut db, &vault, &her, now).await, Ok(false));
        // Another module's table, read through `query_to_xml` as `server`'s tests do.
        let texts = sqlx::query_scalar!(
            r#"SELECT coalesce((xpath('/row/v/text()', query_to_xml($1::text, false, true, '')))[1]::text, '') AS "v!""#,
            "SELECT count(*) AS v FROM messaging.outbox"
        );
        let texts = texts.fetch_one(&mut *db).await.expect("texts");
        assert_eq!(texts, "0", "confirmed on screen, never by text");
    }

    /// PRIV-032: a number typed in the web chat and never proven there is proven by a sign-in: a wrong
    /// code leaves its contact marked as only typed, the right one ends the mark for good.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn a_sign_in_proves_a_typed_number(pool: PgPool) {
        let (mut db, vault) = (pool.acquire().await.expect("db"), vault());
        let her = UsPhone::parse(PHONE).expect("fake US number");
        let stored = store_typed_contact(&mut db, &vault, &her).await;
        stored.expect("contact");
        let now = Timestamp::from_second(1_800_000_000).expect("time");
        let key = SecretString::from("fake-key-for-tests".to_owned());
        let send = send_sign_in_code(&pool, (&vault, &FakeVerify, &key), &her, now).await;
        assert_eq!(send, Ok(()));
        for (code, signs_in, marks) in [("654321", false, "1"), ("123456", true, "0")] {
            let parts = (&vault, &FakeVerify);
            let done = finish_sign_in(&pool, parts, (CookieJar::new(), &her, code), now).await;
            assert_eq!(done.is_ok(), signs_in);
            let left = sqlx::query_scalar!(
                r#"SELECT coalesce((xpath('/row/v/text()', query_to_xml($1::text, false, true, '')))[1]::text, '') AS "v!""#,
                "SELECT count(*) AS v FROM privacy.typed_contact"
            );
            assert_eq!(left.fetch_one(&mut *db).await.expect("marks"), marks);
        }
    }

    /// SEC-008, SEC-055: only the right code, after a sign-in send, signs her in, to her own
    /// contact in the homeowner realm. A code that isn't 6 digits uses no try, and each refusal of
    /// a number on file is one `auth_failed` event naming her contact.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn only_the_right_code_signs_her_in(pool: PgPool) {
        let (mut db, vault) = (pool.acquire().await.expect("db"), vault());
        let phone = Some(SecretString::from(PHONE.to_owned()));
        let new = NewContact {
            phone,
            ..NewContact::default()
        };
        let id = store_contact(&mut db, &vault, &new).await.expect("contact");
        let now = Timestamp::from_second(1_800_000_000).expect("time");
        let parts = (&vault, &FakeVerify);
        let key = SecretString::from("fake-key-for-tests".to_owned());
        let her = UsPhone::parse(PHONE).expect("fake US number");
        let send = send_sign_in_code(&pool, (&vault, &FakeVerify, &key), &her, now).await;
        assert_eq!(send, Ok(()));
        for (phone, code) in [(PHONE, "654321"), (PHONE, "12"), ("+19285550199", "123456")] {
            let phone = UsPhone::parse(phone).expect("fake US number");
            let refused = finish_sign_in(&pool, parts, (CookieJar::new(), &phone, code), now);
            assert_eq!(refused.await.err(), Some(HomeownerError::Refused));
        }
        let tries = sqlx::query_scalar!("SELECT tries FROM portals.code_challenge");
        let tries = tries.fetch_all(&mut *db).await.expect("tries");
        assert_eq!(tries, [1], "only the wrong 6 digits used a try");
        let named = sqlx::query_scalar!(
            "SELECT actor_ref FROM portals.security_event WHERE kind = 'auth_failed'"
        );
        let named = named.fetch_all(&mut *db).await.expect("events");
        assert_eq!(
            named,
            [Some(id), Some(id)],
            "her contact, no unknown number"
        );
        let signed = finish_sign_in(&pool, parts, (CookieJar::new(), &her, "123456"), now);
        let jar = signed.await.expect("signed in");
        let session = current_session(&mut db, &jar, now).await.expect("db");
        let session = session.expect("live session");
        assert_eq!(session.realm(), Realm::Homeowner);
        assert_eq!(session.homeowner_contact(), Some(id), "her own contact");
    }
}
