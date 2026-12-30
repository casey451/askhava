//! Checks identity and builds the next sign-up screen.
//! Requirements: BIZ-001, BIZ-016, BIZ-019, BIZ-026, BIZ-031, BIZ-040, BIZ-049, BIZ-053, BIZ-058, CON-019, LIC-006, LIC-008, LIC-015, LIC-016, LIC-034, LIC-047, PRIV-016, SEC-004, SEC-014, SEC-019, SEC-034, SEC-040, SEC-042, SEC-048.

use super::*;

/// A step after the identity code, one per route (BIZ-040, BIZ-058).
#[derive(Debug, Clone, Copy)]
pub(super) enum Later {
    /// The base ZIP and radius, then the first email code.
    Area,
    /// The typed email code.
    Check,
    /// "Send the email again".
    Resend,
}

impl Later {
    /// The step's route, the security event's route (SEC-048).
    pub(super) const fn path(self) -> &'static str {
        match self {
            Self::Area => SERVICE_AREA_ROUTE,
            Self::Check => EMAIL_CHECK_ROUTE,
            Self::Resend => EMAIL_RESEND_ROUTE,
        }
    }
}

/// BIZ-058: `POST` [`SERVICE_AREA_ROUTE`], [`Later::Area`].
pub(super) async fn area_post(State(form): State<Arc<Form>>, request: Request) -> Response {
    later_post(form, request, Later::Area).await
}

/// BIZ-040: `POST` [`EMAIL_CHECK_ROUTE`], [`Later::Check`].
pub(super) async fn email_check(State(form): State<Arc<Form>>, request: Request) -> Response {
    later_post(form, request, Later::Check).await
}

/// BIZ-040: `POST` [`EMAIL_RESEND_ROUTE`], [`Later::Resend`].
pub(super) async fn email_resend(State(form): State<Arc<Form>>, request: Request) -> Response {
    later_post(form, request, Later::Resend).await
}

/// A later step's `POST`, as [`step_post`]: the cross-site or wrong-CSRF 403 with its event, the
/// bare 403 for a missing or bad binding cookie, then [`Form::later`] for the cookie's sign-up and
/// the client IP (SEC-040, SEC-019, SEC-042, SEC-048).
async fn later_post(form: Arc<Form>, request: Request, later: Later) -> Response {
    let now = Timestamp::now();
    let ip = security_event_client(&request);
    let (fields, jar) = match same_site(&form.pool, request, later.post(), now).await {
        Ok(posted) => posted,
        Err(refused) => return *refused,
    };
    let Some(business) = bound_signup(&jar, &form.secret) else {
        return not_now("binding");
    };
    let Ok(db) = form.pool.acquire().await else {
        return failure("database");
    };
    let posted = Posted(&fields);
    form.later(db, (business, later), &posted, (ip, now)).await
}

impl Form {
    /// The business must be `Pending` or `NeedsReview`, its identity code done and its email not
    /// yet verified (`signup_progress`), else the bare 403. The service area is taken once; the
    /// email steps only once it is saved (else the 403). The right email code posted again shows
    /// what it led to ([`Form::email_taken`]) (BIZ-016, BIZ-058).
    pub(super) async fn later(
        &self,
        mut conn: PoolConnection<Postgres>,
        (business, later): (Uuid, Later),
        posted: &Posted<'_>,
        (ip, now): (IpAddr, Timestamp),
    ) -> Response {
        let db = &mut *conn;
        if matches!(later, Later::Check) {
            let code = posted.get("code").trim();
            match signup_code_taken(db, &self.start.id_secret, business, code).await {
                Ok(Some(taken)) => {
                    let at = (now.max(taken), taken);
                    return self.email_taken(conn, business, posted.asked(), at).await;
                }
                Ok(None) => {}
                Err(_) => return failure("email code read"),
            }
        }
        match stored_business(db, business).await {
            Ok(b) if b.status.takes_identity_code() => {}
            Ok(_) => return not_now("status"),
            Err(_) => return failure("business"),
        }
        match signup_progress(db, business).await {
            Ok(p) if p.code_done() && !p.email_verified() => {}
            Ok(_) => return not_now("order"),
            Err(_) => return failure("sign-up progress"),
        }
        let Ok(area) = service_area(db, business).await else {
            return failure("service area");
        };
        let csrf = self.switched(db, posted.asked()).await;
        match (later, area.is_some()) {
            (Later::Area, false) => self.area(conn, business, (posted, csrf), (ip, now)).await,
            (Later::Area, true) => shown(self.page(Screen::EmailCode(None), csrf)),
            (Later::Check | Later::Resend, false) => not_now("no service area"),
            (Later::Resend, true) => self.email_code(conn, business, (ip, now), csrf).await,
            (Later::Check, true) => {
                let code = posted.get("code").trim();
                self.email_checked(conn, business, (code, csrf), now).await
            }
        }
    }

    /// The base ZIP and radius parsed and saved, then the first email code; refused fields show the
    /// screen again with what was typed (BIZ-058, BIZ-049, A11Y-030).
    pub(super) async fn area(
        &self,
        db: PoolConnection<Postgres>,
        business: Uuid,
        (posted, csrf): (&Posted<'_>, Asked<'_>),
        (ip, now): (IpAddr, Timestamp),
    ) -> Response {
        let (base_zip, radius) = (posted.get("base_zip"), posted.get("radius"));
        let area = match ServiceArea::parse(base_zip, radius) {
            Ok(area) => area,
            Err(problems) => {
                let entered = AreaEntered {
                    base_zip,
                    radius,
                    problems: &problems,
                    carried: &[],
                };
                return shown(self.page(Screen::ServiceArea(&entered), csrf));
            }
        };
        let saved = self.save_area(db, (business, &area), (ip, now), csrf).await;
        let Ok(response) = saved else {
            return failure("service area save");
        };
        response
    }

    /// One email code send ([`send_signup_code`]), then the email code screen, the same whether the
    /// send was admitted or refused (BIZ-040, SEC-014).
    pub(super) async fn email_code(
        &self,
        db: PoolConnection<Postgres>,
        business: Uuid,
        (ip, now): (IpAddr, Timestamp),
        csrf: Asked<'_>,
    ) -> Response {
        match self.send_email_code(db, business, (ip, now)).await {
            Ok(()) => shown(self.page(Screen::EmailCode(None), csrf)),
            Err(()) => failure("email code send"),
        }
    }

    /// [`send_signup_code`] with this form's pool, email key and mailers.
    pub(super) async fn send_email_code(
        &self,
        db: PoolConnection<Postgres>,
        business: Uuid,
        (ip, now): (IpAddr, Timestamp),
    ) -> Result<(), ()> {
        let parts = (&self.start.id_secret, &self.start.mail);
        send_signup_code(parts, (&self.pool, db), business, (ip, now))
            .await
            .map_err(drop)
    }

    /// The typed code through `confirm_mailbox`; a wrong or expired code (`confirm` answers only
    /// taken or not) shows `CodeProblem::Refused` and changes nothing else; a taken one leaves the
    /// business `Active` (`receives_cards`, [`Form::activated`]) or waiting in `NeedsReview`
    /// (`Screen::Review`, the cookie kept) (BIZ-040, BIZ-016, A11Y-030).
    pub(super) async fn email_checked(
        &self,
        mut conn: PoolConnection<Postgres>,
        business: Uuid,
        (code, csrf): (&str, Asked<'_>),
        now: Timestamp,
    ) -> Response {
        let db = &mut *conn;
        let Ok(mailbox) = signup_mailbox(db, business).await else {
            return failure("sign-up mailbox");
        };
        let secret = &self.start.id_secret;
        match confirm_mailbox(db, secret, (business, mailbox), code, now).await {
            Ok(true) => {}
            Ok(false) => {
                let refused = Screen::EmailCode(Some(CodeProblem::Refused));
                return shown(self.page(refused, csrf));
            }
            Err(_) => return failure("email code check"),
        }
        let Ok(status) = stored_business(db, business).await.map(|b| b.status) else {
            return failure("business");
        };
        if status.receives_cards() {
            drop(conn);
            self.activated((business, mailbox), csrf, (now, now)).await
        } else if status.takes_identity_code() {
            shown(self.page(Screen::Review, csrf))
        } else {
            failure("status after email")
        }
    }

    /// SEC-019: the right email code posted again with the binding cookie, as after a
    /// failed answer: the done screen of an active business or the review screen. An active one
    /// gets its sign-in link only when none was made since the code was taken.
    pub(super) async fn email_taken(
        &self,
        mut conn: PoolConnection<Postgres>,
        business: Uuid,
        csrf: Asked<'_>,
        at: LinkTimes,
    ) -> Response {
        let csrf = self.switched(&mut conn, csrf).await;
        match stored_business(&mut conn, business).await.map(|b| b.status) {
            Ok(status) if status.receives_cards() => {
                let Ok(mailbox) = signup_mailbox(&mut conn, business).await else {
                    return failure("sign-up mailbox");
                };
                drop(conn);
                self.activated((business, mailbox), csrf, at).await
            }
            Ok(status) if status.takes_identity_code() => shown(self.page(Screen::Review, csrf)),
            Ok(_) => not_now("status"),
            Err(_) => failure("business"),
        }
    }

    /// The owner's sign-in link to the sign-up mailbox (a failed send is logged once; the owner can
    /// ask for one at sign-in) unless one was made since the code was `taken`, then
    /// [`Form::finished`] (BIZ-016, SEC-004).
    pub(super) async fn activated(
        &self,
        (business, mailbox): (Uuid, Uuid),
        csrf: Asked<'_>,
        (now, taken): LinkTimes,
    ) -> Response {
        let to = SignInAddress { business, mailbox };
        // Links are counted strictly after a time, and the first is made as the code is taken.
        let since = taken - SignedDuration::from_millis(1);
        if self
            .start
            .mail
            .0
            .link(&self.pool, to, (now, since))
            .await
            .is_err()
        {
            tracing::warn!("sign-up sign-in link not sent");
        }
        let Ok(mut db) = self.pool.acquire().await else {
            return failure("database");
        };
        self.finished(&mut db, business, csrf).await
    }

    /// The done screen and the cleared [`SIGNUP_COOKIE`]; a failed read keeps the cookie, so the
    /// same code posted again reaches the screen (BIZ-016, BIZ-031).
    pub(super) async fn finished(
        &self,
        db: &mut PgConnection,
        business: Uuid,
        csrf: Asked<'_>,
    ) -> Response {
        let Some(facts) = done(db, business, false).await else {
            return failure("done facts");
        };
        let mut response = shown(self.page(Screen::Done(&facts), csrf));
        let cleared =
            format!("{SIGNUP_COOKIE}=; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=0");
        if let Ok(cleared) = HeaderValue::from_str(&cleared) {
            response.headers_mut().append(SET_COOKIE, cleared);
        }
        response
    }
}

/// BIZ-031: the done screen's facts for an active or waiting business, in its first sign-up trade by the
/// catalog's name; `None` when a read fails.
pub(super) async fn done(
    db: &mut PgConnection,
    business: Uuid,
    waiting: bool,
) -> Option<DoneFacts> {
    let joined = join_facts(db, business).await.ok()??;
    let code = joined.trades().first()?.clone();
    let name = catalog_category(db, &code).await.ok()??.name;
    done_facts(db, business, (&code, &name), (waiting, !waiting))
        .await
        .ok()
}

/// The masked record contact `step` goes to; a letter's shows the record address's town and ZIP,
/// the part after its last comma in licensing's `street, town zip` (BIZ-026, PRIV-016).
pub(super) fn masked_for(found: &RecordFound, step: Step) -> Option<MaskedContact> {
    let address = found.seen().address.map(ExposeSecret::expose_secret);
    let place = address.and_then(|a| a.rsplit_once(", "));
    let place = place.and_then(|(_, p)| p.rsplit_once(' '));
    MaskedContact::for_step(found.contacts(), step, place.unwrap_or_default())
}

/// SEC-034: a screen's page, `no-store`; a page that failed to render is the bare failure.
pub(super) fn shown(html: Option<String>) -> Response {
    html.map_or_else(
        || failure("sign-up template"),
        |h| (no_store(), Html(h)).into_response(),
    )
}

/// LIC-008: an unreadable or unbound record changes nothing: 503 with `Retry-After`.
pub(super) fn try_again() -> Response {
    let wait = [(RETRY_AFTER, HeaderValue::from_static(TRY_AGAIN_SECS))];
    (StatusCode::SERVICE_UNAVAILABLE, no_store(), wait).into_response()
}

/// SEC-019: a step refused for its binding or the business's status: the bare 403,
/// `no-store`, nothing changed or sent, logged once by reason without values.
pub(super) fn not_now(why: &'static str) -> Response {
    tracing::info!(why, "sign-up step refused");
    (StatusCode::FORBIDDEN, no_store()).into_response()
}

/// The screened names, a pest business's complete attestation, the `btr_number` for a
/// home-inspection or alarm category (the BTR's licenses, stored `typed_unchecked` until a BTR
/// source checks it, LIC-034; never for septic pumping, whose ADEQ license the form has no field
/// for) and the ROC number bound once by `check_license`, or kept unbound before any ROC list. An
/// incomplete attestation or a blank agency number records nothing for that agency (LIC-015,
/// LIC-016, LIC-047).
///
/// On the sign-up's transaction, so an error leaves nothing of the sign-up stored.
pub(super) async fn licenses(
    db: &mut PgConnection,
    business: Uuid,
    posted: &Posted<'_>,
) -> Result<(), ()> {
    let names = (posted.get("business_name"), posted.given("trade_name"));
    let city = posted.given("city_license_number");
    save_business_name(db, business, names, city)
        .await
        .map_err(|_| ())?;
    let actor = Actor::Business(business);
    let (pest, agencies) = typed_licenses(posted);
    if let Some(pest) = pest {
        let recorded = record_pest_attestation(db, business, &pest, actor).await;
        recorded.map_err(|_| ())?;
    }
    for typed in agencies {
        let recorded = record_typed_agency_number(db, business, typed, actor).await;
        recorded.map_err(|_| ())?;
    }
    let Some(roc) = posted.given("roc_number") else {
        return Ok(());
    };
    match check_license(db, business, roc).await {
        Ok(_) => Ok(()),
        Err(ImportError::NoList) => keep_typed_roc(db, business, roc).await.map_err(drop),
        Err(_) => Err(()),
    }
}

/// LIC-047: the pest attestation and agency numbers `posted` gives, as
/// [`licenses`] stores them.
pub(super) fn typed_licenses<'a>(
    posted: &Posted<'a>,
) -> (Option<PestAttestation>, Vec<(Agency, &'a str)>) {
    let chosen = posted.all("category");
    let ticks = posted.all("pest_category");
    let pest = PestAttestation::new(
        posted.get("pest_license") == "yes",
        posted.get("pest_number"),
        ticks.contains(&"wood_destroying"),
        ticks.contains(&"weed_control"),
    );
    let pest = pest
        .ok()
        .filter(|_| chosen.contains(&Agency::PestManagement.category()));
    let btr = |a: &Agency| matches!(a, Agency::HomeInspector | Agency::AlarmBusiness);
    let agencies = chosen.iter().filter_map(|c| Agency::for_category(c));
    let number = posted.given("btr_number");
    let numbered = |agency| number.map(|number| (agency, number));
    (pest, agencies.filter(btr).filter_map(numbered).collect())
}

/// The form's refusals that `submit_stored_signup` would give after the mailbox is minted (no
/// channel, a text box with no phone, a category or source code `check_stored_signup` refuses) and
/// a blank ROC number for a trade that needs one (LIC-006; not on the waitlist, which stores no
/// license), checked first so a refused form leaves no `privacy.business_mailbox` row behind. The
/// mailbox is checked with a placeholder; the caller sets the minted one (CON-019, BIZ-001,
/// BIZ-019, BIZ-053).
pub(super) async fn checked_form(
    posted: &Posted<'_>,
    (pool, map): (&PgPool, &ClassMap),
    chosen: &[ConsentChannel],
    has_phone: bool,
) -> Result<SignUpForm, SignupRefusal> {
    if chosen.is_empty() {
        return Err(SignupRefusal::NoConsent);
    }
    if chosen.contains(&ConsentChannel::Text) && !has_phone {
        return Err(SignupRefusal::NoTextPhone);
    }
    let categories = posted.all("category").into_iter().map(str::to_owned);
    let form = SignUpForm {
        categories: categories.collect(),
        mailbox_id: Some(Uuid::nil()),
        heard_from: None,
        g_code: None,
    };
    let checked = check_stored_signup(pool, map, &form).await;
    let waitlist = checked.map_err(SignupRefusal::Signup)?;
    if !waitlist && posted.given("roc_number").is_none() {
        let needed = needs_roc_number(pool, &form.categories).await;
        if needed.map_err(|e| SignupRefusal::Signup(SignupError::Businesses(e)))? {
            return Err(SignupRefusal::NoRocNumber);
        }
    }
    Ok(form)
}

impl<'a> Posted<'a> {
    /// Keep email, phone, categories, pest attestation, pest license number, pest classes and
    /// E-SIGN box from this post alone on the form again, never from anything stored (A11Y-012,
    /// CON-019).
    pub(super) fn keep<'b>(&self, entered: &mut Entered<'b>, categories: &'b [&'b str])
    where
        'a: 'b,
    {
        entered.email = self.get("email");
        entered.text_phone = self.get("text_phone");
        entered.categories = categories;
        entered.pest_license = self.get("pest_license") == "yes";
        entered.pest_number = self.get("pest_number");
        let pest_classes = self.all("pest_category");
        entered.pest_wood_destroying = pest_classes.contains(&"wood_destroying");
        entered.pest_weed_control = pest_classes.contains(&"weed_control");
        entered.consent = self.get("consent") == "yes";
    }
}

/// The field a refused name is shown beside.
pub(super) const fn name_field(refused: NameRefusal) -> &'static str {
    match refused {
        NameRefusal::CityLicense
        | NameRefusal::CityLicenseScreened(_)
        | NameRefusal::CityLicenseCharacters => "city_license_number",
        NameRefusal::Missing | NameRefusal::TooLong | NameRefusal::Screened(_) => "business_name",
    }
}

/// SEC-019: the `Set-Cookie` value binding this browser to `signup`: its ID, a fresh
/// 128-bit salt and the `link_token` MAC over both; `None` when no random salt could be drawn.
pub(super) fn binding_cookie(secret: &IdSecret, signup: Uuid) -> Option<HeaderValue> {
    let salt = LinkSalt::generate().ok()?;
    let mac = link_token(secret, LinkKind::Action, signup, &salt);
    let salt: String = salt.as_bytes().iter().map(|b| format!("{b:02x}")).collect();
    let value = format!(
        "{SIGNUP_COOKIE}={signup}.{salt}.{}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={SIGNUP_COOKIE_SECS}",
        mac.as_str()
    );
    HeaderValue::from_str(&value).ok()
}

/// SEC-019: the sign-up the request's [`SIGNUP_COOKIE`] names, only when its MAC is the
/// one `secret` makes over its ID and salt, compared in constant time; any other shape is `None`.
#[must_use]
pub fn bound_signup(jar: &CookieJar, secret: &IdSecret) -> Option<Uuid> {
    let cookie = jar.get(SIGNUP_COOKIE)?;
    let mut parts = cookie.value().split('.');
    let (id, salt, mac) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let id = Uuid::try_parse(id).ok()?;
    let salt = LinkSalt::from_bytes(&unhex(salt)?).ok()?;
    let want = link_token(secret, LinkKind::Action, id, &salt);
    let (want, got) = (Sha256::digest(want.as_str()), Sha256::digest(mac));
    let differ = want
        .iter()
        .zip(got.iter())
        .fold(0_u8, |acc, (a, b)| acc | (a ^ b));
    (differ == 0).then_some(id)
}

/// Lower-case or upper-case hex to bytes; `None` for an odd length or a non-hex digit.
fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let pairs = (0..text.len()).step_by(2);
    pairs
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

/// The license records, or every read unreadable when none are configured (dev and CI).
pub(super) struct Records<'a>(pub(super) Option<&'a LicenseLists>);

impl LicenseRecords for Records<'_> {
    async fn lookup_record(&self, list: &str, number: &str) -> Result<Vec<u8>, AdapterError> {
        match self.0 {
            Some(lists) => lists.lookup_record(list, number).await,
            None => Err(AdapterError::NotSent),
        }
    }
}

/// BIZ-001: the Stripe customer through the client, or not made (dev and CI with no client), so
/// `customer_ready` stays false. The sign-up makes no other Stripe call; the rest refuse.
pub(super) struct Customers<'a>(pub(super) Option<&'a StripePayments>);

impl PaymentsAdapter for Customers<'_> {
    async fn create_customer(
        &self,
        idempotency: &IdempotencyKey,
        business_id: &str,
    ) -> Result<String, AdapterError> {
        match self.0 {
            Some(stripe) => stripe.create_customer(idempotency, business_id).await,
            None => Err(AdapterError::NotSent),
        }
    }

    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn fetch_payment_intent(&self, _: &str) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }
}
