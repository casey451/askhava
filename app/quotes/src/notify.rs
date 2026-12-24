//! The homeowner texts about quotes: the first-quote text, the quote-count updates and their
//! 3-hour gap, the LIST text and the cards-out text (TXT-016, TXT-017, TXT-031 to TXT-033,
//! WORD-011, PICK-002, PICK-003; D-1190 to D-1194).
//!
//! This module only builds words and decides when a quote text is due; it sends nothing and holds
//! no homeowner detail. `intake` (T048) finds the homeowner, her language and phone zones, fills the
//! private quote-page link (never kept here, SEC-037), applies quiet hours and queues the outbox
//! row. Every fixed sentence is a `messaging` template (`first_quote`, `quote_update`, `quote_list`,
//! `quote_list_which`, `request_out` and its `request_out_*` additions), in English and Spanish.
//!
//! A quote's amount and period are printed exactly as the business stored them: this module has no
//! conversion, rounding or suggestion (WORD-011, D-358). The first-quote text carries no amount at
//! all; the amounts are in the LIST text and on the quote card (D-1191).

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use laftly_core::api::brand;
use laftly_messaging::api::{Language, Text, render};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::intake::{DayPart, Period, Price};
use crate::models::{self, ListRow, QuotesError};

/// The least gap between two quote texts on one job, measured from the delivery of the previous
/// one (TXT-017, D-012). The gap is a setting; this is its default.
pub const UPDATE_GAP: SignedDuration = SignedDuration::from_hours(3);
/// The most quotes in one LIST text (TXT-031).
pub const LIST_PAGE: usize = 10;
/// The default for "a card went to 1 or 2 businesses" (TXT-032, a setting).
pub const SLOW_AT_MOST: u32 = 2;
/// The clock Laftly states every time in (TXT-033).
const ARIZONA: &str = "America/Phoenix";

/// The opening every template in `language` begins with, `<short_name>: ` from the brand file;
/// a joined text keeps it once (WORD-008, D-1932).
fn prefix(language: Language) -> String {
    let short = match language {
        Language::En => brand().short_name(),
        Language::Es => brand().es().short_name(),
    };
    format!("{short}: ")
}

/// The language a homeowner is texted in: her own, and whether Spanish conversations are on
/// (TXT-039). The same rule `messaging::api::render` applies to each template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reader {
    /// The language she chose.
    pub wanted: Language,
    /// The owner-portal "Spanish conversations" setting.
    pub spanish_on: bool,
}

impl Reader {
    /// The language the texts come out in.
    #[must_use]
    pub fn language(self) -> Language {
        if self.wanted == Language::Es && self.spanish_on {
            Language::Es
        } else {
            Language::En
        }
    }
}

/// A job's quotes now (TXT-017, D-7644).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotesIn {
    /// Those her page shows: confirmed and not withdrawn.
    pub shown: u32,
    /// Every quote ever confirmed, one withdrawn or edited since included, so it never falls and a
    /// new quote always raises it.
    pub confirmed: u32,
}

/// The previous quote text on a job: when it was delivered and what it counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// The delivery time of the first-quote or update text (TXT-017).
    pub at: Timestamp,
    /// The confirmed quotes in when that text went ([`QuotesIn::confirmed`]; 1 for the first).
    pub confirmed: u32,
}

/// What the homeowner is due to be told about quotes now (TXT-016, TXT-017).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// No quote to show, or none new since the last text.
    Nothing,
    /// The first quote is in and no quote text has gone: send the TXT-016 text.
    First,
    /// A new quote is in and the gap has passed: send the update telling of these.
    Update(QuotesIn),
    /// A new quote is in but the gap has not passed; try again at `until`.
    Held {
        /// The earliest delivery time of the next update.
        until: Timestamp,
    },
}

/// TXT-016, TXT-017, D-012, D-7644: the first quote gets the first-quote text; after it, a new quote
/// is any rise in the job's confirmed quotes, ones later withdrawn included, so one that replaces
/// a withdrawn quote is told too (L-3032). Updates go at most once
/// per [`UPDATE_GAP`] from the previous text's delivery (the first-quote text counts as the
/// previous text, D-1190), 2:59:59 later is held and 3:00:00 later is sent.
#[must_use]
pub fn notice(quotes: QuotesIn, previous: Option<Sent>, now: Timestamp) -> Notice {
    let Some(last) = previous else {
        return if quotes.shown == 0 {
            Notice::Nothing
        } else {
            Notice::First
        };
    };
    if quotes.shown == 0 || quotes.confirmed <= last.confirmed {
        return Notice::Nothing;
    }
    let due = last.at.saturating_add(UPDATE_GAP).unwrap_or(last.at);
    if now < due {
        Notice::Held { until: due }
    } else {
        Notice::Update(quotes)
    }
}

/// TXT-016, TXT-017: [`notice`] for the job's quotes now.
///
/// # Errors
///
/// [`QuotesError::Database`].
pub async fn notice_for(
    db: &mut PgConnection,
    job: Uuid,
    previous: Option<Sent>,
    now: Timestamp,
) -> Result<Notice, QuotesError> {
    let quotes = crate::count_update::quotes_in(db, job).await?;
    Ok(notice(quotes, previous, now))
}

/// Renders one template for `reader`.
fn text(id: &str, reader: Reader, values: &[(&str, &str)]) -> Result<Text, QuotesError> {
    render(id, reader.wanted, reader.spanish_on, values).map_err(|_| QuotesError::Text)
}

/// TXT-016, D-290, D-438: "Your first quote for request <n> is in", the free line, the introduction
/// fee line, the LIST line before the link, the private page `link` and "Terms (18+)". No amount.
///
/// # Errors
///
/// [`QuotesError::Text`].
pub fn first_quote_text(reader: Reader, job: &str, link: &str) -> Result<String, QuotesError> {
    Ok(text("first_quote", reader, &[("job", job), ("link", link)])?.body)
}

/// The numbers a quote-count update tells (TXT-017, TXT-032).
#[derive(Debug, Clone, Copy)]
pub struct Counts<'a> {
    /// The request number.
    pub job: &'a str,
    /// How many quotes are in (<k>).
    pub quoted: u32,
    /// How many businesses the card went to, as CARD-019 counts them (<N>).
    pub sent: u32,
}

/// TXT-017, TXT-032: "You now have <k> quotes ... <k> of <N> businesses have quoted so far" and the
/// page `link`; one quote has its own words (D-7644).
///
/// # Errors
///
/// [`QuotesError::Text`].
pub fn update_text(reader: Reader, counts: Counts<'_>, link: &str) -> Result<String, QuotesError> {
    let (quoted, sent) = (counts.quoted.to_string(), counts.sent.to_string());
    let values = [
        ("job", counts.job),
        ("quoted", &quoted),
        ("count", &sent),
        ("link", link),
    ];
    let template = match counts.quoted {
        1 => "quote_update_one",
        _ => "quote_update",
    };
    let used = values
        .iter()
        .filter(|(k, _)| counts.quoted != 1 || *k != "quoted");
    let used: Vec<_> = used.copied().collect();
    Ok(text(template, reader, &used)?.body)
}

/// A pickable quote as the LIST text states it (TXT-031).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The business's name.
    pub name: String,
    /// The price exactly as the business stored it (PICK-002).
    pub price: Price,
    /// The earliest visit the business gave.
    pub earliest_visit: Option<(Date, DayPart)>,
}

/// The dollars of `cents`, whole when there are no cents: "$40", "$1,250", "$40.50".
fn money(cents: u64) -> String {
    let (dollars, rest) = (cents / 100, cents % 100);
    let digits = dollars.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if rest == 0 {
        format!("${out}")
    } else {
        format!("${out}.{rest:02}")
    }
}

/// "per visit", "per week" ... in the reader's language.
fn per(period: Period, es: bool) -> &'static str {
    let (en, sp) = match period {
        Period::Visit => ("per visit", "por visita"),
        Period::Week => ("per week", "por semana"),
        Period::Month => ("per month", "por mes"),
        Period::Quarter => ("per quarter", "por trimestre"),
        Period::Year => ("per year", "por año"),
    };
    if es { sp } else { en }
}

/// WORD-011, D-358: the amount and period as the business stated them, nothing converted, rounded
/// or added. A tier's name is the business's own (it passed the PICK-007 bounce).
fn amount(price: &Price, es: bool) -> String {
    let (to, setup, site) = if es {
        (
            " a ",
            "más {} de instalación única",
            "rango por confirmar en el sitio",
        )
    } else {
        (
            " to ",
            "plus {} one-time setup",
            "Range to be confirmed on site",
        )
    };
    match price {
        Price::Firm(c) => money(*c),
        Price::Range { low, high, on_site } => {
            let base = format!("{}{to}{}", money(*low), money(*high));
            if *on_site {
                format!("{base}, {site}")
            } else {
                base
            }
        }
        Price::Monthly {
            cents,
            period,
            setup: s,
        } => {
            let base = format!("{} {}", money(*cents), per(*period, es));
            s.map_or(base.clone(), |s| {
                format!("{base}, {}", setup.replace("{}", &money(s)))
            })
        }
        Price::Tiers(t) => t
            .iter()
            .map(|(n, c)| format!("{n} {}", money(*c)))
            .collect::<Vec<_>>()
            .join("; "),
        Price::VisitFee(c) => format!(
            "{} {}",
            money(*c),
            if es { "por la visita" } else { "visit fee" }
        ),
        Price::Hourly { rate, hours } => hourly(*rate, *hours, es),
    }
}

/// An hourly rate with the hours the business estimated, if any (FEE-043).
fn hourly(rate: u64, hours: Option<(u32, u32)>, es: bool) -> String {
    let base = format!(
        "{} {}",
        money(rate),
        if es { "por hora" } else { "per hour" }
    );
    let (about, unit) = if es {
        ("unas", "horas")
    } else {
        ("about", "hours")
    };
    match hours {
        None => base,
        Some((lo, hi)) if lo == hi => format!("{base}, {about} {lo} {unit}"),
        Some((lo, hi)) => {
            let to = if es { "a" } else { "to" };
            format!("{base}, {about} {lo} {to} {hi} {unit}")
        }
    }
}

/// "Nov 9" ("9 nov" in Spanish), the day of `date` (TXT-031, PICK-040, PICK-051).
fn month_day(date: Date, es: bool) -> String {
    const EN: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const ES: [&str; 12] = [
        "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
    ];
    let i = usize::try_from(date.month() - 1)
        .unwrap_or_default()
        .min(11);
    if es {
        format!("{} {}", date.day(), ES[i])
    } else {
        format!("{} {}", EN[i], date.day())
    }
}

/// "Nov 9, evening" in the reader's language (TXT-031, PICK-040).
fn visit(date: Date, part: DayPart, es: bool) -> String {
    let parts = if es {
        ["mañana", "tarde", "noche", "esta noche"]
    } else {
        ["morning", "afternoon", "evening", "tonight"]
    };
    format!("{}, {}", month_day(date, es), parts[part as usize])
}

/// PICK-051, TXT-033: "Updated Nov 3, 9:15 a.m. Arizona time" ("Actualizada el 3 nov, 9:15 a.m.
/// hora de Arizona"), the line an edited quote shows on the quote page and its card. Arizona keeps
/// UTC-7 all year, so the time needs no zone database and can't fail.
#[must_use]
pub fn updated_line(at: Timestamp, es: bool) -> String {
    let az = at.to_zoned(jiff::tz::TimeZone::fixed(jiff::tz::offset(-7)));
    let day = month_day(az.date(), es);
    if es {
        format!("Actualizada el {day}, {} hora de Arizona", clock(&az))
    } else {
        format!("Updated {day}, {} Arizona time", clock(&az))
    }
}

/// One LIST line: its number, the business, the amount and the earliest visit (TXT-031).
fn list_line(n: usize, item: &Listed, es: bool) -> String {
    let head = format!("{n}. {}: {}.", item.name, amount(&item.price, es));
    match item.earliest_visit {
        Some((d, p)) => {
            let label = if es {
                "Primera visita:"
            } else {
                "Earliest visit:"
            };
            format!("{head} {label} {}.", visit(d, p, es))
        }
        None => head,
    }
}

/// One numbered LIST line: a pickable quote, or a withdrawn one's number (PICK-051).
enum Line {
    /// A quote she can pick.
    Quote(Listed),
    /// A quote its business withdrew: its number and "Withdrawn by the business", no name or price.
    Withdrawn,
}

/// PICK-051, TXT-001: "2. Withdrawn by the business." ("2. Retirada por el negocio.").
fn withdrawn_line(n: usize, es: bool) -> String {
    if es {
        format!("{n}. Retirada por el negocio.")
    } else {
        format!("{n}. Withdrawn by the business.")
    }
}

/// TXT-031, PICK-051: the LIST texts for `lines`, each with its own number, at most [`LIST_PAGE`]
/// lines a text, each text ending with the "2 YES" line, the share sentence and the Terms line. A
/// text with no pickable line is not sent (its lines are all withdrawn quotes, still shown on the
/// quote page), so a "2 YES" line never goes with nothing to pick; no pickable line makes no text.
fn numbered_texts(
    reader: Reader,
    job: &str,
    lines: &[(usize, Line)],
) -> Result<Vec<String>, QuotesError> {
    let es = reader.language() == Language::Es;
    lines
        .chunks(LIST_PAGE)
        .filter(|chunk| chunk.iter().any(|(_, l)| matches!(l, Line::Quote(_))))
        .map(|chunk| {
            let words: Vec<String> = chunk
                .iter()
                .map(|(n, line)| match line {
                    Line::Quote(item) => list_line(*n, item, es),
                    Line::Withdrawn => withdrawn_line(*n, es),
                })
                .collect();
            let head = text("quote_list", reader, &[("job", job)])?.body;
            let end = text("quote_list_end", reader, &[])?.body;
            let end = end.strip_prefix(&prefix(reader.language())).unwrap_or(&end);
            Ok(format!("{head}\n{}\n{end}", words.join("\n")))
        })
        .collect()
}

/// TXT-031, D-239, D-290, D-358, D-420, D-443, D-446: the pickable quotes in the order given (arrival
/// order), numbered from 1, at most [`LIST_PAGE`] to a text; every text ends with the "2 YES" line,
/// the share sentence and the Terms line (PICK-016). Twelve quotes make two texts, numbered 1 to 10
/// and 11 to 12. No quotes make no text.
///
/// # Errors
///
/// [`QuotesError::Text`].
pub fn list_texts_from(
    reader: Reader,
    job: &str,
    items: &[Listed],
) -> Result<Vec<String>, QuotesError> {
    let lines: Vec<(usize, Line)> = items
        .iter()
        .enumerate()
        .map(|(i, item)| (i + 1, Line::Quote(item.clone())))
        .collect();
    numbered_texts(reader, job, &lines)
}

/// OPS-036, PRIV-030: the first available LIST quote in shown order for the owner's
/// HELP email. Keep its number, amount and visit, never a business name, package
/// label or note. A history of withdrawn or unavailable quotes differs from no quotes.
///
/// # Errors
///
/// [`QuotesError::Database`] when the quote rows cannot be read or decoded.
pub async fn help_quote_summary(db: &mut PgConnection, job: Uuid) -> Result<String, QuotesError> {
    let rows = models::list_rows(db, job).await?;
    if rows.is_empty() {
        return Ok("none yet".to_owned());
    }
    for (number, row) in rows {
        let ListRow::Pickable(quote) = row else {
            continue;
        };
        let price = match &quote.price {
            Price::Tiers(tiers) => tiers
                .iter()
                .map(|(_, cents)| money(*cents))
                .collect::<Vec<_>>()
                .join("; "),
            other => amount(other, false),
        };
        let line = format!("{number}. {price}.");
        return Ok(match quote.earliest_visit {
            Some((d, part)) => format!("{line} Earliest visit: {}.", visit(d, part, false)),
            None => line,
        });
    }
    Ok("none available".to_owned())
}

/// TXT-031, PICK-002, PICK-051, PICK-008, D-084, D-2632: the LIST texts for the job's confirmed
/// quotes in shown-number order, each line numbered by the quote's shown number, which never
/// changes (the number "<n> YES" picks, T564):
/// a quote marked unavailable is left out with its number skipped, a withdrawn one keeps its line
/// as "Withdrawn by the business" with no name or price, and each pickable one is named from
/// `names` (a withdrawn one needs no name). A text whose lines are all withdrawn is not sent, so no
/// pickable quote makes no text.
///
/// # Errors
///
/// [`QuotesError::Database`], or [`QuotesError::Business`] when a pickable quote's business has no
/// name in `names`, or [`QuotesError::Text`].
pub async fn list_texts(
    db: &mut PgConnection,
    (job_id, job): (Uuid, &str),
    reader: Reader,
    names: &[(Uuid, String)],
) -> Result<Vec<String>, QuotesError> {
    let rows = models::list_rows(db, job_id).await?;
    let mut lines = Vec::new();
    for (number, row) in rows {
        let line = match row {
            ListRow::Unavailable => continue,
            ListRow::Withdrawn => Line::Withdrawn,
            ListRow::Pickable(p) => {
                let name = names.iter().find(|(id, _)| *id == p.business);
                Line::Quote(Listed {
                    name: name.ok_or(QuotesError::Business)?.1.clone(),
                    price: p.price,
                    earliest_visit: p.earliest_visit,
                })
            }
        };
        let number = usize::try_from(number).map_err(|_| QuotesError::Database)?;
        lines.push((number, line));
    }
    numbered_texts(reader, job, &lines)
}

/// TXT-031, PICK-035, PICK-046, PICK-008, D-3579, D-2632: the job's pickable quotes as
/// `(number, line)` pairs in shown-number order, the shown number "<n> YES" picks (as in
/// [`list_texts`], T564) and the
/// line the TXT-031 line alone in `language`, with no heading, "2 YES" line or footer; an
/// unavailable or withdrawn quote gives no pair. `intake`'s PICK-046 text keeps the numbers
/// `picks::api::lapse_plan` leaves her, so the lapsed business's own line never shows.
///
/// # Errors
///
/// [`QuotesError::Database`], or [`QuotesError::Business`] when a pickable quote's business has no
/// name in `names`.
pub async fn list_lines(
    db: &mut PgConnection,
    job_id: Uuid,
    language: Language,
    names: &[(Uuid, String)],
) -> Result<Vec<(u32, String)>, QuotesError> {
    let rows = models::list_rows(db, job_id).await?;
    let mut lines = Vec::new();
    for (number, row) in rows {
        let ListRow::Pickable(p) = row else {
            continue;
        };
        let name = names.iter().find(|(id, _)| *id == p.business);
        let item = Listed {
            name: name.ok_or(QuotesError::Business)?.1.clone(),
            price: p.price,
            earliest_visit: p.earliest_visit,
        };
        let n = usize::try_from(number).map_err(|_| QuotesError::Database)?;
        lines.push((number, list_line(n, &item, language == Language::Es)));
    }
    Ok(lines)
}

/// TXT-031, D-239: with more than one job in Quotes ready the homeowner is first asked which job,
/// with one of her request numbers (`example`) as the example (D-1192).
///
/// # Errors
///
/// [`QuotesError::Text`].
pub fn which_job_text(reader: Reader, example: &str) -> Result<String, QuotesError> {
    Ok(text("quote_list_which", reader, &[("job", example)])?.body)
}

/// A zone's name in a time: "Mountain", "Central" ... or its own abbreviation for any other zone.
fn zone_name(zone: &str, es: bool, at: &jiff::Zoned) -> String {
    let (en, sp) = match zone {
        "America/New_York" => ("Eastern", "Este"),
        "America/Chicago" => ("Central", "Central"),
        "America/Denver" => ("Mountain", "Montaña"),
        "America/Los_Angeles" => ("Pacific", "Pacífico"),
        "America/Anchorage" => ("Alaska", "Alaska"),
        "Pacific/Honolulu" => ("Hawaii", "Hawái"),
        _ => return at.strftime("%Z").to_string(),
    };
    (if es { sp } else { en }).to_owned()
}

/// "8 a.m." or "5:30 p.m.", the clock of `at`.
fn clock(at: &jiff::Zoned) -> String {
    let (h, m) = (at.hour(), at.minute());
    let hour = match h % 12 {
        0 => 12,
        n => n,
    };
    let half = if h < 12 { "a.m." } else { "p.m." };
    if m == 0 {
        format!("{hour} {half}")
    } else {
        format!("{hour}:{m:02} {half}")
    }
}

/// TXT-033, D-293: `at` as Arizona time, plus the clock time in each of the recipient's area-code
/// `zones` that shows a different one: "5 p.m. Arizona time (6 p.m. Mountain)".
///
/// # Errors
///
/// [`QuotesError::Text`] when a time zone is unknown.
pub fn arizona_time(at: Timestamp, zones: &[String], es: bool) -> Result<String, QuotesError> {
    let az = at.in_tz(ARIZONA).map_err(|_| QuotesError::Text)?;
    let label = if es {
        "hora de Arizona"
    } else {
        "Arizona time"
    };
    let mut out = format!("{} {label}", clock(&az));
    let mut others: Vec<String> = Vec::new();
    for zone in zones {
        let local = at.in_tz(zone).map_err(|_| QuotesError::Text)?;
        let shown = format!("{} {}", clock(&local), zone_name(zone, es, &local));
        if clock(&local) != clock(&az) && !others.contains(&shown) {
            others.push(shown);
        }
    }
    if !others.is_empty() {
        out = format!("{out} ({})", others.join(", "));
    }
    Ok(out)
}

/// What the cards-out text tells (TXT-032).
#[derive(Debug, Clone, Copy)]
pub struct CardsOut<'a> {
    /// The request number.
    pub job: &'a str,
    /// The businesses the card went to, as CARD-019 counts them (<N>).
    pub count: u32,
    /// The trade's name, as the card says it.
    pub trade: &'a str,
    /// When quiet hours let the cards go, when they hold them (D-241).
    pub held_until: Option<Timestamp>,
    /// The job was answered "Today, it's urgent" (D-292).
    pub today: bool,
    /// "Quotes may be slow" shows for 1 up to this many businesses ([`SLOW_AT_MOST`], a setting).
    pub slow_at_most: u32,
}

/// TXT-032, TXT-033, D-241, D-292, D-435: "Request <n> is out to <N> <trade> businesses ...", then
/// "It goes out at <time>." when quiet hours hold the cards, the "pick as soon as the first quote
/// arrives" lines for a "Today" job and "Quotes may be slow with only <N> on Laftly so far." for
/// a small count. Each time is Arizona time, with the recipient's `zones` clock beside it when it
/// differs.
///
/// # Errors
///
/// [`QuotesError::Text`].
pub fn cards_out_text(
    reader: Reader,
    out: &CardsOut<'_>,
    zones: &[String],
) -> Result<String, QuotesError> {
    let count = out.count.to_string();
    let base = [("job", out.job), ("count", &count), ("trade", out.trade)];
    let mut parts = vec![text("request_out", reader, &base)?];
    if let Some(until) = out.held_until {
        let time = arizona_time(until, zones, reader.language() == Language::Es)?;
        parts.push(text("request_out_held", reader, &[("time", &time)])?);
    }
    if out.today {
        parts.push(text("request_out_today", reader, &[])?);
    }
    if (1..=out.slow_at_most).contains(&out.count) {
        parts.push(text("request_out_slow", reader, &[("count", &count)])?);
    }
    let opening = prefix(reader.language());
    let bodies: Vec<&str> = parts
        .iter()
        .map(|t| t.body.strip_prefix(&opening).unwrap_or(&t.body))
        .collect();
    Ok(format!("{opening}{}", bodies.join(" ")))
}
