//! Accepts files through homeowner photo links.
//! Requirements: CARD-013, INT-044, PRIV-014, PRIV-015, PRIV-023, PRIV-025, PRIV-028, PRIV-031, SEC-010, SEC-019, SEC-034, SEC-042, SEC-046, SEC-048.

use super::*;

/// The path of a photo's short-lived link: the token in the path only (PRIV-014, PRIV-028).
pub const PHOTO_LINK_ROUTE: &str = "/photos/{token}";
/// The room the upload's body limit leaves past `MAX_PHOTO_BYTES` for the form's own parts, so a
/// file just over the limit reaches `prepare_job_upload` and gets the page's error (PRIV-025).
pub(super) const FORM_SLACK: usize = 64 * 1024;
/// Where photos are stored: a local folder until real storage is built (see `docs/status.md`).
const STORAGE_BASE_URL: &str = "LAFTLY_STORAGE_BASE_URL";

/// The photo routes' keys (PRIV-014, PRIV-023): the seal under `VAULT_KEY`, the photo
/// storage and the `ID_SECRET` for storage keys and link tokens. No `Debug`: nothing prints.
pub struct PhotoParts {
    /// Seals each photo before it is stored.
    pub(super) seal: PhotoSeal,
    pub(super) storage: LocalStorage,
    pub(super) id_secret: SecretString,
    pub(super) link: IdSecret,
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

/// The answer to any photo post once her card was shown: a 409 linking to her page; nothing
/// changed, since a shown card keeps its photo IDs (INT-044, CARD-013).
fn card_out() -> Response {
    let line = format!(
        "Your request is past the photo step, so its photos can't change now. <a \
         href=\"{HOMEOWNER_HOME_ROUTE}\">Go back to your page</a>."
    );
    let words = ("Photos closed", "Photos can't change now");
    note(StatusCode::CONFLICT, words, &line)
}

/// The job whose number is `number` when a request of the signed-in homeowner opened it
/// (`photo_job_is_hers`); the signed-out answer with no session, else [`not_found`] (SEC-019,
/// SEC-046).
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

/// The upload page of request `number` in `screen`, as `status` (INT-044, PRIV-015, A11Y-027).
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
pub(super) async fn photos_page(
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
/// the photo her preview showed (`photo_id`) and the uploaded file; `over` when the file
/// ran past the body limit.
#[derive(Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PhotoPost {
    #[serde(default)]
    pub(super) csrf: String,
    #[serde(default)]
    pub(super) answer: String,
    #[serde(default)]
    pub(super) photo_id: String,
    #[serde(skip)]
    pub(super) photo: Option<Vec<u8>>,
    #[serde(skip)]
    pub(super) over: bool,
}

impl CsrfField for PhotoPost {
    fn csrf(&self) -> &str {
        &self.csrf
    }
}

/// The parts `photo_upload.html`'s multipart form posts (SEC-010).
const UPLOAD_PARTS: [&str; 2] = ["csrf", "photo"];

/// The fields of a multipart upload, and whether every part was one the served form posts, each
/// once (SEC-010). A file past the body limit is `over`, never kept; an unknown or
/// repeated part is read past, never kept, so the caller still checks the CSRF token first.
pub(super) async fn upload_fields(mut parts: Multipart) -> (PhotoPost, bool) {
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

/// The post with its CSRF token checked before anything else.
///
/// A form-encoded body goes through `CsrfForm`; a multipart body's token is checked the same way,
/// and a wrong one is refused by `CsrfForm` itself over the same request with an empty token, so
/// either refusal is the one 403 and one `csrf_rejected` event naming the route template. Only
/// after a right token, a multipart post with an unknown or repeated part is a bare 400 (SEC-010,
/// SEC-042, SEC-048).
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

/// Recheck the session and request after decoding (INT-044, PRIV-014, PRIV-025).
pub(super) async fn taken(
    state: &Portal,
    jar: &CookieJar,
    (job, file): (Uuid, Vec<u8>),
) -> Result<UploadScreen, Box<Response>> {
    let Some(photos) = state.photos.as_deref() else {
        return Err(Box::new(failed("photo keys")));
    };
    let prepared = prepare_job_upload(&state.pool, job, file, DEFAULT_MIN_SHORT_SIDE)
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

/// Release the checkout before decoding. An answer acts only on its named waiting photo under her
/// lock. Invalid answers yield no screen (INT-044, CARD-013).
pub(super) async fn acted(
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
pub(super) async fn photos_post(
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
    tx.commit()
        .await
        .map_err(|_| Box::new(failed("photo upload")))?;
    let PhotoTaken::Stored(photo) = taken else {
        return Ok(upload_screen(taken, String::new));
    };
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
pub(super) async fn photo(State(state): State<Portal>, Path(token): Path<String>) -> Response {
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
pub(super) fn lookup_failed<E: std::fmt::Display>(error: E) {
    tracing::warn!(%error, "homeowner sign-in lookup failed");
}

/// SEC-046: her session's proof and own contact, else the signed-out answer.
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

/// PRIV-031: her "Download my data" file; without hooks it still reads her non-vault
/// records, from her session's own contact, and skips only the vault conversation-email item.
pub(super) async fn download_answer(
    state: &Portal,
    jar: &CookieJar,
) -> Result<Response, Box<Response>> {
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
