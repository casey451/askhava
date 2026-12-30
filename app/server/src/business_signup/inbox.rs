//! Handles the inbox check and prepares signed-in sign-up steps.
//! Requirements: BIZ-001, BIZ-021, BIZ-031, BIZ-036, BIZ-040, BIZ-042, BIZ-049, BIZ-058, FEE-036, SEC-004, SEC-006, SEC-010, SEC-014, SEC-015, SEC-019, SEC-024, SEC-025, SEC-034, SEC-042, SEC-048, TXT-035, WEB-019.

use super::*;

/// The inbox check, served after activation behind the business session. It is not one of the nine
/// sign-up paths that need no session, so nobody gets here without signing in (BIZ-042).
pub const INBOX_CHECK_ROUTE: &str = "/b/signup/inbox";

/// The inbox check's state: the pool and the shared web security its CSRF check records through.
#[derive(Clone)]
pub(super) struct Inbox {
    pub(super) pool: PgPool,
    pub(super) security: WebSecurity,
}

impl FromRef<Inbox> for WebSecurity {
    fn from_ref(inbox: &Inbox) -> Self {
        inbox.security.clone()
    }
}

/// The mail app the page's own `GET` form sends back (BIZ-042).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AppQuery {
    pub(super) app: Option<String>,
}

/// The inbox check's posted form: the CSRF token, the mail app and either the send step or an
/// answer (`email_check.html`'s two forms, which post to their own path).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct InboxForm {
    pub(super) csrf: String,
    pub(super) app: Option<String>,
    pub(super) step: Option<String>,
    pub(super) answer: Option<String>,
}

impl CsrfField for InboxForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// `GET` and `POST` [`INBOX_CHECK_ROUTE`] and [`CAPABILITY_ROUTE`] over `pool`, every answer
/// `no-store` and every cross-site `POST` refused with its security event (SEC-034, SEC-042).
pub(super) fn inbox_routes(pool: PgPool) -> Router {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let security = WebSecurity::new(pool.clone(), clock);
    let state = Inbox {
        pool,
        security: security.clone(),
    };
    Router::new()
        .route(INBOX_CHECK_ROUTE, get(inbox_page).post(inbox_post))
        .route(CAPABILITY_ROUTE, get(capability_get).post(capability_post))
        .route_layer(from_fn(note_request_site))
        .with_state(state)
        .layer(from_fn_with_state(security, refuse_cross_site))
        .layer(from_fn(no_store_layer))
}

/// `GET` [`INBOX_CHECK_ROUTE`], the signed-in person's own inbox check with the steps for the mail
/// app `?app=` names; it changes nothing. No business person gets [`signed_out`] (BIZ-042,
/// SEC-004).
async fn inbox_page(
    State(inbox): State<Inbox>,
    jar: CookieJar,
    Query(query): Query<AppQuery>,
) -> Response {
    let by = match acting(&inbox.pool, &jar).await {
        Ok(by) => by,
        Err(answer) => return *answer,
    };
    let Ok(mut db) = inbox.pool.acquire().await else {
        return failure("connection");
    };
    let Ok(check) = inbox_facts(&mut db, by).await else {
        return failure("inbox check");
    };
    let app = MailApp::from_code(query.app.as_deref().unwrap_or_default());
    let csrf = csrf_token(&jar).unwrap_or_default();
    shown(email_check_page(check, app, &csrf).ok())
}

/// `POST` [`INBOX_CHECK_ROUTE`] after the CSRF check: sends the sample card (`step=send_sample`) or
/// stores the person's answer, in one transaction, then shows the page again (303); anything else
/// is a 422 that changes nothing. There is no sample pick step here (BIZ-042, SEC-042).
async fn inbox_post(
    State(inbox): State<Inbox>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<InboxForm>,
) -> Response {
    let by = match acting(&inbox.pool, &jar).await {
        Ok(by) => by,
        Err(answer) => return *answer,
    };
    let answer = form.answer.as_deref().map(InboxAnswer::from_code);
    let (now, app) = (
        Timestamp::now(),
        MailApp::from_code(form.app.as_deref().unwrap_or_default()),
    );
    let Ok(mut tx) = inbox.pool.begin().await else {
        return failure("connection");
    };
    let done = match (form.step.as_deref(), answer) {
        (Some("send_sample"), None) => send_sample_card(&mut tx, by, now).await,
        (None, Some(Some(answer))) => record_inbox_answer(&mut tx, by, answer, now).await,
        _ => return (StatusCode::UNPROCESSABLE_ENTITY, no_store()).into_response(),
    };
    if done.is_err() || tx.commit().await.is_err() {
        return failure("inbox check");
    }
    let back = format!("{INBOX_CHECK_ROUTE}?app={}", app.code());
    match HeaderValue::from_str(&back) {
        Ok(to) => (StatusCode::SEE_OTHER, no_store(), [(LOCATION, to)]).into_response(),
        Err(_) => failure("inbox location"),
    }
}

/// The capability screen slug or final save action (BIZ-049).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StepQuery {
    pub(super) step: Option<String>,
}

/// The capability step's posted `(name, value)` pairs; `job_type` and `town` repeat (BIZ-049).
/// A name outside `csrf` and the eight `CapabilityValues::from_pairs` reads, or another name
/// given twice, is axum's own 4xx (SEC-010).
#[derive(serde::Deserialize)]
#[serde(try_from = "Vec<(String, String)>")]
pub(super) struct CapabilityForm(pub(super) Vec<(String, String)>);

/// SEC-010: `csrf` and the names `CapabilityValues::from_pairs` reads.
const CAPABILITY_NAMES: [&str; 9] = [
    "csrf",
    "job_type",
    "town",
    "largest",
    "largest_amount",
    "recurring",
    "after_hours",
    "base_zip",
    "radius",
];

impl TryFrom<Vec<(String, String)>> for CapabilityForm {
    type Error = &'static str;

    /// SEC-010: the pairs, when every name is a capability name and only `job_type` and `town`
    /// repeat.
    fn try_from(pairs: Vec<(String, String)>) -> Result<Self, Self::Error> {
        if strict_names(&pairs, &CAPABILITY_NAMES) {
            Ok(Self(pairs))
        } else {
            Err("an unknown or repeated capability field")
        }
    }
}

/// The names that may repeat in a sign-up post: the start form's ticks and the capability
/// answers the service-area form carries (SEC-010).
const MULTI_VALUE: [&str; 4] = ["category", "pest_category", "job_type", "town"];

/// SEC-010: the names the start form (`business_signup.html`, `es_business_signup.html`) posts to
/// [`SIGNUP_FORM_ROUTE`].
pub(super) const START_NAMES: &[&str] = &[
    "csrf",
    "lang",
    "consent_channels",
    "consent_seal",
    "business_name",
    "trade_name",
    "roc_number",
    "btr_number",
    "city_license_number",
    "google_link",
    "yelp_link",
    "email",
    "notice_channel",
    "text_phone",
    "category",
    "pest_license",
    "pest_number",
    "pest_category",
    "consent",
];

/// SEC-010: [`CODE_SEND_ROUTE`]'s button posts `csrf` and `lang`; `code` is posted by
/// `tests/business_signup_route.rs:783` and `roc_number` by `tests/business_signup_route.rs:850`.
const CODE_SEND_NAMES: &[&str] = &["csrf", "lang", "code", "roc_number"];

/// SEC-010: [`NUMBER_OLD_ROUTE`]'s and [`LETTER_ROUTE`]'s buttons post `csrf` and `lang`; `code`
/// is posted by `tests/business_signup_route.rs:783`.
const BUTTON_CODE_NAMES: &[&str] = &["csrf", "lang", "code"];

/// SEC-010: the code form on [`IDENTITY_CHECK_ROUTE`] posts `csrf`, `lang` and `code`.
pub(super) const IDENTITY_CHECK_NAMES: &[&str] = &["csrf", "lang", "code"];

/// SEC-010: the service-area form posts `csrf`, `lang`, `base_zip`, `radius` and the carried
/// capability answers (`CapabilityValues::carried`); `code` is posted by
/// `tests/business_signup_route.rs:1040`.
pub(super) const SERVICE_AREA_NAMES: &[&str] = &[
    "csrf",
    "lang",
    "base_zip",
    "radius",
    "job_type",
    "town",
    "largest",
    "largest_amount",
    "recurring",
    "after_hours",
    "code",
];

/// SEC-010: the code form on [`EMAIL_CHECK_ROUTE`] posts `csrf`, `lang` and `code`; `base_zip` and
/// `radius` are posted by `tests/business_signup_route.rs:1040`.
const EMAIL_CHECK_NAMES: &[&str] = &["csrf", "lang", "code", "base_zip", "radius"];

/// SEC-010: [`EMAIL_RESEND_ROUTE`]'s button posts `csrf` and `lang`; `base_zip`, `radius` and
/// `code` are posted by `tests/business_signup_route.rs:1040`.
const EMAIL_RESEND_NAMES: &[&str] = &["csrf", "lang", "base_zip", "radius", "code"];

/// SEC-010: whether every name in `fields` is in `names` and no name outside [`MULTI_VALUE`]
/// repeats.
pub(super) fn strict_names(fields: &[(String, String)], names: &[&str]) -> bool {
    fields.iter().enumerate().all(|(i, (name, _))| {
        let multi = MULTI_VALUE.contains(&name.as_str());
        let once = multi || !fields[..i].iter().any(|(n, _)| n == name);
        once && names.contains(&name.as_str())
    })
}

impl Ask {
    /// The step's route and the names it takes (SEC-010, SEC-048).
    pub(super) const fn post(self) -> (&'static str, &'static [&'static str]) {
        let names = match self {
            Self::Send => CODE_SEND_NAMES,
            Self::Old | Self::Letter => BUTTON_CODE_NAMES,
            Self::Check => IDENTITY_CHECK_NAMES,
        };
        (self.path(), names)
    }
}

impl Later {
    /// The step's route and the names it takes (SEC-010, SEC-048).
    pub(super) const fn post(self) -> (&'static str, &'static [&'static str]) {
        let names = match self {
            Self::Area => SERVICE_AREA_NAMES,
            Self::Check => EMAIL_CHECK_NAMES,
            Self::Resend => EMAIL_RESEND_NAMES,
        };
        (self.path(), names)
    }
}

impl CsrfField for CapabilityForm {
    fn csrf(&self) -> &str {
        let token = self.0.iter().find(|(name, _)| name == "csrf");
        token.map_or("", |(_, value)| value.as_str())
    }
}

/// One warning, naming no value, when the committed sign-up's Stripe customer was not made; the
/// Confirm press makes it (BIZ-001, FEE-036).
pub(super) fn warn_no_customer(
    sent: Result<SignedUp, SignupRefusal>,
) -> Result<SignedUp, SignupRefusal> {
    if sent.as_ref().is_ok_and(|up| !up.customer_ready) {
        tracing::warn!("sign-up stored without its Stripe customer; Confirm retries it");
    }
    sent
}

/// The signed-in owner's business, else the answer to send: no business person gets [`signed_out`];
/// another member gets the one 404 with an `authz_denied` event naming only the member's record ID,
/// under the per-client cap; a client that hangs up can't lose it (SEC-004, SEC-019, SEC-048).
pub(super) async fn owner(
    pool: &PgPool,
    jar: &CookieJar,
    site: RequestSite,
) -> Result<Uuid, Box<Response>> {
    let Ok(mut db) = pool.acquire().await else {
        return Err(Box::new(failure("connection")));
    };
    let now = Timestamp::now();
    match business_principal(&mut db, jar, now).await {
        Ok(Some(who)) if who.is_owner() => Ok(who.business()),
        Ok(Some(who)) => {
            drop(db);
            let refusal = Refusal {
                kind: SecurityEventKind::AuthzDenied,
                route: CAPABILITY_ROUTE.to_owned(),
                request_id: site.request_id,
                client: site.client,
                actor_ref: Some(who.member()),
            };
            record_refusal(pool, refusal, now).await;
            Err(Box::new(
                (StatusCode::NOT_FOUND, no_store()).into_response(),
            ))
        }
        Ok(None) => Err(Box::new(signed_out())),
        Err(_) => Err(Box::new(failure("business principal"))),
    }
}

/// A 303 to `to`, `no-store`.
pub(super) fn see_other(to: &'static str) -> Response {
    let to = HeaderValue::from_static(to);
    (StatusCode::SEE_OTHER, no_store(), [(LOCATION, to)]).into_response()
}

/// The signed-in business person as `Acting`, else the answer to send (SEC-004, SEC-006, SEC-024).
async fn acting(pool: &PgPool, jar: &CookieJar) -> Result<Acting, Box<Response>> {
    let Ok(mut db) = pool.acquire().await else {
        return Err(Box::new(failure("connection")));
    };
    match business_principal(&mut db, jar, Timestamp::now()).await {
        Ok(Some(who)) => Ok(who.acting()),
        Ok(None) => Err(Box::new(signed_out())),
        Err(_) => Err(Box::new(failure("business principal"))),
    }
}

/// SEC-004: the Business door's refusal for no business person: 401, a sign-in link, no detail.
fn signed_out() -> Response {
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><title>Sign in</title></head><body><main>\
         <h1>Sign in to your business account</h1><p><a href=\"{SIGNIN_ROUTE}\">Sign in</a> to \
         see this page.</p></main></body></html>"
    );
    (StatusCode::UNAUTHORIZED, no_store(), Html(page)).into_response()
}

/// SEC-034: every sign-up answer is `Cache-Control: no-store`.
pub(super) fn no_store() -> [(axum::http::HeaderName, HeaderValue); 1] {
    [(CACHE_CONTROL, HeaderValue::from_static("no-store"))]
}

pub(super) fn failure(what: &'static str) -> Response {
    tracing::warn!(what, "business sign-up step failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// WEB-019: what every sign-up page is served for: the session's CSRF
/// token (SEC-042) and the page language, Spanish only when the request carries `lang=es` (the
/// query of `GET` [`SIGNUP_ROUTE`], the hidden `lang` field each Spanish form posts); `Form::page`
/// sets `Parts.language` from it. No new route. `texting_on` is the business-texting switch
/// `Form::switched` read for this request (TXT-035, BIZ-036), off until then.
#[derive(Debug, Clone, Copy)]
pub(super) struct Asked<'a> {
    pub(super) csrf: &'a str,
    pub(super) language: PageLanguage,
    pub(super) texting_on: bool,
}

impl<'a> Asked<'a> {
    /// WEB-019: the `GET`'s token `csrf`, Spanish when its `query` holds `lang=es`.
    pub(super) fn from_query(csrf: &'a str, query: Option<&str>) -> Self {
        let es = query.is_some_and(|q| q.split('&').any(|p| p == "lang=es"));
        Self::new(csrf, es)
    }

    /// WEB-019: the token `csrf`, Spanish when `es`, else English.
    pub(super) const fn new(csrf: &'a str, es: bool) -> Self {
        let language = if es {
            PageLanguage::Es
        } else {
            PageLanguage::En
        };
        Self {
            csrf,
            language,
            texting_on: false,
        }
    }
}

impl<'a> Posted<'a> {
    /// The posted CSRF token and the language its hidden `lang` field asks for (WEB-019, SEC-042).
    pub(super) fn asked(&self) -> Asked<'a> {
        let es = self.0.iter().any(|(n, v)| n == "lang" && v == "es");
        Asked::new(self.get("csrf"), es)
    }
}

/// One sign-up email code send for `business` from `ip`, admitted first under `CODE_SENDS_PER_IP`
/// then [`SIGNUP_EMAIL_CODES_PER_BUSINESS`], counted on the route's own connection `db` so the
/// count never waits on a second (a refusal or counter error opens and sends nothing, so the
/// earlier code still works); then `signup_check_to_mail` opens the check and `mail` sends the code
/// to the mailbox it was opened for alone, `db` back in `pool` while the provider is called. The
/// code is never logged or kept (SEC-014, SEC-015, SEC-025, BIZ-040).
///
/// # Errors
///
/// A failed check, mailbox read or send, as a fixed sentence (the route shows its failure page).
pub async fn send_signup_code(
    (secret, mail): (&SecretString, &SignupMail),
    (pool, mut db): (&PgPool, PoolConnection<Postgres>),
    business: Uuid,
    (ip, now): (IpAddr, Timestamp),
) -> io::Result<()> {
    let failed = |_| io::Error::other("the sign-up email code send failed");
    let checks = [
        (CODE_SENDS_PER_IP, Key::Ip(ip)),
        (SIGNUP_EMAIL_CODES_PER_BUSINESS, Key::Record(business)),
    ];
    if !matches!(
        admit_with(&mut db, &checks, now).await,
        Ok(Admission::Admitted)
    ) {
        tracing::info!("sign-up email code send refused");
        return Ok(());
    }
    let opened = signup_check_to_mail(&mut db, secret, business, now).await;
    let Some((mailbox, code)) = opened.map_err(|_| failed(()))? else {
        return Ok(());
    };
    let code = SecretString::from(code);
    let sent = mail.0.code((pool, db), (mailbox, &code), now).await;
    sent.map_err(failed)
}

impl Form {
    /// Only the first insert starts a send, after commit. A competing submission gets the same
    /// email screen unless the sign-up already moved on (BIZ-058, BIZ-040).
    pub(super) async fn save_area(
        &self,
        mut db: PoolConnection<Postgres>,
        (business, area): (Uuid, &ServiceArea),
        (ip, now): (IpAddr, Timestamp),
        csrf: Asked<'_>,
    ) -> Result<Response, BusinessesError> {
        match save_signup_area(&mut db, business, area, now).await {
            Ok(true) => Ok(self.email_code(db, business, (ip, now), csrf).await),
            Ok(false) => Ok(shown(self.page(Screen::EmailCode(None), csrf))),
            Err(BusinessesError::MovedOn) => Ok(not_now("order")),
            Err(error) => Err(error),
        }
    }
}

impl Form {
    /// The waitlist finishes here, before licenses and identity codes (BIZ-021, BIZ-031).
    pub(super) async fn waitlist(&self, business: Uuid, csrf: Asked<'_>) -> Response {
        let Ok(mut db) = self.pool.acquire().await else {
            return failure("database");
        };
        let Some(facts) = done(&mut db, business, true).await else {
            return failure("waitlist facts");
        };
        shown(self.page(Screen::Done(&facts), csrf))
    }
}
