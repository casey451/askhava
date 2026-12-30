//! Handles sign-in links and verification on a new device.
//! Requirements: BIZ-040, BIZ-049, BIZ-051, PICK-024, SEC-004, SEC-009, SEC-010, SEC-014, SEC-018, SEC-020, SEC-025, SEC-026, SEC-048, TXT-038.

use super::*;

/// `GET` [`SIGNIN_ROUTE`] for the composition: a valid notice link's "Sign in" button (posting
/// the link to [`NOTICE_SEGMENT`]), the job page when its person is already signed in, else the
/// email form. Changes nothing (SEC-026, PICK-024).
pub async fn signin_page<M: SignInMail>(
    State(state): State<SignIn<M>>,
    RawQuery(raw): RawQuery,
    jar: CookieJar,
) -> Response {
    let q = NoticeQuery::from_raw(raw.as_deref());
    match open_notice(&state, &jar, &q).await {
        Ok(Opened::Notice(n)) => {
            let (p, j, e, t) = (n.person, n.job, n.expires, n.token.as_str());
            let action = format!("{NOTICE_SEGMENT}?p={p}&j={j}&e={e}&t={t}");
            page(jar, "open", ("", &action), false)
        }
        Ok(Opened::SignedIn(job)) => job_page(job),
        Ok(Opened::Plain) => signin_form(jar).await,
        Err(what) => failure(what),
    }
}

/// The notice button's `POST`: checks the link again and emails its person the one-time link
/// with the job next, at most [`LINKS_PER_LIFE`] as always; the "check your email" screen either
/// way. Signs no one in (SEC-004, PICK-024).
async fn notice_post<M: SignInMail>(
    state: &SignIn<M>,
    jar: CookieJar,
    q: &NoticeQuery,
) -> Response {
    let n = match open_notice(state, &jar, q).await {
        Ok(Opened::Notice(n)) => n,
        Ok(Opened::SignedIn(job)) => return job_page(job),
        Ok(Opened::Plain) => return page(jar, "form", ("", ""), false),
        Err(what) => return failure(what),
    };
    let Ok(mut db) = state.pool.acquire().await else {
        return failure("database");
    };
    let Ok(found) = businesses_of_mailbox(&mut db, n.person).await else {
        return failure("member lookup");
    };
    drop(db);
    let now = state.clock.now();
    for business in found {
        let to = SignInAddress {
            business,
            mailbox: n.person,
        };
        let timing = (now, Some(n.job), None);
        let sent = send_one(&state.pool, state.mail.as_ref(), to, timing).await;
        if sent.is_err() {
            tracing::warn!("sign-in link was not sent");
        }
    }
    page(jar, "sent", ("", ""), false)
}

/// The job number an emailed link carries as `?job=`, when it is one.
fn next_job(q: &NoticeQuery) -> Option<i64> {
    q.job.as_deref().and_then(job_number)
}

/// `token` with `?job=<n>` when there is a next job, for the link's and code's form actions.
fn with_next(token: &str, next: Option<i64>) -> String {
    next.map_or_else(|| token.to_owned(), |job| format!("{token}?job={job}"))
}

/// The sign-in form's fields; any other field name is axum's own 4xx (SEC-010).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressForm {
    #[serde(default)]
    pub(super) csrf: String,
    #[serde(default)]
    pub(super) email: String,
}

impl CsrfField for AddressForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// An address worth looking up: one `@` with text on both sides and no spaces.
fn plausible(email: &str) -> bool {
    email.split_once('@').is_some_and(|(user, host)| {
        !user.is_empty() && host.contains('.') && !host.contains('@') && !email.contains(' ')
    })
}

/// `POST` [`SIGNIN_ROUTE`]: emails a link to every member the address is on file for, then shows
/// the same "check your email" screen either way (SEC-004). Whatever the lookup and the sends do,
/// a failure included, the answer comes no sooner than [`REPLY_WINDOW`] after the request
/// ([`wait_for_reply`]; SEC-026).
pub async fn signin_request<M: SignInMail>(
    State(state): State<SignIn<M>>,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<AddressForm>,
) -> Response {
    let started = tokio::time::Instant::now();
    let email = form.email.trim();
    if !plausible(email) {
        return page(jar, "form", (email, ""), true);
    }
    let (deliveries, failed) = match email_links(&state, email).await {
        Ok(deliveries) => (deliveries, None),
        Err(what) => (Vec::new(), Some(what)),
    };
    wait_for_reply(started, deliveries, state.codes.longest_wait()).await;
    // Sends that outlast the window finish in the background and log a failure.
    // The reply is the same page either way (SEC-004, SEC-026).
    failed.map_or_else(|| page(jar, "sent", ("", ""), false), failure)
}

/// [`signin_request`]'s lookup for one plausible `email`, and its sends, started; the error names
/// what failed.
async fn email_links<M: SignInMail>(
    state: &SignIn<M>,
    email: &str,
) -> Result<Vec<tokio::task::JoinHandle<()>>, &'static str> {
    let mut db = state.pool.acquire().await.map_err(|_| "database")?;
    let now = state.clock.now();
    let found = state.mail.addresses(&mut db, email).await;
    let found = found.map_err(|_| "address lookup")?;
    drop(db);
    let send = |to| {
        let (pool, mail) = (state.pool.clone(), Arc::clone(&state.mail));
        tokio::spawn(deliver_link(pool, mail, to, (now, None, None)))
    };
    Ok(found.into_iter().map(send).collect())
}

/// When a link is made, its `?job=`, and the time after which an earlier one makes it needless.
pub(super) type LinkTiming = (Timestamp, Option<i64>, Option<Timestamp>);

/// Send the current member a link with an optional `?job=`. Commit the count
/// and insert under the member lock before email so concurrent requests respect
/// [`LINKS_PER_LIFE`] without holding a transaction during delivery (SEC-014).
pub(super) async fn send_one<M: SignInMail>(
    pool: &PgPool,
    mail: &M,
    to: SignInAddress,
    timing: LinkTiming,
) -> Result<(), PortalsError> {
    let mut db = pool
        .acquire()
        .await
        .map_err(database_failure(PortalsError::Database))?;
    if let Some(link) = prepare_link(&mut db, to, timing).await? {
        mail.send_link_pooled(pool, db, to, &link).await?;
    }
    Ok(())
}

/// BIZ-040: the activation path shares the sign-in form's pooled delivery. Nothing is sent when
/// the member got a link after `once`, so the code posted again sends no second.
///
/// # Errors
/// As [`send_sign_in_link`].
pub async fn send_sign_in_link_pooled<M: SignInMail>(
    pool: &PgPool,
    mail: &M,
    to: SignInAddress,
    (now, once): (Timestamp, Timestamp),
) -> Result<(), PortalsError> {
    send_one(pool, mail, to, (now, None, Some(once))).await
}

/// The body of [`send_one`] and [`send_sign_in_link`]: the member check, the capped insert under
/// the business's share lock (none for a business that left) and the member's lock, then
/// return the link with no lock held (SEC-004, SEC-014, BIZ-051).
pub(super) async fn prepare_link(
    db: &mut PgConnection,
    to: SignInAddress,
    (now, next, once): LinkTiming,
) -> Result<Option<SecretString>, PortalsError> {
    let team = members(db, to.business)
        .await
        .map_err(|_| PortalsError::Database)?;
    let Some(member) = team.into_iter().find(|m| m.mailbox == to.mailbox) else {
        return Ok(None);
    };
    let since = now
        .checked_sub(LINK_LIFE)
        .map_err(|_| PortalsError::BadLifetime)?;
    let expires = now
        .checked_add(LINK_LIFE)
        .map_err(|_| PortalsError::BadLifetime)?;
    let token = models::new_link_token()?;
    let ids = (member.id, to.business);
    if !admit_staying(db, &token, ids, (now, expires, since), once).await? {
        return Ok(None);
    }
    let path = with_next(&token, next);
    let link = SecretString::from(format!("{}/b/sign-in/{path}", site()));
    Ok(Some(link))
}

/// A link token's shape, 64 lower-case hex (SEC-025): sign-in and action links ask it.
pub(crate) fn well_formed(token: &str) -> bool {
    token.len() == 64
        && token
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `GET` [`SIGNIN_LINK_ROUTE`]: the "Sign in" button for a usable link, or the "ended" screen.
/// Uses nothing up (SEC-026); a `?job=` rides on to the button's form.
pub async fn signin_open<M: SignInMail>(
    State(state): State<SignIn<M>>,
    Path(token): Path<String>,
    RawQuery(raw): RawQuery,
    jar: CookieJar,
) -> Response {
    let q = NoticeQuery::from_raw(raw.as_deref());
    if !well_formed(&token) {
        return page(jar, "ended", ("", ""), false);
    }
    let Ok(mut db) = state.pool.acquire().await else {
        return failure("database");
    };
    match models::link_open(&mut db, &token, state.clock.now()).await {
        Ok(true) => page(jar, "open", ("", &with_next(&token, next_job(&q))), false),
        Ok(false) => page(jar, "ended", ("", ""), false),
        Err(_) => failure("link read"),
    }
}

/// The link button's fields: the code, empty until the new-device code step (SEC-004); any
/// other field name is axum's own 4xx (SEC-010).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeForm {
    #[serde(default)]
    pub(super) csrf: String,
    #[serde(default)]
    pub(super) code: String,
}

impl CsrfField for CodeForm {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// What the link's button does next (SEC-004).
enum Step {
    /// A used, expired or unknown link; the link's row ID when its tries are used up.
    Refused(Option<Uuid>),
    /// The code field; `phone` when the code went by text, `failed` after a wrong code.
    Code { phone: bool, failed: bool },
    /// Past a code-send limit: no code went (SEC-014).
    Limited,
    /// Sign in; `remember` marks the browser a known device.
    SignIn { remember: bool },
}

/// `POST` [`SIGNIN_LINK_ROUTE`]: uses the link and signs its member in for 30 days, after the
/// new-device code on a browser that is not a known device of that member when [`DeviceCodes`] is
/// set; a bad link or a wrong code is an `auth_failed` event (SEC-004, SEC-048, TXT-038). With a
/// `?job=` a finished sign-in is a 303 to that job page; [`NOTICE_SEGMENT`] is a notice link's
/// button, which only emails a link. Otherwise the done screen, with the link to the
/// capability step for an owner whose business has no saved capability row (BIZ-049).
pub async fn signin_post<M: SignInMail>(
    State(state): State<SignIn<M>>,
    Path(token): Path<String>,
    RawQuery(raw): RawQuery,
    ClientAddress(ip): ClientAddress,
    jar: CookieJar,
    CsrfForm(form): CsrfForm<CodeForm>,
) -> Response {
    let q = NoticeQuery::from_raw(raw.as_deref());
    if token == NOTICE_SEGMENT {
        return notice_post(&state, jar, &q).await;
    }
    let next = next_job(&q);
    let now = state.clock.now();
    let pool = &state.pool;
    let step = match (state.codes.device_codes(), well_formed(&token)) {
        (_, false) => Ok(Step::Refused(None)),
        (None, true) => Ok(Step::SignIn { remember: false }),
        (Some(codes), true) => {
            device_step(codes, pool, (&jar, &token), &form.code, (ip, now)).await
        }
    };
    let mut spent = None;
    let signed = match step {
        Ok(Step::SignIn { remember }) => start(pool, jar.clone(), &token, now, remember).await,
        Ok(Step::Refused(link)) => {
            spent = link.map(|link| (link, Reason::TriesUsedUp));
            Ok(None)
        }
        Ok(Step::Code { phone, failed }) => {
            return code_page(jar, &with_next(&token, next), phone, failed);
        }
        Ok(Step::Limited) => return limited_page(jar, &with_next(&token, next)),
        Err(what) => return failure(what),
    };
    match signed {
        Ok(Some((jar, unset))) => match next {
            Some(job) => (jar, job_page(job)).into_response(),
            None => done_page(jar, unset),
        },
        Ok(None) if auth_failed(pool, spent, now).await => page(jar, "ended", ("", ""), false),
        Ok(None) => failure("security event"),
        Err(_) => failure("sign-in"),
    }
}

/// The new-device step for an open link: a known device signs in; otherwise an empty `code`
/// sends the link's one Verify code ([`send_once`]) and a correct one signs in and is remembered;
/// past [`CODE_TRIES`] the link is refused (SEC-004, TXT-038).
/// Each database step takes a pooled connection and gives it back before Verify is called, so
/// a slow or hanging Verify holds no connection (PT-04). The error names what failed.
async fn device_step(
    codes: &DeviceCodes,
    pool: &PgPool,
    (jar, token): (&CookieJar, &str),
    code: &str,
    (ip, now): (IpAddr, Timestamp),
) -> Result<Step, &'static str> {
    let (link, member, to) = {
        let mut db = pool.acquire().await.map_err(|_| "database")?;
        let Some((link, member)) = open_link(&mut db, token, now)
            .await
            .map_err(|_| "link read")?
        else {
            return Ok(Step::Refused(None));
        };
        if known_device(&mut db, jar, member, now)
            .await
            .map_err(|_| "device read")?
        {
            return Ok(Step::SignIn { remember: false });
        }
        let to = codes.to.code_to(&mut db, member).await;
        (link, member, to.map_err(|_| "code address")?)
    };
    let phone = to.channel() == CodeChannel::Sms;
    let code = code.trim();
    if code.is_empty() {
        let went = send_once(codes, pool, (link, member, ip), &to, now).await?;
        return Ok(if went {
            Step::Code {
                phone,
                failed: false,
            }
        } else {
            Step::Limited
        });
    }
    Ok(
        match check_once(codes, pool, (link, &to), code, now).await? {
            None => Step::Refused(Some(link)),
            Some(true) => Step::SignIn { remember: true },
            Some(false) => Step::Code {
                phone,
                failed: true,
            },
        },
    )
}

/// Sends `link`'s one code. Twilio ignores the idempotency key (`app/adapters/CLAUDE.md`), so the
/// send is reserved first in `portals.code_send`, in one committed statement: a second or racing
/// press finds it reserved or sent and sends nothing. Verify is then called with no transaction
/// and no connection held, and the outcome recorded: a failed send can be pressed again, and a
/// reservation a crash left `pending` is retaken after [`SEND_STALE`] (SEC-004, SEC-018).
/// A reserved send is then counted by [`admit_signin_code_send`] for the address and the
/// member (SEC-014), so a press that finds the code sent counts nothing; past a limit nothing
/// is sent and the answer is `false`; a count that failed ends as a failed send does.
async fn send_once(
    codes: &DeviceCodes,
    pool: &PgPool,
    (link, member, ip): (Uuid, Uuid, IpAddr),
    to: &CodeTo,
    now: Timestamp,
) -> Result<bool, &'static str> {
    let stale = now.checked_sub(SEND_STALE).map_err(|_| "time")?;
    if !models::reserve_code_send(pool, link, (now, stale))
        .await
        .map_err(|_| "code record")?
    {
        return Ok(true);
    }
    let threshold = i32::try_from(VERIFY_DAILY_THRESHOLD).unwrap_or(i32::MAX);
    let admitted = admit_signin_code_send(pool, (ip, member), (now, threshold)).await;
    let due = matches!(admitted, Ok(Admission::Admitted));
    let key = IdempotencyKey::derive(&codes.key, "verify.signin_code", &[&link.to_string()]);
    let sent = due && codes.verify.send(&key, to).await;
    models::finish_code_send(pool, (link, now), sent)
        .await
        .map_err(|_| "code record")?;
    match (sent, admitted) {
        (true, _) => Ok(true),
        (false, Ok(Admission::Admitted)) => Err("code not sent"),
        (false, Ok(Admission::Refused(_))) => Ok(false),
        (false, Err(_)) => Err("code send limit"),
    }
}

/// Checks `code` for `link`. A link whose code was not sent reaches no Verify and uses no try: it
/// is an `auth_failed` event and `Some(false)` (PT-03). Otherwise the next of
/// [`CODE_TRIES`] numbered tries is reserved first (none left: the link is used up and `None`),
/// Verify is called with nothing held, and the try's outcome recorded; a wrong code or a failed
/// check is an `auth_failed` event naming the link, then `Some(false)` or the error. A try whose
/// outcome was never recorded still counts (SEC-004, SEC-020, SEC-048).
async fn check_once(
    codes: &DeviceCodes,
    pool: &PgPool,
    (link, to): (Uuid, &CodeTo),
    code: &str,
    now: Timestamp,
) -> Result<Option<bool>, &'static str> {
    if !models::code_sent(pool, link)
        .await
        .map_err(|_| "send read")?
    {
        return if auth_failed(pool, Some((link, Reason::NoCodeSent)), now).await {
            Ok(Some(false))
        } else {
            Err("security event")
        };
    }
    let reserved = models::reserve_try(pool, link, now, CODE_TRIES).await;
    let Some(try_no) = reserved.map_err(|_| "try record")? else {
        models::use_up_link(pool, link, now)
            .await
            .map_err(|_| "link use")?;
        return Ok(None);
    };
    let six = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
    let checked = if six {
        codes.verify.check(to, code).await
    } else {
        Some(false)
    };
    let outcome = match checked {
        Some(true) => "right",
        Some(false) => "wrong",
        None => "abandoned",
    };
    models::finish_try(pool, (link, try_no), outcome)
        .await
        .map_err(|_| "try record")?;
    if checked != Some(true) && !auth_failed(pool, Some((link, Reason::WrongCode)), now).await {
        return Err("security event");
    }
    checked.map(Some).ok_or("code check")
}

pub(super) fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// The `(link, member)` of an unused, unexpired link of a business that has not left, so no
/// code goes to a business that left (BIZ-051, C06); reads only (SEC-026).
async fn open_link(
    db: &mut PgConnection,
    token: &str,
    now: Timestamp,
) -> Result<Option<(Uuid, Uuid)>, PortalsError> {
    let Some((link, member, business)) = link_candidate(db, token, now).await? else {
        return Ok(None);
    };
    Ok(staying(db, business).await?.then_some((link, member)))
}

/// Whether the browser's [`DEVICE_COOKIE`] names a live known device of `member`: a
/// `login_link` row born used whose life is [`DEVICE_LIFE`], never a 15-minute link.
async fn known_device(
    db: &mut PgConnection,
    jar: &CookieJar,
    member: Uuid,
    now: Timestamp,
) -> Result<bool, sqlx::Error> {
    let Some(cookie) = jar.get(DEVICE_COOKIE) else {
        return Ok(false);
    };
    let known = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM portals.login_link WHERE token_sha256 = $1 \
         AND member_id = $2 AND used_at = created_at AND expires_at > $3 \
         AND expires_at - created_at > interval '1 day')",
        digest(cookie.value()),
        member,
        now.to_sqlx(),
    )
    .fetch_one(db)
    .await?;
    Ok(known.unwrap_or(false))
}

/// Stores a new known device of `member` and sets its `__Host-` cookie (SEC-009).
pub(super) async fn remember_device(
    db: &mut PgConnection,
    jar: CookieJar,
    (member, business): (Uuid, Uuid),
    now: Timestamp,
) -> Result<CookieJar, PortalsError> {
    let token = models::new_link_token()?;
    let expires = now
        .checked_add(DEVICE_LIFE)
        .map_err(|_| PortalsError::BadLifetime)?;
    sqlx::query!(
        "INSERT INTO portals.login_link \
         (token_sha256, member_id, business_id, created_at, expires_at, used_at) \
         VALUES ($1, $2, $3, $4, $5, $4)",
        digest(&token),
        member,
        business,
        now.to_sqlx(),
        expires.to_sqlx(),
    )
    .execute(db)
    .await
    .map_err(database_failure(PortalsError::Database))?;
    let age = DEVICE_LIFE.as_secs();
    let line =
        format!("{DEVICE_COOKIE}={token}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={age}");
    // The hex token and fixed attributes always parse; the one computed part is the device
    // life's Max-Age, so a refusal is reported as a bad lifetime.
    let cookie = Cookie::parse(line).map_err(|_| PortalsError::BadLifetime)?;
    Ok(jar.add(cookie))
}
