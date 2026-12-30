//! Serves homeowner data requests and help links.
//! Requirements: CON-035, OPS-036, PRIV-011, PRIV-031, SEC-009, SEC-014, SEC-026, SEC-034, SEC-042, SEC-046, TXT-018.

use super::*;

/// PRIV-031: her requests (`intake::api::conversations_of_contact`) and each one's consent
/// records, both read once for all of them (`consent_records_of`).
pub(super) async fn request_items(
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

/// PRIV-031: the confirmed quotes still held on her jobs.
/// The download includes withdrawn quotes marked as such. The public page
/// still hides their words. Never use these records for a quote page.
pub(super) async fn quote_items(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Vec<HeldItem>, &'static str> {
    let jobs = jobs_of_contact(db, contact).await.map_err(|_| "jobs")?;
    let held = held_quotes(db, &jobs).await.map_err(|_| "quotes")?;
    if held.is_empty() {
        return Ok(Vec::new());
    }

    // The reader deduplicates businesses across all jobs. Index its
    // screened names once, then visit the quotes in arrival order.
    // The lookup order never determines the order of the download.
    let ids: Vec<_> = held.iter().map(|q| q.business).collect();
    let screened = public_names(db, &ids).await.map_err(|_| "business names")?;
    let names: std::collections::HashMap<_, _> = screened.into_iter().collect();

    // Use the stored amount, never parse it back out of the words.
    // The name and wording still pass through the full contact mask.
    // A price-shaped digit run in a message might also be a phone number.
    let items = held.into_iter().map(|quote| {
        let original = HeldItem::quote_words(quote.original, quote.range);
        let mark = if quote.withdrawn { "Withdrawn: " } else { "" };
        // Never reuse an unscreened name when the reader omitted a business.
        let name = names
            .get(&quote.business)
            .map_or(CARD_FALLBACK_NAME[0], String::as_str);
        let words = format!("{mark}Quote from {name}: {original}");
        item(contact, Section::Quotes, quote.received_at, words)
    });
    Ok(items.collect())
}

/// PRIV-031: her "Download my data" file: only her own items, on one connection held for the reads.
pub(super) async fn held_file(
    state: &Portal,
    owner: &DownloadOwner,
) -> Result<String, &'static str> {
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
pub(super) async fn download(State(state): State<Portal>, jar: CookieJar) -> Response {
    match download_answer(&state, &jar).await {
        Ok(answer) => answer,
        Err(answer) => *answer,
    }
}

/// The data-request forms: the CSRF token, the kind (`copy` or `delete`), the request's ID and,
/// on the code step, the code. A missing field reads as empty, so CSRF and the realm come first.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DataForm {
    #[serde(default)]
    pub(super) csrf: String,
    #[serde(default)]
    pub(super) kind: String,
    #[serde(default)]
    pub(super) request: String,
    #[serde(default)]
    pub(super) code: String,
}

impl CsrfField for DataForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

impl DataForm {
    /// The kind asked for; `None` for any other word.
    pub(super) fn kind(&self) -> Option<DataRequestKind> {
        match self.kind.as_str() {
            "copy" => Some(DataRequestKind::Copy),
            "delete" => Some(DataRequestKind::Delete),
            _ => None,
        }
    }

    /// The request's ID; `None` when it is not a number.
    pub(super) fn request(&self) -> Option<i64> {
        self.request.parse().ok()
    }
}

/// A short page with `title`, `heading` and the paragraph `line` (no detail, never a value).
pub(super) fn note(status: StatusCode, (title, heading): (&str, &str), line: &str) -> Response {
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

/// SEC-014: whether the per-IP and per-contact send limits admit one more code or link
/// to her; an error refuses.
async fn send_admitted(state: &Portal, ip: IpAddr, her: &OnFile) -> bool {
    let threshold = i32::try_from(VERIFY_DAILY_THRESHOLD).unwrap_or(i32::MAX);
    let at = (state.clock.now(), threshold);
    passed(admit_code_send(&state.pool, (ip, Some(her.contact())), at).await)
}

/// SEC-014: the Verify parts when the send limits admit one more code to her; `None`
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

/// `POST` [`DATA_REQUEST_ROUTE`] (PRIV-031, SEC-014): opens her copy or delete request
/// and texts its code after the send limits; the code step follows. A number on the suppression
/// list gets no code: [`link_request`] emails the confirm link instead.
pub(super) async fn data_request(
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

/// `POST` [`DATA_RESEND_ROUTE`] (PRIV-031, SEC-014): texts her open request's code again
/// after the send limits. A number on the suppression list by now gets no code: [`link_resend`]
/// answers as her first request would (CON-035).
pub(super) async fn data_resend(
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

/// A listed number's resend: [`link_request`] for the kind of her open request `id`; one that is
/// not hers or has ended sends nothing (CON-035, PRIV-031).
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
pub(super) async fn data_code(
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

/// Whether her number is on the suppression list; with no vault it reads as not listed (the code
/// path, which then sends nothing) (CON-035, PRIV-031).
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

/// A listed number's request: after the same send limits as a code, emails the single-use confirm
/// link to her confirmed update address and sends no code; with no confirmed address she is told to
/// email help@ from her own address (OPS-036, PRIV-031, SEC-014, TXT-018).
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

/// PRIV-031: the answer once her confirm link is emailed (or an earlier one is still live).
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

/// The answer when she has no confirmed update email: email help@ from her own address, which opens
/// a help request (PRIV-031, OPS-036).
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

/// `GET` [`DATA_LINK_ROUTE`] (PRIV-031, SEC-026, SEC-042): with a pre-session cookie for
/// the CSRF token, the confirm page of a live link, else the one generic page; always a 200 and
/// it changes nothing (a mail scanner may open it).
pub(super) async fn data_link(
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

/// `POST` [`DATA_LINK_ROUTE`] (PRIV-031, PRIV-011, SEC-026, SEC-009): after the
/// cross-site and CSRF checks, acts on the link's request once and uses the link up; a copy
/// answers the sign-in link and no data, a delete the PRIV-011 sentence, a repeat the same; a
/// dead link the generic page as a 404.
pub(super) async fn data_link_press(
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
