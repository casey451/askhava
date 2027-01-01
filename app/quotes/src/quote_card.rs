//! Builds the quote card: the same lines for the homeowner and for the business that wrote it.
//!
//! [`QuoteCard::lines`] never asks who is looking, so the two can't differ. The order is fixed:
//! name, license lines, review links, "check it yourself", the facts of the quote, what the price
//! form means, and the business's own words. An AI summary shows only when its setting is on and it
//! passed [`check_summary`]. [`ShownCard`] adds the price after the name and, for an edited quote,
//! "Updated" with the time. No line holds a phone, an address or the minutes the quote took.
//!
//! Requirements: BIZ-007, BIZ-052, LIC-026, LIC-034, LIC-047, PICK-002, PICK-003, PICK-004,
//! PICK-005, PICK-040, PICK-041, PICK-044, PICK-051, PICK-053, WORD-014.

use jiff::Timestamp;
use jiff::civil::Date;
use laftly_core::api::{brand, is_invisible};
use laftly_licensing::api::{CardLanguage, CardLine};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::intake::{DayPart, Format, Price};
use crate::models::{self, QuotesError};
use crate::notify::updated_line;
use crate::price_words::price_lines;

/// "Trip fee counts toward the repair" (PICK-040).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TripFee {
    /// It counts toward the repair.
    Counts,
    /// It does not.
    DoesNotCount,
    /// The business charges no trip fee.
    None,
}

/// "Parts and materials" (PICK-040).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parts {
    /// Included in the price.
    Included,
    /// Charged on top.
    Extra,
    /// Estimated on site.
    OnSite,
}

/// "Permit" (PICK-040).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permit {
    /// Included in the price.
    Included,
    /// Not included.
    NotIncluded,
    /// The job needs none.
    NotNeeded,
}

/// "Speaks Spanish" (PICK-040).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spanish {
    /// On the phone.
    Phone,
    /// On site.
    OnSite,
    /// On the phone and on site.
    Both,
    /// No.
    No,
}

/// The business's own statements on one quote, never set or checked by Laftly (PICK-040).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuoteFacts {
    /// Trip fee counts toward the repair.
    pub trip_fee: TripFee,
    /// Parts and materials.
    pub parts: Parts,
    /// Permit.
    pub permit: Permit,
    /// Price may change after seeing the job.
    pub may_change: bool,
    /// Earliest visit: a date and a part of the day.
    pub earliest_visit: (Date, DayPart),
    /// Speaks Spanish.
    pub spanish: Spanish,
}

/// The "AI quote summaries" owner-portal setting: off by default and at launch (PICK-003).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SummarySetting {
    /// No summary is made, stored or shown.
    #[default]
    Off,
    /// Summaries that pass [`check_summary`] show under the business's own words.
    On,
}

/// The AI-018 privacy-policy sentence that must be live before summaries switch on (PICK-003).
pub const POLICY_SUMMARY_SENTENCE: &str =
    "AI may also shorten a business's quote into a summary shown next to the business's own words.";

/// Why the setting stays off (PICK-003).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchRefused {
    /// No recorded decision of the owner's (a `D-<n>` id) was given.
    NoDecision,
    /// The policy version in force today lacks the summary sentence, or is not yet published.
    PolicyLacksSentence,
}

/// PICK-003: switches summaries on only with the owner's recorded `decision` (`D-<n>`) and on a
/// `today` when the published policy version (`policy_text`, published on `published_on`) holds
/// [`POLICY_SUMMARY_SENTENCE`].
///
/// # Errors
///
/// [`SwitchRefused`]; the setting then stays [`SummarySetting::Off`].
pub fn switch_on(
    decision: Option<&str>,
    (policy_text, published_on): (&str, Date),
    today: Date,
) -> Result<SummarySetting, SwitchRefused> {
    let recorded = decision
        .and_then(|d| d.strip_prefix("D-"))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if !recorded {
        return Err(SwitchRefused::NoDecision);
    }
    if published_on > today || !policy_text.contains(POLICY_SUMMARY_SENTENCE) {
        return Err(SwitchRefused::PolicyLacksSentence);
    }
    Ok(SummarySetting::On)
}

/// A summary that adds nothing to the business's words; only [`check_summary`] makes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary(String);

/// Words a summary may use that the business did not write: they carry no price, scope or claim, so
/// "or" and "will" are not among them.
const LINKING_WORDS: &[&str] = &[
    "a", "an", "and", "the", "of", "to", "for", "in", "on", "at", "with", "is", "it", "this", "be",
    "by", "y", "el", "la", "los", "las", "de", "del", "en", "un", "una", "con", "por", "para",
    "es",
];

/// Words that carry a "no" or a limit: a summary may
/// not drop one from a clause it uses (PICK-004).
const NEGATIONS: &[&str] = &[
    "no",
    "not",
    "t",
    "without",
    "none",
    "never",
    "nor",
    "except",
    "excluded",
    "sin",
    "nunca",
    "ni",
    "nada",
    "excepto",
    "cannot",
    "nothing",
    "neither",
    "nobody",
    "unless",
    "only",
    "exclude",
    "excludes",
    "excluding",
    "excluido",
    "excluida",
    "excluye",
    "excluyendo",
    "tampoco",
    "nadie",
    "salvo",
    "solo",
    "sólo",
    "solamente",
];

/// One word or lone symbol of a text, lower-cased, with its clause number and the unbroken piece
/// it stands in ("285" in "$285").
struct Word {
    clause: usize,
    text: String,
    piece: String,
}

impl Word {
    /// A linking word standing alone, which a summary may add ([`LINKING_WORDS`]).
    fn links(&self) -> bool {
        self.text == self.piece && LINKING_WORDS.contains(&self.text.as_str())
    }

    /// A number, a negation or a lone symbol: a summary keeps it in every clause it draws on.
    fn binding(&self) -> bool {
        self.text.bytes().any(|b| b.is_ascii_digit())
            || !self.text.contains(char::is_alphanumeric)
            || NEGATIONS.contains(&self.text.as_str())
    }
}

/// The words of `text` in order; a clause ends at `,` `.` `;` `:` `!` `?` or a line break, except
/// inside a number such as "1,200".
fn clause_words(text: &str) -> Vec<Word> {
    let chars: Vec<char> = text.chars().collect();
    let digit = |j: Option<usize>| {
        j.and_then(|j| chars.get(j))
            .is_some_and(char::is_ascii_digit)
    };
    let (mut out, mut clause, mut piece) = (Vec::new(), 0, String::new());
    for (i, &c) in chars.iter().enumerate() {
        let ends = ",.;:!?\n".contains(c) && !(digit(i.checked_sub(1)) && digit(Some(i + 1)));
        if ends || c.is_whitespace() {
            push_piece(&mut out, clause, &std::mem::take(&mut piece));
            clause += usize::from(ends);
        } else {
            piece.extend(c.to_lowercase());
        }
    }
    push_piece(&mut out, clause, &piece);
    out
}

/// Adds `piece`'s words to `out`, or the piece itself when it holds no letter or digit ("-");
/// quote marks and brackets around it are left off.
fn push_piece(out: &mut Vec<Word>, clause: usize, piece: &str) {
    let piece = piece.trim_matches(|c| "()\"\u{201c}\u{201d}".contains(c));
    let word = |text: &str| Word {
        clause,
        text: text.to_owned(),
        piece: piece.to_owned(),
    };
    if piece.contains(char::is_alphanumeric) {
        let parts = piece.split(|c: char| !c.is_alphanumeric());
        out.extend(parts.filter(|w| !w.is_empty()).map(word));
    } else if !piece.is_empty() {
        out.push(word(piece));
    }
}

/// PICK-004: the summary's words, linking words aside, appear in the original in the same
/// order, and in every clause it draws on it keeps the clause's last word and every number and
/// negation, so it can't move a price to another item or turn "not included" into "included".
/// Each word stands in the same unbroken piece ("$1,200", "10%"), and two words share a
/// clause in the summary exactly when they do in the original.
fn adds_nothing(original: &str, summary: &str) -> bool {
    let own = clause_words(original);
    let mut used = vec![false; own.len()];
    let mut last_at: Option<(usize, usize)> = None;
    for w in clause_words(summary).iter().filter(|w| !w.links()) {
        let next = last_at.map_or(0, |(_, at)| at + 1);
        let same = |o: &Word| o.text == w.text && o.piece == w.piece;
        let Some(at) = own[next..].iter().position(same).map(|n| next + n) else {
            return false;
        };
        if last_at.is_some_and(|(c, i)| (c == w.clause) != (own[i].clause == own[at].clause)) {
            return false;
        }
        used[at] = true;
        last_at = Some((w.clause, at));
    }
    let kept = own.iter().enumerate().all(|(i, word)| {
        let drawn_on = own
            .iter()
            .zip(&used)
            .any(|(o, &u)| u && o.clause == word.clause);
        let last = own.get(i + 1).is_none_or(|o| o.clause != word.clause);
        used[i] || !drawn_on || !(last || word.binding())
    });
    last_at.is_some() && kept
}

/// PICK-003, PICK-004: the summary to show, or none: none while the setting is off, and none when
/// it adds a word or number the business did not write beyond [`LINKING_WORDS`], reorders the
/// business's words, or drops a number, a negation or a clause's last word from a clause it uses,
/// or that changes a number's sign or punctuation or a clause break. A summary
/// holding an invisible or text-direction mark is refused too, since what she
/// reads would not be the words checked.
#[must_use]
pub fn check_summary(setting: SummarySetting, original: &str, summary: &str) -> Option<Summary> {
    if setting == SummarySetting::Off || summary.trim().is_empty() {
        return None;
    }
    if summary.contains(is_invisible) {
        return None;
    }
    adds_nothing(original, summary).then(|| Summary(summary.trim().to_owned()))
}

/// Everything one quote card shows (PICK-040, PICK-041, PICK-044).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuoteCard {
    /// The business's public business name (PICK-041).
    pub business_name: String,
    /// Its license record lines with their links, from `licensing::api` (LIC-026, LIC-034, LIC-047).
    pub license_lines: Vec<CardLine>,
    /// It ticked after-hours emergencies (BIZ-007, PICK-044).
    pub after_hours: bool,
    /// The quote's format (PICK-053).
    pub format: Format,
    /// The business selected “Range to be confirmed on site”.
    pub confirm_on_site: bool,
    /// The quote facts (PICK-040).
    pub facts: QuoteFacts,
    /// The business's original wording, always shown (PICK-003).
    pub original: String,
    /// A checked summary, present only while summaries are on (PICK-003, PICK-004).
    pub summary: Option<Summary>,
}

impl QuoteCard {
    /// PICK-005, PICK-040, PICK-041, PICK-044: the card's lines in `language`; the same for the
    /// homeowner and for the business's preview.
    #[must_use]
    pub fn lines(&self, language: CardLanguage) -> Vec<CardLine> {
        let (w, spanish) = match language {
            CardLanguage::English => (&EN, false),
            CardLanguage::Spanish => (&ES, true),
        };
        let plain = |text: String| CardLine { text, link: None };
        let mut out = vec![plain(self.business_name.clone())];
        out.extend(self.license_lines.iter().cloned());
        out.push(plain(branded(w.check_yourself, spanish)));
        out.push(plain(branded(w.independent, spanish)));
        if self.after_hours {
            out.push(plain(w.after_hours.to_owned()));
        }
        out.extend(fact_lines(w, &self.facts).into_iter().map(plain));
        out.push(plain(w.definition(self.format).to_owned()));
        if self.facts.trip_fee == TripFee::None
            && self.format == Format::Range
            && self.confirm_on_site
        {
            out.push(plain(w.free_estimate.to_owned()));
        }
        out.push(plain(format!("{} {}", w.own_words, self.original)));
        if let Some(Summary(text)) = &self.summary {
            out.push(plain(format!(
                "{} {}",
                branded(w.summary_label, spanish),
                text
            )));
        }
        out
    }
}

/// What the caller brings to a stored quote's card: the business's public name and license lines
/// (`businesses`, `licensing`) and its quote facts (the form). A stored earliest
/// visit replaces `facts.earliest_visit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSource {
    /// The business's public business name.
    pub business_name: String,
    /// Its license record lines.
    pub license_lines: Vec<CardLine>,
    /// Its quote facts.
    pub facts: QuoteFacts,
}

/// PICK-003, PICK-005, PICK-044: the card of `business`'s shown quote on `job`, or none when it has
/// no confirmed, unwithdrawn quote. The original wording is read from the stored quote; no summary
/// is stored, so none is shown while summaries are off; the after-hours tick is read from
/// `businesses::api` (BIZ-007).
///
/// # Errors
///
/// [`QuotesError::Database`] or [`QuotesError::Business`].
pub async fn quote_card(
    db: &mut PgConnection,
    (job, business): (Uuid, Uuid),
    source: CardSource,
) -> Result<Option<QuoteCard>, QuotesError> {
    let shown = shown_card(db, (job, business), source).await?;
    Ok(shown.map(|shown| shown.card))
}

/// BIZ-052, PICK-041: the business's Google and Yelp links as plain link lines ("Google",
/// "Yelp"; the same names in Spanish), in that order, none when not given; never stars, counts or
/// excerpts. They follow the license lines, before the "check it yourself" line.
#[must_use]
pub fn review_lines(links: &laftly_businesses::api::ReviewLinks) -> Vec<CardLine> {
    [("Google", links.google()), ("Yelp", links.yelp())]
        .into_iter()
        .filter_map(|(text, link)| {
            link.map(|l| CardLine {
                text: text.to_owned(),
                link: Some(l.to_owned()),
            })
        })
        .collect()
}

/// The card of a business's `stored` quote, with its `after_hours` tick (BIZ-007, PICK-044) and
/// its saved Google and Yelp `links` after the license lines ([`review_lines`], BIZ-052).
fn card_of(
    stored: models::StoredCard,
    source: CardSource,
    (after_hours, links): (bool, &laftly_businesses::api::ReviewLinks),
) -> QuoteCard {
    let mut facts = source.facts;
    facts.earliest_visit = stored.earliest_visit.unwrap_or(facts.earliest_visit);
    let mut license_lines = source.license_lines;
    license_lines.extend(review_lines(links));
    QuoteCard {
        business_name: source.business_name,
        license_lines,
        after_hours,
        format: stored.format,
        confirm_on_site: matches!(stored.price, Some(Price::Range { on_site: true, .. })),
        facts,
        original: stored.original,
        summary: None,
    }
}

/// A shown quote's card with its last edit time (PICK-051): what the homeowner sees and the
/// business previews (PICK-005), so an edited quote reads "Updated <time>" on both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownCard {
    /// The card itself.
    pub card: QuoteCard,
    /// The price as the business gave it (PICK-002); none when the stored one does not read back.
    pub price: Option<Price>,
    /// When the business last edited the quote; none if never edited.
    pub updated_at: Option<Timestamp>,
}

impl ShownCard {
    /// PICK-005, PICK-051: [`QuoteCard::lines`] and, for an edited quote, "Updated <time>" in
    /// Arizona time right after the business's own words; an unedited card is unchanged.
    #[must_use]
    pub fn lines(&self, language: CardLanguage) -> Vec<CardLine> {
        let mut out = self.card.lines(language);
        if let Some(at) = self.updated_at {
            let es = language == CardLanguage::Spanish;
            let line = CardLine {
                text: format!("{}.", updated_line(at, es)),
                link: None,
            };
            let after_words = out.len() - usize::from(self.card.summary.is_some());
            out.insert(after_words, line);
        }
        out
    }

    /// PICK-002, PICK-053: the card as the quote page shows it: [`Self::lines`] with the type and
    /// the amount right after the business's name.
    #[must_use]
    pub fn priced_lines(&self, language: CardLanguage) -> Vec<CardLine> {
        let mut out = self.lines(language);
        if let Some(price) = &self.price {
            let price = price_lines(price, language == CardLanguage::Spanish);
            out.splice(1..1, price.map(|text| CardLine { text, link: None }));
        }
        out
    }
}

/// PICK-003, PICK-005, PICK-051: [`quote_card`] with the quote's last edit time, the card both the
/// homeowner and the business's preview show; none when the business has no confirmed, unwithdrawn
/// quote on `job`.
///
/// # Errors
///
/// [`QuotesError::Database`] or [`QuotesError::Business`].
pub async fn shown_card(
    db: &mut PgConnection,
    (job, business): (Uuid, Uuid),
    source: CardSource,
) -> Result<Option<ShownCard>, QuotesError> {
    let mut shown = shown_cards(db, job, vec![(business, source)]).await?;
    Ok(shown.pop().map(|(_, card)| card))
}

/// PICK-003, PICK-051: [`shown_card`] of each business of `sources` on `job`, in that order,
/// the quotes, businesses and links each read once for all of them; a business with no confirmed,
/// unwithdrawn quote is left out.
///
/// # Errors
///
/// As [`shown_card`].
pub async fn shown_cards(
    db: &mut PgConnection,
    job: Uuid,
    sources: Vec<(Uuid, CardSource)>,
) -> Result<Vec<(Uuid, ShownCard)>, QuotesError> {
    let asked: Vec<Uuid> = sources.iter().map(|(id, _)| *id).collect();
    let mut stored = models::stored_cards(db, job, &asked).await?;
    let quoted: Vec<Uuid> = stored.keys().copied().collect();
    let records = laftly_businesses::api::businesses(db, &quoted)
        .await
        .map_err(|_| QuotesError::Business)?;
    let mut links = laftly_businesses::api::review_links_of(db, &quoted)
        .await
        .map_err(|_| QuotesError::Business)?;
    let mut cards = Vec::with_capacity(quoted.len());
    for (business, source) in sources {
        let (Some(quote), Some(record)) = (stored.remove(&business), records.get(&business)) else {
            continue;
        };
        let (updated_at, price) = (quote.edited_at, quote.price.clone());
        let links = links.remove(&business).unwrap_or_default();
        let card = card_of(quote, source, (record.after_hours, &links));
        let shown = ShownCard {
            card,
            price,
            updated_at,
        };
        cards.push((business, shown));
    }
    Ok(cards)
}

/// `text` with its `{brand}` token filled from the brand file, Spanish names when `spanish`
/// (WORD-001, WORD-014). The card words hold only `{brand}`, so `fill` never refuses
/// them (`src/tests/quote_card.rs`); a refusal would leave the words as written.
fn branded(text: &str, spanish: bool) -> String {
    brand()
        .fill(text, spanish)
        .unwrap_or_else(|_| text.to_owned())
}

/// The `i`th word of a fixed list (the enums' order matches each list).
fn pick(i: usize, set: &[&'static str]) -> &'static str {
    set.get(i).copied().unwrap_or_default()
}

/// The six facts in PICK-040's fixed order.
fn fact_lines(w: &Words, f: &QuoteFacts) -> [String; 6] {
    let (date, part) = f.earliest_visit;
    let month = usize::try_from(date.month() - 1).unwrap_or_default();
    let day = w
        .date
        .replace("{month}", pick(month, &w.months))
        .replace("{day}", &date.day().to_string());
    [
        format!("{} {}", w.facts[0], pick(f.trip_fee as usize, &w.trip_fee)),
        format!("{} {}", w.facts[1], pick(f.parts as usize, &w.parts)),
        format!("{} {}", w.facts[2], pick(f.permit as usize, &w.permit)),
        format!("{} {}", w.facts[3], w.yes_no[usize::from(!f.may_change)]),
        format!(
            "{} {}",
            w.facts[4],
            pick(part as usize, &w.day_part).replace("{day}", &day)
        ),
        format!("{} {}", w.facts[5], pick(f.spanish as usize, &w.spanish)),
    ]
}

/// One language's card words.
struct Words {
    check_yourself: &'static str,
    independent: &'static str,
    after_hours: &'static str,
    facts: [&'static str; 6],
    trip_fee: [&'static str; 3],
    parts: [&'static str; 3],
    permit: [&'static str; 3],
    yes_no: [&'static str; 2],
    day_part: [&'static str; 4],
    spanish: [&'static str; 4],
    months: [&'static str; 12],
    date: &'static str,
    definitions: [&'static str; 5],
    free_estimate: &'static str,
    own_words: &'static str,
    summary_label: &'static str,
}

impl Words {
    /// PICK-040, PICK-053: the plain definition of a quote format.
    fn definition(&self, format: Format) -> &'static str {
        let i = match format {
            Format::Firm => 0,
            Format::Range => 1,
            Format::Monthly => 2,
            Format::Tiers => 3,
            Format::DiagnosticVisit => 4,
        };
        self.definitions[i]
    }
}

/// PICK-053: the English plain definition of `format`, the same line the quote card shows,
/// set beside the quote form's price fields so every business reads what the homeowner reads.
#[must_use]
pub fn format_definition(format: Format) -> &'static str {
    EN.definition(format)
}

const EN: Words = Words {
    check_yourself: "{brand} doesn't rank businesses; check it yourself.",
    independent: "Independent business, not affiliated with {brand}.",
    after_hours: "Gets emergency requests at night",
    facts: [
        "Trip fee counts toward the repair:",
        "Parts and materials:",
        "Permit:",
        "Price may change after seeing the job:",
        "Earliest visit:",
        "Speaks Spanish:",
    ],
    trip_fee: ["Yes", "No", "No trip fee"],
    parts: ["Included", "Extra", "Estimated on site"],
    permit: ["Included", "Not included", "Not needed"],
    yes_no: ["Yes", "No"],
    day_part: [
        "{day}, morning",
        "{day}, afternoon",
        "{day}, evening",
        "the night of {day}",
    ],
    spanish: [
        "On the phone",
        "In person",
        "On the phone and in person",
        "No",
    ],
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    date: "{month} {day}",
    definitions: [
        "Firm price: the business's stated price for the work described. Ask for any change in writing before work starts.",
        "Price range: the lowest and highest the business expects to charge for this job. Ask what would push it to the high end.",
        "Recurring price: what the business charges each visit, week or month (the quote says which). Ask what each visit covers.",
        "Packages: options the business offers, each with its own price. You pick one.",
        "Visit fee: what the business charges to come out and look at the job. While there, the business gives you a price for the work.",
    ],
    free_estimate: "Free estimate: the business comes out and prices the job on site.",
    own_words: "The business's own words:",
    summary_label: "Summary by {brand}'s software. The business's own words above control.",
};

const ES: Words = Words {
    check_yourself: "{brand} no califica ni ordena a los negocios; revise este negocio usted mismo.",
    independent: "Negocio independiente, sin relación con {brand}.",
    after_hours: "Recibe solicitudes de emergencia de noche",
    facts: [
        "El cargo por venir se descuenta de la reparación:",
        "Piezas y materiales:",
        "Permiso:",
        "El precio puede cambiar después de que el negocio vea el trabajo:",
        "Lo más pronto que puede venir:",
        "Habla español:",
    ],
    trip_fee: ["Sí", "No", "No cobra por venir"],
    parts: ["Incluidos", "Se cobran aparte", "Se calculan en el lugar"],
    permit: ["Incluido", "No incluido", "No hace falta"],
    yes_no: ["Sí", "No"],
    day_part: [
        "{day}, en la mañana",
        "{day}, en la tarde",
        "{day}, en la noche",
        "la noche del {day}",
    ],
    spanish: [
        "Por teléfono",
        "En persona",
        "Por teléfono y en persona",
        "No",
    ],
    months: [
        "enero",
        "febrero",
        "marzo",
        "abril",
        "mayo",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
    ],
    date: "{day} de {month}",
    definitions: [
        "Precio fijo: el precio que el negocio da por el trabajo descrito. Pida por escrito cualquier cambio antes de que empiece el trabajo.",
        "Rango de precio: el precio más bajo y el más alto que el negocio cobraría por este trabajo. Pregunte qué haría que cueste lo más alto.",
        "Servicio regular: lo que el negocio cobra por cada visita, semana o mes (la cotización dice cuál). Pregunte qué incluye cada visita.",
        "Paquetes: opciones que ofrece el negocio, cada una con su precio. Usted elige una.",
        "Cargo por revisión: lo que el negocio cobra por venir a revisar el trabajo. Ahí mismo, el negocio le da el precio del trabajo.",
    ],
    free_estimate: "Cotización gratis: el negocio viene y le da el precio del trabajo en el lugar.",
    own_words: "Palabras del negocio:",
    summary_label: "Resumen hecho por el software de {brand}. Las palabras del negocio arriba son las que valen.",
};
