//! Checks pick codes and completes the selected contact choice.
//! Requirements: CON-026, PICK-008, PICK-013, PICK-014, PICK-016, PICK-018, PICK-029, PICK-047, PICK-049, PRIV-016, SEC-033, SEC-042, TERMS-016.

use super::*;

/// The posted code-and-contact form. No `Debug`: it carries her email (PRIV-016).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CodeForm {
    // Only the review form takes the card’s raw tier field (TD-SEC-14).
    #[serde(default)]
    pub(super) reviewed_package: Option<String>,
    #[serde(default)]
    pub(super) csrf: String,
    pub(super) quote: usize,
    #[serde(default)]
    pub(super) code: String,
    #[serde(default)]
    pub(super) reach: String,
    #[serde(default)]
    pub(super) email: String,
    #[serde(default)]
    pub(super) send: String,
    /// The review form's backup choice, accepted so that form posted here is not refused
    /// (PICK-047) and never read: only the final Pick stores a backup.
    #[serde(default, rename = "backup")]
    pub(super) _backup: String,
    /// The review form's share box, accepted and never read here: only the final Pick logs it
    /// (PICK-049).
    #[serde(default, rename = "share")]
    pub(super) _share: String,
    /// The business the number was shown for; optional, as on [`PickForm`].
    #[serde(default)]
    pub(super) business: String,
}

impl CsrfField for CodeForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The code-and-contact step (`templates/pick_code.html`): what she entered, kept but for the
/// code, and the message for each field that failed (A11Y-011, A11Y-012, SEC-033).
#[derive(Template)]
#[template(path = "pick_code.html")]
pub(super) struct CodeView {
    pub(super) package: Option<Package>,
    /// The request (job) number.
    pub(super) request: i64,
    /// The quote's number on the page.
    pub(super) quote: usize,
    /// The quote page's token, for the form's address and "Go back".
    pub(super) token: String,
    /// The form's CSRF token (SEC-042).
    pub(super) csrf: String,
    /// The code as typed or pasted, for the server's checks only: not kept, the template never
    /// renders it, so the code field is always empty (SEC-033).
    pub(super) code: String,
    /// `call` or `email` when chosen (PICK-018).
    pub(super) reach: String,
    /// The email she typed, kept after an error.
    pub(super) email: String,
    /// The code field's message.
    pub(super) code_error: Option<String>,
    /// Whether that message is Spanish (A11Y-004).
    pub(super) code_error_spanish: bool,
    /// The contact choice's message.
    pub(super) reach_error: Option<&'static str>,
    /// The email field's message.
    pub(super) email_error: Option<&'static str>,
    /// `true` when any field failed: the title starts "Error: " and the summary shows.
    pub(super) failed: bool,
    /// The line at the top when no field failed.
    pub(super) line: Option<PageLine>,
    /// Whether the form shows (not after a line saying no code can come).
    pub(super) form: bool,
    /// The business the quote was shown for, carried by the form (PICK-008).
    pub(super) bound: String,
    pub(super) language: PageLanguage,
    pub(super) channel: Option<CodeChannel>,
    pub(super) call_offer: bool,
    pub(super) call_help: bool,
    pub(super) call_tapped: bool,
}

impl CodeView {
    pub(super) fn emailed(&self) -> bool {
        self.channel == Some(CodeChannel::Email)
    }
    pub(super) fn called(&self) -> bool {
        self.channel == Some(CodeChannel::Call)
    }
    /// PICK-029: "from our text" only when the code went by SMS; with no attempt
    /// (a failed or capped send, then Finish) the hint names no channel.
    pub(super) fn texted(&self) -> bool {
        self.channel == Some(CodeChannel::Sms)
    }
    pub(super) fn spanish(&self) -> bool {
        self.language == PageLanguage::Es
    }
    /// A11Y-004: the code field's message in parts, each with whether it is Spanish. An English
    /// message on a Spanish page names the new-code button in Spanish.
    pub(super) fn code_error_parts(&self) -> Vec<(&str, bool)> {
        let Some(message) = self.code_error.as_deref() else {
            return Vec::new();
        };
        if self.code_error_spanish {
            return vec![(message, true)];
        }
        let label = self.new_code_label();
        match message.split_once(label).filter(|_| self.spanish()) {
            Some((before, after)) => vec![(before, false), (label, true), (after, false)],
            None => vec![(message, false)],
        }
    }
    /// PICK-029, PICK-013: the "new code" button's words for the channel the code went by.
    pub(super) fn new_code_label(&self) -> &'static str {
        match (self.channel, self.spanish()) {
            (Some(CodeChannel::Email), true) => "Enviar otro código por correo",
            (Some(CodeChannel::Email), false) => "Send a new code by email",
            (Some(CodeChannel::Call), true) => "Llámenme con otro código",
            (Some(CodeChannel::Call), false) => "Call me with a new code",
            (_, true) => "Enviar otro código",
            (_, false) => "Send a new code",
        }
    }
    pub(super) fn line_words(&self, line: &PageLine) -> &'static str {
        if *line == NOT_SENT && self.emailed() {
            return if self.spanish() {
                "No pudimos mandar el código por correo. Toque \"Enviar otro código por correo\" para intentarlo otra vez."
            } else {
                "We couldn't email the code. Press \"Send a new code by email\" to try again."
            };
        }
        if *line == COOLING_DOWN && self.emailed() {
            return if self.spanish() {
                "Ya van 5 códigos incorrectos. Espere 15 minutos y pida otro por correo."
            } else {
                "That's 5 wrong codes. Wait 15 minutes, then ask for a new code by email."
            };
        }
        if *line == COOLING_DOWN && self.called() {
            return if self.spanish() {
                "Ya van 5 códigos incorrectos, así que los códigos nuevos están en pausa por 15 minutos. Después, toque \"Llámenme con otro código\"."
            } else {
                "That code didn't match 5 times, so new codes are paused for 15 minutes. After that, press \"Call me with a new code\"."
            };
        }
        if self.spanish() { line.2 } else { line.1 }
    }

    /// The step on arrival from the final Pick: no check, no line yet.
    pub(super) fn arrival(request: i64, quote: usize, token: String, csrf: String) -> Self {
        let form = CodeForm {
            reviewed_package: None,
            csrf: String::new(),
            quote,
            code: String::new(),
            reach: String::new(),
            email: String::new(),
            send: String::new(),
            _backup: String::new(),
            _share: String::new(),
            business: String::new(),
        };
        Self::checked(request, token, csrf, form)
    }

    /// Only `line`, no form, in the request's language: nothing can be picked here now.
    pub(super) fn line_only(
        request: i64,
        quote: usize,
        (language, token): (PageLanguage, String),
        line: PageLine,
    ) -> Self {
        let mut view = Self::arrival(request, quote, token, String::new());
        view.language = language;
        view.line = Some(line);
        view.form = false;
        view
    }

    /// The step for `form` (PICK-013, PICK-018, A11Y-010 to A11Y-012, A11Y-015): on arrival no
    /// check; "Send a new code" clears only the code; "Finish my pick" checks every field.
    pub(super) fn checked(request: i64, token: String, csrf: String, form: CodeForm) -> Self {
        let mut view = Self {
            request,
            quote: form.quote,
            package: None,
            token,
            csrf,
            code: form.code,
            reach: form.reach,
            email: form.email,
            code_error: None,
            code_error_spanish: false,
            reach_error: None,
            email_error: None,
            failed: false,
            line: None,
            form: true,
            bound: form.business,
            language: PageLanguage::En,
            channel: None,
            call_offer: false,
            call_help: false,
            call_tapped: form.send == "call",
        };
        match form.send.as_str() {
            "new" | "call" => view.code.clear(),
            "pick" => {
                view.code_error = code_problem(&view.code).map(str::to_owned);
                view.reach_error = reach_problem(&view.reach);
                view.email_error = (view.reach == "email")
                    .then(|| email_problem(&view.email))
                    .flatten();
                view.failed = view.code_error.is_some()
                    || view.reach_error.is_some()
                    || view.email_error.is_some();
            }
            _ => {}
        }
        view
    }

    /// The code field failed with `message` after Verify's answer (A11Y-011).
    pub(super) fn code_failed(mut self, message: String) -> Self {
        self.code_error = Some(message.replace("Send a new code", self.new_code_label()));
        self.failed = true;
        self
    }
}

/// The code field's message for a code that is not six digits (PICK-014).
const MALFORMED_CODE: &str = "The code must be 6 numbers, like 123456.";

/// The code field's message, if any (PICK-014: spaces and dashes are allowed, as when pasted).
pub(super) fn code_problem(code: &str) -> Option<&'static str> {
    if code.trim().is_empty() {
        Some("Enter the 6-digit code.")
    } else if parse_code(code).is_none() {
        Some(MALFORMED_CODE)
    } else {
        None
    }
}

/// The contact choice's message, if any (PICK-018: a masked call or a shared email).
pub(super) fn reach_problem(reach: &str) -> Option<&'static str> {
    (!matches!(reach, "call" | "email")).then_some("Choose how the business should reach you.")
}

/// The email field's message when email was chosen: one `@`, a dotted domain, no spaces.
pub(super) fn email_problem(email: &str) -> Option<&'static str> {
    let email = email.trim();
    let shaped = email.len() <= 254
        && !email.contains(char::is_whitespace)
        && email.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty()
                && !domain.contains('@')
                && domain.split('.').all(|p| !p.is_empty())
                && domain.contains('.')
        });
    (!shaped).then_some("Enter your email address, like name@example.com.")
}

/// The code field's message for Verify's answer (PICK-013), `None` for a passed code.
fn check_message(check: CodeCheck) -> Option<String> {
    match check {
        CodeCheck::Accepted => None,
        CodeCheck::Wrong { left: 1 } => {
            Some("That code didn't match. You have 1 try left.".to_owned())
        }
        CodeCheck::Wrong { left } => Some(format!(
            "That code didn't match. You have {left} tries left."
        )),
        CodeCheck::Expired => {
            Some("That code has expired. Codes work for 10 minutes. Press \"Send a new code\" to get another one.".to_owned())
        }
        CodeCheck::CoolingDown(_) => Some(COOLING_DOWN.1.to_owned()),
        CodeCheck::Malformed => Some(MALFORMED_CODE.to_owned()),
        CodeCheck::NoCode => {
            Some("We haven't sent a code for this pick yet. Press \"Send a new code\" to get one.".to_owned())
        }
    }
}

/// PICK-013: an empty code names the channel the code went by, email or call.
fn empty_code_line(view: &mut CodeView) {
    if !view.code.trim().is_empty() {
        return;
    }
    let line = match (view.channel, view.spanish()) {
        (Some(CodeChannel::Email), true) => "Ingrese el código de 6 dígitos del correo.",
        (Some(CodeChannel::Email), false) => "Enter the 6-digit code from our email.",
        (Some(CodeChannel::Call), true) => "Ingrese el código de 6 dígitos que escuchó.",
        (Some(CodeChannel::Call), false) => "Enter the 6-digit code you heard.",
        _ => return,
    };
    view.code_error = Some(line.to_owned());
    view.code_error_spanish = view.spanish();
}

/// Resolve the current quote before checking its package or sending a code.
async fn code_target<V>(
    flow: &PickFlow<V>,
    raw: &str,
    form: &CodeForm,
) -> Result<(Uuid, i64, Bound, Vec<Numbered>), Box<Response>> {
    let quote = form.quote;
    match pickable(flow, raw, form).await {
        Ok(Pickable::Open {
            job,
            request,
            bound,
            quotes,
            ..
        }) => Ok((job, request, bound, quotes)),
        Ok(Pickable::Confirmed { job, request }) if flow.keys.is_some() => {
            let link = (code_language(flow, job).await, raw.to_owned());
            Err(Box::new(render(CodeView::line_only(
                request, quote, link, CONFIRMED,
            ))))
        }
        Ok(_) => Err(Box::new(back(raw, quote))),
        Err(status) => Err(Box::new(status.into_response())),
    }
}

/// `POST /q/{token}/code`: the code-and-contact step for a quote that can still be picked
/// (PICK-013, PICK-018); a bad link is a bare 404, a quote that can't be picked goes back to its
/// card. Without keys it sends and stores nothing and says so; with them "Send a new
/// code" sends one and "Finish my pick" checks the fields, then the code, then stores the pick.
pub(super) async fn code_step<V>(
    State(flow): State<PickFlow<V>>,
    Path(raw): Path<String>,
    ClientIp(ip): ClientIp,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<CodeForm>,
) -> Response
where
    V: VerifyAdapter + Send + Sync,
{
    let csrf = csrf_token(&jar).unwrap_or_default();
    let quote = form.quote;
    let (job, request, bound, quotes) = match code_target(&flow, &raw, &form).await {
        Ok(target) => target,
        Err(response) => return *response,
    };
    let (send, reviewed) = (form.send.clone(), form.reviewed_package.clone());
    let mut view = CodeView::checked(request, raw, csrf, form);
    let finishing = send == "pick" && !view.failed && flow.keys.is_some();
    let given = match package::code_package(
        &flow,
        (job, quote, &quotes),
        (&jar, &view.token),
        reviewed.as_deref(),
        finishing,
    )
    .await
    {
        Ok(tier) => tier,
        Err(no) => return no.answer(&view.token, quote),
    };
    view.package = given.as_ref().map(Package::from);
    view.bound = bound.business.to_string();
    view.language = code_language(&flow, job).await;
    let Some(keys) = flow.keys.clone() else {
        if !view.failed {
            view.line = Some(NOT_OPEN);
        }
        return render(view);
    };
    if send == "pick" {
        if view.failed {
            view = worded(&flow, job, view).await;
        }
        empty_code_line(&mut view);
    }
    let tiered = given.is_some();
    match send.as_str() {
        "new" | "call" => started(&flow, (&keys, ip), (job, bound, tiered), view).await,
        "pick" if !view.failed => finish(&flow, (&keys, ip), (job, bound, given), view).await,
        _ => render(view),
    }
}

/// PICK-029: `view`, about to show its form again, in the words of the last code's channel. Copy
/// only, so a failed read (logged) falls to the words that name no channel, and a Finish
/// that shows no form never reads it.
pub(super) async fn worded<V>(flow: &PickFlow<V>, job: Uuid, mut view: CodeView) -> CodeView {
    view.channel = latest_channel(flow, job).await.unwrap_or(None);
    view
}

/// PICK-029: use stored attempt channel only for copy; picks independently checks the binding.
async fn latest_channel<V>(
    flow: &PickFlow<V>,
    job: Uuid,
) -> Result<Option<CodeChannel>, StatusCode> {
    let mut db = flow.pool.acquire().await.map_err(|_| failed("pool"))?;
    let Some(owner) = job_homeowner(&mut db, job)
        .await
        .map_err(|_| failed("homeowner"))?
    else {
        return Ok(None);
    };
    page_code_channel(&mut db, (job, owner.contact))
        .await
        .map_err(|_| failed("code channel"))
}

/// CON-026: the language of this request's code page, English when the read fails.
pub(super) async fn code_language<V>(flow: &PickFlow<V>, job: Uuid) -> PageLanguage {
    let Ok(mut db) = flow.pool.acquire().await else {
        return PageLanguage::En;
    };
    job_language(&mut db, job)
        .await
        .map_or(PageLanguage::En, PageLanguage::of)
}

// --- Storing the pick ---------------------------------------------------------------------------
// One transaction stores the pick, the backup, the share tick, the contact choice and the accepted
// terms. An email goes into the homeowner's vault record only. A wrong code stores nothing.

/// "Finish my pick" with every field shaped: past the per-IP try limit ([`try_admitted`]; refused,
/// the daily-cap line and no Verify call), checks the code against her vaulted phone, then
/// stores the pick, her contact choice and the terms acceptance in one transaction (PICK-013,
/// PICK-016, PICK-018, TERMS-016).
async fn finish<V>(
    flow: &PickFlow<V>,
    (keys, ip): (&PickCodeKeys<V>, IpAddr),
    (job, bound, tier): (Uuid, Bound, Option<ChosenTier>),
    mut view: CodeView,
) -> Response
where
    V: VerifyAdapter + Send + Sync,
{
    match try_admitted(flow, ip).await {
        Ok(true) => {}
        Ok(false) => {
            view.line = Some(CAPPED);
            return render(worded(flow, job, view).await);
        }
        Err(status) => return status.into_response(),
    }
    let Ok(mut db) = flow.pool.acquire().await else {
        return failed("pool").into_response();
    };
    let owner = match job_homeowner(&mut db, job).await {
        Ok(Some(owner)) => owner,
        Ok(None) => {
            return render(CodeView::line_only(
                view.request,
                view.quote,
                (view.language, view.token),
                CANT_TEXT,
            ));
        }
        Err(_) => return failed("homeowner").into_response(),
    };
    drop(db);
    let now = flow.clock.now();
    let ids = (job, owner.contact);
    let check = check_page_code(&flow.pool, &keys.code_keys(), ids, &view.code, now).await;
    match check.map(check_message) {
        Ok(None) => {}
        Ok(Some(message)) => {
            return render(worded(flow, job, view).await.code_failed(message));
        }
        Err(_) => return failed("check").into_response(),
    }
    let (request, quote, language) = (view.request, view.quote, view.language);
    let asked = Asked {
        browser: browser(&view.csrf),
        email: (view.reach == "email").then(|| SecretString::from(view.email.trim().to_owned())),
    };
    match store(flow, keys, (job, bound, tier.as_ref()), (owner, &asked)).await {
        Ok(Stored::Done) => done(flow, job, (request, quote), view.token).await,
        Ok(Stored::Taken) => {
            let link = (language, view.token);
            render(CodeView::line_only(request, quote, link, TAKEN))
        }
        Ok(Stored::Again) => again(&view.token, quote),
        Err(status) => status.into_response(),
    }
}
