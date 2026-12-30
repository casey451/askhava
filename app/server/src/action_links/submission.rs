//! Handles quote and payment submissions from action links.
//! Requirements: BIZ-028, BIZ-032, BIZ-034, BIZ-038, CARD-023, PICK-021, PICK-040, PICK-043, PICK-045, SEC-004, SEC-014, SEC-025, SEC-026, SEC-027.

use super::*;

/// `POST /b/a/{kind}/{object}/{token}`: after the cross-site and CSRF checks, a Quote link acts
/// by the link alone, Pause, Resume and Ask about a charge with a business session,
/// Approve with the owner's session and a fresh step-up, Hold by the link alone,
/// Away and Busy with a business session, Confirm by [`confirm_post`]. A
/// press refused as not found, its transaction gone, asks [`replay`] whether the link was used
/// already, so a double tap shows its result (SEC-026).
pub(super) async fn act(
    State(links): State<Links>,
    Extension(Client(ip)): Extension<Client>,
    Path(raw): Path<(String, String, String)>,
    jar: CookieJar,
    CsrfForm(posted): CsrfForm<ActionLinkForm>,
) -> Response {
    let (kind, object, token) = match target(raw) {
        Ok(found) => found,
        Err(stop) => return stop.into_response(),
    };
    let link = (kind, object, token.as_str());
    let acted = match act_kind(&links, link, ip, &posted, jar.clone()).await {
        Err(Stop::NotFound) => replay(&links, link, jar).await,
        acted => acted,
    };
    acted.unwrap_or_else(IntoResponse::into_response)
}

/// The `POST` of one `kind`, by its own handler.
async fn act_kind(
    links: &Links,
    (kind, object, token): (ActionKind, Uuid, &str),
    ip: IpAddr,
    posted: &ActionLinkForm,
    jar: CookieJar,
) -> Result<Response, Stop> {
    match kind {
        ActionKind::Quote => quote_post(links, (object, token), ip, posted, jar).await,
        ActionKind::Pause | ActionKind::Resume | ActionKind::AskCharge => {
            session_post(links, (kind, object, token), &jar).await
        }
        ActionKind::Approve => approve_post(links, (object, token), &jar).await,
        ActionKind::Hold => hold_post(links, (object, token)).await,
        ActionKind::Away => away_post(links, (object, token), &jar, &posted.hours).await,
        ActionKind::Busy => busy_post(links, (object, token), &jar, &posted.days).await,
        ActionKind::LinkPhone => link_phone_post(links, (object, token), &jar).await,
        ActionKind::Confirm => {
            let code = posted.code.as_deref();
            confirm_post(links, (object, token), ip, jar, code).await
        }
    }
}

/// A refused press of a link already used, on a bare connection after the refused use rolled back;
/// it stores, sends and logs nothing. Only a link `used_action_link` names (used, in its window,
/// its member still allowed, its business not left) gets an answer: a Quote link its job's page
/// again with the quote as stored ([`quote_again`]), a Confirm link the same 303 to its Confirm
/// page, a session kind the "already used" page only for its own signed-in person, a Hold link that
/// page alone; anything else is the one not-found answer (SEC-026, SEC-025, BIZ-038).
async fn replay(
    links: &Links,
    (kind, object, token): (ActionKind, Uuid, &str),
    jar: CookieJar,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let mut db = links.pool.acquire().await.map_err(failed)?;
    let used = used_action_link(&mut db, (kind, object), token, now).await;
    let used = used.map_err(link_stop)?;
    match kind.use_by() {
        UseBy::LinkAndCode => Ok(Redirect::to(&confirm_path(object)).into_response()),
        UseBy::LinkAlone if kind == ActionKind::Quote => {
            quote_again(&mut db, used, token, jar).await
        }
        UseBy::LinkAlone => Ok(page(jar, action_done_page().ok())),
        UseBy::Session => {
            let principal = business_principal(&mut db, &jar, links.clock.real_now()).await;
            let own = principal
                .map_err(failed)?
                .is_some_and(|p| p.member() == used.member && p.business() == used.business);
            if !own {
                return Err(Stop::NotFound);
            }
            Ok(page(jar, action_done_page().ok()))
        }
    }
}

/// A used Quote link's job page again, read now (the quote as stored, "Not a fit for us" as after
/// the first press), when the job still passes the unused link's checks ([`read_form`]: open to
/// this business, its card sent, its page there); else the "already used" page (PICK-040, CARD-023,
/// SEC-026).
async fn quote_again(
    db: &mut PgConnection,
    used: ActionTarget,
    token: &str,
    jar: CookieJar,
) -> Result<Response, Stop> {
    let link = JobLink {
        job: used.object,
        business: used.business,
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    let shown = match read_form(db, link, false).await {
        Ok(form) => {
            let action = not_a_fit_action(link.job, token);
            let choice = NotAFitChoice {
                action: &action,
                csrf: &csrf,
            };
            done_page(db, link, &form, choice).await
        }
        Err(stop) => Err(stop),
    };
    match shown {
        Ok(html) => Ok(page(jar, html)),
        Err(Stop::NotFound) => Ok(page(jar, action_done_page().ok())),
        Err(Stop::Failed) => Err(Stop::Failed),
    }
}

/// The Quote form's `POST` (PICK-040): the stored quote's page, the form again or the
/// refused quote's page.
async fn quote_post(
    links: &Links,
    (job, token): (Uuid, &str),
    ip: IpAddr,
    posted: &ActionLinkForm,
    jar: CookieJar,
) -> Result<Response, Stop> {
    let csrf = csrf_token(&jar).unwrap_or_default();
    let sent = send_quote(links, (job, token), ip, posted, &csrf).await;
    match sent? {
        Sent::Page(html) => Ok(page(jar, html)),
        Sent::TryLater => Ok((StatusCode::TOO_MANY_REQUESTS, Html(TRY_LATER)).into_response()),
    }
}

/// What a session action came to: done (committed) or refused (rolled back), each with its
/// page's heading and body HTML.
pub(super) enum Outcome {
    Done(&'static str, String),
    Refused(&'static str, &'static str),
}

/// A session kind's `POST`. Signed out is the 401 before any token read; the link is used in the
/// action's transaction and must be the signed-in person's own, for a kind `session_may` allows,
/// else the one not-found answer; a refusal rolls back, so the link stays unused and nothing
/// changes (BIZ-028, BIZ-032, SEC-004, SEC-025, SEC-026).
pub(super) async fn session_post(
    links: &Links,
    (kind, object, token): (ActionKind, Uuid, &str),
    jar: &CookieJar,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let principal = business_principal(&mut tx, jar, links.clock.real_now())
        .await
        .map_err(failed)?;
    let Some(principal) = principal else {
        return Ok(signed_out());
    };
    let grant = use_action_link(&mut tx, (kind, object), token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    let business = grant.business();
    if !grant.same_person(&principal) || !session_may(&principal, kind, business) {
        return Err(Stop::NotFound);
    }
    let outcome = match kind {
        ActionKind::AskCharge => ask_charge(&mut tx, business, object, now).await?,
        _ if object != business => return Err(Stop::NotFound),
        ActionKind::Pause => paused(pause_self(&mut tx, business, now).await)?,
        _ => resumed(resume_self(&mut tx, business, now).await)?,
    };
    Ok(match outcome {
        Outcome::Done(title, body) => {
            tx.commit().await.map_err(failed)?;
            done(StatusCode::OK, title, &body)
        }
        Outcome::Refused(title, why) => {
            tx.rollback().await.map_err(failed)?;
            done(
                StatusCode::CONFLICT,
                title,
                &format!("<p id=\"why\">{why}</p>"),
            )
        }
    })
}

/// The Hold link's `POST`, by the link alone. An ended or unknown link, or a pick that no longer
/// waits, is the one not-found answer before anything is used; then `use_action_link` with the
/// pick's facts, and `hold_pick` in the same transaction, committed only when the window moved.
/// Every refusal rolls back (link unused) and answers [`not_held`]; one found before the link is
/// used is told only to the link's own current person ([`hold_person`]) (PICK-043, BIZ-038,
/// SEC-025, SEC-026).
async fn hold_post(links: &Links, (pick, token): (Uuid, &str)) -> Result<Response, Stop> {
    let now = links.clock.now();
    let kind_pick = (ActionKind::Hold, pick);
    let mut tx = links.pool.begin().await.map_err(failed)?;
    open_action_link(&mut tx, kind_pick, token, now)
        .await
        .map_err(link_stop)?;
    let found = hold_ask(&mut tx, pick, Roles::BOTH).await.map_err(failed)?;
    let (business, ask) = found.ok_or(Stop::NotFound)?;
    if let Err(refusal) = hold_allowed(ask) {
        let person = hold_person(&mut tx, (pick, token), now).await;
        tx.rollback().await.map_err(failed)?;
        person?;
        return Ok(not_held(refusal));
    }
    let grant = use_action_link(&mut tx, kind_pick, token, Some(ask), now).await;
    if grant.map_err(link_stop)?.business() != business {
        return Err(Stop::NotFound);
    }
    let rules = WindowRules::default();
    let held = match hold_pick(&mut tx, pick, Roles::BOTH, now, rules).await {
        Ok(held) => held,
        Err(PicksError::MovedOn) => Err(TimeRefusal::Ended),
        Err(_) => return Err(Stop::Failed),
    };
    match held {
        Ok(due) => {
            tx.commit().await.map_err(failed)?;
            Ok(held_page(due))
        }
        Err(refusal) => {
            tx.rollback().await.map_err(failed)?;
            Ok(not_held(refusal))
        }
    }
}

/// The Confirm link's `POST`. The link's person is named by `use_action_link` in a transaction that
/// is committed only when `confirm_code_needed` says no code is needed (that person's own live
/// session, inbox not shared): then 303 to the Confirm page. Otherwise it is rolled back, so the
/// link stays unused: with no `code` field a code is sent (`send_link_code`), with one it is
/// checked (`check_link_code`), and only a right code goes on to [`code_passed`]; every other
/// answer is the code step again. With no codes configured nothing is sent or checked and the step
/// shows `CodeSent::Failed`'s line (SEC-004, SEC-025, SEC-026, SEC-027, BIZ-038, PICK-021).
async fn confirm_post(
    links: &Links,
    (pick, token): (Uuid, &str),
    ip: IpAddr,
    jar: CookieJar,
    code: Option<&str>,
) -> Result<Response, Stop> {
    let (now, real) = (links.clock.now(), links.clock.real_now());
    let kind_pick = (ActionKind::Confirm, pick);
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let grant = use_action_link(&mut tx, kind_pick, token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    let principal = business_principal(&mut tx, &jar, real).await;
    let signed_in = principal
        .map_err(failed)?
        .is_some_and(|p| grant.same_person(&p));
    let needed = confirm_code_needed(&mut tx, grant.member(), signed_in).await;
    if !needed.map_err(failed)? {
        tx.commit().await.map_err(failed)?;
        return Ok(Redirect::to(&confirm_path(pick)).into_response());
    }
    tx.rollback().await.map_err(failed)?;
    let who = (ip, grant.member(), grant.business(), pick);
    let step = match (links.codes.as_deref(), code) {
        (None, _) => CodeStep {
            line: Some(CodeSent::Failed.line()),
            error: None,
        },
        (Some(codes), None) => code_sent(links, codes, (ip, grant.member(), pick), real).await?,
        (Some(codes), Some(code)) => {
            let checked = check_link_code(codes, &links.pool, who, code, real).await;
            match checked.map_err(failed)? {
                CodeCheck::Right(proof) => {
                    return code_passed(links, (pick, token), jar, (now, real), proof).await;
                }
                wrong => CodeStep {
                    line: None,
                    error: wrong.error(),
                },
            }
        }
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    let html = confirm_link_code_page(&csrf, step).map_err(failed)?;
    let status = match step.error {
        Some(_) => StatusCode::UNPROCESSABLE_ENTITY,
        None => StatusCode::OK,
    };
    Ok((status, Html(html)).into_response())
}

/// PICK-021: the served Confirm page of `pick` (`portals::api::CONFIRM_ROUTE`).
fn confirm_path(pick: Uuid) -> String {
    format!("/b/picks/{pick}/confirm")
}

/// Sends the link's person a code for the pick through `codes` (`send_link_code`: a text, or an
/// email to a person with no texting phone) and gives the step's line; a shared inbox with no
/// texting phone gets `CodeSent::NoPhone`'s (SEC-004, SEC-014, SEC-027).
async fn code_sent(
    links: &Links,
    codes: &LinkCodes,
    to: (IpAddr, Uuid, Uuid),
    now: Timestamp,
) -> Result<CodeStep, Stop> {
    let threshold = i32::try_from(VERIFY_DAILY_THRESHOLD).unwrap_or(i32::MAX);
    let sent = send_link_code(codes, &links.pool, to, (now, threshold)).await;
    Ok(CodeStep {
        line: Some(sent.map_err(failed)?.line()),
        error: None,
    })
}

/// After a right code, one transaction uses the link and starts its person's business session on
/// this device, then 303 to the Confirm page; a link used or ended meanwhile is the one not-found
/// answer and signs nobody in. The link is used at `now`, the session started at `real`
/// (`real_now()`) (SEC-004, SEC-026).
async fn code_passed(
    links: &Links,
    (pick, token): (Uuid, &str),
    jar: CookieJar,
    (now, real): (Timestamp, Timestamp),
    proof: ConfirmCodeProof,
) -> Result<Response, Stop> {
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let grant = use_action_link(&mut tx, (ActionKind::Confirm, pick), token, None, now).await;
    let grant = grant.map_err(link_stop)?;
    if !consume_confirm_link_code(&mut tx, proof, (pick, grant.member()), real)
        .await
        .map_err(failed)?
    {
        return Err(Stop::NotFound);
    }
    let jar = confirm_link_session(&mut tx, jar, &grant, real).await;
    let jar = jar.map_err(failed)?;
    tx.commit().await.map_err(failed)?;
    Ok((jar, Redirect::to(&confirm_path(pick))).into_response())
}

/// Where the Confirm link's code goes: the member's own first texting line, else the member's own
/// sign-in address, each opened from the vault under `SignInCode` and never logged or shown; no
/// vault or a removed member: no code (SEC-004, SEC-027).
pub struct LinkCodeAddress {
    pub(super) vault: Option<Arc<Vault>>,
}

impl LinkCodeAddress {
    /// Opens numbers in `vault`; none: no code goes.
    #[must_use]
    pub const fn new(vault: Option<Arc<Vault>>) -> Self {
        Self { vault }
    }
}

/// SEC-004: `member`'s own texting phone, else `member`'s sign-in address (the `mailbox`
/// of `sign_in_lines`), both read under `BusinessPurpose::SignInCode`; no vault is a refusal. The
/// one code address of the link sign-in ([`LinkCodeAddress`]) and of the business step-up
/// (`business_step_up`'s `MemberStepUpAddress`).
pub(crate) async fn member_code_to(
    db: &mut PgConnection,
    vault: Option<&Vault>,
    member: Uuid,
) -> Result<CodeTo, PortalsError> {
    let lines = sign_in_lines(db, member).await;
    let lines = lines.map_err(|_| PortalsError::Database)?;
    let lines = lines.ok_or(PortalsError::Database)?;
    let vault = vault.ok_or(PortalsError::Database)?;
    let purpose = BusinessPurpose::SignInCode;
    let to = match lines.texting_lines.first() {
        Some(line) => read_staff_phone(db, vault, purpose, *line)
            .await
            .map(CodeTo::Phone),
        None => read_business_mailbox(db, vault, purpose, lines.mailbox)
            .await
            .map(CodeTo::Email),
    };
    to.map_err(|_| PortalsError::Database)
}

impl CodeAddress for LinkCodeAddress {
    fn code_to<'a>(
        &'a self,
        db: &'a mut PgConnection,
        member: Uuid,
    ) -> CodeFuture<'a, Result<CodeTo, PortalsError>> {
        Box::pin(member_code_to(db, self.vault.as_deref(), member))
    }
}

/// SEC-004: the Confirm link's codes `main` passes to
/// `RouterParts::with_confirm_link_codes`: the Twilio Verify client, the vault and
/// `LAFTLY_ID_SECRET` from `pairs`, with `NoVerify` (every send and check fails) in dev and CI
/// without Twilio settings.
///
/// # Errors
///
/// A missing `LAFTLY_ID_SECRET`, missing or bad Twilio settings in the test or live project, or
/// a bad vault key pair. Never a value.
pub fn confirm_link_codes<I>(settings: &Settings, pairs: I) -> io::Result<LinkCodes>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let secret = pairs
        .iter()
        .find(|(k, v)| k == "LAFTLY_ID_SECRET" && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()))
        .ok_or_else(|| io::Error::other("missing LAFTLY_ID_SECRET"))?;
    let vault = crate::vault_from(settings, pairs.clone())?.map(Arc::new);
    let verify = match TwilioConfig::from_settings(settings, pairs) {
        Ok(config) => {
            let (_, _, verify) = twilio_clients(&config).map_err(io::Error::other)?;
            IdentityCodes::new(verify)
        }
        Err(error) => match settings.environment() {
            Environment::Dev | Environment::Ci => IdentityCodes::new(NoVerify),
            Environment::Test | Environment::Live => return Err(io::Error::other(error)),
        },
    };
    Ok(ConfirmCodes::new(
        verify,
        LinkCodeAddress::new(vault),
        secret,
    ))
}

/// SEC-025: whether the Hold link `token` for `pick` would grant (its member still
/// current with the Hold role), asked with facts that pass `hold_allowed` so the token and role
/// alone decide; else the one not-found answer. The caller rolls back, so nothing is used.
async fn hold_person(
    tx: &mut PgConnection,
    (pick, token): (Uuid, &str),
    now: Timestamp,
) -> Result<(), Stop> {
    let open = HoldAsk {
        by: Roles::BOTH,
        emergency: false,
        held: false,
        away_delayed: false,
    };
    let grant = use_action_link(tx, (ActionKind::Hold, pick), token, Some(open), now).await;
    grant.map(drop).map_err(link_stop)
}

/// The held window's new end, in Arizona time; the homeowner gets no text (PICK-043, PICK-045).
fn held_page(due: Timestamp) -> Response {
    let end = arizona_time(due)
        .strftime("%-I:%M %p on %A, %B %-d")
        .to_string();
    let body = format!(
        "<p id=\"new-end\">You now have until {end}, Arizona time, to confirm this pick.</p>\
         <p>We don't text the homeowner about this.</p>"
    );
    done(StatusCode::OK, "Pick held", &body)
}

/// PICK-043: the window can't be extended, and why (409).
fn not_held(refusal: TimeRefusal) -> Response {
    let why = match refusal {
        TimeRefusal::Emergency => "This job is an emergency, so its window can't be extended.",
        TimeRefusal::AlreadyHeld => {
            "This pick was already held once, so its window can't be extended again."
        }
        TimeRefusal::AwayDelayed => {
            "This pick's window started when your away time ended, so it can't be extended."
        }
        TimeRefusal::Role | TimeRefusal::Ended | TimeRefusal::TooFar => {
            "This pick's window isn't running, so it can't be extended."
        }
    };
    let body = format!("<p id=\"why\">{why}</p>");
    done(StatusCode::CONFLICT, "Window not extended", &body)
}

/// The Away link's `POST` (object: the business). Signed out is the 401 before any token read; the
/// link is used in the action's transaction and must be the signed-in person's own, on their own
/// business, for a person `session_may` allows, else the one not-found answer (link unused). The
/// hours are bounded with `picks::api::away_for` (1 to the setting's limit) and stored with
/// `set_away`; a refusal rolls back, so the link stays unused, and shows the page again with its
/// reason (BIZ-034, BIZ-038, SEC-004, SEC-025, SEC-026).
pub(super) async fn away_post(
    links: &Links,
    (object, token): (Uuid, &str),
    jar: &CookieJar,
    hours: &str,
) -> Result<Response, Stop> {
    let now = links.clock.now();
    let mut tx = links.pool.begin().await.map_err(failed)?;
    let target = (ActionKind::Away, object, token);
    let at = (now, links.clock.real_now());
    let Some(by) = acting_by_link(&mut tx, target, jar, at).await? else {
        return Ok(signed_out());
    };
    let set = away_set(&mut tx, by, hours, now).await?;
    let csrf = csrf_token(jar).unwrap_or_default();
    match set {
        Ok(until) => {
            tx.commit().await.map_err(failed)?;
            Ok(away_done(until))
        }
        Err(refused) => {
            tx.rollback().await.map_err(failed)?;
            away_again(&csrf, hours, refused)
        }
    }
}
