//! Checks a homeowner's photo, makes a clean copy, seals it and serves it by a short-lived link.
//!
//! [`clean`] is the only way in. It reads the type from the bytes, never the name, refuses a
//! picture too big to decode safely, and writes the pixels out as a new JPEG, so location and other
//! hidden data are gone. Only a [`CleanPhoto`] is ever stored, shown or put on a card. A photo is
//! sealed for its own job and ID. [`open_link`] honors a link for [`LINK_TTL_SECS`] only.
//! [`rotate_photos`] moves photos to a new key and deletes the old copy only after the new one is
//! saved.
//!
//! Requirements: PRIV-013, PRIV-014, PRIV-023, PRIV-024, PRIV-025, PRIV-028.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::time::Duration;

use aes_gcm::aead::{Aead, Generate, KeyInit, Nonce, Payload};
use aes_gcm::{Aes256Gcm, Key};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{IdempotencyKey, StorageAdapter, StorageDelete};
use laftly_core::api::{IdSecret, LinkKind, LinkSalt, LinkToken, NewTask, enqueue, link_token};
use laftly_ops::api::{Actor, AuditEntry, Change, audit};
use secrecy::{ExposeSecret, SecretString};
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::types::uuid::Builder;
use sqlx::{Connection, PgConnection};
use tokio::sync::Semaphore;

use crate::models::PhotoError;
use crate::photo_generation::{self, PhotoAdmission};
use crate::purge::{PHOTO_DELETE_KIND, queue_object_delete};
use crate::vault::in_transaction;

/// The largest upload accepted, in bytes; the photo route's body limit is this too (PRIV-013).
pub const MAX_PHOTO_BYTES: usize = 15 * 1024 * 1024;
/// The longest side a photo may have, in pixels (PRIV-025).
pub const MAX_SIDE: u32 = 8_000;
/// The most pixels a photo may have: 40 megapixels (PRIV-025).
pub const MAX_PIXELS: u64 = 40_000_000;
/// The most memory one decode's pixel buffers may take: 256 MiB (PRIV-025). It is checked from the
/// header before any pixel is decoded, against the decoded frame plus the rotated copy (when the
/// orientation needs one) or the RGB8 copy for the encoder, whichever is larger ([`peak_bytes`]).
/// The decoders' own scratch memory, bounded by the same `image::Limits`, and the output JPEG are
/// not counted.
pub const MAX_ALLOC: u64 = 256 * 1024 * 1024;
/// How many decodes run at once; with [`MAX_ALLOC`] it caps decode pixel buffers at 512 MiB
/// (PRIV-025).
pub const DECODE_PERMITS: usize = 2;
/// How long the wait for a decode permit plus the decode and re-encode may take before the upload is
/// refused as [`PhotoError::Busy`] (PRIV-025).
pub const DECODE_TIMEOUT: Duration = Duration::from_secs(20);
/// How long a photo link works after it is issued, in seconds (PRIV-014).
pub const LINK_TTL_SECS: i64 = 600;

const JPEG_QUALITY: u8 = 85;
const VERSION_LEN: usize = 2;
const NONCE_LEN: usize = 12;
const HEIC_BRANDS: [&[u8; 4]; 8] = [
    b"heic", b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1",
];

pub(crate) static DECODES: Semaphore = Semaphore::const_new(DECODE_PERMITS);

/// A photo type the app decodes, as read from the file's first bytes (PRIV-013).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoKind {
    /// Starts `FF D8 FF`.
    Jpeg,
    /// Starts with the 8-byte PNG signature.
    Png,
    /// A RIFF file of form `WEBP`; an animated one keeps its first frame only.
    WebP,
}

impl PhotoKind {
    fn format(self) -> ImageFormat {
        match self {
            Self::Jpeg => ImageFormat::Jpeg,
            Self::Png => ImageFormat::Png,
            Self::WebP => ImageFormat::WebP,
        }
    }
}

/// A photo after [`clean`]: a fresh JPEG with no metadata and nothing after its end marker. The
/// field is private and only [`clean`] or [`open_link`] makes one; `Debug` shows the length only
/// (PRIV-014, PRIV-016).
#[derive(Clone, PartialEq, Eq)]
pub struct CleanPhoto(Vec<u8>);

impl std::fmt::Debug for CleanPhoto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CleanPhoto({} bytes)", self.0.len())
    }
}

impl CleanPhoto {
    /// The JPEG bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The JPEG bytes themselves, for an answer that sends them on with no second copy.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

/// The kind of an upload from its bytes, after the size check: a HEIC file is
/// [`PhotoError::Heic`] and is never decoded; anything else unknown is
/// [`PhotoError::NotAPhoto`], whatever its name says (PRIV-013, PRIV-025).
///
/// # Errors
///
/// [`PhotoError::TooLarge`], [`PhotoError::Heic`] or [`PhotoError::NotAPhoto`].
pub fn sniff(bytes: &[u8]) -> Result<PhotoKind, PhotoError> {
    if bytes.len() > MAX_PHOTO_BYTES {
        return Err(PhotoError::TooLarge);
    }
    let head = |range: std::ops::Range<usize>| bytes.get(range).unwrap_or_default();
    if head(0..3) == [0xFF, 0xD8, 0xFF] {
        Ok(PhotoKind::Jpeg)
    } else if head(0..8) == b"\x89PNG\r\n\x1a\n" {
        Ok(PhotoKind::Png)
    } else if head(0..4) == b"RIFF" && head(8..12) == b"WEBP" {
        Ok(PhotoKind::WebP)
    } else if is_heif(bytes) {
        Err(PhotoError::Heic)
    } else {
        Err(PhotoError::NotAPhoto)
    }
}

/// Whether `bytes` start with an ISO-BMFF `ftyp` box naming a HEIC/HEIF brand as its major brand
/// or any compatible brand, read up to the box's declared size (PRIV-025).
fn is_heif(bytes: &[u8]) -> bool {
    if bytes.get(4..8) != Some(b"ftyp".as_slice()) {
        return false;
    }
    let declared = bytes
        .get(0..4)
        .and_then(|b| <[u8; 4]>::try_from(b).ok())
        .map_or(0, u32::from_be_bytes);
    let end = usize::try_from(declared)
        .ok()
        .filter(|&n| n >= 16)
        .unwrap_or(bytes.len())
        .min(bytes.len());
    let major = bytes.get(8..12).and_then(|b| <&[u8; 4]>::try_from(b).ok());
    let (compatible, _) = bytes.get(16..end).unwrap_or_default().as_chunks::<4>();
    major
        .into_iter()
        .chain(compatible)
        .any(|brand| HEIC_BRANDS.contains(&brand))
}

/// Checks, decodes and re-encodes an upload off the runtime, at most [`DECODE_PERMITS`] at once;
/// the wait for a permit and the decode share [`DECODE_TIMEOUT`], so a stuck decode turns later
/// uploads away as busy instead of queueing them; the result is the only form any later step sees (PRIV-013,
/// PRIV-014, PRIV-025). The uploaded bytes are dropped here and never stored.
///
/// # Errors
///
/// [`sniff`]'s errors, then [`PhotoError::TooManyPixels`], [`PhotoError::Undecodable`] or
/// [`PhotoError::Busy`] when the permit wait and decode ran out of time.
pub async fn clean(upload: Vec<u8>) -> Result<CleanPhoto, PhotoError> {
    clean_within(upload, DECODE_TIMEOUT).await
}

/// [`clean`] with the decode time limit `within`, so a test can run out the clock.
pub(crate) async fn clean_within(
    upload: Vec<u8>,
    within: Duration,
) -> Result<CleanPhoto, PhotoError> {
    let kind = sniff(&upload)?;
    let gated = async move {
        let permit = DECODES.acquire().await.map_err(|_| PhotoError::Busy)?;
        tokio::task::spawn_blocking(move || {
            let _held = permit;
            reencode(&upload, kind)
        })
        .await
        .map_err(|_| PhotoError::Undecodable)?
    };
    tokio::time::timeout(within, gated)
        .await
        .map_err(|_| PhotoError::Busy)?
        .map(CleanPhoto)
}

/// The decode limits of PRIV-025.
fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_ALLOC);
    limits
}

/// Decodes the primary frame of `bytes` as `kind` under [`limits`], refusing more than
/// [`MAX_PIXELS`] or a [`peak_bytes`] over [`MAX_ALLOC`] from the header before any pixel is
/// allocated, applies the orientation, and writes the pixels as a new JPEG with no metadata
/// (PRIV-014, PRIV-025).
pub(crate) fn reencode(bytes: &[u8], kind: PhotoKind) -> Result<Vec<u8>, PhotoError> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), kind.format());
    reader.limits(limits());
    let mut decoder = reader.into_decoder().map_err(too_big_or_bad)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(PhotoError::TooManyPixels);
    }
    let orientation = decoder.orientation().map_err(|_| PhotoError::Undecodable)?;
    if peak_bytes(decoder.total_bytes(), width, height, orientation) > MAX_ALLOC {
        return Err(PhotoError::TooManyPixels);
    }
    let mut image = DynamicImage::from_decoder(decoder).map_err(too_big_or_bad)?;
    image.apply_orientation(orientation);
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .encode_image(&image.to_rgb8())
        .map_err(|_| PhotoError::Undecodable)?;
    Ok(out)
}

/// The most pixel-buffer memory [`reencode`] holds at once for a `width` by `height` frame of
/// `frame` decoded bytes: the frame plus a second frame-sized buffer while a quarter-turn
/// orientation is applied, or plus the RGB8 copy the encoder takes, whichever is larger (PRIV-025).
pub(crate) fn peak_bytes(frame: u64, width: u32, height: u32, orientation: Orientation) -> u64 {
    let rgb8 = (u64::from(width) * u64::from(height)).saturating_mul(3);
    let turned = match orientation {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => frame,
        _ => 0,
    };
    frame.saturating_add(turned.max(rgb8))
}

/// A decoder error as a photo error: a limit hit is [`PhotoError::TooManyPixels`].
fn too_big_or_bad(error: image::ImageError) -> PhotoError {
    match error {
        image::ImageError::Limits(_) => PhotoError::TooManyPixels,
        _ => PhotoError::Undecodable,
    }
}

/// The photo cipher: every version of `VAULT_KEY`, the highest active (PRIV-023). It has no
/// `Debug`, so no key can reach a log (PRIV-016).
pub struct PhotoSeal {
    keys: BTreeMap<u16, Aes256Gcm>,
}

impl PhotoSeal {
    /// Builds the cipher from `VAULT_KEY` (`<version>:<base64 of 32 bytes>`, comma-separated), the
    /// same value [`crate::api::Vault::new`] reads (PRIV-023). It does not repeat
    /// `Vault::new`'s key-separation checks, so build it only from the `VAULT_KEY` value a
    /// `Vault` has already accepted.
    ///
    /// # Errors
    ///
    /// [`PhotoError::Keys`], never naming the value.
    pub fn new(vault_key: &SecretString) -> Result<Self, PhotoError> {
        let mut keys = BTreeMap::new();
        for entry in vault_key.expose_secret().split(',').map(str::trim) {
            let (version, b64) = entry.split_once(':').ok_or(PhotoError::Keys)?;
            let version: u16 = version.parse().map_err(|_| PhotoError::Keys)?;
            let bytes =
                zeroize::Zeroizing::new(STANDARD.decode(b64).map_err(|_| PhotoError::Keys)?);
            let key = Key::<Aes256Gcm>::try_from(bytes.as_slice()).map_err(|_| PhotoError::Keys)?;
            if version == 0 || keys.insert(version, Aes256Gcm::new(&key)).is_some() {
                return Err(PhotoError::Keys);
            }
        }
        Ok(Self { keys })
    }

    /// The active (highest) key version (PRIV-024).
    fn active_version(&self) -> Result<u16, PhotoError> {
        self.keys
            .last_key_value()
            .map(|(version, _)| *version)
            .ok_or(PhotoError::Sealed)
    }

    /// Opens `sealed` for `photo` of `job` only when its header names `key_version`, the version its
    /// `privacy.photo` row records, so the row's version
    /// binds the object as the AAD does (PRIV-023).
    fn open_as_row(
        &self,
        (job, photo, key_version): (Uuid, Uuid, i32),
        sealed: &[u8],
    ) -> Result<Vec<u8>, PhotoError> {
        let head = sealed.get(..VERSION_LEN).ok_or(PhotoError::Sealed)?;
        if i32::from(u16::from_be_bytes([head[0], head[1]])) != key_version {
            return Err(PhotoError::Sealed);
        }
        self.open(job, photo, sealed)
    }

    /// Seals `photo` of `job` under the active key: key version, random nonce, ciphertext.
    pub(crate) fn seal(&self, job: Uuid, photo: Uuid, plain: &[u8]) -> Result<Vec<u8>, PhotoError> {
        let (version, cipher) = self.keys.last_key_value().ok_or(PhotoError::Sealed)?;
        let nonce = Nonce::<Aes256Gcm>::generate();
        let aad = associated_data(job, photo, *version);
        let sealed = cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: plain,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| PhotoError::Sealed)?;
        Ok([&version.to_be_bytes()[..], &nonce[..], &sealed].concat())
    }

    /// Opens a photo sealed for `photo` of `job`; any other job or photo ID fails (PRIV-023).
    pub(crate) fn open(
        &self,
        job: Uuid,
        photo: Uuid,
        sealed: &[u8],
    ) -> Result<Vec<u8>, PhotoError> {
        let (head, body) = sealed
            .split_at_checked(VERSION_LEN + NONCE_LEN)
            .ok_or(PhotoError::Sealed)?;
        let version = u16::from_be_bytes([head[0], head[1]]);
        let cipher = self.keys.get(&version).ok_or(PhotoError::Sealed)?;
        let nonce =
            Nonce::<Aes256Gcm>::try_from(&head[VERSION_LEN..]).map_err(|_| PhotoError::Sealed)?;
        let aad = associated_data(job, photo, version);
        cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: body,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| PhotoError::Sealed)
    }
}

/// The associated data binding a sealed photo to its job, photo ID and key version (PRIV-023).
fn associated_data(job: Uuid, photo: Uuid, version: u16) -> String {
    format!("privacy.photo|{job}|{photo}|v{version}")
}

/// Seals `photo` for `job` under a new random photo ID, writes it through `storage` as
/// `photos/<id>`, then records the job, key version and storage name in `privacy.photo` with an
/// audit row, and returns the ID. The bucket never holds a readable photo (PRIV-014, PRIV-023).
/// The object is written before the row, so a failed insert leaves an orphan `photos/<id>`
/// ciphertext with no `privacy.photo` row; the photo purge (PRIV-007) must sweep objects by
/// listing the bucket, not only by the table.
///
/// # Errors
///
/// [`PhotoError::Sealed`], [`PhotoError::Storage`] or [`PhotoError::Database`].
pub async fn store_photo<S: StorageAdapter>(
    db: &mut PgConnection,
    (seal, storage, id_secret): (&PhotoSeal, &S, &SecretString),
    job: Uuid,
    photo: &CleanPhoto,
    at: Timestamp,
) -> Result<Uuid, PhotoError> {
    let admitted = photo_generation::snapshot(db, job).await?;
    store_admitted(db, (seal, storage, id_secret), admitted, photo, at)
        .await?
        .ok_or(PhotoError::NotFound)
}

/// PRIV-009, PRIV-011: upload first, then check the deletion counter inside the insert
/// transaction. A stale result commits only the durable removal of its uploaded object.
pub(crate) async fn store_admitted<S: StorageAdapter>(
    db: &mut PgConnection,
    (seal, storage, id_secret): (&PhotoSeal, &S, &SecretString),
    admitted: PhotoAdmission,
    photo: &CleanPhoto,
    at: Timestamp,
) -> Result<Option<Uuid>, PhotoError> {
    let job = admitted.job;
    let random = LinkSalt::generate().map_err(|_| PhotoError::Sealed)?;
    let id = Builder::from_random_bytes(*random.as_bytes()).into_uuid();
    let sealed = seal.seal(job, id, photo.as_bytes())?;
    let version = u16::from_be_bytes([sealed[0], sealed[1]]);
    let name = format!("photos/{id}");
    let key = IdempotencyKey::derive(id_secret, "photo.put", &[&name]);
    storage
        .put_object(&key, &name, sealed)
        .await
        .map_err(|_| PhotoError::Storage)?;
    let mut tx = db.begin().await.map_err(db_err)?;
    if !photo_generation::current(&mut tx, admitted).await? {
        queue_object_delete(&mut tx, &name, "stale", at)
            .await
            .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        return Ok(None);
    }
    sqlx::query!(
        "INSERT INTO privacy.photo (id, job_id, key_version, storage_key, stored_at) \
         VALUES ($1, $2, $3, $4, $5)",
        id,
        job,
        i32::from(version),
        name,
        at.to_sqlx() as _,
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    record(&mut tx, id, "privacy.photo_stored").await?;
    tx.commit().await.map_err(db_err)?;
    Ok(Some(id))
}

/// Issues a link token for `photo`, live for [`LINK_TTL_SECS`] from `at`.
///
/// Only the token's SHA256 is stored, so the database alone never opens a photo. Put it in the
/// path with [`photo_path`], never in a query string (PRIV-014, PRIV-028).
/// Each call makes a new token; the older ones stay live until they expire.
///
/// # Errors
///
/// [`PhotoError::Sealed`] without a random source, [`PhotoError::NotFound`] for an unknown photo,
/// or [`PhotoError::Database`].
pub async fn issue_link(
    db: &mut PgConnection,
    secret: &IdSecret,
    photo: Uuid,
    at: Timestamp,
) -> Result<LinkToken, PhotoError> {
    let salt = LinkSalt::generate().map_err(|_| PhotoError::Sealed)?;
    let token = link_token(secret, LinkKind::Photo, photo, &salt);
    let expires = at
        .checked_add(SignedDuration::from_secs(LINK_TTL_SECS))
        .map_err(|_| PhotoError::Database)?;
    let hash = token.hash();
    let mut tx = db.begin().await.map_err(db_err)?;
    let added = sqlx::query!(
        "INSERT INTO privacy.photo_link (token_hash, photo_id, issued_at, expires_at) \
         SELECT $1, id, $3, $4 FROM privacy.photo WHERE id = $2",
        hash.as_slice(),
        photo,
        at.to_sqlx() as _,
        expires.to_sqlx() as _,
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    if added.rows_affected() == 0 {
        return Err(PhotoError::NotFound);
    }
    record(&mut tx, photo, "privacy.photo_link_issued").await?;
    tx.commit().await.map_err(db_err)?;
    Ok(token)
}

/// The app's photo route path for `token` (PRIV-028).
///
/// The token goes in the path and never in the query, because the log keeps a request's route
/// template and a query string is easily copied into other systems' logs.
#[must_use]
pub fn photo_path(token: &LinkToken) -> String {
    format!("/photos/{}", token.as_str())
}

/// Gives the photo that a live link opens at `now`.
///
/// An unknown or expired token is [`PhotoError::LinkDead`], which the route answers with 404.
/// Whoever holds a live link can open it; the link is not tied to one viewer.
///
/// The `privacy.photo_opened` audit row commits in a transaction of its own before the bytes are
/// returned, and a failed audit returns no bytes. So a connection that is already inside a
/// transaction is refused first: its caller could hold the photo and roll the audit row back
/// (PRIV-003, PRIV-014, PRIV-023, PRIV-028).
///
/// # Errors
///
/// [`PhotoError::InTransaction`], [`PhotoError::LinkDead`], [`PhotoError::Storage`],
/// [`PhotoError::Sealed`] or [`PhotoError::Database`].
pub async fn open_link<S: StorageAdapter>(
    db: &mut PgConnection,
    (seal, storage): (&PhotoSeal, &S),
    token: &LinkToken,
    now: Timestamp,
) -> Result<CleanPhoto, PhotoError> {
    if in_transaction(db).await.map_err(db_err)? {
        return Err(PhotoError::InTransaction);
    }
    let hash = token.hash();
    let row = sqlx::query!(
        "SELECT p.id, p.job_id, p.key_version, p.storage_key FROM privacy.photo_link l \
         JOIN privacy.photo p ON p.id = l.photo_id \
         WHERE l.token_hash = $1 AND l.expires_at > $2",
        hash.as_slice(),
        now.to_sqlx() as _,
    )
    .fetch_optional(&mut *db)
    .await
    .map_err(db_err)?
    .ok_or(PhotoError::LinkDead)?;
    let sealed = storage
        .read_object(&row.storage_key)
        .await
        .map_err(|_| PhotoError::Storage)?;
    let plain = seal.open_as_row((row.job_id, row.id, row.key_version), &sealed)?;
    let mut tx = db.begin().await.map_err(db_err)?;
    lock_live_link(
        &mut tx,
        token,
        (row.id, &row.storage_key, row.key_version),
        now,
    )
    .await?;
    record(&mut tx, row.id, "privacy.photo_opened").await?;
    tx.commit().await.map_err(db_err)?;
    Ok(CleanPhoto(plain))
}

/// [`open_link`]'s second look, after the photo was read from storage (PRIV-023). The link stays
/// open to whoever holds it; inside the audit's transaction its photo row, still the one read
/// before, is share-locked so a purge or delete waits for the audit's commit, and a photo purged,
/// deleted or moved to another key since the object read is [`PhotoError::LinkDead`], no bytes.
async fn lock_live_link(
    db: &mut PgConnection,
    token: &LinkToken,
    (id, storage_key, key_version): (Uuid, &str, i32),
    now: Timestamp,
) -> Result<(), PhotoError> {
    let hash = token.hash();
    sqlx::query!(
        "SELECT p.id, p.job_id, p.key_version, p.storage_key FROM privacy.photo_link l \
         JOIN privacy.photo p ON p.id = l.photo_id \
         WHERE l.token_hash = $1 AND l.expires_at > $2 FOR SHARE OF p",
        hash.as_slice(),
        now.to_sqlx() as _,
    )
    .fetch_optional(db)
    .await
    .map_err(db_err)?
    .filter(|row| row.id == id && row.storage_key == storage_key && row.key_version == key_version)
    .ok_or(PhotoError::LinkDead)?;
    Ok(())
}

/// The tries the queued object delete of a removed photo gets, as the purge's (PRIV-009).
const DELETE_ATTEMPTS: i32 = 10;

/// INT-044, CARD-013: the IDs of `job`'s stored photos, newest first, for the
/// homeowner's answer about the newest one she has not confirmed.
///
/// # Errors
///
/// [`PhotoError::Database`].
pub async fn job_photos(db: &mut PgConnection, job: Uuid) -> Result<Vec<Uuid>, PhotoError> {
    sqlx::query_scalar!(
        "SELECT id FROM privacy.photo WHERE job_id = $1 ORDER BY stored_at DESC, id",
        job
    )
    .fetch_all(db)
    .await
    .map_err(db_err)
}

/// INT-044, PRIV-009, PRIV-028: the homeowner's "Take it off". In one transaction
/// it deletes `photo` only while it is a photo of `job` (its `photo_link` rows cascade, so every
/// link is dead at once), writes one `privacy.photo_removed` audit row naming the photo ID only
/// and queues the [`PHOTO_DELETE_KIND`] task for the sealed object, as `purge_photos` does; the
/// object is deleted by that task after the commit and retried there (the orphan sweep covers
/// the rest), so a failure never leaves a row whose object is gone. `false`, changing
/// nothing, for an unknown photo or a photo of another job.
///
/// # Errors
///
/// [`PhotoError::Database`].
pub async fn delete_photo(
    db: &mut PgConnection,
    (job, photo): (Uuid, Uuid),
    at: Timestamp,
) -> Result<bool, PhotoError> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let name = sqlx::query_scalar!(
        "DELETE FROM privacy.photo WHERE id = $1 AND job_id = $2 RETURNING storage_key",
        photo,
        job
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_err)?;
    let Some(name) = name else {
        return Ok(false);
    };
    record(&mut tx, photo, "privacy.photo_removed").await?;
    let mut task = NewTask::new(PHOTO_DELETE_KIND, json!({ "name": name }), at);
    task.max_attempts = DELETE_ATTEMPTS;
    task.dedupe_key = Some(format!("{PHOTO_DELETE_KIND}:purged:{name}"));
    enqueue(&mut tx, &task).await.map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    Ok(true)
}

/// Re-seals up to `limit` photos whose `key_version` is below the active `VAULT_KEY` version and
/// returns how many rows moved; run it with `rotate_batch` until both return 0 before the old key
/// is dropped (PRIV-023, PRIV-024). Each photo is read, opened under its row's
/// version and AAD, sealed under the active version and AAD and written as a new `photos/<random>`
/// object; then one statement moves the row to that object and version only while it still holds
/// the version and object it was read with, with a `privacy.photo_resealed` audit row, and the old
/// object is deleted only after that commits. A row moved meanwhile is left alone and the new
/// object is an orphan; a crash at any step leaves a readable photo and at most one orphan, which
/// the orphan sweep removes. No plaintext is logged or kept, and no open audit is written:
/// nothing reaches a reader. A connection inside a transaction is refused first: the old object is
/// deleted after the move commits, so an outer rollback must never undo the move.
///
/// # Errors
///
/// [`PhotoError::InTransaction`], [`PhotoError::Storage`], [`PhotoError::Sealed`] or
/// [`PhotoError::Database`].
pub async fn rotate_photos<S: StorageDelete + Sync>(
    db: &mut PgConnection,
    keys: (&PhotoSeal, &S, &SecretString),
    limit: i64,
) -> Result<u64, PhotoError> {
    if in_transaction(db).await.map_err(db_err)? {
        return Err(PhotoError::InTransaction);
    }
    let active = keys.0.active_version()?;
    let rows = sqlx::query_as!(
        OldPhoto,
        "SELECT id, job_id, key_version, storage_key FROM privacy.photo \
         WHERE key_version < $1 ORDER BY id LIMIT $2",
        i32::from(active),
        limit,
    )
    .fetch_all(&mut *db)
    .await
    .map_err(db_err)?;
    let mut moved = 0;
    for row in &rows {
        if reseal_photo(db, keys, row).await? {
            moved += 1;
        }
    }
    Ok(moved)
}

/// A `privacy.photo` row as [`rotate_photos`] read it.
struct OldPhoto {
    id: Uuid,
    job_id: Uuid,
    key_version: i32,
    storage_key: String,
}

/// Re-seals one photo as a new object and moves its row if it still holds what was read; `false`
/// when it had moved meanwhile (PRIV-023, PRIV-024).
async fn reseal_photo<S: StorageDelete + Sync>(
    db: &mut PgConnection,
    (seal, storage, id_secret): (&PhotoSeal, &S, &SecretString),
    row: &OldPhoto,
) -> Result<bool, PhotoError> {
    let old = storage
        .read_object(&row.storage_key)
        .await
        .map_err(|_| PhotoError::Storage)?;
    let plain =
        zeroize::Zeroizing::new(seal.open_as_row((row.job_id, row.id, row.key_version), &old)?);
    let sealed = seal.seal(row.job_id, row.id, &plain)?;
    let version = i32::from(u16::from_be_bytes([sealed[0], sealed[1]]));
    let random = LinkSalt::generate().map_err(|_| PhotoError::Sealed)?;
    let name = format!(
        "photos/{}",
        Builder::from_random_bytes(*random.as_bytes()).into_uuid()
    );
    let key = IdempotencyKey::derive(id_secret, "photo.put", &[&name]);
    storage
        .put_object(&key, &name, sealed)
        .await
        .map_err(|_| PhotoError::Storage)?;
    let mut tx = db.begin().await.map_err(db_err)?;
    let updated = sqlx::query!(
        "UPDATE privacy.photo SET key_version = $1, storage_key = $2 \
         WHERE id = $3 AND key_version = $4 AND storage_key = $5",
        version,
        name,
        row.id,
        row.key_version,
        row.storage_key,
    )
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    if updated.rows_affected() == 0 {
        return Ok(false);
    }
    record(&mut tx, row.id, "privacy.photo_resealed").await?;
    tx.commit().await.map_err(db_err)?;
    let key = IdempotencyKey::derive(id_secret, "photo.delete", &[&row.storage_key]);
    storage
        .delete_object(&key, &row.storage_key)
        .await
        .map_err(|_| PhotoError::Storage)?;
    Ok(true)
}

/// The audit row for `action` on `photo`, by the system; it names the photo ID only (PRIV-028).
async fn record(
    db: &mut PgConnection,
    photo: Uuid,
    action: &'static str,
) -> Result<(), PhotoError> {
    let entry = AuditEntry {
        actor: Actor::System,
        action,
        subject_kind: "privacy.photo",
        subject_id: photo,
        change: Change::Action,
    };
    audit(db, &entry).await.map(|_| ()).map_err(db_err)
}

/// Any database or audit failure, carrying no message (PRIV-016).
fn db_err<E>(_: E) -> PhotoError {
    PhotoError::Database
}
