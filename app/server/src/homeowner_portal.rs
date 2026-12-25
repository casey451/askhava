//! The served homeowner portal: sign-in by phone and texted code, her home page and the texts-off
//! switch (SEC-008, SEC-014, SEC-034, SEC-042, SEC-046, SEC-048, PRIV-021, CON-035; T307, D-2128,
//! D-3877, D-3967, D-4025).
//!
//! [`routes`] serves `portals`' homeowner portal (T087): `GET` [`HOMEOWNER_SIGNIN_ROUTE`] (the
//! phone form, with a pre-session cookie for its CSRF token), `POST` [`HOMEOWNER_SIGNIN_ROUTE`]
//! (send a code), `POST` [`HOMEOWNER_CODE_ROUTE`] (check it and start her 30-day session), `GET`
//! [`HOMEOWNER_HOME_ROUTE`] (her own record, `HomeFacts::read` with her session's proof) and `POST`
//! [`TEXTS_OFF_ROUTE`] (one suppression entry at once, confirmed on screen). Every answer is
//! `no-store`; every `POST` passes `refuse_cross_site`, then the CSRF form check (both refusals a
//! 403 and a `csrf_rejected` security event), then the realm, then its fields. No session, another
//! realm's or an ended one gets [`signed_out`], a 401 linking to `/h/sign-in` with no detail.
//! SEC-014: a send passes `admit_code_send` (the IP, then her contact when on file, so an unknown
//! number spends the IP limit and sends nothing) and a check `admit_code_try` first; a refusal
//! answers as always and sends or checks nothing. A number not on file gets the same code page.
//! The vault and ID secret are the Twilio webhooks'; the Verify client is the optional
//! [`HomeownerVerify`] part (`RouterParts::with_homeowner_verify`, from [`homeowner_verify`] in
//! `main`); without either a send sends nothing and a check calls nothing and answers the
//! wrong-code page, never a 5xx. `server` names no vault read: her number never leaves `portals`
//! except into the rendered page.
//!
//! The data routes (T561, D-3967, D-3877; PRIV-031, PRIV-011): `GET` [`DOWNLOAD_ROUTE`] answers
//! her "Download my data" file (`download_file` over [`held_file`]: her requests and consent
//! records through `intake::api`, her shown and withdrawn quotes through `quotes::api` with each
//! business's public name, the words `messaging` still holds for her through `held_words`, and
//! `portals`' `more_held_items`: job descriptions, intake answers, feedback, and opt-out, START and
//! HELP records; T820, D-5399). `POST`
//! [`DATA_REQUEST_ROUTE`] opens a copy or delete request and texts its code, `POST`
//! [`DATA_RESEND_ROUTE`] texts it again (never to a number listed since), and `POST`
//! [`DATA_CODE_ROUTE`] acts only on her open request with the right code: a copy answers the same file, a delete the PRIV-011 sentence. Each
//! send passes `admit_code_send` (the IP, then her contact) and each check `admit_code_try`
//! first; a refused or impossible send answers [`not_sent`] and sends nothing.
//!
//! The data-request link (T804, D-5281, D-5332, D-5339, D-5340; PRIV-031, SEC-014, SEC-026,
//! SEC-037): for a number on the suppression list [`data_request`] and
//! [`data_resend`] send no code; after the same send limits [`link_request`] has `portals` email a 15-minute single-use link to her confirmed
//! update address (the footer postal line is `RouterParts::with_data_link_postal`'s), or answers
//! [`email_help`] when she has none. `GET` [`DATA_LINK_ROUTE`] (under `/help`, no session) shows
//! the confirm page or the one generic page, always a 200, changing nothing; its `POST`, after the
//! cross-site and pre-session CSRF checks, acts once and uses the link up; a copy answers only the
//! sign-in link, never data. The help form is unchanged (D-5339).
//!
//! The photo routes (T674, D-4360, D-5082; INT-044, PRIV-014, PRIV-015, PRIV-025, PRIV-028,
//! CARD-013, SEC-019, A11Y-027): `GET` `PHOTO_UPLOAD_ROUTE` shows `portals`' upload page for her
//! own request (`{job}` is the job number; a request that is not hers, or no number, is the one
//! bare 404) and changes nothing. Its `POST` reads the CSRF token from either body first
//! ([`csrf_checked`]): a multipart body is an upload, taken by `privacy::api::prepare_upload` (format
//! and size checks, metadata stripped, re-encoded here, no outside AI) and shown through a
//! short-lived link by `upload_screen`; a form-encoded body is her answer about the photo her
//! preview showed, named by its `photo_id` (D-6246), while it still waits unconfirmed
//! (`intake::api::press_photo`: `answer=yes` records the `photo_ok` row, `answer=remove` deletes
//! the photo); a stale or repeated press changes nothing and one without `photo_id` is a 400. The body limit is `MAX_PHOTO_BYTES` plus [`FORM_SLACK`],
//! so a file just over the limit still gets the page's own error. A post with neither is the
//! page again as a 400; any post after her card was shown is [`card_out`], a 409. `GET`
//! [`PHOTO_LINK_ROUTE`] answers the opened JPEG of a live token and a bare 404 for any other,
//! with no session: the token in the path is the key (PRIV-028). Without [`PhotoParts`] an
//! upload fails and every photo link is the 404.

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
    Admission, PhotoPress, card_went_out, consent_records_of, conversation, conversations,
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
    PhotoTaken, UsPhone, find_by_phone, issue_link, open_link, photo_path, prepare_upload,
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
    fn send<'a>(
        &'a self,
        key: &'a IdempotencyKey,
        to: &'a str,
        by: CodeChannel,
    ) -> Answer<'a, String>;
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

/// The homeowner sign-in's Verify client (SEC-008): Twilio Verify in `main`, a fake in this
/// task's own tests.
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
/// client from `pairs`; `None` in dev and CI without Twilio settings (SEC-008, D-3877).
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
    pool: PgPool,
    clock: Arc<dyn Clock>,
    security: WebSecurity,
    hooks: Option<Arc<Webhooks>>,
    verify: Option<Arc<HomeownerVerify>>,
    postal: Option<Arc<PostalAddress>>,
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

/// The path of a data request's "Text me the code again" form (T561, D-3877 (1), D-2348).
pub const DATA_RESEND_ROUTE: &str = "/h/my-data/resend";

/// The portal and data routes over `pool`, with the webhooks' vault and ID secret, `verify` and
/// the data-request link email's footer `postal` line (T804).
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

/// A failed read or render: a bare 500, logged once here without values (R5).
fn failed(what: &'static str) -> Response {
    tracing::warn!(what, "homeowner portal page failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// SEC-008, SEC-034: the answer to a request with no homeowner session: a 401 linking to
/// `/h/sign-in`, with no detail.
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

/// Whether `admitted` let the request through; an error refuses (D-1951).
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

/// `POST` [`HOMEOWNER_SIGNIN_ROUTE`] (SEC-008, SEC-014; L-0103): after the per-IP and
/// per-number send limits, one code to a number on file; every admitted or refused number gets the
/// same code page. A failed lookup refuses the send (L-0103). L-0107, D-7402: the typed number is
/// read once ([`UsPhone`]); that `+1` and ten digits find the contact Verify texts.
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

/// TD-PICK-36, D-1954, D-4013: sends the sign-in code off the request, so the code page never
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
/// the code; a right one starts her 30-day session and goes to her home (303). L-0107, D-7402:
/// Verify checks the same [`UsPhone`] that finds her contact; a number that is not a US one is a
/// wrong try. Every answer but a sign-in comes no sooner than 1 second after the request
/// ([`hold_back`]), so its time does not show whether the number is on file (SEC-008, Hermes L-0106).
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
    let ids = conversations_of_contact(db, contact).await;
    let Some(latest) = ids.map_err(|_| "requests")?.pop() else {
        return Ok(false);
    };
    let row = conversation(db, latest).await.map_err(|_| "request")?;
    Ok(row.is_some_and(|r| r.language == "es"))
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
/// the stored switch is never shown as failed (Hermes L-0110).
fn texts_are_off() -> Response {
    let off = laftly_portals::api::TEXTS_OFF_LINE;
    let line = format!("{off} <a href=\"{HOMEOWNER_HOME_ROUTE}\">Go back to your page</a>.");
    note(StatusCode::OK, ("Texts are off", "Texts are off"), &line)
}

/// SEC-046, PRIV-031: preserve the session proof with the number it authorized.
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

/// PRIV-031: her requests (`intake::api::conversations_of_contact`) and each one's consent
/// records, both read once for all of them (`consent_records_of`, L-0111).
async fn request_items(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Vec<HeldItem>, &'static str> {
    let ids = conversations_of_contact(db, contact)
        .await
        .map_err(|_| "requests")?;
    let rows = conversations(db, &ids).await.map_err(|_| "request")?;
    let consent = consent_records_of(db, &ids).await.map_err(|_| "consent")?;
    let mut items = Vec::new();
    for row in rows {
        let language = if row.language == "es" {
            "Spanish"
        } else {
            "English"
        };
        let state = row.closed_at.map_or_else(
            || "still open".to_owned(),
            |at| format!("closed {}", arizona_day(at)),
        );
        let words = format!("Job request, texts in {language}, {state}");
        items.push(item(contact, Section::Requests, row.opened_at, words));
        for record in consent.iter().filter(|r| r.conversation_id == row.id) {
            let by = if record.channel == "web_chat" {
                "web chat"
            } else {
                "replying to a text"
            };
            let version = &record.consent_version;
            let words = format!("You agreed to our texts by {by} (wording {version})");
            items.push(item(contact, Section::Consent, record.consented_at, words));
        }
    }
    Ok(items)
}

/// PRIV-031, D-5399, D-5526: the confirmed quotes still held on her jobs.
/// The download includes withdrawn quotes marked as such. The public page
/// still hides their words. Never use these records for a quote page.
async fn quote_items(db: &mut PgConnection, contact: Uuid) -> Result<Vec<HeldItem>, &'static str> {
    let jobs = jobs_of_contact(db, contact).await.map_err(|_| "jobs")?;
    let held = held_quotes(db, &jobs).await.map_err(|_| "quotes")?;
    if held.is_empty() {
        return Ok(Vec::new());
    }

    // One public name per business, even when several of her jobs
    // have quotes from that business. Keep the quotes in arrival order.
    let mut ids: Vec<_> = held.iter().map(|q| q.business).collect();
    ids.sort_unstable();
    ids.dedup();
    let names = public_names(db, &ids).await.map_err(|_| "business names")?;

    // L-0262: use the stored amount, never parse it back out of the words.
    // The name and wording still pass through the full contact mask.
    // A price-shaped digit run in a message might also be a phone number.
    let items = held.into_iter().map(|quote| {
        let original = HeldItem::quote_words(quote.original, quote.range);
        let mark = if quote.withdrawn { "Withdrawn: " } else { "" };
        let name = names
            .iter()
            .find(|(id, _)| *id == quote.business)
            .map_or(CARD_FALLBACK_NAME[0], |(_, name)| name.as_str());
        let words = format!("{mark}Quote from {name}: {original}");
        item(contact, Section::Quotes, quote.received_at, words)
    });
    Ok(items.collect())
}

/// PRIV-031: her "Download my data" file: only her own items, on one connection held for the reads.
async fn held_file(state: &Portal, owner: &DownloadOwner) -> Result<String, &'static str> {
    let hooks = state.hooks.as_deref().ok_or("vault")?;
    let her = owner.on_file();
    let mut db = state.pool.acquire().await.map_err(|_| "connection")?;
    let contact = her.contact();
    let mut items = request_items(&mut db, contact).await?;
    items.extend(own_conversation_item(&mut db, &hooks.vault, owner, state.clock.now()).await?);
    items.extend(quote_items(&mut db, contact).await?);
    items.extend(more_held_items(&mut db, contact).await?);
    let held = held_words(&mut db, contact).await.map_err(|_| "messages")?;
    let messages = held
        .into_iter()
        .map(|(at, words)| item(contact, Section::Messages, at, words));
    items.extend(messages);
    Ok(download_file(her, &items))
}

/// Her file as a JSON download, or the failed answer.
async fn file_answer(state: &Portal, owner: &DownloadOwner) -> Response {
    match held_file(state, owner).await {
        Ok(file) => {
            let kind = (CONTENT_TYPE, "application/json; charset=utf-8");
            let saved = (CONTENT_DISPOSITION, "attachment; filename=\"my-data.json\"");
            (StatusCode::OK, [kind, saved], file).into_response()
        }
        Err(what) => failed(what),
    }
}

/// `GET` [`DOWNLOAD_ROUTE`] (PRIV-031, SEC-034, SEC-046): her own file. Changes nothing.
async fn download(State(state): State<Portal>, jar: CookieJar) -> Response {
    match download_answer(&state, &jar).await {
        Ok(answer) => answer,
        Err(answer) => *answer,
    }
}

/// The data-request forms: the CSRF token, the kind (`copy` or `delete`), the request's ID and,
/// on the code step, the code. A missing field reads as empty, so CSRF and the realm come first.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct DataForm {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    request: String,
    #[serde(default)]
    code: String,
}

impl CsrfField for DataForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

impl DataForm {
    /// The kind asked for; `None` for any other word.
    fn kind(&self) -> Option<DataRequestKind> {
        match self.kind.as_str() {
            "copy" => Some(DataRequestKind::Copy),
            "delete" => Some(DataRequestKind::Delete),
            _ => None,
        }
    }

    /// The request's ID; `None` when it is not a number.
    fn request(&self) -> Option<i64> {
        self.request.parse().ok()
    }
}

/// A short page with `title`, `heading` and the paragraph `line` (no detail, never a value).
fn note(status: StatusCode, (title, heading): (&str, &str), line: &str) -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><title>{title}</title></head><body><main>\
         <h1>{heading}</h1><p>{line}</p></main></body></html>"
    );
    (status, Html(page)).into_response()
}

/// SEC-014: the answer when no code was sent (a limit refused it, or Verify is not set up or
/// failed): a 429 linking back to her page; nothing was sent.
fn not_sent() -> Response {
    let line = format!(
        "Nothing has changed. Wait a few minutes and try again, or <a \
         href=\"{HOMEOWNER_HOME_ROUTE}\">go back to your page</a>."
    );
    let words = ("Code not sent", "We couldn't text your code");
    note(StatusCode::TOO_MANY_REQUESTS, words, &line)
}

/// PRIV-031: the answer for a request that is not hers or has ended: a 404 linking to her page.
fn ended() -> Response {
    let line = format!(
        "Delete and copy requests close after 30 days, and each code works once. <a \
         href=\"{HOMEOWNER_HOME_ROUTE}\">Go back to your page</a> to start a new one."
    );
    note(
        StatusCode::NOT_FOUND,
        ("Request closed", "This data request has closed"),
        &line,
    )
}

/// The code step of request `request`; a 400 with the error summary when `failed`.
fn request_screen(
    jar: &CookieJar,
    (kind, request): (DataRequestKind, i64),
    failed: bool,
) -> Response {
    let status = if failed {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    let screen = PortalScreen::Request {
        kind,
        request,
        failed,
    };
    shown(jar, &screen, status)
}

/// SEC-014, D-1951: whether the per-IP and per-contact send limits admit one more code or link
/// to her; an error refuses.
async fn send_admitted(state: &Portal, ip: IpAddr, her: &OnFile) -> bool {
    let threshold = i32::try_from(VERIFY_DAILY_THRESHOLD).unwrap_or(i32::MAX);
    let at = (state.clock.now(), threshold);
    passed(admit_code_send(&state.pool, (ip, Some(her.contact())), at).await)
}

/// SEC-014, D-1951: the Verify parts when the send limits admit one more code to her; `None`
/// (send nothing) when refused or not set up.
async fn admitted_send(
    state: &Portal,
    ip: IpAddr,
    her: &OnFile,
) -> Option<(Arc<Webhooks>, Arc<HomeownerVerify>)> {
    let admitted = send_admitted(state, ip, her).await;
    let parts = state.hooks.clone().zip(state.verify.clone());
    parts.filter(|_| admitted)
}

/// `POST` [`DATA_REQUEST_ROUTE`] (PRIV-031, SEC-014, D-5339): opens her copy or delete request
/// and texts its code after the send limits; the code step follows. A number on the suppression
/// list gets no code: [`link_request`] emails the confirm link instead.
async fn data_request(
    State(state): State<Portal>,
    Extension(ClientIp(ip)): Extension<ClientIp>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<DataForm>,
) -> Response {
    let her = match her(&state, &jar).await {
        Ok(her) => her,
        Err(answer) => return *answer,
    };
    let Some(kind) = form.kind() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match listed(&state, &her).await {
        Ok(true) => return link_request(&state, ip, &her, kind).await,
        Ok(false) => {}
        Err(answer) => return *answer,
    }
    let Some((hooks, verify)) = admitted_send(&state, ip, &her).await else {
        return not_sent();
    };
    let keys = (verify.as_ref(), &hooks.id_secret);
    match open_request(&state.pool, keys, &her, (kind, state.clock.now())).await {
        Ok(request) => request_screen(&jar, (kind, request.id), false),
        Err(RequestError::Verify) => provider_failed("data code send", not_sent()),
        Err(_) => failed("data request"),
    }
}

/// `POST` [`DATA_RESEND_ROUTE`] (PRIV-031, SEC-014, D-2348): texts her open request's code again
/// after the send limits. A number on the suppression list by now gets no code: [`link_resend`]
/// answers as her first request would (CON-035).
async fn data_resend(
    State(state): State<Portal>,
    Extension(ClientIp(ip)): Extension<ClientIp>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<DataForm>,
) -> Response {
    let her = match her(&state, &jar).await {
        Ok(her) => her,
        Err(answer) => return *answer,
    };
    let Some(id) = form.request() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    match listed(&state, &her).await {
        Ok(true) => return link_resend(&state, ip, &her, id).await,
        Ok(false) => {}
        Err(answer) => return *answer,
    }
    let Some((hooks, verify)) = admitted_send(&state, ip, &her).await else {
        return not_sent();
    };
    let keys = (verify.as_ref(), &hooks.id_secret);
    match resend_request_code(&state.pool, keys, &her, (id, state.clock.now())).await {
        Ok(request) => request_screen(&jar, (request.kind, request.id), false),
        Err(RequestError::NoRequest) => ended(),
        Err(RequestError::Verify) => provider_failed("data code send", not_sent()),
        Err(_) => failed("data resend"),
    }
}

/// CON-035, PRIV-031: a listed number's resend: [`link_request`] for the kind of her open request
/// `id`; one that is not hers or has ended sends nothing.
async fn link_resend(state: &Portal, ip: IpAddr, her: &OnFile, id: i64) -> Response {
    match her_open_request(&state.pool, her, id, state.clock.now()).await {
        Ok(request) => link_request(state, ip, her, request.kind).await,
        Err(RequestError::NoRequest) => ended(),
        Err(_) => failed("data resend"),
    }
}

/// `POST` [`DATA_CODE_ROUTE`] (PRIV-031, PRIV-011, SEC-014): after the per-IP try limit, acts on
/// her open request only with its right code: a copy answers her file, a delete the PRIV-011
/// sentence; anything else changes nothing.
async fn data_code(
    State(state): State<Portal>,
    Extension(ClientIp(ip)): Extension<ClientIp>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<DataForm>,
) -> Response {
    let owner = match her_with_proof(&state, &jar).await {
        Ok(owner) => owner,
        Err(answer) => return *answer,
    };
    let (Some(kind), Some(id)) = (form.kind(), form.request()) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let now = state.clock.now();
    let admitted = passed(admit_code_try(&state.pool, (ip, None), now).await);
    let Some(verify) = state.verify.as_deref().filter(|_| admitted) else {
        return request_screen(&jar, (kind, id), true);
    };
    match confirm_request(&state.pool, verify, owner.on_file(), (id, &form.code, now)).await {
        Ok(Acted::Copy) => file_answer(&state, &owner).await,
        Ok(Acted::Deleted(sentence)) => note(
            StatusCode::OK,
            ("Data deleted", "Your data is deleted"),
            sentence,
        ),
        Err(RequestError::NoRequest) => ended(),
        Err(RequestError::Database) => failed("data code"),
        Err(error) => data_code_page(error, request_screen(&jar, (kind, id), true)),
    }
}

/// CON-035, PRIV-031: whether her number is on the suppression list; with no vault it reads as
/// not listed (the code path, which then sends nothing).
async fn listed(state: &Portal, her: &OnFile) -> Result<bool, Box<Response>> {
    let Some(hooks) = state.hooks.as_deref() else {
        return Ok(false);
    };
    let Ok(mut db) = state.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    let listed = number_listed(&mut db, &hooks.vault, her).await;
    listed.map_err(|_| Box::new(failed("suppression check")))
}

/// PRIV-031, SEC-014, TXT-018, D-5339: a listed number's request: after the same send limits as
/// a code, emails the single-use confirm link to her confirmed update address and sends no code;
/// with no confirmed address she is told to email help@ from her own address (OPS-036).
async fn link_request(state: &Portal, ip: IpAddr, her: &OnFile, kind: DataRequestKind) -> Response {
    let admitted = send_admitted(state, ip, her).await;
    let parts = state.hooks.clone().zip(state.postal.clone());
    let Some((hooks, postal)) = parts.filter(|_| admitted) else {
        return link_not_sent();
    };
    let Ok(mut db) = state.pool.acquire().await else {
        return failed("connection");
    };
    let language = match spanish(&mut db, her.contact()).await {
        Ok(true) => Language::Es,
        Ok(false) => Language::En,
        Err(what) => return failed(what),
    };
    drop(db);
    let keys = (&hooks.id_secret, postal.as_ref());
    let asked = (kind, language, state.clock.now());
    match send_request_link(&state.pool, keys, her, asked).await {
        Ok(LinkSent::Sent) => link_sent(),
        Ok(LinkSent::NoConfirmedAddress) => email_help(),
        Err(_) => failed("data request link"),
    }
}

/// SEC-014: the answer when no link was sent (a limit refused it, or email is not set up): a 429
/// linking back to her page; nothing was stored or sent.
fn link_not_sent() -> Response {
    let line = format!(
        "Your request hasn't gone through yet, and your data hasn't changed. Wait a few minutes \
         and try again, or <a href=\"{HOMEOWNER_HOME_ROUTE}\">go back to your page</a>."
    );
    let words = ("Link not sent", "We couldn't email your link");
    note(StatusCode::TOO_MANY_REQUESTS, words, &line)
}

/// PRIV-031, D-5339: the answer once her confirm link is emailed (or an earlier one is still live).
fn link_sent() -> Response {
    let line = format!(
        "Texts are off for your number, so we emailed you a link instead. It went to the email \
         you gave us for updates. Open it within 15 minutes and press the button to confirm. The \
         link works once. <a href=\"{HOMEOWNER_HOME_ROUTE}\">Go back to your page</a>."
    );
    note(
        StatusCode::OK,
        ("Check your email", "Check your email"),
        &line,
    )
}

/// PRIV-031, OPS-036, D-5339: the answer when she has no confirmed update email: email help@
/// from her own address, which opens a help request.
fn email_help() -> Response {
    let help = laftly_messaging::api::reply_to();
    let line = format!(
        "Texts are off for your number, and we don't have a confirmed email for you. So we can't \
         send you a code or a link. Email <a href=\"mailto:{help}\">{help}</a> from your own \
         email address. Tell us if you want a copy of your data or want it deleted. We'll answer \
         within 30 days."
    );
    let words = ("Email us", "Email us to finish your request");
    note(StatusCode::OK, words, &line)
}

/// The link page for `screen` with the jar's CSRF token, answered with `status`.
fn link_shown(jar: &CookieJar, screen: LinkScreen, status: StatusCode) -> Response {
    let Some(csrf) = csrf_token(jar) else {
        return failed("csrf token");
    };
    match data_link_page(screen, &csrf) {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => failed("data link page"),
    }
}

/// `GET` [`DATA_LINK_ROUTE`] (PRIV-031, SEC-026, SEC-042, D-5332): with a pre-session cookie for
/// the CSRF token, the confirm page of a live link, else the one generic page; always a 200 and
/// it changes nothing (a mail scanner may open it).
async fn data_link(
    State(state): State<Portal>,
    jar: CookieJar,
    Path((object, token)): Path<(String, String)>,
) -> Response {
    let Ok(jar) = ensure_pre_session(jar) else {
        return failed("pre-session");
    };
    let page = match state.hooks.as_deref() {
        Some(hooks) => {
            let path = (object.as_str(), token.as_str());
            open_data_link(&state.pool, &hooks.id_secret, path, state.clock.now()).await
        }
        None => Ok(LinkPage::Ended),
    };
    let Ok(page) = page else {
        return failed("data link");
    };
    let shown = link_shown(&jar, LinkScreen::Opened(page), StatusCode::OK);
    (jar, shown).into_response()
}

/// `POST` [`DATA_LINK_ROUTE`] (PRIV-031, PRIV-011, SEC-026, SEC-009, D-5340): after the
/// cross-site and CSRF checks, acts on the link's request once and uses the link up; a copy
/// answers the sign-in link and no data, a delete the PRIV-011 sentence, a repeat the same; a
/// dead link the generic page as a 404.
async fn data_link_press(
    State(state): State<Portal>,
    jar: CookieJar,
    Path((object, token)): Path<(String, String)>,
    CsrfForm(_): CsrfForm<ButtonForm>,
) -> Response {
    let acted = match state.hooks.as_deref() {
        Some(hooks) => {
            let path = (object.as_str(), token.as_str());
            confirm_data_link(&state.pool, &hooks.id_secret, path, state.clock.now()).await
        }
        None => Ok(None),
    };
    match acted {
        Ok(Some(acted)) => link_shown(&jar, LinkScreen::Done(acted), StatusCode::OK),
        Ok(None) => link_shown(
            &jar,
            LinkScreen::Opened(LinkPage::Ended),
            StatusCode::NOT_FOUND,
        ),
        Err(_) => failed("data link press"),
    }
}

/// The path of a photo's short-lived link: the token in the path only (PRIV-014, PRIV-028).
pub const PHOTO_LINK_ROUTE: &str = "/photos/{token}";
/// The room the upload's body limit leaves past `MAX_PHOTO_BYTES` for the form's own parts, so a
/// file just over the limit reaches `prepare_upload` and gets the page's error (PRIV-025).
const FORM_SLACK: usize = 64 * 1024;
const STORAGE_BASE_URL: &str = "LAFTLY_STORAGE_BASE_URL";

/// The photo routes' keys (T674; PRIV-014, PRIV-023): the seal under `VAULT_KEY`, the photo
/// storage and the `ID_SECRET` for storage keys and link tokens. No `Debug`: nothing prints.
pub struct PhotoParts {
    seal: PhotoSeal,
    storage: LocalStorage,
    id_secret: SecretString,
    link: IdSecret,
}

impl PhotoParts {
    /// The parts over `storage`, sealing under `vault_key` and keyed by `id_secret`.
    ///
    /// # Errors
    ///
    /// A bad vault key or a weak ID secret; the message names no value.
    pub fn new(
        vault_key: &SecretString,
        storage: LocalStorage,
        id_secret: SecretString,
    ) -> io::Result<Self> {
        let seal = PhotoSeal::new(vault_key).map_err(io::Error::other)?;
        let link = IdSecret::new(1, id_secret.clone()).map_err(io::Error::other)?;
        Ok(Self {
            seal,
            storage,
            id_secret,
            link,
        })
    }
}

/// The photo parts from `VAULT_KEY`, `LAFTLY_STORAGE_BASE_URL` and `LAFTLY_ID_SECRET` in
/// `pairs` (a blank value counts as unset); `None`, serving no upload and no photo link, when
/// any of the three is absent.
///
/// # Errors
///
/// A storage URL that is invalid or a stand-in in live, a bad vault key or a weak ID secret; the
/// message names the key, never a value.
pub fn photo_parts<I>(settings: &Settings, pairs: I) -> io::Result<Option<PhotoParts>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let (mut key, mut base, mut secret) = (None, None, None);
    for (name, value) in pairs.into_iter().filter(|(_, v)| !v.trim().is_empty()) {
        match name.as_str() {
            "VAULT_KEY" => key = Some(SecretString::from(value)),
            STORAGE_BASE_URL => base = Some(value.trim().to_owned()),
            "LAFTLY_ID_SECRET" => secret = Some(SecretString::from(value.trim().to_owned())),
            _ => {}
        }
    }
    let (Some(key), Some(base), Some(secret)) = (key, base, secret) else {
        return Ok(None);
    };
    laftly_core::api::check_base_url(settings.environment(), STORAGE_BASE_URL, &base)
        .map_err(io::Error::other)?;
    let storage = LocalStorage::new(&base)
        .map_err(|_| io::Error::other("invalid LAFTLY_STORAGE_BASE_URL"))?;
    PhotoParts::new(&key, storage, secret).map(Some)
}

/// SEC-019: the one not-found answer, with no detail, for a request that is not hers, an unknown
/// number and a dead or unknown photo token.
fn not_found() -> Response {
    StatusCode::NOT_FOUND.into_response()
}

/// INT-044, CARD-013 (D-5082): the answer to any photo post once her card was shown: a 409
/// linking to her page; nothing changed, since a shown card keeps its photo IDs.
fn card_out() -> Response {
    let line = format!(
        "Your request is past the photo step, so its photos can't change now. <a \
         href=\"{HOMEOWNER_HOME_ROUTE}\">Go back to your page</a>."
    );
    let words = ("Photos closed", "Photos can't change now");
    note(StatusCode::CONFLICT, words, &line)
}

/// SEC-019, SEC-046: the job whose number is `number` when a request of the signed-in homeowner
/// opened it (`photo_job_is_hers`, D-5083); the signed-out answer with no session, else [`not_found`].
async fn her_job(state: &Portal, jar: &CookieJar, number: &str) -> Result<Uuid, Box<Response>> {
    let her = her(state, jar).await?;
    let Ok(number) = number.parse::<i64>() else {
        return Err(Box::new(not_found()));
    };
    let Ok(mut db) = state.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    let Ok(job) = job_by_number(&mut db, number).await else {
        return Err(Box::new(failed("job number")));
    };
    let Some(job) = job else {
        return Err(Box::new(not_found()));
    };
    match photo_job_is_hers(&mut db, her.contact(), job).await {
        Ok(true) => Ok(job),
        Ok(false) => Err(Box::new(not_found())),
        Err(_) => Err(Box::new(failed("her jobs"))),
    }
}

/// INT-044, PRIV-015, A11Y-027: the upload page of request `number` in `screen`, as `status`.
fn upload_page(
    jar: &CookieJar,
    number: &str,
    screen: &UploadScreen,
    status: StatusCode,
) -> Response {
    let Some(csrf) = csrf_token(jar) else {
        return failed("csrf token");
    };
    match photo_upload_page(number, &[], screen, &csrf) {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => failed("photo upload page"),
    }
}

/// `GET` `PHOTO_UPLOAD_ROUTE` (INT-044, PRIV-015, SEC-019, SEC-034): the upload form for her own
/// request, whatever its status. Changes nothing.
async fn photos_page(
    State(state): State<Portal>,
    jar: CookieJar,
    Path(number): Path<String>,
) -> Response {
    match her_job(&state, &jar, &number).await {
        Ok(_) => upload_page(&jar, &number, &UploadScreen::Ask(None), StatusCode::OK),
        Err(answer) => *answer,
    }
}

/// One photo post, from either body: the CSRF token, her answer (`yes` or `remove`), the ID of
/// the photo her preview showed (`photo_id`, D-6246) and the uploaded file; `over` when the file
/// ran past the body limit.
#[derive(Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PhotoPost {
    #[serde(default)]
    csrf: String,
    #[serde(default)]
    answer: String,
    #[serde(default)]
    photo_id: String,
    #[serde(skip)]
    photo: Option<Vec<u8>>,
    #[serde(skip)]
    over: bool,
}

impl CsrfField for PhotoPost {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The parts `photo_upload.html`'s multipart form posts (SEC-010, D-5410).
const UPLOAD_PARTS: [&str; 2] = ["csrf", "photo"];

/// The fields of a multipart upload, and whether every part was one the served form posts, each
/// once (SEC-010, D-5410). A file past the body limit is `over`, never kept; an unknown or
/// repeated part is read past, never kept, so the caller still checks the CSRF token first.
async fn upload_fields(mut parts: Multipart) -> (PhotoPost, bool) {
    let mut post = PhotoPost::default();
    let mut seen: Vec<String> = Vec::new();
    let mut known = true;
    while let Some(field) = still_open(parts.next_field().await, (&mut post.over, &mut known)) {
        let name = field.name().unwrap_or_default().to_owned();
        if !UPLOAD_PARTS.contains(&name.as_str()) || seen.contains(&name) {
            known = false;
            continue;
        }
        if name == "csrf" {
            post.csrf = field.text().await.unwrap_or_default();
        } else {
            match field.bytes().await {
                Ok(bytes) => post.photo = Some(Vec::from(bytes)),
                Err(error) => broke_off(&error, (&mut post.over, &mut known)),
            }
        }
        seen.push(name);
    }
    (post, known)
}

/// SEC-042, SEC-048: the post with its CSRF token checked before anything else. A form-encoded
/// body goes through `CsrfForm`; a multipart body's token is checked the same way, and a wrong
/// one is refused by `CsrfForm` itself over the same request with an empty token, so either
/// refusal is the one 403 and one `csrf_rejected` event naming the route template. Only after a
/// right token, a multipart post with an unknown or repeated part is a bare 400 (SEC-010, D-5410).
async fn csrf_checked(state: &Portal, request: Request) -> Result<PhotoPost, Box<Response>> {
    let kind = request.headers().get(CONTENT_TYPE);
    let kind = kind.and_then(|v| v.to_str().ok()).unwrap_or_default();
    if !kind.starts_with("multipart/form-data") {
        let form = CsrfForm::<PhotoPost>::from_request(request, state).await;
        return form.map(|CsrfForm(post)| post).map_err(Box::new);
    }
    let (parts, body) = request.into_parts();
    let request = Request::from_parts(parts.clone(), body);
    let fields = Multipart::from_request(request, state).await;
    let (post, known) = upload_fields(fields.map_err(|e| Box::new(e.into_response()))?).await;
    if csrf_matches(&CookieJar::from_headers(&parts.headers), &post.csrf) {
        if !known {
            return Err(Box::new(StatusCode::BAD_REQUEST.into_response()));
        }
        return Ok(post);
    }
    let mut refused = Request::from_parts(parts, Body::from("csrf="));
    let form = HeaderValue::from_static("application/x-www-form-urlencoded");
    refused.headers_mut().insert(CONTENT_TYPE, form);
    refused.headers_mut().remove(CONTENT_LENGTH);
    match CsrfForm::<ButtonForm>::from_request(refused, state).await {
        Ok(_) => Err(Box::new(StatusCode::FORBIDDEN.into_response())),
        Err(refusal) => Err(Box::new(refusal)),
    }
}

/// INT-044, PRIV-014, PRIV-025: recheck the session and request after decoding.
async fn taken(
    state: &Portal,
    jar: &CookieJar,
    (job, file): (Uuid, Vec<u8>),
) -> Result<UploadScreen, Box<Response>> {
    let Some(photos) = state.photos.as_deref() else {
        return Err(Box::new(failed("photo keys")));
    };
    let prepared = prepare_upload(file, DEFAULT_MIN_SHORT_SIDE)
        .await
        .map_err(|_| Box::new(failed("photo upload")))?;
    let her = her(state, jar).await?;
    let Ok(mut tx) = state.pool.begin().await else {
        return Err(Box::new(failed("connection")));
    };
    let gate = laftly_intake::api::lock_photo_upload(&mut tx, her.contact(), job).await;
    match gate {
        Ok(Some(true)) => store_upload((state, photos), tx, job, prepared).await,
        Ok(Some(false)) => Err(Box::new(card_out())),
        Ok(None) => Err(Box::new(not_found())),
        Err(_) => Err(Box::new(failed("card state"))),
    }
}

/// INT-044, CARD-013, D-6246: release the checkout before decoding. An answer
/// acts only on its named waiting photo under her lock. Invalid answers yield no screen.
async fn acted(
    state: &Portal,
    mut db: sqlx::pool::PoolConnection<sqlx::Postgres>,
    (job, post, jar): (Uuid, PhotoPost, &CookieJar),
) -> Result<Option<UploadScreen>, Box<Response>> {
    if post.over {
        return Ok(Some(UploadScreen::Ask(Some(TOO_BIG_ERROR))));
    }
    if let Some(file) = post.photo {
        drop(db);
        return taken(state, jar, (job, file)).await.map(Some);
    }
    if post.answer.is_empty() {
        return Ok(None);
    }
    let Ok(photo) = Uuid::parse_str(&post.photo_id) else {
        return Ok(None);
    };
    let answer = photo_answer(&post.answer);
    match press_photo(&mut db, (job, photo), answer, state.clock.now()).await {
        Ok(PhotoPress::CardOut) => Err(Box::new(card_out())),
        Ok(_) => Ok(Some(UploadScreen::Ask(None))),
        Err(_) => Err(Box::new(failed("photo answer"))),
    }
}

/// `POST` `PHOTO_UPLOAD_ROUTE` (INT-044, PRIV-014, PRIV-025, CARD-013, SEC-019, SEC-042): after
/// the CSRF token and her own request, a multipart body is her upload and a form-encoded one her
/// "Send this photo" or "Take it off"; a post with neither is the page as a 400, a refused file
/// the page with its error as a 400, and any post after her card was shown [`card_out`].
async fn photos_post(
    State(state): State<Portal>,
    jar: CookieJar,
    Path(number): Path<String>,
    request: Request,
) -> Response {
    let post = match csrf_checked(&state, request).await {
        Ok(post) => post,
        Err(refusal) => return *refusal,
    };
    let job = match her_job(&state, &jar, &number).await {
        Ok(job) => job,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = state.pool.acquire().await else {
        return failed("connection");
    };
    let nothing = post.photo.is_none() && !post.over && post.answer.is_empty();
    match card_went_out(&mut db, job).await {
        Ok(true) if !nothing => return card_out(),
        Ok(_) => {}
        Err(_) => return failed("card state"),
    }
    let screen = match acted(&state, db, (job, post, &jar)).await {
        Ok(screen) => screen,
        Err(answer) => return *answer,
    };
    let bad = !matches!(
        screen,
        Some(UploadScreen::Preview(..) | UploadScreen::Ask(None))
    );
    let status = if bad {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    upload_page(
        &jar,
        &number,
        &screen.unwrap_or(UploadScreen::Ask(None)),
        status,
    )
}

/// Commit storage under the request lock before attempting the preview link.
/// Rejected uploads return their original classification and store nothing.
async fn store_upload(
    (state, photos): (&Portal, &PhotoParts),
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    job: Uuid,
    prepared: laftly_privacy::api::PreparedPicture,
) -> Result<UploadScreen, Box<Response>> {
    let now = state.clock.now();
    let keys = (&photos.seal, &photos.storage, &photos.id_secret);
    let taken =
        laftly_privacy::api::store_prepared_picture(&mut tx, keys, job, prepared, now).await;
    let taken = taken.map_err(|_| Box::new(failed("photo upload")))?;
    let PhotoTaken::Stored(photo) = taken else {
        return Ok(upload_screen(taken, String::new));
    };
    tx.commit()
        .await
        .map_err(|_| Box::new(failed("photo upload")))?;
    let Ok(mut db) = state.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    let token = issue_link(&mut db, &photos.link, photo, state.clock.now()).await;
    let token = token.map_err(|_| Box::new(failed("photo link")))?;
    Ok(upload_screen(taken, || photo_path(&token)))
}

/// `GET` [`PHOTO_LINK_ROUTE`] (PRIV-014, PRIV-028, SEC-034): the opened photo of a live token as
/// a JPEG, with its `privacy.photo_opened` audit row; a dead, unknown or malformed token, and
/// any token without the photo parts, is [`not_found`]. No session opens or is needed.
async fn photo(State(state): State<Portal>, Path(token): Path<String>) -> Response {
    let (Some(photos), Ok(token)) = (state.photos.as_deref(), LinkToken::parse(&token)) else {
        return not_found();
    };
    let Ok(mut db) = state.pool.acquire().await else {
        return failed("connection");
    };
    let keys = (&photos.seal, &photos.storage);
    match open_link(&mut db, keys, &token, state.clock.now()).await {
        Ok(photo) => {
            let kind = [(CONTENT_TYPE, HeaderValue::from_static("image/jpeg"))];
            (kind, photo.into_bytes()).into_response()
        }
        Err(PhotoError::LinkDead) => not_found(),
        Err(_) => failed("photo"),
    }
}

/// Logs a failed sign-in lookup once, without the number.
fn lookup_failed<E: std::fmt::Display>(error: E) {
    tracing::warn!(%error, "homeowner sign-in lookup failed");
}

/// SEC-046, L-0114: her session's proof and own contact, else the signed-out answer.
async fn download_session(
    state: &Portal,
    jar: &CookieJar,
) -> Result<(HomeownerSessionProof, Uuid), Box<Response>> {
    let Ok(mut db) = state.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    match current_session(&mut db, jar, state.clock.now()).await {
        Ok(Some(session)) => {
            let proof = session
                .homeowner_proof(crate::session_minter())
                .ok_or_else(|| Box::new(signed_out()))?;
            let contact = session
                .homeowner_contact()
                .ok_or_else(|| Box::new(signed_out()))?;
            Ok((proof, contact))
        }
        Ok(None) => Err(Box::new(signed_out())),
        Err(_) => Err(Box::new(failed("session"))),
    }
}

/// PRIV-031, L-0114: her "Download my data" file; without hooks it still reads her non-vault
/// records, from her session's own contact, and skips only the vault conversation-email item.
async fn download_answer(state: &Portal, jar: &CookieJar) -> Result<Response, Box<Response>> {
    let (proof, contact) = download_session(state, jar).await?;
    let owner = match state.hooks.as_deref() {
        Some(hooks) => {
            let Ok(mut db) = state.pool.acquire().await else {
                return Err(Box::new(failed("connection")));
            };
            match DownloadOwner::read(&mut db, &hooks.vault, proof).await {
                Ok(Some(owner)) => Some(owner),
                Ok(None) => return Err(Box::new(signed_out())),
                Err(_) => return Err(Box::new(failed("her record"))),
            }
        }
        None => None,
    };
    let contact = owner
        .as_ref()
        .map_or(contact, |owner| owner.on_file().contact());
    let Ok(mut db) = state.pool.acquire().await else {
        return Err(Box::new(failed("connection")));
    };
    let mut items = request_items(&mut db, contact)
        .await
        .map_err(|what| Box::new(failed(what)))?;
    if let (Some(hooks), Some(owner)) = (state.hooks.as_deref(), owner.as_ref()) {
        let own = own_conversation_item(&mut db, &hooks.vault, owner, state.clock.now())
            .await
            .map_err(|what| Box::new(failed(what)))?;
        items.extend(own);
    }
    items.extend(
        quote_items(&mut db, contact)
            .await
            .map_err(|what| Box::new(failed(what)))?,
    );
    items.extend(
        more_held_items(&mut db, contact)
            .await
            .map_err(|what| Box::new(failed(what)))?,
    );
    let held = held_words(&mut db, contact)
        .await
        .map_err(|_| Box::new(failed("messages")))?;
    let messages = held
        .into_iter()
        .map(|(at, words)| item(contact, Section::Messages, at, words));
    items.extend(messages);
    let file = laftly_portals::api::download_file_for_contact(contact, &items);
    Ok(json_file(file))
}

/// Her file as a JSON download.
fn json_file(file: String) -> Response {
    let kind = (CONTENT_TYPE, "application/json; charset=utf-8");
    let saved = (CONTENT_DISPOSITION, "attachment; filename=\"my-data.json\"");
    (StatusCode::OK, [kind, saved], file).into_response()
}

#[cfg(test)]
mod tests {
    //! SEC-010, D-5410: the photo post refuses a field or part `photo_upload.html` does not post.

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

    /// SEC-010: the form-encoded answer form takes `csrf`, `answer` and `photo_id` (D-6246) and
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

    /// L-0126: a file over the limit is `over`; a body that breaks off inside the file is refused as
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
