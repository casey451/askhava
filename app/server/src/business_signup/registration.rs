//! Validates sign-up submissions and handles repeat visits.
//! Requirements: BIZ-001, BIZ-002, BIZ-016, BIZ-026, BIZ-036, BIZ-040, BIZ-052, BIZ-058, CON-019, LIC-008, LIC-011, LIC-048, SEC-010, SEC-014, SEC-015, SEC-019, SEC-034, SEC-041, SEC-042, SEC-048, TXT-035, TXT-038.

use super::*;

/// `POST` [`SIGNUP_FORM_ROUTE`]. `admit_sign_up` first (a refusal is the bare failure and does
/// nothing else); then a cross-site post or one whose `csrf` field is not the pre-session cookie's
/// token is a 403 and a `csrf_rejected` security event, storing nothing else; then [`Form::submit`]
/// (SEC-014, SEC-015, SEC-042, SEC-048).
pub(super) async fn start_post(State(form): State<Arc<Form>>, request: Request) -> Response {
    let now = Timestamp::now();
    let ip = security_event_client(&request);
    let admitted = admit_sign_up(&form.pool, ip, now).await;
    if !matches!(admitted, Ok(Admission::Admitted)) {
        return failure("sign-up limit");
    }
    match same_site(&form.pool, request, (SIGNUP_FORM_ROUTE, START_NAMES), now).await {
        Ok((fields, jar)) => {
            let posted = Posted(&fields);
            let asked = form.switched_now(posted.asked()).await;
            form.submit(&posted, (asked, jar, now)).await
        }
        Err(refused) => *refused,
    }
}

/// The fields and cookies of a same-site post to `route` whose `csrf` is the cookie's token; else
/// the 403 and `csrf_rejected` event ([`refuse`]), or a 400 for a body that is no form, holds a
/// name outside `names` or repeats a single-value name. A cross-site post is refused before its
/// body is read, so a broken one is recorded too (SEC-010, SEC-042, SEC-048).
pub(super) async fn same_site(
    pool: &PgPool,
    request: Request,
    (route, names): (&'static str, &'static [&'static str]),
    now: Timestamp,
) -> Result<(Vec<(String, String)>, CookieJar), Box<Response>> {
    let ip = security_event_client(&request);
    let headers = request.headers().clone();
    let host = headers.get(HOST).and_then(|h| h.to_str().ok());
    if is_cross_site(&headers, host) {
        return Err(Box::new(refuse(pool, (ip, route), &headers, now).await));
    }
    let parsed = axum::Form::<Vec<(String, String)>>::from_request(request, &()).await;
    let Some(fields) = parsed.ok().map(|f| f.0).filter(|f| strict_names(f, names)) else {
        return Err(Box::new(StatusCode::BAD_REQUEST.into_response()));
    };
    let jar = CookieJar::from_headers(&headers);
    if !csrf_matches(&jar, Posted(&fields).get("csrf")) {
        return Err(Box::new(refuse(pool, (ip, route), &headers, now).await));
    }
    Ok((fields, jar))
}

/// SEC-048: the 403 for a cross-site or wrong-CSRF post to `route`, with its security event
/// (request ID and route, no actor: there is no session) while the per-minute cap admits it.
pub(super) async fn refuse(
    pool: &PgPool,
    (ip, route): (IpAddr, &'static str),
    headers: &HeaderMap,
    now: Timestamp,
) -> Response {
    let request_id = headers
        .get("x-request-id")
        .and_then(|id| Uuid::try_parse_ascii(id.as_bytes()).ok());
    let refusal = Refusal {
        kind: SecurityEventKind::CsrfRejected,
        route: route.to_owned(),
        request_id,
        client: ip,
        actor_ref: None,
    };
    record_refusal(pool, refusal, now).await;
    (StatusCode::FORBIDDEN, no_store()).into_response()
}

/// The posted form's fields, read by name.
pub(super) struct Posted<'a>(pub(super) &'a [(String, String)]);

impl<'a> Posted<'a> {
    /// The first value posted as `name`, or empty.
    pub(super) fn get(&self, name: &str) -> &'a str {
        let found = self.0.iter().find(|(n, _)| n == name);
        found.map_or("", |(_, v)| v.as_str())
    }

    /// Every value posted as `name`.
    pub(super) fn all(&self, name: &str) -> Vec<&'a str> {
        let named = self.0.iter().filter(|(n, _)| n == name);
        named.map(|(_, v)| v.as_str()).collect()
    }

    /// The value posted as `name` when it is not blank.
    pub(super) fn given(&self, name: &str) -> Option<&'a str> {
        Some(self.get(name)).filter(|v| !v.trim().is_empty())
    }

    /// The typed names, numbers and links, kept on the form again.
    pub(super) fn fill(&self, entered: &mut Entered<'a>) {
        entered.business_name = self.get("business_name");
        entered.trade_name = self.get("trade_name");
        entered.roc_number = self.get("roc_number");
        entered.btr_number = self.get("btr_number");
        entered.city_license_number = self.get("city_license_number");
        entered.google_link = self.get("google_link");
        entered.yelp_link = self.get("yelp_link");
    }
}

impl Form {
    /// `asked` with the business-texting switch as stored now, failing closed: on only while the
    /// stored switch is on and the business number is configured (TXT-035, BIZ-036).
    pub(super) async fn switched<'a>(&self, db: &mut PgConnection, asked: Asked<'a>) -> Asked<'a> {
        let texting_on = business_texting_on(db, self.business_number.as_ref()).await;
        Asked {
            texting_on,
            ..asked
        }
    }

    /// As [`Form::switched`] on a connection of its own; none to be had counts as off.
    pub(super) async fn switched_now<'a>(&self, asked: Asked<'a>) -> Asked<'a> {
        match self.pool.acquire().await {
            Ok(mut db) => self.switched(&mut db, asked).await,
            Err(_) => asked,
        }
    }

    /// The consent from the verified seal (else the form again with `CONSENT_AGAIN`), the names
    /// screened (else the form again with the reason), the box ticked (else `CONSENT_MISSING`,
    /// nothing minted), the text phone, categories and source code checked (`checked_form`, nothing
    /// minted), the mailbox minted from the typed address, then `submit_stored_signup`, unless
    /// [`Form::new_only`] answers a form posted again (CON-019, BIZ-001).
    pub(super) async fn submit(
        &self,
        posted: &Posted<'_>,
        (csrf, jar, now): Visit<'_>,
    ) -> Response {
        let channels = ChannelPost::parse(posted.0, csrf.texting_on, (&self.secret, csrf.csrf));
        let (mut entered, ticks) = (channels.entered(), posted.all("category"));
        posted.fill(&mut entered);
        posted.keep(&mut entered, &ticks);
        let chosen = channels.consent_channels();
        let Some(chosen) = chosen.filter(|_| channels.problem().is_none()) else {
            return self.again(&entered, csrf).await;
        };
        let names = (posted.get("business_name"), posted.given("trade_name"));
        if let Err(refused) = screen_names(names.0, names.1, posted.given("city_license_number")) {
            let reason = refused.reason();
            entered.problem = Some((name_field(refused), reason.as_str()));
            return self.again(&entered, csrf).await;
        }
        if !entered.consent {
            return self.refused(&SignupRefusal::NoConsent, entered, csrf).await;
        }
        let (Some((vault, directory)), Ok(map)) = (&self.start.vault, ClassMap::shipped()) else {
            return failure("vault or class map");
        };
        let has_phone = channels.text_phone.is_some();
        let mut form = match checked_form(posted, (&self.pool, map), &chosen, has_phone).await {
            Ok(form) => form,
            Err(refusal) => return self.refused(&refusal, entered, csrf).await,
        };
        let links = match self.links(posted, &entered, csrf).await {
            Ok(links) => links,
            Err(again) => return *again,
        };
        // The same form posted again stores nothing new and shows its stored step.
        let typed = (&links, channels.text_phone.as_ref());
        let kept = (posted, &mut form, &entered);
        let minted = self.minted(vault, kept, typed, (csrf, jar, now));
        let tx = match minted.await {
            Ok(tx) => tx,
            Err(answer) => return *answer,
        };
        let consent = SignupConsent {
            ticked: entered.consent,
            channels: &chosen,
            text_phone: channels.text_phone.as_ref().map(|p| (directory, p)),
        };
        let keys = (&self.start.id_secret, map);
        match submit_stored_signup(tx, keys, (&form, &links), consent, now).await {
            Ok(open) => self.stored(open, posted, csrf, now).await,
            Err(refusal) => self.refused(&refusal, entered, csrf).await,
        }
    }

    /// The typed Google and Yelp links through `check_links` (blank is none, shape before any
    /// fetch, Google before Yelp); a refusal is the field and reason on the form again with all of
    /// `entered`, so nothing is minted or stored (BIZ-052, SEC-041).
    pub(super) async fn links(
        &self,
        posted: &Posted<'_>,
        entered: &Entered<'_>,
        csrf: Asked<'_>,
    ) -> Result<ReviewLinks, Box<Response>> {
        let (google, yelp) = (posted.given("google_link"), posted.given("yelp_link"));
        match check_links(&self.opener, google, yelp).await {
            Ok(links) => Ok(links),
            Err(refused) => {
                let problem = Some(link_problem(refused, csrf.language));
                let again = Entered {
                    problem,
                    ..*entered
                };
                Err(Box::new(self.again(&again, csrf).await))
            }
        }
    }

    /// Mint inside the sign-up transaction so a switch change rolls back the mailbox.
    pub(super) async fn mailbox(&self, vault: &Vault, address: &str) -> Option<SignupMailbox> {
        let mut tx = self.pool.begin().await.ok()?;
        match mailbox_for(&mut tx, vault, address).await {
            Ok(id) => Some((tx, Some(id))),
            Err(BusinessContactError::BadAddress) => Some((tx, None)),
            Err(_) => None,
        }
    }

    /// A refusal that stored nothing shows the form again (with its message when the form can fix
    /// it); any other is the bare failure (CON-019, A11Y-030).
    pub(super) async fn refused(
        &self,
        refusal: &SignupRefusal,
        mut entered: Entered<'_>,
        csrf: Asked<'_>,
    ) -> Response {
        let fixable = matches!(
            refusal,
            SignupRefusal::NoConsent
                | SignupRefusal::NoTextPhone
                | SignupRefusal::NoRocNumber
                | SignupRefusal::Signup(
                    SignupError::NoEmail | SignupError::BadCategories | SignupError::BadSourceCode
                )
        );
        if !fixable {
            return failure("sign-up store");
        }
        entered.problem = refusal_problem(refusal);
        self.again(&entered, csrf).await
    }

    /// The form again with what was typed and the reason, sealed for the same token.
    pub(super) async fn again(&self, entered: &Entered<'_>, csrf: Asked<'_>) -> Response {
        let Some(categories) = categories(&self.pool).await else {
            return failure("category list");
        };
        match self.page(Screen::FormAgain(&categories, entered), csrf) {
            Some(html) => (no_store(), Html(html)).into_response(),
            None => failure("sign-up template"),
        }
    }

    /// The screen's page for `csrf`, its shown channels sealed (CON-019).
    pub(super) fn page(&self, screen: Screen<'_>, csrf: Asked<'_>) -> Option<String> {
        let parts = Parts {
            texting_on: csrf.texting_on,
            language: csrf.language,
            csrf: csrf.csrf,
            fees: fee_numbers(self.confirm, WindowRules::default()),
        };
        sealed_signup_page(screen, &parts, &self.secret).ok()
    }

    /// SEC-019: the rest of the sign-up `open`, then its commit.
    ///
    /// `submit_stored_signup` has written, on `open`'s transaction, the business, its owner, a
    /// chosen text phone, the consent rows, the checked review links (BIZ-052) and the
    /// sign-up email's check, opened unsent so activation waits for it (BIZ-040; its code
    /// is dropped and the email step opens a new one). A waitlist sign-up is only that.
    ///
    /// Here, on the same transaction: the names and licenses. The binding cookie is made
    /// before the commit, so a failure up to it stores nothing and one after it, or a commit whose
    /// answer was lost, still sets the cookie: the same browser posts the form again or presses a
    /// step to go on ([`Form::matched`]). The contact screen's own record read decides the match
    /// ([`Self::contact`]). All `no-store` (SEC-034).
    pub(super) async fn stored(
        &self,
        mut open: OpenSignUp,
        posted: &Posted<'_>,
        csrf: Asked<'_>,
        now: Timestamp,
    ) -> Response {
        let up = open.recorded();
        let stripe = Customers(self.start.stripe.as_ref());
        let keys = (&stripe, &self.start.id_secret);
        if up.waitlist {
            return match warn_no_customer(open.commit(&self.pool, keys).await) {
                Ok(_) => self.waitlist(up.business, csrf).await,
                Err(_) => failure("sign-up commit"),
            };
        }
        let Some(cookie) = binding_cookie(&self.secret, up.business) else {
            return failure("sign-up binding");
        };
        if licenses(open.db(), up.business, posted).await.is_err() {
            return failure("names or licenses");
        }
        let mut response = match warn_no_customer(open.commit(&self.pool, keys).await) {
            Ok(_) => self.contact(up.business, csrf, now).await,
            Err(_) => failure("sign-up commit"),
        };
        response.headers_mut().append(SET_COOKIE, cookie);
        (no_store(), response).into_response()
    }

    /// One `signup_record_pooled` read decides the match, the flag and the screen; nothing from the
    /// record is stored, logged or put in an error. `Unreadable` and `Unbound` change nothing and
    /// answer 503 with `Retry-After`. No connection is held during the outside lookup (BIZ-016,
    /// LIC-008, LIC-011, LIC-048, SEC-034).
    pub(super) async fn contact(
        &self,
        business: Uuid,
        csrf: Asked<'_>,
        now: Timestamp,
    ) -> Response {
        let Ok(record) = self.own_record(business).await else {
            return failure("sign-up record");
        };
        if self.matched(business, &record, now).await.is_err() {
            return failure("record match");
        }
        let delay = self.start.settings.list_delay_days;
        let screen = match &record {
            SignupRecord::Read(found) => found
                .masked()
                .map_or(Screen::NumberOld(delay), |to| Screen::Contact(to, None)),
            SignupRecord::NoContact => Screen::NumberOld(delay),
            SignupRecord::Unreadable | SignupRecord::Unbound => return try_again(),
        };
        shown(self.page(screen, csrf))
    }

    /// Records the match and flag `record` gives `business`, in one transaction. The match is the
    /// stored license check's; with no check a found record passes (a city-list business). A record
    /// that could not be read records nothing (BIZ-016, LIC-011).
    pub(super) async fn matched(
        &self,
        business: Uuid,
        record: &SignupRecord,
        now: Timestamp,
    ) -> Result<(), ()> {
        let found = match record {
            SignupRecord::Read(_) => Some(true),
            SignupRecord::NoContact => None,
            SignupRecord::Unreadable | SignupRecord::Unbound => return Ok(()),
        };
        let mut tx = self.pool.begin().await.map_err(drop)?;
        let active = latest_check_active(&mut tx, business).await;
        let passed = active.map_err(drop)?.or(found);
        let matched = record_match(&mut tx, business, passed, record.flag(), now).await;
        matched.map_err(drop)?;
        tx.commit().await.map_err(drop)
    }
}

/// The identity step a `POST` asks for, one per route (BIZ-002, BIZ-026).
#[derive(Debug, Clone, Copy)]
pub(super) enum Ask {
    /// "Send the code" and "Send a new code": the chain's next code (TXT-038).
    Send,
    /// "That number is old" and "Stop, I'll fix my record first".
    Old,
    /// "Mail the letter".
    Letter,
    /// The typed identity code.
    Check,
}

impl Ask {
    /// The step's route, the security event's route (SEC-048).
    pub(super) const fn path(self) -> &'static str {
        match self {
            Self::Send => CODE_SEND_ROUTE,
            Self::Old => NUMBER_OLD_ROUTE,
            Self::Letter => LETTER_ROUTE,
            Self::Check => IDENTITY_CHECK_ROUTE,
        }
    }
}

/// BIZ-026: `POST` [`CODE_SEND_ROUTE`], [`Ask::Send`].
pub(super) async fn code_send(State(form): State<Arc<Form>>, request: Request) -> Response {
    step_post(form, request, Ask::Send).await
}

/// BIZ-026: `POST` [`NUMBER_OLD_ROUTE`], [`Ask::Old`].
pub(super) async fn number_old(State(form): State<Arc<Form>>, request: Request) -> Response {
    step_post(form, request, Ask::Old).await
}

/// BIZ-026: `POST` [`LETTER_ROUTE`], [`Ask::Letter`].
pub(super) async fn letter(State(form): State<Arc<Form>>, request: Request) -> Response {
    step_post(form, request, Ask::Letter).await
}

/// BIZ-002: `POST` [`IDENTITY_CHECK_ROUTE`], [`Ask::Check`].
pub(super) async fn identity_check(State(form): State<Arc<Form>>, request: Request) -> Response {
    step_post(form, request, Ask::Check).await
}

/// An identity step's `POST`. A cross-site or wrong-CSRF post is the 403 with its security event; a
/// missing or bad binding cookie is the bare 403; else [`Form::step`] for the sign-up the cookie
/// names. No posted ID or license number is read (SEC-019, SEC-042, SEC-048).
pub(super) async fn step_post(form: Arc<Form>, request: Request, ask: Ask) -> Response {
    let now = Timestamp::now();
    let (fields, jar) = match same_site(&form.pool, request, ask.post(), now).await {
        Ok(posted) => posted,
        Err(refused) => return *refused,
    };
    let Some(business) = bound_signup(&jar, &form.secret) else {
        return not_now("binding");
    };
    let Ok(mut db) = form.pool.acquire().await else {
        return failure("database");
    };
    let posted = Posted(&fields);
    let asked = form.switched(&mut db, posted.asked()).await;
    let typed = (posted.get("code"), asked);
    form.step(db, (business, ask), typed, now).await
}

impl Form {
    /// The business must be `Pending` or `NeedsReview` (`takes_identity_code`) and its code not
    /// done (else the bare 403); its record is read in this request (`signup_record_pooled`, the
    /// bound ROC number). `ask` acts only when `signup_progress`'s stored step allows it: a code
    /// send when the chain's next step is a text or email, the letter when it is the letter, the
    /// code check once any step was sent (so an early check takes no try); "That number is old" any
    /// time, then the saved screen. While the sign-up waits on a new record (`waiting_on_record`)
    /// every other press shows the saved screen and sends or checks nothing, so no code reaches the
    /// number called old. Any other press shows the stored state's screen and changes nothing. A
    /// sign-up whose form could not record its match has it recorded first (BIZ-002, BIZ-016,
    /// BIZ-026).
    pub(super) async fn step(
        &self,
        conn: PoolConnection<Postgres>,
        (business, ask): (Uuid, Ask),
        (code, csrf): (&str, Asked<'_>),
        now: Timestamp,
    ) -> Response {
        let (at, matched) = match self.step_reached(conn, (business, ask), csrf).await {
            Ok(reached) => reached,
            Err(answer) => return *answer,
        };
        let Ok(record) = self.own_record(business).await else {
            return failure("sign-up record");
        };
        if !matched && self.matched(business, &record, now).await.is_err() {
            return failure("record match");
        }
        let found = match record {
            SignupRecord::Read(found) => found,
            SignupRecord::NoContact => return shown(self.saved(csrf)),
            SignupRecord::Unreadable | SignupRecord::Unbound => return try_again(),
        };
        let here = (&found, csrf);
        match (ask, at, next_step(found.contacts(), at)) {
            (Ask::Send, _, Some(Step::Text | Step::Email))
            | (Ask::Letter, _, Some(Step::Letter)) => self.send((business, at), here, now).await,
            (Ask::Send, _, Some(Step::Letter)) => self.screen(here, Some(Step::Letter), None),
            (Ask::Old, ..) => self.old(business, here, now).await,
            (Ask::Check, Some(at), _) => self.check((business, at), here, (code, now)).await,
            _ => self.screen(here, None, at.map(|s| (s, None))),
        }
    }

    /// The stored step `ask` acts on and whether the match is recorded, or the answer when it may
    /// not act now; `conn` goes back before the outside record is read.
    pub(super) async fn step_reached(
        &self,
        mut conn: PoolConnection<Postgres>,
        (business, ask): (Uuid, Ask),
        csrf: Asked<'_>,
    ) -> Result<(Option<Step>, bool), Box<Response>> {
        let db = &mut *conn;
        match stored_business(db, business).await {
            Ok(b) if b.status.takes_identity_code() => {}
            Ok(_) => return Err(Box::new(not_now("status"))),
            Err(_) => return Err(Box::new(failure("business"))),
        }
        let at = match signup_progress(db, business).await {
            Ok(progress) if !progress.code_done() => progress.step(),
            Ok(_) => return Err(Box::new(not_now("code done"))),
            Err(_) => return Err(Box::new(failure("sign-up progress"))),
        };
        match waiting_on_record(db, business).await {
            Ok(true) if !matches!(ask, Ask::Old) => Err(Box::new(shown(self.saved(csrf)))),
            Ok(_) => match match_recorded(db, business).await {
                Ok(matched) => Ok((at, matched)),
                Err(_) => Err(Box::new(failure("match read"))),
            },
            Err(_) => Err(Box::new(failure("waiting on record"))),
        }
    }

    /// "That number is old", then the saved screen.
    pub(super) async fn old(
        &self,
        business: Uuid,
        (found, csrf): (&RecordFound, Asked<'_>),
        now: Timestamp,
    ) -> Response {
        let Ok(mut db) = self.pool.acquire().await else {
            return failure("database");
        };
        let seen = (business, found.seen());
        match number_is_old(&mut db, &self.start.id_secret, seen, now).await {
            Ok(()) => shown(self.saved(csrf)),
            Err(_) => failure("number is old"),
        }
    }

    /// The chain's next code (a letter step is recorded), then its screen (BIZ-002, TXT-038).
    pub(super) async fn send(
        &self,
        (business, at): (Uuid, Option<Step>),
        (found, csrf): (&RecordFound, Asked<'_>),
        now: Timestamp,
    ) -> Response {
        let keys = (&self.start.verify, &self.start.id_secret);
        match send_code_pooled(&self.pool, keys, business, found.seen(), now).await {
            Ok(sent) => self.screen((found, csrf), None, sent.or(at).map(|s| (s, None))),
            Err(_) => failure("identity code send"),
        }
    }

    /// The typed code checked by `check_code_pooled` for the stored step; right goes on to the
    /// service area (BIZ-058), wrong shows the code screen again with `CodeProblem::Refused` (it
    /// answers only right or wrong, so an expired code is shown as refused) (BIZ-002, BIZ-016,
    /// A11Y-030).
    pub(super) async fn check(
        &self,
        (business, at): (Uuid, Step),
        (found, csrf): (&RecordFound, Asked<'_>),
        (code, now): (&str, Timestamp),
    ) -> Response {
        let keys = (&self.start.verify, &self.start.id_secret);
        let typed = (code, now);
        match check_code_pooled(&self.pool, keys, business, found.contacts(), typed).await {
            Ok(true) => shown(self.page(Screen::ServiceArea(&AreaEntered::default()), csrf)),
            Ok(false) => self.screen((found, csrf), None, Some((at, Some(CodeProblem::Refused)))),
            Err(_) => failure("identity code check"),
        }
    }

    /// The screen for the stored state, the step from `signup_progress` (`code`: a sent step and
    /// its problem), never from `RecordFound::masked`: the code screen for a sent step; before any,
    /// the letter screen (`letter`, or a letter-only record) or the contact screen with any
    /// landline on the record; the saved screen when the record has no contact for the step. Always
    /// `no-store` (BIZ-026, SEC-034).
    pub(super) fn screen(
        &self,
        (found, csrf): (&RecordFound, Asked<'_>),
        letter: Option<Step>,
        code: Option<(Step, Option<CodeProblem>)>,
    ) -> Response {
        let delay = self.start.settings.list_delay_days;
        let first = letter.or_else(|| next_step(found.contacts(), None));
        let html = match (code, first) {
            (Some((at, problem)), _) => masked_for(found, at)
                .and_then(|to| self.page(Screen::IdentityCode(&to, problem), csrf)),
            (None, Some(Step::Letter)) => masked_for(found, Step::Letter)
                .and_then(|to| self.page(Screen::Letter(&to, delay), csrf)),
            (None, Some(step)) => masked_for(found, step).and_then(|to| {
                let landline = found.masked().filter(|m| m.kind() == ContactKind::Landline);
                self.page(Screen::Contact(&to, landline), csrf)
            }),
            (None, None) => None,
        };
        shown(html.or_else(|| self.saved(csrf)))
    }

    /// BIZ-026: the saved screen with the typical list delay.
    pub(super) fn saved(&self, csrf: Asked<'_>) -> Option<String> {
        let delay = self.start.settings.list_delay_days;
        self.page(Screen::NumberOld(delay), csrf)
    }
}
