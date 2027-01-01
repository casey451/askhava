//! Serves the homeowner's pages: sign-in by texted code, home, their data and their photos.
//!
//! A number not on file gets the same pages and answers as a known one, so nobody can find out who
//! uses Laftly. Limits are counted before a code is sent or checked. A copy or delete request needs
//! its own code, or a single-use emailed link when the number has opted out of texts. A photo is
//! re-encoded and shown to the homeowner before it can go on a job card; the short-lived link to it
//! is its own key, with no session.
//! Requirements: A11Y-027, CARD-013, CON-035, INT-044, PRIV-011, PRIV-014, PRIV-015, PRIV-021,
//! PRIV-025, PRIV-028, PRIV-031, SEC-008, SEC-014, SEC-019, SEC-026, SEC-034, SEC-037, SEC-042,
//! SEC-046, SEC-048.

use std::future::Future;
use std::io;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{
    DefaultBodyLimit, Extension, FromRef, FromRequest, Multipart, Path, Request, State,
};
use axum::http::StatusCode;
use axum::http::header::{
    CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE, HeaderValue, LOCATION,
};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use jiff::Timestamp;
use laftly_adapters::api::{
    AdapterError, CodeChannel, IdempotencyKey, LocalStorage, TwilioConfig, VerifyAdapter,
    twilio_clients,
};
use laftly_businesses::api::public_names;
use laftly_core::api::{Clock, Environment, IdSecret, LinkToken, Settings, SystemClock};
use laftly_intake::api::{
    Admission, PhotoPress, card_went_out, consent_records_of, conversations,
    conversations_of_contact, jobs_of_contact, photo_answer, photo_job_is_hers, press_photo,
};
use laftly_jobs::api::job_by_number;
use laftly_messaging::api::{Language, PostalAddress, held_words};
use laftly_portals::api::{
    Acted, ButtonForm, CARD_FALLBACK_NAME, CookieJar, CsrfField, CsrfForm, DATA_CODE_ROUTE,
    DATA_LINK_ROUTE, DATA_REQUEST_ROUTE, DOWNLOAD_ROUTE, DataRequestKind, DownloadOwner,
    HOMEOWNER_CODE_ROUTE, HOMEOWNER_HOME_ROUTE, HOMEOWNER_SIGNIN_ROUTE, HeldItem, HomeFacts,
    HomeownerError, LinkPage, LinkScreen, LinkSent, OnFile, PHOTO_UPLOAD_ROUTE, PortalScreen,
    RequestError, Section, TEXTS_OFF_ROUTE, TOO_BIG_ERROR, UploadScreen, VERIFY_DAILY_THRESHOLD,
    WebSecurity, admit_code_send, admit_code_try, confirm_data_link, confirm_request, csrf_matches,
    csrf_token, current_session, data_link_page, download_file, ensure_pre_session, finish_sign_in,
    her_open_request, homeowner_page, more_held_items, no_store, number_listed, open_data_link,
    open_request, own_conversation_item, photo_upload_page, refuse_cross_site, resend_request_code,
    security_event_client, send_request_link, send_sign_in_code, turn_texts_off, upload_screen,
};
use laftly_privacy::api::{
    DEFAULT_MIN_SHORT_SIDE, HomeownerSessionProof, MAX_PHOTO_BYTES, PhotoError, PhotoSeal,
    PhotoTaken, UsPhone, find_by_phone, issue_link, open_link, photo_path, prepare_job_upload,
};
use laftly_quotes::api::held_quotes;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use super::code_provider_log::{data_code_page, provider_failed, sign_in_page_after};
use super::code_reply_floor::hold_back;
use super::form_body::{broke_off, still_open};
use crate::inbound_text::Webhooks;

/// A boxed Verify answer, so the part can be any [`VerifyAdapter`].
type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, AdapterError>> + Send + 'a>>;

/// [`VerifyAdapter`] behind a box (its methods return `impl Future`, so it has no `dyn` form).
trait BoxedVerify: Send + Sync {
    /// Sends a code to `to`, once per `key`, and gives the provider's ID for the send.
    fn send<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        to: &'a str,
        by: CodeChannel,
    ) -> Answer<'a, String>;
    /// Whether `code` is the one last sent to `to`.
    fn check<'a>(&'a self, to: &'a str, code: &'a str) -> Answer<'a, bool>;
}

impl<V: VerifyAdapter + Send + Sync> BoxedVerify for V {
    fn send<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        to: &'a str,
        by: CodeChannel,
    ) -> Answer<'a, String> {
        Box::pin(self.send_code(key, to, by))
    }

    fn check<'a>(&'a self, to: &'a str, code: &'a str) -> Answer<'a, bool> {
        Box::pin(self.check_code(to, code))
    }
}

/// The homeowner sign-in's Verify client (SEC-008): Twilio Verify in `main`, a fake in the
/// tests.
pub struct HomeownerVerify(Box<dyn BoxedVerify>);

impl HomeownerVerify {
    /// Codes sent and checked through `verify`.
    #[must_use]
    pub fn new<V: VerifyAdapter + Send + Sync + 'static>(verify: V) -> Self {
        Self(Box::new(verify))
    }
}

impl VerifyAdapter for HomeownerVerify {
    async fn send_code(
        &self,
        idempotency: &IdempotencyKey,
        to: &str,
        channel: CodeChannel,
    ) -> Result<String, AdapterError> {
        self.0.send(idempotency, to, channel).await
    }

    async fn check_code(&self, to: &str, code: &str) -> Result<bool, AdapterError> {
        self.0.check(to, code).await
    }
}

/// The Verify part `main` passes to `RouterParts::with_homeowner_verify`: the Twilio Verify
/// client from `pairs`; `None` in dev and CI without Twilio settings (SEC-008).
///
/// # Errors
///
/// Bad Twilio settings in the test or live project. Never a value.
pub fn homeowner_verify<I>(settings: &Settings, pairs: I) -> io::Result<Option<HomeownerVerify>>
where
    I: IntoIterator<Item = (String, String)>,
{
    match TwilioConfig::from_settings(settings, pairs) {
        Ok(config) => {
            let (_, _, verify) = twilio_clients(&config).map_err(io::Error::other)?;
            Ok(Some(HomeownerVerify::new(verify)))
        }
        Err(error) => match settings.environment() {
            Environment::Dev | Environment::Ci => Ok(None),
            Environment::Test | Environment::Live => Err(io::Error::other(error)),
        },
    }
}

/// The portal routes' state.
#[derive(Clone)]
struct Portal {
    /// The app's database pool.
    pool: PgPool,
    /// System time: sessions, codes and limits never follow the test clock.
    clock: Arc<dyn Clock>,
    /// Records refused cross-site and CSRF posts as security events (SEC-048).
    security: WebSecurity,
    /// The Twilio webhooks, for their vault and ID secret; with none, nothing is sent.
    hooks: Option<Arc<Webhooks>>,
    /// Sends and checks the codes; with none, no code passes.
    verify: Option<Arc<HomeownerVerify>>,
    /// The footer address of the emailed data-request link.
    postal: Option<Arc<PostalAddress>>,
    /// The photo keys and store; with none, uploads fail and every photo link is a 404.
    photos: Option<Arc<PhotoParts>>,
}

impl FromRef<Portal> for WebSecurity {
    fn from_ref(state: &Portal) -> Self {
        state.security.clone()
    }
}

/// The request's client address, for the SEC-014 limits; never stored (SEC-040).
#[derive(Clone, Copy)]
struct ClientIp(IpAddr);

/// The path of a data request's "Text me the code again" form.
pub const DATA_RESEND_ROUTE: &str = "/h/my-data/resend";

/// The portal and data routes over `pool`, with the webhooks' vault and ID secret, `verify` and
/// the data-request link email's footer `postal` line.
///
/// Signing in:
///
/// - `GET` and `POST` [`HOMEOWNER_SIGNIN_ROUTE`]: the phone form, and sending the code. A number
///   not on file gets the same page and no code.
/// - `POST` [`HOMEOWNER_CODE_ROUTE`]: the right code starts a 30-day session (SEC-008).
/// - `GET` [`HOMEOWNER_HOME_ROUTE`]: the person's own requests.
/// - `POST` [`TEXTS_OFF_ROUTE`]: puts the number on the do-not-text list at once (CON-035).
///
/// Their data (PRIV-031, PRIV-011):
///
/// - `GET` [`DOWNLOAD_ROUTE`]: everything held about the signed-in person as one file ([`held_file`]).
/// - `POST` [`DATA_REQUEST_ROUTE`]: opens a copy or delete request and texts its code.
/// - `POST` [`DATA_RESEND_ROUTE`]: texts that code again, never to a number that has since opted out.
/// - `POST` [`DATA_CODE_ROUTE`]: with the right code, a copy answers the file and a delete runs.
/// - `GET` and `POST` [`DATA_LINK_ROUTE`]: the same request for a number that has opted out of
///   texts, by a 15-minute single-use link to the person's confirmed email. The `GET` changes
///   nothing, and a copy answers only the sign-in link, never data (SEC-026, SEC-037).
///
/// Their photos (INT-044, PRIV-014, CARD-013):
///
/// - `GET` and `POST` `PHOTO_UPLOAD_ROUTE`: the upload page for the person's own request. A file is
///   checked, stripped of its metadata and re-encoded, then shown back. Only their "yes" to that
///   preview lets it onto a job card, and "remove" deletes it. After the card went out it is a 409.
/// - `GET` [`PHOTO_LINK_ROUTE`]: one photo by a short-lived token. It needs no session, because the
///   token is the key (PRIV-028).
///
/// Every answer is `no-store`. Every `POST` passes the cross-site check, then the CSRF check, then
/// the session. Sends count against the address and then the contact, so an unknown number still
/// uses up the address's limit (SEC-014). Without the vault or the Verify client the pages still
/// work, but nothing is sent and no code passes.
pub fn routes(
    pool: PgPool,
    hooks: Option<&Arc<Webhooks>>,
    (verify, postal): (Option<HomeownerVerify>, Option<PostalAddress>),
    photos: Option<PhotoParts>,
) -> Router {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let security = WebSecurity::new(pool.clone(), Arc::clone(&clock));
    let state = Portal {
        pool,
        clock,
        security: security.clone(),
        hooks: hooks.cloned(),
        verify: verify.map(Arc::new),
        postal: postal.map(Arc::new),
        photos: photos.map(Arc::new),
    };
    let upload = Router::new()
        .route(PHOTO_UPLOAD_ROUTE, get(photos_page).post(photos_post))
        .layer(DefaultBodyLimit::max(MAX_PHOTO_BYTES + FORM_SLACK));
    Router::new()
        .route(HOMEOWNER_SIGNIN_ROUTE, get(sign_in_page).post(send))
        .route(HOMEOWNER_CODE_ROUTE, post(check))
        .route(HOMEOWNER_HOME_ROUTE, get(home))
        .route(TEXTS_OFF_ROUTE, post(texts_off))
        .route(DOWNLOAD_ROUTE, get(download))
        .route(DATA_REQUEST_ROUTE, post(data_request))
        .route(DATA_CODE_ROUTE, post(data_code))
        .route(DATA_RESEND_ROUTE, post(data_resend))
        .route(DATA_LINK_ROUTE, get(data_link).post(data_link_press))
        .merge(upload)
        .route(PHOTO_LINK_ROUTE, get(photo))
        .route_layer(from_fn(note_client))
        .with_state(state)
        .layer(from_fn_with_state(security, refuse_cross_site))
        .layer(from_fn(no_store))
}

/// Notes the client address (SEC-040) for the limits.
async fn note_client(mut request: Request, next: Next) -> Response {
    let ip = security_event_client(&request);
    request.extensions_mut().insert(ClientIp(ip));
    next.run(request).await
}

/// A failed read or render: a bare 500, logged once here without values.
fn failed(what: &'static str) -> Response {
    tracing::warn!(what, "homeowner portal page failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// The answer to a request with no homeowner session: a 401 linking to `/h/sign-in`, with no detail
/// (SEC-008, SEC-034).
fn signed_out() -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><title>Sign in</title></head><body><main>\
         <h1>Sign in</h1><p><a href=\"{HOMEOWNER_SIGNIN_ROUTE}\">Sign in</a> to see this page.\
         </p></main></body></html>"
    );
    (StatusCode::UNAUTHORIZED, Html(page)).into_response()
}

/// `screen` with the jar's CSRF token, answered with `status`.
fn shown(jar: &CookieJar, screen: &PortalScreen, status: StatusCode) -> Response {
    let Some(csrf) = csrf_token(jar) else {
        return failed("csrf token");
    };
    match homeowner_page(screen, &csrf) {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => failed("homeowner page"),
    }
}

/// The code page for the number as typed; `failed` after a wrong or refused code.
fn code_page(jar: &CookieJar, phone: &str, failed: bool) -> Response {
    let phone = SecretString::from(phone.to_owned());
    let status = if failed {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    shown(jar, &PortalScreen::Code { phone, failed }, status)
}

/// `GET` [`HOMEOWNER_SIGNIN_ROUTE`] (SEC-008, SEC-042): the phone form, with a pre-session cookie
/// for its CSRF token. Changes nothing stored.
async fn sign_in_page(jar: CookieJar) -> Response {
    let Ok(jar) = ensure_pre_session(jar) else {
        return failed("pre-session");
    };
    let screen = PortalScreen::SignIn {
        phone: SecretString::from(String::new()),
        failed: false,
    };
    let page = shown(&jar, &screen, StatusCode::OK);
    (jar, page).into_response()
}

/// The sign-in forms: the CSRF token, the typed number and, on the code step, the code. A missing
/// field reads as empty, so the CSRF check is reached first; any other field fails the parse.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SignInForm {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    code: String,
}

impl CsrfField for SignInForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// Whether `admitted` let the request through; an error refuses.
fn passed<E>(admitted: Result<Admission, E>) -> bool {
    matches!(admitted, Ok(Admission::Admitted))
}

/// The contact holding `phone`; `Ok(None)` for none or no vault. A failed lookup is logged once,
/// without the number, and is `Err`.
async fn on_file(state: &Portal, phone: &UsPhone) -> Result<Option<Uuid>, ()> {
    let Some(hooks) = state.hooks.as_deref() else {
        return Ok(None);
    };
    let mut db = state.pool.acquire().await.map_err(lookup_failed)?;
    find_by_phone(&mut db, &hooks.vault, phone.e164())
        .await
        .map_err(lookup_failed)
}

/// `POST` [`HOMEOWNER_SIGNIN_ROUTE`] (SEC-008, SEC-014): after the per-IP and per-number send
/// limits, one code to a number on file; every admitted or refused number gets the same code page.
///
/// A failed lookup refuses the send. The typed number is read once ([`UsPhone`]); that `+1` and ten
/// digits find the contact Verify texts.
async fn send(
    State(state): State<Portal>,
    Extension(ClientIp(ip)): Extension<ClientIp>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<SignInForm>,
) -> Response {
    let Ok(phone) = UsPhone::parse(&form.phone) else {
        let phone = SecretString::from(form.phone);
        let screen = PortalScreen::SignIn {
            phone,
            failed: true,
        };
        return shown(&jar, &screen, StatusCode::BAD_REQUEST);
    };
    let now = state.clock.now();
    let Ok(contact) = on_file(&state, &phone).await else {
        return code_page(&jar, &form.phone, false);
    };
    let threshold = i32::try_from(VERIFY_DAILY_THRESHOLD).unwrap_or(i32::MAX);
    let limit = admit_code_send(&state.pool, (ip, contact), (now, threshold)).await;
    let parts = state.hooks.clone().zip(state.verify.clone());
    if let (true, Some(parts)) = (passed(limit), parts) {
        tokio::spawn(send_later(state.pool.clone(), parts, phone, now));
    }
    code_page(&jar, &form.phone, false)
}

/// TD-PICK-36: sends the sign-in code off the request, so the code page never
/// waits on the challenge write or Verify and its timing does not show whether a number is on
/// file; a failure is logged once, without the number.
async fn send_later(
    pool: PgPool,
    (hooks, verify): (Arc<Webhooks>, Arc<HomeownerVerify>),
    phone: UsPhone,
    now: Timestamp,
) {
    let keys = (&hooks.vault, verify.as_ref(), &hooks.id_secret);
    if let Err(error) = send_sign_in_code(&pool, keys, &phone, now).await {
        tracing::warn!(%error, "homeowner sign-in code not sent");
    }
}

/// `POST` [`HOMEOWNER_CODE_ROUTE`] (SEC-008, SEC-014, SEC-020): after the per-IP try limit, checks
/// the code; a right one starts her 30-day session and goes to her home (303).
///
/// Verify checks the same [`UsPhone`] that finds her contact; a number that is not a US one is a
/// wrong try. Every answer but a sign-in comes no sooner than 1 second after the request
/// ([`hold_back`]), so its time does not show whether the number is on file (SEC-008).
async fn check(
    State(state): State<Portal>,
    Extension(ClientIp(ip)): Extension<ClientIp>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<SignInForm>,
) -> Response {
    let started = tokio::time::Instant::now();
    hold_back(started, checked(&state, ip, jar, form).await).await
}

/// [`check`]'s work.
async fn checked(state: &Portal, ip: IpAddr, jar: CookieJar, form: SignInForm) -> Response {
    let now = state.clock.now();
    let parts = state.hooks.as_deref().zip(state.verify.as_deref());
    let admitted = passed(admit_code_try(&state.pool, (ip, None), now).await);
    let phone = UsPhone::parse(&form.phone).ok();
    let Some(((hooks, verify), phone)) = parts.filter(|_| admitted).zip(phone) else {
        return code_page(&jar, &form.phone, true);
    };
    let typed = (jar.clone(), &phone, form.code.as_str());
    match finish_sign_in(&state.pool, (&hooks.vault, verify), typed, now).await {
        Ok(jar) => {
            let to = HeaderValue::from_static(HOMEOWNER_HOME_ROUTE);
            (jar, (StatusCode::SEE_OTHER, [(LOCATION, to)])).into_response()
        }
        Err(HomeownerError::Database) => failed("sign-in check"),
        Err(error) => sign_in_page_after(error, code_page(&jar, &form.phone, true)),
    }
}

/// SEC-046: her session's proof, else the signed-out answer.
async fn signed_in(
    state: &Portal,
    jar: &CookieJar,
) -> Result<HomeownerSessionProof, Box<Response>> {
    let Ok(mut db) = state.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    match current_session(&mut db, jar, state.clock.now()).await {
        Ok(session) => session
            .and_then(|s| s.homeowner_proof(crate::session_minter()))
            .ok_or_else(|| Box::new(signed_out())),
        Err(_) => Err(Box::new(failed("session"))),
    }
}

/// CON-026: whether her latest request's texts are in Spanish; `false` with no request.
async fn spanish(db: &mut PgConnection, contact: Uuid) -> Result<bool, &'static str> {
    // Home and request links need just one language. The download still
    // reads every request for the contact's complete consent history.
    laftly_intake::api::latest_request_language(db, contact)
        .await
        .map(|language| language.as_deref() == Some("es"))
        .map_err(|_| "requests")
}

/// PRIV-021: her home page, read through her own proof alone; no number on file is signed out.
async fn home_page(state: &Portal, jar: &CookieJar, proof: &HomeownerSessionProof) -> Response {
    let Some(hooks) = state.hooks.as_deref() else {
        return failed("vault");
    };
    let Ok(mut db) = state.pool.acquire().await else {
        return failed("connection");
    };
    let her = match OnFile::read(&mut db, &hooks.vault, proof).await {
        Ok(Some(her)) => her,
        Ok(None) => return signed_out(),
        Err(_) => return failed("her record"),
    };
    let spanish = match spanish(&mut db, her.contact()).await {
        Ok(spanish) => spanish,
        Err(what) => return failed(what),
    };
    match HomeFacts::read(&mut db, &hooks.vault, proof, spanish).await {
        Ok(Some(facts)) => shown(jar, &PortalScreen::Home(facts), StatusCode::OK),
        Ok(None) => signed_out(),
        Err(_) => failed("home facts"),
    }
}

/// `GET` [`HOMEOWNER_HOME_ROUTE`] (PRIV-021, SEC-034, SEC-046): her own record. Changes nothing.
async fn home(State(state): State<Portal>, jar: CookieJar) -> Response {
    match signed_in(&state, &jar).await {
        Ok(proof) => home_page(&state, &jar, &proof).await,
        Err(answer) => *answer,
    }
}

/// `POST` [`TEXTS_OFF_ROUTE`] (CON-035, PRIV-021): puts her number on the suppression list at once
/// and shows her home with the on-screen confirmation; no text is sent.
async fn texts_off(
    State(state): State<Portal>,
    jar: CookieJar,
    CsrfForm(_): CsrfForm<ButtonForm>,
) -> Response {
    let proof = match signed_in(&state, &jar).await {
        Ok(proof) => proof,
        Err(answer) => return *answer,
    };
    let Some(hooks) = state.hooks.as_deref() else {
        return failed("vault");
    };
    let Ok(mut db) = state.pool.acquire().await else {
        return failed("connection");
    };
    let her = match OnFile::read(&mut db, &hooks.vault, &proof).await {
        Ok(Some(her)) => her,
        Ok(None) => return signed_out(),
        Err(_) => return failed("her record"),
    };
    let now = state.clock.now();
    if turn_texts_off(&mut db, &hooks.vault, &her, now)
        .await
        .is_err()
    {
        return failed("texts off");
    }
    drop(db);
    let home = home_page(&state, &jar, &proof).await;
    if home.status().is_success() {
        return home;
    }
    texts_are_off()
}

/// CON-035: the confirmation alone, for texts turned off when her home could not be read after it:
/// the stored switch is never shown as failed.
fn texts_are_off() -> Response {
    let off = laftly_portals::api::TEXTS_OFF_LINE;
    let line = format!("{off} <a href=\"{HOMEOWNER_HOME_ROUTE}\">Go back to your page</a>.");
    note(StatusCode::OK, ("Texts are off", "Texts are off"), &line)
}

/// Preserve the session proof with the number it authorized (SEC-046, PRIV-031).
async fn her_with_proof(state: &Portal, jar: &CookieJar) -> Result<DownloadOwner, Box<Response>> {
    let proof = signed_in(state, jar).await?;
    let Some(hooks) = state.hooks.as_deref() else {
        return Err(Box::new(failed("vault")));
    };
    let Ok(mut db) = state.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    match DownloadOwner::read(&mut db, &hooks.vault, proof).await {
        Ok(Some(her)) => Ok(her),
        Ok(None) => Err(Box::new(signed_out())),
        Err(_) => Err(Box::new(failed("her record"))),
    }
}

/// SEC-046: the number on file read through her session's proof, else the signed-out answer.
async fn her(state: &Portal, jar: &CookieJar) -> Result<OnFile, Box<Response>> {
    her_with_proof(state, jar)
        .await
        .map(DownloadOwner::into_on_file)
}

/// The Arizona day of `at` (UTC-7 all year, no daylight saving), as "November 1, 2026".
fn arizona_day(at: Timestamp) -> String {
    let arizona = jiff::tz::TimeZone::fixed(jiff::tz::offset(-7));
    at.to_zoned(arizona).strftime("%B %-d, %Y").to_string()
}

/// One held record of `contact`'s for the file.
fn item(contact: Uuid, section: Section, at: Timestamp, words: String) -> HeldItem {
    HeldItem {
        contact,
        section,
        at,
        words,
    }
}

mod requests;
use requests::{
    data_code, data_link, data_link_press, data_request, data_resend, download, note, quote_items,
    request_items,
};

mod uploads;
use uploads::{FORM_SLACK, download_answer, lookup_failed, photo, photos_page, photos_post};
#[allow(
    unused_imports,
    reason = "integration tests compile this file as a private module and use only part of its public API"
)]
pub use uploads::{PHOTO_LINK_ROUTE, PhotoParts, photo_parts};
#[cfg(test)]
use uploads::{PhotoPost, upload_fields};

#[cfg(test)]
mod tests {
    //! SEC-010: the photo post refuses a field or part `photo_upload.html` does not post.

    use super::*;
    use crate::owner_tools::tests::{check, parses};

    const BOUNDARY: &str = "fakeboundary827";

    /// `upload_fields` over a multipart body posting `names` in order, each with a fake value.
    async fn fields(names: &[&str]) -> (PhotoPost, bool) {
        let mut body = String::new();
        for name in names {
            body.push_str(&format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\nfake\r\n"
            ));
        }
        body.push_str(&format!("--{BOUNDARY}--\r\n"));
        let request = Request::builder()
            .method("POST")
            .header(
                CONTENT_TYPE,
                format!("multipart/form-data; boundary={BOUNDARY}"),
            )
            .body(Body::from(body))
            .expect("fake request");
        let parts = Multipart::from_request(request, &())
            .await
            .expect("multipart");
        upload_fields(parts).await
    }

    /// SEC-010: the form-encoded answer form takes `csrf`, `answer` and `photo_id` and
    /// refuses an unknown name, the multipart-only `photo` included.
    #[test]
    fn the_answer_form_refuses_an_unknown_field() {
        check(&[(parses::<PhotoPost>, &["csrf", "answer", "photo_id"])]);
        assert!(!parses::<PhotoPost>(&["csrf", "photo"]));
    }

    /// SEC-010: the served parts are taken; an unknown or a repeated part marks the post
    /// refused, and the token is still read past an unknown part for the CSRF check.
    #[tokio::test]
    async fn the_upload_refuses_an_unknown_or_repeated_part() {
        let (post, known) = fields(&["csrf", "photo"]).await;
        assert!(known);
        assert_eq!(post.csrf, "fake");
        assert_eq!(post.photo.as_deref(), Some(&b"fake"[..]));
        for names in [
            &["csrf", "photo", "answer"][..],
            &["csrf", "photo", "photo"],
            &["csrf", "csrf", "photo"],
        ] {
            assert!(!fields(names).await.1, "{names:?}");
        }
        let (post, known) = fields(&["stray", "csrf"]).await;
        assert!(!known);
        assert_eq!(post.csrf, "fake");
    }

    /// A file over the limit is `over`; a body that breaks off inside the file is refused as
    /// broken, not as too big, and the token before it is still read for the CSRF check.
    #[tokio::test]
    async fn a_broken_upload_is_not_called_too_big() {
        let head = format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"csrf\"\r\n\r\nfake\r\n\
             --{BOUNDARY}\r\nContent-Disposition: form-data; name=\"photo\"\r\n\r\n"
        );
        let whole = format!("{head}{}\r\n--{BOUNDARY}--\r\n", "x".repeat(2_000));
        for (body, over) in [(whole, true), (format!("{head}cut off"), false)] {
            let mut request = Request::builder()
                .method("POST")
                .header(
                    CONTENT_TYPE,
                    format!("multipart/form-data; boundary={BOUNDARY}"),
                )
                .body(Body::from(body))
                .expect("fake request");
            DefaultBodyLimit::max(1_000).apply(&mut request);
            let parts = Multipart::from_request(request, &())
                .await
                .expect("multipart");
            let (post, known) = upload_fields(parts).await;
            assert_eq!((post.over, known), (over, over));
            // One buffered piece is refused whole; a real upload streams, its token first.
            assert_eq!(post.csrf, if over { "" } else { "fake" });
            assert!(post.photo.is_none());
        }
    }
}
