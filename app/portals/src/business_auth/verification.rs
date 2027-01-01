//! Renders code challenges and schedules sign-in replies.
//! Requirements: BIZ-040, BIZ-049, BIZ-051, SEC-004, SEC-014, SEC-025, SEC-026.

use super::*;

/// The code step (A11Y-013: one paste-friendly one-time-code field; A11Y-030, A11Y-031).
#[derive(Template)]
#[template(
    ext = "html",
    source = r##"{% extends "base.html" %}
{% block title %}{% if failed %}Error: {% endif %}Enter your sign-in code{% endblock %}
{% block main %}<h1>Enter your sign-in code</h1>
{% if failed %}<div id="error-summary" role="alert" tabindex="-1" autofocus>
<h2>Check the code</h2>
<p><a href="#code">That code didn't work. Enter the 6-digit code we just sent you.</a></p>
</div>
{% endif %}<p>We haven't seen this phone or computer before, so we need a code to check it's you.</p>
<form method="post" action="/b/sign-in/{{ token }}" novalidate>
<input type="hidden" name="csrf" value="{{ csrf }}">
<p><label for="code">Sign-in code</label></p>
<p id="code-hint">{% if phone %}We texted a 6-digit code to your phone.{% else %}We emailed a 6-digit code to the same inbox your sign-in link went to.{% endif %}</p>
{% if failed %}<p id="code-error">Error: That code didn't work. Enter the 6-digit code we just sent you.</p>
{% endif %}<p><input type="text" id="code" name="code" autocomplete="one-time-code" inputmode="numeric" spellcheck="false" aria-describedby="code-hint{% if failed %} code-error{% endif %}"{% if failed %} aria-invalid="true"{% endif %}></p>
<p><button type="submit" id="code-button">Sign in</button></p>
</form>
<p>If the code doesn't come, <a href="/b/sign-in">get a new sign-in link</a>.</p>
{% endblock %}"##
)]
struct CodeView<'a> {
    pub(super) token: &'a str,
    pub(super) phone: bool,
    pub(super) failed: bool,
    pub(super) csrf: String,
}

pub(super) fn code_page(jar: CookieJar, token: &str, phone: bool, failed: bool) -> Response {
    let Ok(jar) = ensure_pre_session(jar) else {
        return failure("pre-session");
    };
    let csrf = csrf_token(&jar).unwrap_or_default();
    let view = CodeView {
        token,
        phone,
        failed,
        csrf,
    };
    match view.render() {
        Ok(html) => (jar, Html(html)).into_response(),
        Err(_) => failure("code template failed"),
    }
}

/// In one transaction: uses `token` under its business's lock ([`use_link_of_staying`]), checks
/// its member is on the team, starts the 30-day session, names its business and, if `remember`,
/// stores the known device. `None` (nothing changed) when a check fails; else the cookies and
/// whether the member owns a business with no saved capability row (BIZ-049).
pub(super) async fn start(
    pool: &PgPool,
    jar: CookieJar,
    token: &str,
    now: Timestamp,
    remember: bool,
) -> Result<Option<(CookieJar, bool)>, PortalsError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(database_failure(PortalsError::Database))?;
    let Some((member, business)) = use_link_of_staying(&mut tx, token, now).await? else {
        return Ok(None);
    };
    let team = members(&mut tx, business)
        .await
        .map_err(|_| PortalsError::Database)?;
    let Some(signed) = team.iter().find(|m| m.id == member) else {
        return Ok(None);
    };
    let unset = signed.owner
        && !capabilities(&mut tx, &[business])
            .await
            .map_err(|_| PortalsError::Database)?
            .contains_key(&business);
    let login = (Realm::Business, member);
    let jar = start_session(&mut tx, jar, login, BUSINESS_SESSION_LIFE, now).await?;
    let session = current_session(&mut tx, &jar, now)
        .await?
        .ok_or(PortalsError::Database)?;
    models::insert_business_session(&mut tx, session.id(), business).await?;
    let jar = if remember {
        remember_device(&mut tx, jar, (member, business), now).await?
    } else {
        jar
    };
    tx.commit()
        .await
        .map_err(database_failure(PortalsError::Database))?;
    Ok(Some((jar, unset)))
}

/// The `(link, member, business)` of an unused, unexpired link; reads only, locks nothing.
pub(super) async fn link_candidate(
    db: &mut PgConnection,
    token: &str,
    now: Timestamp,
) -> Result<Option<(Uuid, Uuid, Uuid)>, PortalsError> {
    let row = sqlx::query!(
        "SELECT id, member_id, business_id FROM portals.login_link \
         WHERE token_sha256 = $1 AND used_at IS NULL AND expires_at > $2",
        digest(token),
        now.to_sqlx(),
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(PortalsError::Database))?;
    Ok(row.map(|r| (r.id, r.member_id, r.business_id)))
}

/// BIZ-051, SEC-004: the final admission of [`start`]: share-locks the business of
/// `token`'s unused link before the link row (leaving's order), then uses the link; `None` when
/// there is no such link, its business left (a leave racing this waits or is waited on), or the
/// used row names another business.
async fn use_link_of_staying(
    tx: &mut PgConnection,
    token: &str,
    now: Timestamp,
) -> Result<Option<(Uuid, Uuid)>, PortalsError> {
    let Some((_, _, business)) = link_candidate(tx, token, now).await? else {
        return Ok(None);
    };
    let staying = lock_business_not_left(tx, business).await;
    if !staying.map_err(|_| PortalsError::Database)? {
        return Ok(None);
    }
    let used = models::use_link(tx, token, now).await?;
    Ok(used.filter(|&(_, of)| of == business))
}

/// BIZ-051, SEC-004: whether `business` has not left; a plain read.
pub(super) async fn staying(db: &mut PgConnection, business: Uuid) -> Result<bool, PortalsError> {
    business_not_left(db, business)
        .await
        .map_err(|_| PortalsError::Database)
}

/// BIZ-051, SEC-004, SEC-014: in one transaction, share-locks the business
/// (refused once it left; a leave racing this waits or is waited on) before `models::admit_link`'s
/// capped insert under the member's lock, so no new link row outlives a leave's commit.
pub(super) async fn admit_staying(
    db: &mut PgConnection,
    token: &str,
    ids: (Uuid, Uuid),
    window: (Timestamp, Timestamp, Timestamp),
    once: Option<Timestamp>,
) -> Result<bool, PortalsError> {
    let mut tx = sqlx::Connection::begin(&mut *db)
        .await
        .map_err(database_failure(PortalsError::Database))?;
    let open = lock_business_not_left(&mut tx, ids.1).await;
    if !open.map_err(|_| PortalsError::Database)?
        || !models::admit_link(&mut tx, token, ids, window, (LINKS_PER_LIFE, once)).await?
    {
        return Ok(false);
    }
    tx.commit()
        .await
        .map_err(database_failure(PortalsError::Database))?;
    Ok(true)
}

/// Stores and emails `to`'s sign-in link on the caller's connection. Only tests call this; routes
/// use [`send_sign_in_link_pooled`], which gives the connection back during delivery. Nothing is
/// sent when the mailbox is not a current member's, or past [`LINKS_PER_LIFE`] links. `M` must
/// deliver only to that mailbox's own address (SEC-004, SEC-025, SEC-026, BIZ-040).
///
/// # Errors
///
/// [`PortalsError::Database`] or [`PortalsError::BadLifetime`], or `M`'s send error.
pub async fn send_sign_in_link<M: SignInMail>(
    db: &mut PgConnection,
    mail: &M,
    to: SignInAddress,
    now: Timestamp,
) -> Result<(), PortalsError> {
    if let Some(link) = prepare_link(db, to, (now, None, None)).await? {
        mail.send_link(db, to, &link).await?;
    }
    Ok(())
}

impl<V: VerifyAdapter + Send + Sync + 'static> Codes for V {
    fn send<'a>(&'a self, key: &'a IdempotencyKey, to: &'a CodeTo) -> CodeFuture<'a, bool> {
        Box::pin(async move {
            self.send_code(key, to.address(), to.channel())
                .await
                .is_ok()
        })
    }

    fn check<'a>(&'a self, to: &'a CodeTo, code: &'a str) -> CodeFuture<'a, Option<bool>> {
        Box::pin(async move { self.check_code(to.address(), code).await.ok() })
    }
}

/// How long [`signin_request`] takes to reply whether or not the address is on file (SEC-004,
/// SEC-026): all sends start at once, and the reply waits at most this long for them.
pub(super) const REPLY_WINDOW: std::time::Duration = std::time::Duration::from_millis(300);

/// The longest a link-only test's reply waits for its emails; no served state uses it.
pub(super) const TEST_EMAIL_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// Sends one link off the request; a failed or slow send never changes the reply.
pub(super) async fn deliver_link<M: SignInMail>(
    pool: PgPool,
    mail: Arc<M>,
    to: SignInAddress,
    timing: LinkTiming,
) {
    if send_one(&pool, mail.as_ref(), to, timing).await.is_err() {
        tracing::warn!("sign-in link was not sent");
    }
}

/// Waits for the deliveries until the reply window, counted from `started`, ends; any still running
/// keep going in the background, and the reply is never sent before the window ends (SEC-004,
/// SEC-026). `longest` is [`REPLY_WINDOW`] itself except in link-only tests.
pub(super) async fn wait_for_reply(
    started: tokio::time::Instant,
    deliveries: Vec<tokio::task::JoinHandle<()>>,
    longest: std::time::Duration,
) {
    let drain = async {
        for delivery in deliveries {
            let _ = delivery.await;
        }
    };
    let _ = tokio::time::timeout_at(started + longest, drain).await;
    tokio::time::sleep_until(started + REPLY_WINDOW).await;
}
