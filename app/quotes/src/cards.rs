//! The anonymous job card: what a business sees of a job (CARD-005 to CARD-009, PRIV-006).
//!
//! A [`JobCard`] holds the town, the kind of place, the screened card photos and the card text,
//! and nothing else: no field exists for a name, phone, email, street address, on-site contact or
//! original photo. The text is the approved description (the AI card or the scrubbed words,
//! INT-041), then one line per card-field answer (LIC-040, D-202), the "How soon?" answer
//! (INT-030, D-292), the 911 line when that text was sent (D-436) and any concept image label
//! (INT-046), each field through the final gate ([`crate::gate::final_gate`], CARD-008) and the
//! whole text through it again last. A description left with fewer than the setting's words
//! (default 5) becomes "<Category> job (details on the job page)" (CARD-009, D-434).
//!
//! [`JobCard::text_for`] is the text one business gets: the stored text, then "Homeowner prefers
//! Spanish" for a business that speaks Spanish (CARD-012), "No introduction fee for this job." for
//! a fee-free job type (FEE-045) and "Sent to <N> businesses." (CARD-019), all fixed wording.

use sqlx::types::Uuid;

use laftly_core::api::fold_text;

use crate::gate::{final_gate, word_count};
use crate::models::CardLines;

/// CARD-009's default: a gated description with fewer words than this becomes the fallback line.
/// The caller passes the setting's value to [`build_card`].
pub const DEFAULT_MIN_WORDS: usize = 5;

/// CARD-012: the line for a business that speaks Spanish.
const SPANISH_LINE: &str = "Homeowner prefers Spanish.";
/// FEE-045: the line of a fee-free job type.
const FEE_FREE_LINE: &str = "No introduction fee for this job.";
/// INT-030, D-436, INT-046: what the card's own timing, 911 and picture lines start with.
const TIMING_LABEL: &str = "How soon";
const DANGER_LABEL: &str = "911 text sent";
const PICTURE_LABEL: &str = "Example picture";

/// The kind of place a job is at, the only location detail besides the town (CARD-006).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A house.
    House,
    /// A marina.
    Marina,
    /// A storage lot.
    StorageLot,
    /// A boat ramp.
    Ramp,
}

/// The "How soon?" answer shown on the card (INT-030, D-292).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Timing {
    /// 1) Today, it's urgent.
    Today,
    /// 2) In the next few days.
    NextFewDays,
    /// INT-030, D-5400: the homeowner is not sure when.
    NotSure,
    /// 3) No rush.
    NoRush,
    /// 4) By a certain day: the day as the homeowner gave it ("Wed").
    NeededBy(String),
}

/// The 911-list situation when the fixed 911 text was sent (INT-004, D-436); never her words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Danger {
    /// A gas or propane smell or hiss.
    Gas,
    /// A CO alarm going off.
    CoAlarm,
    /// Smoke, fire or flames.
    SmokeOrFire,
    /// A sparking, smoking or burning outlet, cord, switch or panel.
    Electrical,
    /// A downed or sparking power line.
    PowerLine,
    /// A person or pet hurt or trapped by a garage door (D-7643); the card names only the door.
    GarageDoor,
}

/// What a card is built from (CARD-007). Every text here is already scrubbed or fixed wording.
/// Its `Debug` hides the description, answers and concept label, so a log never holds her words.
#[derive(Clone)]
pub struct CardParts {
    /// The category's display name, for the CARD-009 line ("Plumbing").
    pub category: String,
    /// The town's display name, an Arizona catalog town (CARD-002, CARD-006).
    pub town: String,
    /// The kind of place (CARD-006).
    pub place: Place,
    /// The approved description: the AI card (AI-019) or her scrubbed words (INT-041).
    pub description: String,
    /// The card-field answers as (question label, answer) fixed wording (LIC-040, D-202).
    pub answers: Vec<(String, String)>,
    /// The "How soon?" answer (INT-030).
    pub timing: Option<Timing>,
    /// The 911 situation, when the 911 text was sent (D-436).
    pub danger: Option<Danger>,
    /// The IDs of the screened card photos, never an original (CARD-013, CARD-014, PRIV-004).
    pub photos: Vec<Uuid>,
    /// A concept image's screened ID and its label (INT-046).
    pub concept: Option<(Uuid, String)>,
}

impl std::fmt::Debug for CardParts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CardParts")
            .field("category", &self.category)
            .field("town", &self.town)
            .field("place", &self.place)
            .field("description", &"<hidden>")
            .field("answers", &self.answers.len())
            .field("timing", &self.timing.is_some())
            .field("danger", &self.danger)
            .field("photos", &self.photos.len())
            .field("concept", &self.concept.is_some())
            .finish()
    }
}

impl Place {
    /// The place's stored code in `quotes.shown_card` (T411, CARD-006).
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::House => "house",
            Self::Marina => "marina",
            Self::StorageLot => "storage_lot",
            Self::Ramp => "ramp",
        }
    }

    /// The place a stored code names, if any (T411, CARD-006).
    pub(crate) fn from_code(code: &str) -> Option<Self> {
        [Self::House, Self::Marina, Self::StorageLot, Self::Ramp]
            .into_iter()
            .find(|p| p.code() == code)
    }
}

/// A built job card. Its fields are private and [`build_card`] is the only public way to make one,
/// so every card has passed the final gate (CARD-005, CARD-008, PRIV-006). Its `Debug` hides the
/// text, as [`CardParts`]' does, so a log never holds her words (PRIV-006, T411).
#[derive(Clone, PartialEq, Eq)]
pub struct JobCard {
    town: String,
    place: Place,
    photos: Vec<Uuid>,
    text: String,
}

impl std::fmt::Debug for JobCard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobCard")
            .field("town", &self.town)
            .field("place", &self.place)
            .field("photos", &self.photos.len())
            .field("text", &"<hidden>")
            .finish()
    }
}

impl JobCard {
    /// CARD-007, T411: the card exactly as [`build_card`] made it and `quotes.shown_card` stored
    /// it; only `job_text` calls it, after checking the text's digest, so the public way to make a
    /// card stays [`build_card`].
    pub(crate) fn from_stored(town: String, place: Place, photos: Vec<Uuid>, text: String) -> Self {
        Self {
            town,
            place,
            photos,
            text,
        }
    }

    /// The town shown on the card (CARD-006).
    #[must_use]
    pub fn town(&self) -> &str {
        &self.town
    }

    /// The kind of place shown on the card (CARD-006).
    #[must_use]
    pub fn place(&self) -> Place {
        self.place
    }

    /// The screened card photos and any concept image (CARD-013, INT-046).
    #[must_use]
    pub fn photos(&self) -> &[Uuid] {
        &self.photos
    }

    /// The card text, stored and sent to businesses character for character (TD-CARD-11).
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text sent to one business: the stored text, then "Homeowner prefers Spanish" only when
    /// she prefers it and `speaks_spanish` (the business ticked "We speak Spanish", CARD-012),
    /// "No introduction fee for this job." for a fee-free job type (FEE-045) and the
    /// "Sent to <N> businesses." line, "Sent to 1 business." for one (CARD-019, D-1032).
    #[must_use]
    pub fn text_for(&self, lines: &CardLines, speaks_spanish: bool) -> String {
        let mut out = vec![self.text.clone()];
        if lines.prefers_spanish && speaks_spanish {
            out.push(SPANISH_LINE.to_owned());
        }
        if lines.fee_free {
            out.push(FEE_FREE_LINE.to_owned());
        }
        out.push(match lines.sent_to {
            1 => "Sent to 1 business.".to_owned(),
            n => format!("Sent to {n} businesses."),
        });
        out.join("\n")
    }
}

/// Builds the card from its parts, gating every field and then the whole text (CARD-005 to
/// CARD-009, PRIV-006). `min_words` is CARD-009's setting ([`DEFAULT_MIN_WORDS`]); it is checked
/// on the gate's fixed point, so the stored description is the one counted.
#[must_use]
pub fn build_card(parts: &CardParts, min_words: usize) -> JobCard {
    let description = own_words(&final_gate(&split_lines(&final_gate(&parts.description))));
    let mut lines = vec![if word_count(&description) < min_words {
        format!("{} job (details on the job page)", parts.category)
    } else {
        description
    }];
    for (label, answer) in &parts.answers {
        lines.push(format!("{label}: {answer}"));
    }
    lines.extend(
        parts
            .timing
            .as_ref()
            .map(|t| format!("{TIMING_LABEL}: {}", timing_text(t))),
    );
    lines.extend(
        parts
            .danger
            .map(|d| format!("{DANGER_LABEL}: {}", danger_text(d))),
    );
    lines.extend(
        parts
            .concept
            .as_ref()
            .map(|(_, l)| format!("{PICTURE_LABEL}: {l}")),
    );
    let gated: Vec<String> = lines.iter().map(|l| final_gate(l)).collect();
    let mut photos = parts.photos.clone();
    photos.extend(parts.concept.as_ref().map(|(id, _)| *id));
    JobCard {
        town: final_gate(&parts.town),
        place: parts.place,
        photos,
        text: final_gate(&gated.join("\n")),
    }
}

/// `text` with every other line separator a reader sees as a new line made one. The gate reads line
/// by line, so it runs before this too: a phone number split by one is still one (CARD-008).
fn split_lines(text: &str) -> String {
    text.replace(
        ['\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'],
        "\n",
    )
}

/// The gated description without any line that reads as one of the card's own fixed lines, so a
/// business can trust each of those as Laftly's (CARD-012, CARD-019, FEE-045, L-2938).
fn own_words(description: &str) -> String {
    let lines = description.lines().filter(|l| !reads_as_fixed(l));
    lines.collect::<Vec<_>>().join("\n")
}

/// Whether `line`, read without case, accents, signs or spacing, is one of the fixed lines
/// [`JobCard::text_for`] and [`build_card`] add.
fn reads_as_fixed(line: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        let folded = fold_text(text);
        let parts = folded.split(|c: char| !c.is_alphanumeric());
        parts.filter(|w| !w.is_empty()).map(str::to_owned).collect()
    };
    let folded = fold_text(line);
    let labelled = folded.split_once(':').is_some_and(|(label, _)| {
        let label = words(label);
        [TIMING_LABEL, DANGER_LABEL, PICTURE_LABEL]
            .iter()
            .any(|fixed| label == words(fixed))
    });
    let line = words(line);
    let sent_to = match line.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["sent", "to", ref count @ .., "business" | "businesses"] => {
            count == ["one"]
                || (!count.is_empty()
                    && count.iter().all(|n| n.chars().all(|c| c.is_ascii_digit())))
        }
        _ => false,
    };
    let same = |fixed: &str| line == words(fixed);
    labelled || sent_to || same(SPANISH_LINE) || same(FEE_FREE_LINE) || same("no introduction fee")
}

/// The card wording of each "How soon?" answer (INT-030, D-292).
fn timing_text(timing: &Timing) -> String {
    match timing {
        Timing::Today => "Today, it's urgent".to_owned(),
        Timing::NextFewDays => "In the next few days".to_owned(),
        Timing::NotSure => "Not sure".to_owned(),
        Timing::NoRush => "No rush".to_owned(),
        Timing::NeededBy(day) => format!("Needed by {day}"),
    }
}

/// The fixed 911 wording of CARD-007 (D-436).
fn danger_text(danger: Danger) -> &'static str {
    match danger {
        Danger::Gas => "gas",
        Danger::CoAlarm => "CO alarm",
        Danger::SmokeOrFire => "smoke or fire",
        Danger::Electrical => "electrical",
        Danger::PowerLine => "power line",
        Danger::GarageDoor => "garage door",
    }
}
