//! The words of every photo text, in English and draft Spanish.
//!
//! [`photo_body`] fills the texts sent to the phone, [`page_photo_body`] the web page's photo ask;
//! nothing here reads or sends.
//! Requirements: INT-044, INT-045, INT-046, PRIV-015, PRIV-025, TXT-039, WORD-008.

use laftly_catalog::api::photo_asks;
use laftly_core::api::brand;
use laftly_messaging::api::Language;
use laftly_quotes::api::LeftOff;

use super::PhotoJob;
use crate::design::{CONCEPT_OFFER_TEMPLATE, LOOK_ASK_TEMPLATE, LOOK_DESCRIBE_TEMPLATE};

/// The photo ask (INT-044, PRIV-015): the job type's asks and the upload page link.
pub const PHOTO_ASK_TEMPLATE: &str = "photo_ask";
/// The one re-ask for a file that did not decode or is too small (INT-044).
pub const PHOTO_REASK_TEMPLATE: &str = "photo_reask";
/// The preview: the link shows the photo as it will appear on the card (INT-044, CARD-013).
pub const PHOTO_CHECK_TEMPLATE: &str = "photo_check";
/// The PRIV-025 reply to a HEIC photo, asking for a JPEG or PNG.
pub const PHOTO_HEIC_TEMPLATE: &str = "photo_heic";
/// INT-044's words in the photo ask.
pub const NO_PHOTO_LINE: &str = "A photo or two helps businesses quote. No photo is fine too.";
/// PRIV-015's line, in the photo ask and on the upload page.
pub const LEAVE_OUT_LINE: &str =
    "Please leave people, house numbers and license plates out of photos.";
/// The most photo asks in one request (INT-044).
pub const MAX_PHOTO_ASKS: usize = 3;

/// One photo text of a request.
#[derive(Debug, Clone, Copy)]
pub enum PhotoText<'a> {
    /// The photo ask with the job type's asks and the upload link.
    Ask {
        /// The set's photo asks in order; only the first [`MAX_PHOTO_ASKS`] are sent.
        asks: &'a [String],
        /// Her portal page's upload link.
        link: &'a str,
    },
    /// The one re-ask.
    ReAsk,
    /// The PRIV-025 HEIC reply.
    Heic,
    /// The preview of one photo through its short-lived link.
    Check {
        /// The photo's `/photos/<token>` link on the brand's domain.
        link: &'a str,
    },
    /// The look-pictures ask of a design category (INT-045).
    LookAsk,
    /// The look in a few words, before the AI may read photos (INT-045).
    DescribeLook,
    /// One concept image with its label and INT-046's question.
    Concept {
        /// The image's `/photos/<token>` link.
        link: &'a str,
    },
}

/// Not connected yet: nothing shows this, so the homeowner isn't told that a photo was left off.
/// The note to show with the card then, one sentence per reason (INT-044).
#[must_use]
pub const fn left_off_note(why: LeftOff) -> &'static str {
    match why {
        LeftOff::Removed => "You took a photo off. It won't go to businesses.",
        LeftOff::NotConfirmed => "We didn't send one photo because we didn't get your OK.",
        LeftOff::Flagged | LeftOff::NotScreened => {
            "We didn't send one photo because it may show a person or a house number."
        }
    }
}

/// The English and draft Spanish words of each photo and design text after the opening, as
/// (template ID, English, Spanish); `{asks}` and `{link}` are filled by [`photo_body`]. These
/// texts are fixed here, like the question bank's.
const TEXTS: [(&str, &str, &str); 7] = [
    (
        PHOTO_ASK_TEMPLATE,
        "A photo or two helps businesses quote. No photo is fine too. {asks} Text the photos here, or add them on your page: {link} Please leave people, house numbers and license plates out of photos.",
        "Una o dos fotos ayudan a los negocios a cotizar. Si no tiene foto, está bien. {asks} Mande las fotos aquí, o súbalas en su página: {link} Por favor no incluya personas, números de casa ni placas en las fotos.",
    ),
    (
        PHOTO_REASK_TEMPLATE,
        "We couldn't open that photo, or it's too small to see. Can you send it again? No photo is fine too.",
        "No pudimos abrir esa foto, o es muy pequeña. ¿La puede mandar otra vez? Si no tiene foto, está bien.",
    ),
    (
        PHOTO_CHECK_TEMPLATE,
        "Here is your photo the way businesses will see it: {link} Check that it shows no people, house numbers or license plates. Reply YES to send it, or REMOVE to take it off.",
        "Así verán su foto los negocios: {link} Revise que no muestre personas, números de casa ni placas. Responda SI para mandarla, o QUITAR para quitarla.",
    ),
    (
        PHOTO_HEIC_TEMPLATE,
        "We can't open that kind of photo. Please send it again as a JPEG or PNG. No photo is fine too.",
        "No podemos abrir ese tipo de foto. Por favor mándela otra vez como JPEG o PNG. Si no tiene foto, está bien.",
    ),
    (
        LOOK_ASK_TEMPLATE,
        "Have any pictures of the look you want? Screenshots are fine.",
        "¿Tiene fotos del estilo que quiere? Las capturas de pantalla también sirven.",
    ),
    (
        LOOK_DESCRIBE_TEMPLATE,
        "In a few words, what look do you want? For example: light gray, modern, matte. Reply SKIP to skip this.",
        "En pocas palabras, ¿qué estilo quiere? Por ejemplo: gris claro, moderno, mate. Responda OMITIR para saltar esto.",
    ),
    (
        CONCEPT_OFFER_TEMPLATE,
        "Is this the kind of thing you want? Reply YES, or tell us what to change. Example picture, AI-generated, not exact, may not be feasible: {link} Or reply SKIP if you don't want a picture.",
        "¿Es algo así lo que quiere? Responda SI, o díganos qué cambiar. Imagen de ejemplo, hecha con IA, no es exacta, puede que no se pueda hacer: {link} O responda OMITIR si no quiere una imagen.",
    ),
];

/// The whole text of `text` in `language` (Spanish only while Spanish conversations are on,
/// TXT-039), opening with the brand's short name (WORD-008), with its template ID.
#[must_use]
pub fn photo_body(
    text: PhotoText<'_>,
    language: Language,
    spanish_on: bool,
) -> (&'static str, String) {
    let (id, asks, link) = match text {
        PhotoText::Ask { asks, link } => {
            let asks = asks[..asks.len().min(MAX_PHOTO_ASKS)].join(" ");
            (PHOTO_ASK_TEMPLATE, asks, link)
        }
        PhotoText::ReAsk => (PHOTO_REASK_TEMPLATE, String::new(), ""),
        PhotoText::Heic => (PHOTO_HEIC_TEMPLATE, String::new(), ""),
        PhotoText::Check { link } => (PHOTO_CHECK_TEMPLATE, String::new(), link),
        PhotoText::LookAsk => (LOOK_ASK_TEMPLATE, String::new(), ""),
        PhotoText::DescribeLook => (LOOK_DESCRIBE_TEMPLATE, String::new(), ""),
        PhotoText::Concept { link } => (CONCEPT_OFFER_TEMPLATE, String::new(), link),
    };
    let spanish = language == Language::Es && spanish_on;
    let words = TEXTS
        .iter()
        .find(|(key, _, _)| *key == id)
        .map_or("", |(_, en, es)| if spanish { es } else { en });
    let opening = if spanish {
        brand().es().short_name()
    } else {
        brand().short_name()
    };
    let words = words.replace("{asks}", &asks).replace("{link}", link);
    (id, format!("{opening}: {words}"))
}

/// INT-044, TXT-034: the page-only photo ask, with no carrier or portal link.
pub(crate) fn page_photo_body(about: &PhotoJob<'_>, language: Language) -> (&'static str, String) {
    let spanish = about.spanish_on && language == Language::Es;
    let (opening, template, asks) = if spanish {
        (
            brand().es().short_name(),
            "Una o dos fotos ayudan a los negocios a cotizar. Si no tiene foto, está bien. {asks}Por favor no incluya personas, números de casa ni placas en las fotos.",
            String::new(),
        )
    } else {
        (
            brand().short_name(),
            "A photo or two helps businesses quote. No photo is fine too. {asks}Please leave people, house numbers and license plates out of photos.",
            photo_asks(about.trade)
                .into_iter()
                .take(MAX_PHOTO_ASKS)
                .collect::<Vec<_>>()
                .join(" "),
        )
    };
    let asks = if asks.is_empty() {
        asks
    } else {
        format!("{asks} ")
    };
    let body = template.replace("{asks}", &asks);
    (PHOTO_ASK_TEMPLATE, format!("{opening}: {body}"))
}
