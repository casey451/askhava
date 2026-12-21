//! Photos into storage from a picture text or the upload page, and the concept image (INT-044,
//! INT-046, SEC-041, PRIV-014, PRIV-025; D-432, D-433, D-491, D-492).
//!
//! [`prepare_upload`] and [`take_upload`] share the same checks: [`clean`] checks the format and size,
//! strips metadata and re-encodes on Ask Hava's own server (no outside AI); a file that will not
//! decode, or whose shorter side is under the setting (default [`DEFAULT_MIN_SHORT_SIDE`]), is
//! [`Taken::ReAsk`]; a HEIC file is [`Taken::Heic`] (the PRIV-025 reply); only then is it sealed
//! and stored. [`take_picture_text`] first fetches the media through a [`PictureTextMedia`] whose
//! fetch is [`fetch_twilio_media`] (SEC-041: Twilio's hosts only, re-checked redirects, public
//! addresses, size cap, timeout), then takes it like an upload and deletes it at the texting
//! provider. [`make_concept`] asks a [`ConceptImageAdapter`] for one concept image from the written
//! [`ProjectFile`] only (its type holds scrubbed words, never a photo), while the "Concept images"
//! switch is on, for the first image and at most [`CONCEPT_CHANGES`] change rounds; the image is
//! cleaned and stored like a photo and carries [`CONCEPT_LABEL`].

use std::future::Future;
use std::io::Cursor;

use askhava_adapters::api::{
    AdapterError, FetchError, FetchPolicy, IdempotencyKey, StorageAdapter, fetch_untrusted,
};
use image::{ImageFormat, ImageReader};
use jiff::Timestamp;
use secrecy::SecretString;
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

use crate::models::PhotoError;
use crate::photos::{CleanPhoto, PhotoSeal, clean, store_photo};
use crate::scrub::ScrubbedText;

/// The shorter side, in pixels, under which a photo gets the one re-ask; a setting (INT-044).
pub const DEFAULT_MIN_SHORT_SIDE: u32 = 320;
/// The label on and beside every concept image (INT-046).
pub const CONCEPT_LABEL: &str = "AI-generated, not exact, may not be feasible";
/// The change rounds a concept image allows after the first one (INT-046).
pub const CONCEPT_CHANGES: u8 = 3;
/// The longest project file sent for a concept image, in characters (INT-045).
pub const MAX_PROJECT_FILE: usize = 600;

/// The keys a stored photo needs: the seal, the storage adapter and the ID secret for keys.
pub type PhotoKeys<'a, S> = (&'a PhotoSeal, &'a S, &'a SecretString);

/// What became of one photo (INT-044, PRIV-025).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// Checked, stripped, re-encoded and stored under this photo ID.
    Stored(Uuid),
    /// It did not decode or its shorter side is under the setting: one re-ask.
    ReAsk,
    /// A HEIC file: the plain reply asking for a JPEG or PNG (PRIV-025).
    Heic,
    /// Over the byte limit, or the fetch was refused (SEC-041): left off, no re-ask.
    Refused,
    /// Over the pixel limits (side, pixel count or decode memory, PRIV-025): left off, no re-ask.
    TooManyPixels,
}

/// A picture text after [`take_picture_text`]: the photo and the provider's copy of the media.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureText {
    /// What became of the photo.
    pub taken: Taken,
    /// What became of the media at the texting provider.
    pub media: MediaState,
}

/// The provider's copy of a picture text's media after [`take_picture_text`] (INT-044, D-491).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaState {
    /// The fetch was refused before any request (a bad URL, a non-Twilio host, a private address
    /// or a redirect off the rules, SEC-041): no delete is sent and none is to be retried.
    NothingToDelete,
    /// The media was deleted at the provider.
    Deleted,
    /// The media may still be at the provider (the Twilio host was reached or tried but the fetch
    /// or the delete failed): the caller retries the delete.
    DeletePending,
}

impl MediaState {
    /// After a failed fetch: pending only when the URL passed the SEC-041 checks and the host was
    /// tried; a refused URL leaves nothing to delete.
    fn after_failed_fetch(error: &FetchError) -> Self {
        match error {
            FetchError::TooLarge
            | FetchError::TimedOut
            | FetchError::Status(_)
            | FetchError::Failed => Self::DeletePending,
            FetchError::BadUrl
            | FetchError::HostNotAllowed
            | FetchError::AddressRefused
            | FetchError::TooManyRedirects => Self::NothingToDelete,
        }
    }
}

/// A picture text's media at the texting provider (INT-044, SEC-041, SEC-018, D-491).
pub trait PictureTextMedia {
    /// The media bytes at `url`; the live and stand-in fetch is [`fetch_twilio_media`].
    fn fetch_media(&self, url: &str) -> impl Future<Output = Result<Vec<u8>, FetchError>> + Send;
    /// Deletes the media at `url` at the provider, under `idempotency` (SEC-018).
    fn delete_media(
        &self,
        idempotency: &IdempotencyKey,
        url: &str,
    ) -> impl Future<Output = Result<(), AdapterError>> + Send;
}

/// SEC-041: the guarded fetch of a picture text's media from Twilio's hosts only.
///
/// # Errors
///
/// The [`FetchError`] naming the rule that stopped it.
pub async fn fetch_twilio_media(url: &str) -> Result<Vec<u8>, FetchError> {
    fetch_untrusted(&FetchPolicy::twilio_media(), url).await
}

/// The shorter side of a cleaned photo, read from its header only (INT-044).
#[must_use]
pub fn shorter_side(photo: &CleanPhoto) -> Option<u32> {
    ImageReader::with_format(Cursor::new(photo.as_bytes()), ImageFormat::Jpeg)
        .into_dimensions()
        .ok()
        .map(|(w, h)| w.min(h))
}

/// INT-044, PRIV-014, PRIV-025: checks an upload on the server and stores it for `job` when it
/// passes; `min_side` is the re-ask setting ([`DEFAULT_MIN_SHORT_SIDE`]).
///
/// # Errors
///
/// [`PhotoError::Busy`], [`PhotoError::Sealed`], [`PhotoError::Storage`] or
/// [`PhotoError::Database`].
pub async fn take_upload<S: StorageAdapter>(
    db: &mut PgConnection,
    keys: PhotoKeys<'_, S>,
    (job, upload): (Uuid, Vec<u8>),
    min_side: u32,
    at: Timestamp,
) -> Result<Taken, PhotoError> {
    match prepare_photo(upload, min_side).await? {
        Ok(photo) => store_photo(db, keys, job, &photo, at)
            .await
            .map(Taken::Stored),
        Err(taken) => Ok(taken),
    }
}

/// INT-044, PRIV-014, PRIV-025: one cleaning and classification path for both upload sources.
async fn prepare_photo(
    upload: Vec<u8>,
    min_side: u32,
) -> Result<Result<CleanPhoto, Taken>, PhotoError> {
    let photo = match clean(upload).await {
        Ok(photo) => photo,
        Err(PhotoError::Undecodable | PhotoError::NotAPhoto) => return Ok(Err(Taken::ReAsk)),
        Err(PhotoError::Heic) => return Ok(Err(Taken::Heic)),
        Err(PhotoError::TooLarge) => return Ok(Err(Taken::Refused)),
        Err(PhotoError::TooManyPixels) => return Ok(Err(Taken::TooManyPixels)),
        Err(other) => return Err(other),
    };
    if shorter_side(&photo).is_none_or(|side| side < min_side) {
        return Ok(Err(Taken::ReAsk));
    }
    Ok(Ok(photo))
}

/// INT-044, SEC-041, PRIV-014: a bounded, cleaned picture or its refusal, not yet stored.
/// Only privacy can construct the cleaned-photo variant; no raw carrier bytes escape.
pub struct PreparedPicture {
    photo: Result<CleanPhoto, Taken>,
    media: MediaState,
    fetched: bool,
}

impl PreparedPicture {
    /// SEC-041: a malformed carrier tail, with no network request or deletion.
    #[must_use]
    pub fn declined() -> Self {
        Self {
            photo: Err(Taken::Refused),
            media: MediaState::NothingToDelete,
            fetched: false,
        }
    }

    /// Whether the carrier was reached or tried, so its copy needs cleanup.
    #[must_use]
    pub fn needs_delete(&self) -> bool {
        self.media == MediaState::DeletePending
    }

    /// Whether a failed fetch is retryable, rather than a successfully fetched rejected image.
    #[must_use]
    pub fn retry_fetch(&self) -> bool {
        !self.fetched && self.needs_delete()
    }
}

/// INT-044, SEC-041, PRIV-014: fetch and clean without a database or storage handle.
///
/// # Errors
/// The non-classifiable errors of the photo cleaner.
pub async fn prepare_picture_text<M: PictureTextMedia>(
    media: &M,
    url: &str,
    min_side: u32,
) -> Result<PreparedPicture, PhotoError> {
    match media.fetch_media(url).await {
        Ok(bytes) => Ok(PreparedPicture {
            photo: prepare_photo(bytes, min_side).await?,
            media: MediaState::DeletePending,
            fetched: true,
        }),
        Err(error) => Ok(PreparedPicture {
            media: MediaState::after_failed_fetch(&error),
            ..PreparedPicture::declined()
        }),
    }
}

/// INT-044, PRIV-014, PRIV-025: clean a portal upload without borrowing a connection.
/// Use [`store_prepared_picture`] after the job and card have been checked again.
///
/// # Errors
/// [`PhotoError::Busy`] when the cleaner cannot finish in time.
pub async fn prepare_upload(upload: Vec<u8>, min_side: u32) -> Result<PreparedPicture, PhotoError> {
    Ok(PreparedPicture {
        photo: prepare_photo(upload, min_side).await?,
        media: MediaState::NothingToDelete,
        fetched: false,
    })
}

/// INT-044, PRIV-014: attach only after the caller has revalidated the request under its lock.
/// Does not delete carrier media; the caller commits its transaction before cleanup.
///
/// # Errors
/// The storage and database errors of [`store_photo`].
pub async fn store_prepared_picture<S: StorageAdapter>(
    db: &mut PgConnection,
    keys: PhotoKeys<'_, S>,
    job: Uuid,
    prepared: PreparedPicture,
    at: Timestamp,
) -> Result<Taken, PhotoError> {
    match prepared.photo {
        Ok(photo) => store_photo(db, keys, job, &photo, at)
            .await
            .map(Taken::Stored),
        Err(taken) => Ok(taken),
    }
}

/// INT-044, SEC-018, PRIV-014: the original idempotent deletion after a successful fetch and
/// durable attachment (or image rejection); no database transaction is needed.
pub async fn delete_picture_text<M: PictureTextMedia>(
    media: &M,
    secret: &SecretString,
    (job, url): (Uuid, &str),
) -> MediaState {
    let job_id = job.simple().to_string();
    let key = IdempotencyKey::derive(secret, "picture_text.media_delete", &[&job_id, url]);
    match media.delete_media(&key, url).await {
        Ok(()) => MediaState::Deleted,
        Err(_) => MediaState::DeletePending,
    }
}

/// INT-044, SEC-041, D-491: fetches a picture text's media at `url`, takes it as [`take_upload`]
/// does, then deletes it at the provider, so no copy stays there once it is stored or refused. A
/// refused fetch keeps nothing and deletes nothing ([`MediaState::NothingToDelete`]); a fetch
/// that reached or tried the Twilio host and failed, or a failed delete, is
/// [`MediaState::DeletePending`] for the caller's retry.
///
/// # Errors
///
/// [`take_upload`]'s errors; the media is then left for the caller's retry.
pub async fn take_picture_text<S: StorageAdapter, M: PictureTextMedia>(
    db: &mut PgConnection,
    keys: PhotoKeys<'_, S>,
    media: &M,
    (job, url): (Uuid, &str),
    (min_side, at): (u32, Timestamp),
) -> Result<PictureText, PhotoError> {
    let bytes = match media.fetch_media(url).await {
        Ok(bytes) => bytes,
        Err(error) => {
            let media = MediaState::after_failed_fetch(&error);
            let taken = Taken::Refused;
            return Ok(PictureText { taken, media });
        }
    };
    let taken = take_upload(db, keys, (job, bytes), min_side, at).await?;
    let media = delete_picture_text(media, keys.2, (job, url)).await;
    Ok(PictureText { taken, media })
}

/// The written project file a concept image is made from: size, layout, style and finishes in
/// scrubbed words only (INT-045, AI-004). It holds no photo and no contact detail; `Debug` shows
/// the length only (PRIV-016).
#[derive(Clone, PartialEq, Eq)]
pub struct ProjectFile(String);

impl std::fmt::Debug for ProjectFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ProjectFile({} chars)", self.0.chars().count())
    }
}

impl ProjectFile {
    /// The project file from her scrubbed words, cut to [`MAX_PROJECT_FILE`] characters; `None`
    /// when nothing is left (INT-045).
    #[must_use]
    pub fn from_scrubbed(words: &ScrubbedText) -> Option<Self> {
        let text: String = words
            .as_str()
            .trim()
            .chars()
            .take(MAX_PROJECT_FILE)
            .collect();
        (!text.is_empty()).then_some(Self(text))
    }

    /// The words.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The image maker behind the "Concept images" switch: the stand-in until the account checkpoint
/// chooses a provider (INT-046, D-492).
pub trait ConceptImageAdapter {
    /// Makes one image from `request` (the project file and the label) under `idempotency`.
    fn make_image(
        &self,
        idempotency: &IdempotencyKey,
        request: &serde_json::Value,
    ) -> impl Future<Output = Result<Vec<u8>, AdapterError>> + Send;
}

/// What [`make_concept`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Concept {
    /// The switch was off before generation or turned off before storage.
    Off,
    /// The change rounds were exhausted before generation or storage.
    RoundsUsed,
    /// Made and stored under this photo ID, labeled [`CONCEPT_LABEL`].
    Made(Uuid),
    /// Generation or cleaning failed, or a later round superseded the image.
    Failed,
}

/// INT-046, D-492: make a concept from the written project only. `current` reads
/// (change round, switch on) before generation and again just before storage. Zero
/// is the first image. A disabled or superseded round never stores its result.
///
/// # Errors
///
/// [`PhotoError::Sealed`], [`PhotoError::Storage`] or [`PhotoError::Database`].
pub async fn make_concept<S: StorageAdapter, A: ConceptImageAdapter>(
    pool: &PgPool,
    (keys, adapter): (PhotoKeys<'_, S>, &A),
    (job, current): (Uuid, impl Fn() -> (u8, bool)),
    project: &ProjectFile,
    at: Timestamp,
) -> Result<Concept, PhotoError> {
    let changes = match concept_round(current()) {
        Ok(round) => round,
        Err(skip) => return Ok(skip),
    };
    let Some(image) = prepare_concept(keys.2, adapter, (job, changes), project).await else {
        return Ok(Concept::Failed);
    };
    let mut db = pool.acquire().await.map_err(|_| PhotoError::Database)?;
    match concept_round(current()) {
        Err(skip) => Ok(skip),
        Ok(round) if round != changes => Ok(Concept::Failed),
        Ok(_) => store_photo(&mut db, keys, job, &image, at)
            .await
            .map(Concept::Made),
    }
}

fn concept_round((changes, switch_on): (u8, bool)) -> Result<u8, Concept> {
    if !switch_on {
        Err(Concept::Off)
    } else if changes > CONCEPT_CHANGES {
        Err(Concept::RoundsUsed)
    } else {
        Ok(changes)
    }
}

/// INT-046: generating and cleaning the labeled image need no database connection.
async fn prepare_concept(
    secret: &SecretString,
    adapter: &impl ConceptImageAdapter,
    (job, changes): (Uuid, u8),
    project: &ProjectFile,
) -> Option<CleanPhoto> {
    let request = json!({ "project_file": project.as_str(), "label": CONCEPT_LABEL });
    let ids = [job.simple().to_string(), changes.to_string()];
    let key = IdempotencyKey::derive(secret, "concept.image", &[&ids[0], &ids[1]]);
    let bytes = adapter.make_image(&key, &request).await.ok()?;
    clean(bytes).await.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn side_of(width: u32, height: u32) -> Option<u32> {
        let mut png = Vec::new();
        image::RgbImage::new(width, height)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .expect("png");
        shorter_side(&clean(png).await.expect("clean"))
    }

    /// TD-INT-27, D-491: a refused URL leaves nothing to delete; a Twilio host tried and failed
    /// leaves the media pending for the delete retry.
    #[test]
    fn td_int_27_a_failed_fetch_names_the_media_state() {
        let pending = [
            FetchError::TooLarge,
            FetchError::TimedOut,
            FetchError::Status(500),
            FetchError::Failed,
        ];
        for error in &pending {
            assert_eq!(
                MediaState::after_failed_fetch(error),
                MediaState::DeletePending
            );
        }
        let refused = [
            FetchError::BadUrl,
            FetchError::HostNotAllowed,
            FetchError::AddressRefused,
            FetchError::TooManyRedirects,
        ];
        for error in &refused {
            assert_eq!(
                MediaState::after_failed_fetch(error),
                MediaState::NothingToDelete
            );
        }
    }

    /// TD-INT-27, INT-044: the shorter side is read after the re-encode, so 319 and 320 differ.
    #[tokio::test]
    async fn td_int_27_the_shorter_side_is_read_from_the_clean_photo() {
        assert_eq!(side_of(400, 319).await, Some(319));
        assert_eq!(side_of(320, 500).await, Some(320));
        assert!(side_of(319, 400).await < Some(DEFAULT_MIN_SHORT_SIDE));
    }
}
