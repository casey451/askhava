//! The homeowner's page for adding a photo to a request.
//!
//! A plain file field that works without JavaScript. The server strips the photo's hidden data and
//! re-encodes it, and shows it as it will appear on the card before it is sent.
//! Never break: the preview's form carries that photo's ID, so "Send this photo" always means the
//! one that was seen. A file that can't be read comes back with the form and the reason.
//! `server::homeowner_portal` serves it.
//! Requirements: INT-044, PRIV-015, PRIV-025, A11Y-027, A11Y-030, CARD-013, SEC-034.

use askama::Template;
use laftly_intake::api::{LEAVE_OUT_LINE, MAX_PHOTO_ASKS, NO_PHOTO_LINE};
use laftly_privacy::api::PhotoTaken;
use sqlx::types::Uuid;

/// The page's path in the homeowner portal; `{job}` is the request number.
pub const PHOTO_UPLOAD_ROUTE: &str = "/h/requests/{job}/photos";
/// The error for a file that did not decode or is too small (INT-044).
pub const REASK_ERROR: &str = "We couldn't open that photo, or it's too small to see. Choose another photo, or skip it. No photo is fine too.";
/// The PRIV-025 error for a HEIC file.
pub const HEIC_ERROR: &str =
    "We can't open that kind of photo. Choose a JPEG or PNG photo. WebP works too.";
/// The error for a file over the byte limit (PRIV-025).
pub const TOO_BIG_ERROR: &str = "That photo is too big. Choose a photo under 15 MB.";
/// The error for a file over the pixel limits: 8,000 pixels a side, 40 megapixels (PRIV-025).
pub const TOO_MANY_PIXELS_ERROR: &str = "That photo has too many pixels. Choose a smaller photo with at most 8,000 pixels on each side and at most 40 megapixels in total.";

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadScreen {
    /// The form, with the error of a refused upload.
    Ask(Option<&'static str>),
    /// One stored photo through its `/photos/<token>` link, and its ID, before the homeowner
    /// confirms it. The answer names this ID, so it can't mean another photo (INT-044, CARD-013).
    Preview(String, Uuid),
}

/// INT-044, PRIV-025, CARD-013: the screen after an upload; `link` makes the preview of a stored
/// photo (from `privacy::api::issue_link` and `photo_path`), which keeps the photo's ID.
#[must_use]
pub fn upload_screen(taken: PhotoTaken, link: impl FnOnce() -> String) -> UploadScreen {
    match taken {
        PhotoTaken::Stored(photo) => UploadScreen::Preview(link(), photo),
        PhotoTaken::ReAsk => UploadScreen::Ask(Some(REASK_ERROR)),
        PhotoTaken::Heic => UploadScreen::Ask(Some(HEIC_ERROR)),
        PhotoTaken::Refused => UploadScreen::Ask(Some(TOO_BIG_ERROR)),
        PhotoTaken::TooManyPixels => UploadScreen::Ask(Some(TOO_MANY_PIXELS_ERROR)),
    }
}

#[derive(Template)]
#[template(path = "photo_upload.html")]
struct UploadView<'a> {
    job_number: &'a str,
    asks: &'a [String],
    no_photo: &'static str,
    leave_out: &'static str,
    error: Option<&'static str>,
    preview: Option<&'a str>,
    photo_id: String,
    csrf: &'a str,
}

/// INT-044, PRIV-015, A11Y-027: the upload page for request `job_number`, with the set's first
/// [`MAX_PHOTO_ASKS`] photo asks, in `screen`.
///
/// # Errors
/// The template's render error.
pub fn photo_upload_page(
    job_number: &str,
    asks: &[String],
    screen: &UploadScreen,
    csrf: &str,
) -> Result<String, askama::Error> {
    let (error, preview, photo_id) = match screen {
        UploadScreen::Ask(error) => (*error, None, String::new()),
        UploadScreen::Preview(link, photo) => (None, Some(link.as_str()), photo.to_string()),
    };
    UploadView {
        job_number,
        asks: &asks[..asks.len().min(MAX_PHOTO_ASKS)],
        no_photo: NO_PHOTO_LINE,
        leave_out: LEAVE_OUT_LINE,
        error,
        preview,
        photo_id,
        csrf,
    }
    .render()
}
