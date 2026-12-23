//! The worker's picture-text handlers and the source that fetches a texted photo.
//!
//! Requirements: INT-044, PRIV-014, SEC-041.

use std::io;
use std::sync::Arc;

use laftly_adapters::api::{LocalStorage, TwilioConfig, TwilioSms};
use laftly_core::api::{Clock, Registry};
use secrecy::SecretString;
use sqlx::types::Uuid;

use super::picture_media;
use super::startup_parts::vault_keys;

/// INT-044, SEC-041, PRIV-014 (T675, D-5337, D-5459): the production
/// `intake::api::PictureSource`: the photo storage, the seal from `VAULT_KEY` (as
/// `homeowner_portal::PhotoParts::new` builds it), the ID secret, T794's
/// `picture_media::TwilioPictureMedia` and the configured Twilio account SID, from which alone
/// each media URL is rebuilt.
struct ServerPictures {
    storage: Arc<LocalStorage>,
    seal: laftly_privacy::api::PhotoSeal,
    id_secret: SecretString,
    media: picture_media::TwilioPictureMedia,
    account: String,
}

impl ServerPictures {
    /// The Twilio media URL of `tail`, exactly `{message SID}/{media SID}` (D-5459); `None` for
    /// any other shape.
    fn url(&self, tail: &str) -> Option<String> {
        let (message, media) = tail.split_once('/')?;
        let sid = |s: &str| s.len() == 34 && s.bytes().all(|b| b.is_ascii_alphanumeric());
        (sid(message) && sid(media)).then(|| {
            format!(
                "https://api.twilio.com/2010-04-01/Accounts/{}/Messages/{message}/Media/{media}",
                self.account
            )
        })
    }
}

impl laftly_intake::api::PictureSource for ServerPictures {
    /// SEC-041, INT-044: prepare over the rebuilt URL, before the intake write lock.
    async fn fetch(
        &self,
        url: &str,
        min_side: u32,
    ) -> Result<Option<laftly_privacy::api::PreparedPicture>, laftly_privacy::api::PhotoError> {
        use laftly_privacy::api::{PreparedPicture, prepare_picture_text};
        let Some(url) = self.url(url) else {
            return Ok(Some(PreparedPicture::declined()));
        };
        prepare_picture_text(&self.media, &url, min_side)
            .await
            .map(Some)
    }

    /// INT-044, PRIV-014: store only under intake's revalidated request lock.
    async fn store(
        &self,
        db: &mut sqlx::PgConnection,
        job: Uuid,
        prepared: laftly_privacy::api::PreparedPicture,
        at: jiff::Timestamp,
    ) -> Result<laftly_privacy::api::PhotoTaken, laftly_privacy::api::PhotoError> {
        let keys = (&self.seal, &*self.storage, &self.id_secret);
        laftly_privacy::api::store_prepared_picture(db, keys, job, prepared, at).await
    }

    /// SEC-018, PRIV-014: normal provider cleanup after the outer commit.
    async fn delete(&self, job: Uuid, url: &str) -> laftly_privacy::api::MediaState {
        use laftly_privacy::api::{MediaState, delete_picture_text};
        let Some(url) = self.url(url) else {
            return MediaState::NothingToDelete;
        };
        delete_picture_text(&self.media, &self.id_secret, (job, &url)).await
    }

    /// INT-044, SEC-018: deletes the media at Twilio, keyed on its URL.
    async fn discard(&self, url: &str) -> bool {
        use laftly_privacy::api::PictureTextMedia;
        let Some(url) = self.url(url) else {
            return false;
        };
        let key = laftly_adapters::api::IdempotencyKey::derive(
            &self.id_secret,
            "picture_text.media_discard",
            &[&url],
        );
        self.media.delete_media(&key, &url).await.is_ok()
    }
}

/// INT-044 (T675, D-5251, D-5337): `intake.picture_text` and T783's `intake.picture_delete` over
/// [`ServerPictures`]; with no `VAULT_KEY` (dev and CI only) nothing is registered.
pub(super) fn register_picture_text(
    registry: &mut Registry,
    (twilio, sms): (&TwilioConfig, TwilioSms),
    (photos, id_secret, clock): (Arc<LocalStorage>, &SecretString, &Arc<dyn Clock>),
    pairs: Vec<(String, String)>,
) -> io::Result<()> {
    let Some(key) = vault_keys(pairs).0 else {
        return Ok(());
    };
    let seal = laftly_privacy::api::PhotoSeal::new(&key).map_err(io::Error::other)?;
    let source = ServerPictures {
        storage: photos,
        seal,
        id_secret: id_secret.clone(),
        media: picture_media::TwilioPictureMedia::new(sms),
        account: twilio.account_sid().to_owned(),
    };
    let secret = id_secret.clone();
    let keys = Arc::new(laftly_intake::api::PictureKeys { source, secret });
    let at = Arc::clone(clock);
    let deletes = Arc::clone(&keys);
    registry.register(laftly_intake::api::PICTURE_DELETE_KIND, move |_, task| {
        laftly_intake::api::run_picture_delete(Arc::clone(&deletes), task)
    });
    registry.register(laftly_intake::api::PICTURE_TEXT_KIND, move |pool, task| {
        laftly_intake::api::run_picture_text_at(pool, Arc::clone(&keys), task, at.now())
    });
    Ok(())
}
