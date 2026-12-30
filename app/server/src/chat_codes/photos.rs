//! Validates chat photo uploads and prepares the page response.
//! Requirements: AI-002, AI-003, AI-020, INT-027, INT-038, PRIV-001, PRIV-025, PRIV-026, SEC-014, SEC-034, SEC-040, SEC-042, SEC-048, TXT-031.

use super::*;

/// PRIV-025: the actual photo API used by the guarded page routes.
pub(super) struct ChatPhotoStore {
    pub(super) seal: PhotoSeal,
    pub(super) storage: LocalStorage,
    pub(super) secret: SecretString,
}

impl PageUpload for ChatPhotoStore {
    async fn take(
        &self,
        db: &mut PgConnection,
        job: Uuid,
        bytes: Vec<u8>,
        now: Timestamp,
    ) -> Result<PhotoTaken, IntakeError> {
        take_upload(
            db,
            (&self.seal, &self.storage, &self.secret),
            (job, bytes),
            DEFAULT_MIN_SHORT_SIDE,
            now,
        )
        .await
        .map_err(|error| match error {
            PhotoError::Database => IntakeError::Database,
            _ => IntakeError::Photo,
        })
    }
}

/// The real page-dispatch chat handlers and, apart, its real upload
/// handler over a prepared verified session, for a test fixture's own router to mount at
/// `site::api::REQUEST_PATH` and `site::api::REQUEST_PHOTOS` and wrap in [`photo_guard`].
/// No Verify provider is installed; the production mount is in `site::api::chat_routes`.
pub fn photo_fixture_parts(
    pool: PgPool,
    intake: IntakeSettings,
    vault: Vault,
    secret: SecretString,
    (seal, storage): (PhotoSeal, LocalStorage),
) -> (MethodRouter, MethodRouter) {
    let photos = ChatPhotoStore {
        seal,
        storage,
        secret: secret.clone(),
    };
    let keys = ChatParts {
        code: None,
        vault: Some(vault),
        secret,
        photos: Some(photos),
        texting: (None, None),
        clock: Arc::new(SystemClock),
        ai: None,
        environment: Environment::Dev,
    };
    chat_photo_fixture(pool, intake, scrubbed, keys)
}

/// The chat's request guard, for production and fixtures. Only a `POST` to
/// `site::api::REQUEST_PHOTOS` is read as multipart, under its own cap
/// (`MAX_PHOTO_BYTES + FORM_LIMIT`); every other chat `POST` keeps `FORM_LIMIT` and its URL-encoded
/// token. Both have their CSRF field checked, inside the cross-site refusal (SEC-042, PRIV-025).
pub fn photo_guard(chat: Router, pool: PgPool) -> Router {
    let security = WebSecurity::new(pool.clone(), Arc::new(SystemClock));
    chat.layer(from_fn_with_state(pool, check_token))
        .layer(from_fn(no_store))
        .layer(from_fn_with_state(security, refuse_cross_site))
}

/// Scrub the bound contact, sealing stated names in its vault memory; her answer to the open
/// name-and-address question is only `[removed]` from here on unless it states an age under 18,
/// which the INT-038 stop then reads (`hides_as_address`) (INT-027, AI-003, AI-020).
pub(super) async fn read_bound(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    raw: &SecretString,
) -> Result<ChatRead, ChatError> {
    let mut read = read_for(db, vault, contact, raw).await?;
    if hides_as_address(raw.expose_secret(), &read.words) && name_address_open(db, contact).await? {
        read.words = answer_words(&read.words, true).to_owned();
    }
    Ok(read)
}

/// `raw` read for vault `contact` as the SMS path's `read` does, in its own transaction: her vault
/// name and stated names removed, a newly stated name sealed. A vault database or audit error is
/// [`ChatError::Vault`] (nothing kept); any other vault error falls back to the empty-context
/// scrub, whose turn stops before intake (AI-003, AI-020, PRIV-026).
async fn read_for(
    db: &mut PgConnection,
    vault: &Vault,
    contact: Uuid,
    raw: &SecretString,
) -> Result<ChatRead, ChatError> {
    let words = InboundWords {
        emergency: &[],
        opt_out: &[],
        help: &[],
        start: &[],
    };
    let mut tx = db.begin().await.map_err(db_failure())?;
    match read_inbound_for(&mut tx, vault, contact, raw.expose_secret(), &words).await {
        Ok(read) => {
            tx.commit().await.map_err(db_failure())?;
            let words = read.text.as_str().to_owned();
            Ok(ChatRead { words, go_on: true })
        }
        Err(VaultError::Database | VaultError::Audit) => Err(ChatError::Vault),
        Err(_) => Ok(plain(raw, false)),
    }
}

/// `raw` with the empty-context scrub ([`scrubbed`]), the turn going on when `go_on`.
pub(super) fn plain(raw: &SecretString, go_on: bool) -> ChatRead {
    let words = scrubbed(raw.expose_secret());
    ChatRead { words, go_on }
}

/// TXT-031: for a LIST message after the code, the public names of every
/// business that quoted a job of her open request, as the text route reads them; else none.
pub(super) async fn list_names(
    db: &mut PgConnection,
    key: &SecretString,
    words: &str,
) -> Result<Vec<(Uuid, String)>, ChatError> {
    if list_ask(words).is_none() {
        return Ok(Vec::new());
    }
    let Some(contact) = chat_contact(db, key).await? else {
        return Ok(Vec::new());
    };
    let jobs = open_request_jobs(db, contact).await?.unwrap_or_default();
    let mut quoted: Vec<Uuid> = Vec::new();
    for job in jobs {
        let prices = quoted_prices(db, job)
            .await
            .map_err(|_| IntakeError::Database)?;
        quoted.extend(prices.iter().map(|p| p.business));
    }
    quoted.sort_unstable();
    quoted.dedup();
    let names = public_names(db, &quoted).await;
    Ok(names.map_err(|_| IntakeError::Database)?)
}

/// `raw` with names, numbers, emails, links and street numbers removed (no vault name: the chat
/// before its code, or with no keys; after it [`ChatParts`] reads with her vault name) (AI-002,
/// PRIV-001).
#[must_use]
pub fn scrubbed(raw: &str) -> String {
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    scrub(raw, &known, &mut NameMemory::default())
        .as_str()
        .to_owned()
}

/// The chat's code-step keys from `settings` and `pairs`: the vault, the Verify
/// client and `LAFTLY_ID_SECRET`; `None` where the vault is not configured (dev and `Ci`), as
/// [`crate::pick_code_keys`] does.
///
/// # Errors
///
/// A missing or bad key, named, never a value.
pub fn chat_keys<I>(settings: &Settings, pairs: I) -> io::Result<Option<ChatParts>>
where
    I: IntoIterator<Item = (String, String)>,
{
    let pairs: Vec<(String, String)> = pairs.into_iter().collect();
    let Some(vault) = crate::vault_from(settings, pairs.clone())? else {
        return Ok(None);
    };
    let secret = pairs
        .iter()
        .find(|(k, v)| k == "LAFTLY_ID_SECRET" && !v.trim().is_empty())
        .map(|(_, v)| SecretString::from(v.trim().to_owned()))
        .ok_or_else(|| io::Error::other("missing LAFTLY_ID_SECRET"))?;
    IdSecret::new(1, secret.clone()).map_err(io::Error::other)?;
    let photos = chat_photo_store(settings, &pairs, &secret)?;
    let twilio = TwilioConfig::from_settings(settings, pairs).map_err(io::Error::other)?;
    let (_, _, verify) = twilio_clients(&twilio).map_err(io::Error::other)?;
    let code = ChatCodes {
        verify,
        secret: secret.clone(),
        texting: (None, None),
    };
    Ok(Some(ChatParts {
        code: Some(code),
        vault: Some(vault),
        secret,
        photos,
        texting: (None, None),
        clock: Arc::new(SystemClock),
        ai: None,
        environment: Environment::Dev,
    }))
}

/// PRIV-025: the chat's photo store from the `VAULT_KEY` and `LAFTLY_STORAGE_BASE_URL`
/// the homeowner page's [`crate::homeowner_portal::photo_parts`] also reads; `None`, so the
/// mounted upload fails closed, when either is absent.
fn chat_photo_store(
    settings: &Settings,
    pairs: &[(String, String)],
    secret: &SecretString,
) -> io::Result<Option<ChatPhotoStore>> {
    let value = |name: &str| {
        pairs
            .iter()
            .find(|(k, v)| k == name && !v.trim().is_empty())
            .map(|(_, v)| v.trim().to_owned())
    };
    let (Some(key), Some(base)) = (value("VAULT_KEY"), value(STORAGE_BASE_URL)) else {
        return Ok(None);
    };
    laftly_core::api::check_base_url(settings.environment(), STORAGE_BASE_URL, &base)
        .map_err(io::Error::other)?;
    let storage = LocalStorage::new(&base)
        .map_err(|_| io::Error::other("invalid LAFTLY_STORAGE_BASE_URL"))?;
    let seal = PhotoSeal::new(&SecretString::from(key)).map_err(io::Error::other)?;
    Ok(Some(ChatPhotoStore {
        seal,
        storage,
        secret: secret.clone(),
    }))
}

/// The storage base URL key, as [`crate::homeowner_portal::photo_parts`] names it.
pub(super) const STORAGE_BASE_URL: &str = "LAFTLY_STORAGE_BASE_URL";

/// `chat` behind the token check, `no-store` and the cross-site refusal (outermost), recording
/// refusals over `pool`. The mounted photo route uses the bounded multipart branch of
/// [`photo_guard`] (SEC-042, SEC-048, SEC-034).
pub fn guard(chat: Router, pool: PgPool) -> Router {
    photo_guard(chat, pool)
}

/// A `POST` whose `csrf` field is not the cookie's token is a 403 with one `csrf_rejected` event;
/// every request passes on with a pre-session cookie and its token, and a passing `POST` with its
/// client IP as `site::api::ChatClientIp` (SEC-014, SEC-040), unless that IP is unspecified (no
/// peer and no edge header), so such posts share no bucket. Not only a token peek: on the mounted
/// `/request/photos` it reads the whole multipart body (up to `PHOTO_FORM_LIMIT`, about 15 MiB) and
/// hands it to [`check_photo_token`], whose [`photo_fields`] closed list the TD-SEC-05 scan does
/// not see (SEC-042, SEC-048).
pub(super) async fn check_token(
    State(pool): State<PgPool>,
    request: Request,
    next: Next,
) -> Response {
    let jar = CookieJar::from_headers(request.headers());
    let mut request = request;
    if request.method() == Method::POST {
        let ip = security_event_client(&request);
        let photo = request.uri().path() == REQUEST_PHOTOS;
        let limit = if photo { PHOTO_FORM_LIMIT } else { FORM_LIMIT };
        let (parts, body) = request.into_parts();
        let bytes = match whole_body(&parts, body, limit).await {
            Ok(bytes) => bytes,
            Err(status) => return status.into_response(),
        };
        if photo {
            let request = Request::from_parts(parts, Body::from(bytes));
            return check_photo_token(pool, jar, request, next, ip).await;
        }
        if !csrf_matches(&jar, &posted_csrf(bytes.clone()).await) {
            return refuse(&pool, ip, &parts.headers, REQUEST_PATH).await;
        }
        request = Request::from_parts(parts, Body::from(bytes));
        if !ip.is_unspecified() {
            request.extensions_mut().insert(ChatClientIp(ip));
        }
    }
    with_token(jar, request, next).await
}

/// Route-specific cap; ordinary chat POSTs still use FORM_LIMIT (SEC-042, PRIV-025).
pub(super) const PHOTO_FORM_LIMIT: usize = MAX_PHOTO_BYTES + FORM_LIMIT;
