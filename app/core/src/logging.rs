//! Logging that can't show personal data.
//!
//! Every log entry is one line of JSON on standard output. A request is logged by its ID and its
//! route template, never its address, so a token in a link never reaches a log. A contact value
//! lives in [`Redacted`], which prints a marker. Error reports to Sentry pass [`scrub_event`]
//! first. sqlx's own events hold SQL text, so a filter drops them. Only its slow-connection
//! warning, which is numbers only, gets through.
//!
//! Requirements: PRIV-016, PRIV-017, PRIV-028.

use std::fmt;
use std::sync::Arc;

use axum::extract::MatchedPath;
use axum::http::Request;
use sentry::protocol::{Breadcrumb, Context, Event, Stacktrace};
use serde::{Deserialize, Deserializer};
use thiserror::Error;
use tracing::{Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;

use crate::db_metrics::{ACQUIRE_TARGET, DbMetrics, STATEMENT_TARGET};
use crate::settings::{Environment, Settings, expose};

/// What a [`Redacted`] value and a scrubbed piece of text print instead.
pub const REDACTED: &str = "[redacted]";
/// The longest request ID, in characters, that a log line may carry. A caller can send its own ID,
/// so a long or odd one is replaced and never logged.
const MAX_REQUEST_ID: usize = 64;
/// The fewest digits in a row that a scrubbed text treats as a phone number. A shorter number,
/// such as a job number, stays readable. Longer ones that are not phones are hidden too, on
/// purpose.
const MIN_PHONE_DIGITS: usize = 7;
/// Sentry contexts that describe the machine, not a person; any other context
/// (such as the tracing fields of an error event) is dropped (PRIV-017).
const SYSTEM_CONTEXTS: &[&str] = &["os", "rust", "device", "runtime", "trace"];

/// A contact value (phone, email, name, address) that cannot print (PRIV-016, PRIV-028).
///
/// Contact fields deserialize straight into it; it has no `Serialize`, so it
/// cannot land in a JSON log either. Read it with [`Redacted::expose`] only
/// where the value is really needed (the vault, a confirmed and paid pick).
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Redacted<T>(T);

impl<T> Redacted<T> {
    /// Wraps a contact value.
    pub fn new(value: T) -> Self {
        Self(value)
    }

    /// The value itself; never pass it to a log, span, error or Sentry.
    pub fn expose(&self) -> &T {
        &self.0
    }
}

impl<T> fmt::Debug for Redacted<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

impl<T> fmt::Display for Redacted<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Redacted<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer).map(Self)
    }
}

/// Why logging could not start.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum LoggingError {
    /// `LAFTLY_SENTRY_DSN` does not parse as a DSN (its value is never shown).
    #[error("setting LAFTLY_SENTRY_DSN has an invalid value")]
    InvalidSentryDsn,
    /// Something installed a global subscriber before `init`.
    #[error("a global log subscriber is already installed")]
    AlreadyInstalled,
}

/// Keeps Sentry flushing until the process ends; hold it for the life of `main`.
#[must_use = "dropping the guard stops Sentry"]
pub struct LogGuard {
    _sentry: Option<sentry::ClientInitGuard>,
}

/// Installs the JSON log on stdout and, with a DSN, Sentry (PRIV-016, PRIV-017).
///
/// # Errors
///
/// An invalid DSN, or a subscriber already installed.
pub fn init(settings: &Settings) -> Result<LogGuard, LoggingError> {
    let sentry = match settings.sentry_dsn() {
        Some(dsn) => {
            let dsn = expose(dsn)
                .parse()
                .map_err(|_| LoggingError::InvalidSentryDsn)?;
            Some(sentry::init(sentry_options(dsn, settings.environment())))
        }
        None => None,
    };
    let sentry_layer = sentry
        .as_ref()
        .map(|_| sentry::integrations::tracing::ErrorLayer::new().with_filter(LevelFilter::ERROR));
    let metrics = crate::db_metrics::global();
    subscriber(settings.log_level(), std::io::stdout, &metrics)
        .with(sentry_layer)
        .try_init()
        .map_err(|_| LoggingError::AlreadyInstalled)?;
    Ok(LogGuard { _sentry: sentry })
}

/// The JSON layer: one line per event, `message` and `level` at the top level,
/// the enclosing spans (request ID, route template) under `spans` (PRIV-016).
pub fn json_layer<S, W>(writer: W) -> impl Layer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    tracing_subscriber::fmt::layer()
        .json()
        .flatten_event(true)
        .with_current_span(false)
        .with_span_list(true)
        .with_writer(writer)
}

/// The JSON log at `level` with its own filter, plus the database metrics layer feeding
/// `metrics` (PRIV-016): what `init` installs, before Sentry. A test passes its own
/// writer and counters to see exactly what the app would log and count.
pub fn subscriber<W>(
    level: Level,
    writer: W,
    metrics: &Arc<DbMetrics>,
) -> impl Subscriber + for<'a> LookupSpan<'a> + Send + Sync
where
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    tracing_subscriber::registry()
        .with(json_layer(writer).with_filter(json_filter(level)))
        .with(metrics.layer().with_filter(metrics_filter()))
}

/// The JSON layer's filter: `level` everywhere, no `sqlx::query` event at any level (its
/// fields hold SQL text), and from `sqlx::pool::acquire` only the slow-acquire WARN line,
/// whose fields are the wait and the threshold in seconds (SEC-001, PRIV-016).
#[must_use]
pub fn json_filter(level: Level) -> Targets {
    let level = LevelFilter::from_level(level);
    Targets::new()
        .with_default(level)
        .with_target(STATEMENT_TARGET, LevelFilter::OFF)
        .with_target(ACQUIRE_TARGET, level.min(LevelFilter::WARN))
}

/// The metrics layer's filter: sqlx's statement and acquire events at every level and nothing
/// else, because they are the only events the counters read.
#[must_use]
pub fn metrics_filter() -> Targets {
    Targets::new()
        .with_target(STATEMENT_TARGET, LevelFilter::TRACE)
        .with_target(ACQUIRE_TARGET, LevelFilter::TRACE)
}

/// Sentry's options: default PII off, no request bodies, the scrubber on every
/// event and breadcrumb, and every Sentry log record dropped, so no log body
/// is ever forwarded unscrubbed (PRIV-017).
pub fn sentry_options(dsn: sentry::types::Dsn, environment: Environment) -> sentry::ClientOptions {
    let mut options = sentry::ClientOptions::default();
    options.dsn = Some(dsn);
    options.environment = Some(environment.as_str().into());
    options.send_default_pii = false;
    options.max_request_body_size = sentry::MaxRequestBodySize::None;
    options.before_send = Some(Arc::new(|event| Some(scrub_event(event))));
    options.before_breadcrumb = Some(Arc::new(|crumb| Some(scrub_breadcrumb(crumb))));
    options.before_send_log = Some(Arc::new(|_log| None));
    options
}

/// The span for one HTTP request, for tower-http's `TraceLayer::make_span_with`
/// (PRIV-016, PRIV-028): the method, the matched route template and the
/// request ID, never the URI or query string. A canonical UUID is kept; an ID not short letters,
/// digits and dashes, or phone-shaped (no letter or 7+ digits) logs as `invalid`.
pub fn request_span<B>(request: &Request<B>) -> tracing::Span {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str);
    let request_id = request.headers().get("x-request-id").map_or("none", |id| {
        id.to_str()
            .ok()
            .filter(|id| is_safe_request_id(id))
            .unwrap_or("invalid")
    });
    tracing::info_span!("request", method = %request.method(), route, request_id)
}

fn is_safe_request_id(id: &str) -> bool {
    // PRIV-016: a canonical UUID is an application correlation ID, not a phone.
    if let Ok(uuid) = sqlx::types::Uuid::parse_str(id) {
        return uuid.hyphenated().to_string() == id.to_ascii_lowercase();
    }
    !id.is_empty()
        && id.len() <= MAX_REQUEST_ID
        && id.bytes().any(|byte| byte.is_ascii_alphabetic())
        && id.bytes().filter(u8::is_ascii_digit).count() < MIN_PHONE_DIGITS
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// Removes what may hold personal data from a Sentry event (PRIV-017): the
/// user, the request (URL, query, headers, cookies, body), the transaction
/// name (it may hold a raw path with a token), the server name, extra data,
/// every context but the system ones, the trace context's span description and
/// data, local variables in stack frames (raw ones too) and log parameters; and scrubs every
/// remaining text with [`scrub_text`].
#[must_use]
pub fn scrub_event(mut event: Event<'static>) -> Event<'static> {
    event.user = None;
    event.request = None;
    event.server_name = None;
    event.transaction = None;
    event.extra.clear();
    event
        .contexts
        .retain(|name, _| SYSTEM_CONTEXTS.contains(&name.as_str()));
    event.contexts.values_mut().for_each(clear_trace_context);
    scrub_option(&mut event.message);
    scrub_option(&mut event.culprit);
    if let Some(entry) = event.logentry.as_mut() {
        entry.message = scrub_text(&entry.message);
        entry.params.clear();
    }
    event
        .tags
        .values_mut()
        .for_each(|value| *value = scrub_text(value));
    for exception in &mut event.exception.values {
        scrub_option(&mut exception.value);
        exception.stacktrace.iter_mut().for_each(clear_frame_vars);
        exception
            .raw_stacktrace
            .iter_mut()
            .for_each(clear_frame_vars);
    }
    event.stacktrace.iter_mut().for_each(clear_frame_vars);
    for thread in &mut event.threads.values {
        thread.stacktrace.iter_mut().for_each(clear_frame_vars);
        thread.raw_stacktrace.iter_mut().for_each(clear_frame_vars);
    }
    event.breadcrumbs.values = event
        .breadcrumbs
        .values
        .drain(..)
        .map(scrub_breadcrumb)
        .collect();
    event
}

/// Scrubs a breadcrumb's message and drops its data (PRIV-017).
#[must_use]
pub fn scrub_breadcrumb(mut crumb: Breadcrumb) -> Breadcrumb {
    scrub_option(&mut crumb.message);
    crumb.data.clear();
    crumb
}

/// Replaces each word with an `@` (an email) and each run of seven or more
/// digits of any script, white space and number separators (a phone number)
/// with [`REDACTED`] (PRIV-017). It over-redacts long numbers such as dates on purpose; names
/// and streets cannot be told apart from text, which is why they travel as
/// [`Redacted`]. URL escapes are decoded only to recognize contact details. Never write the
/// decoded text back to a log: even an unrelated escape could turn into a line break.
#[must_use]
pub fn scrub_text(text: &str) -> String {
    if !text.contains('%') {
        return masked(text, in_number);
    }

    // A URL can contain several fields. Keep the original spelling of other words.
    let mut safe = String::with_capacity(text.len());
    for word in text.split_inclusive(char::is_whitespace) {
        if word.contains('@') || (word.contains('%') && has_encoded_contact(word)) {
            safe.push_str(&redact_word(word));
        } else {
            safe.push_str(word);
        }
    }
    // A number can span multiple words separated by both encoded and ordinary spaces.
    // When its original boundaries are ambiguous, withhold the whole entry.
    if safe.contains('%') && has_encoded_contact(&safe) {
        REDACTED.to_owned()
    } else {
        masked(&safe, in_number)
    }
}

/// Check each layer, including a URL nested inside another URL. Bound the work on long input.
fn has_encoded_contact(text: &str) -> bool {
    let mut current = text.to_owned();
    for _ in 0..3 {
        let next = decode_once(&current);
        if next == current {
            return false;
        }
        if masked(&next, in_number) != next {
            return true;
        }
        current = next;
    }
    // Further nested escapes are ambiguous. Keep them out of the log.
    decode_once(&current) != current
}

/// One pass of `%XX` decoding; a `%` not followed by two hex digits stays as it is.
fn decode_once(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        let escape = bytes.get(i + 1..i + 3).and_then(hex_byte);
        match (b, escape) {
            (b'%', Some(decoded)) => {
                out.push(decoded);
                i += 3;
            }
            _ => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The byte two ASCII hex digits spell, or `None` (a sign such as `+1` is not hex).
fn hex_byte(pair: &[u8]) -> Option<u8> {
    if !pair.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()
}

/// [`scrub_text`] for a person's own copy of her words: a phone number is only digits, spaces and
/// `+-().`, so her dates ("12/24/2026") and amounts ("1200, 950, 750") stay (PRIV-031).
#[must_use]
pub fn scrub_own_text(text: &str) -> String {
    masked(text, |c| c.is_ascii_digit() || "+-(). ".contains(c))
}

/// `text` with its emails and its runs of seven or more digits masked, a run being the characters
/// `in_run` takes.
fn masked(text: &str, in_run: impl Fn(char) -> bool) -> String {
    let emails_gone: String = text
        .split_inclusive(char::is_whitespace)
        .map(|word| {
            if word.contains('@') {
                redact_word(word)
            } else {
                word.to_owned()
            }
        })
        .collect();
    let mut out = String::with_capacity(emails_gone.len());
    let mut run = String::new();
    for c in emails_gone.chars() {
        if in_run(c) {
            run.push(c);
            continue;
        }
        flush_run(&mut out, &mut run);
        out.push(c);
    }
    flush_run(&mut out, &mut run);
    out
}

/// Whether `c` may stand inside a number: a digit of any script, white space, a dash or another
/// separator, or a mark that draws nothing.
fn in_number(c: char) -> bool {
    c.is_numeric()
        || c.is_whitespace()
        || crate::text_fold::is_dash(c)
        || crate::text_fold::is_invisible(c)
        || "+().,/_".contains(c)
}

fn redact_word(word: &str) -> String {
    let trimmed = word.trim_end();
    format!("{REDACTED}{}", &word[trimmed.len()..])
}

fn flush_run(out: &mut String, run: &mut String) {
    if run.chars().filter(|c| c.is_numeric()).count() >= MIN_PHONE_DIGITS {
        // The space, comma, slash or underscore around the number belongs to the text beside it.
        let beside = |c: char| c.is_whitespace() || ",/_".contains(c);
        let start = run.len() - run.trim_start_matches(beside).len();
        let end = run.trim_end_matches(beside).len();
        out.push_str(&run[..start]);
        out.push_str(REDACTED);
        out.push_str(&run[end..]);
    } else {
        out.push_str(run);
    }
    run.clear();
}

fn scrub_option(text: &mut Option<String>) {
    if let Some(value) = text.as_mut() {
        *value = scrub_text(value);
    }
}

/// A span's description can hold a raw URI and its data any span field (PRIV-017).
fn clear_trace_context(context: &mut Context) {
    if let Context::Trace(trace) = context {
        trace.description = None;
        trace.data.clear();
    }
}

fn clear_frame_vars(stacktrace: &mut Stacktrace) {
    stacktrace
        .frames
        .iter_mut()
        .for_each(|frame| frame.vars.clear());
}

/// Map a failed SQL operation to the same error the caller would return, keeping a safe
/// diagnostic at the call site. Apply this after handling expected outcomes such as a
/// duplicate submission. The database message and detail can include the entire row.
#[track_caller]
pub fn database_failure<E>(fallback: E) -> impl FnOnce(sqlx::Error) -> E {
    let caller = std::panic::Location::caller();
    move |error| {
        let database = error.as_database_error();
        let code = database.and_then(|db| db.code());
        let state = code.as_deref().filter(|s| {
            s.len() == 5
                && s.bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        });
        let constraint = database
            .and_then(|db| db.constraint())
            .and_then(known_constraint);
        tracing::warn!(
            source_file = caller.file(),
            source_line = caller.line(),
            sqlstate = state,
            constraint,
            "database operation failed"
        );
        fallback
    }
}

/// Only emit constraint names declared in the bundled migrations. Never echo arbitrary
/// identifiers supplied in an error response.
fn known_constraint(name: &str) -> Option<&'static str> {
    use std::collections::HashSet;
    use std::sync::LazyLock;

    static NAMES: LazyLock<HashSet<&'static str>> = LazyLock::new(constraint_names);
    NAMES.get(name).copied()
}

/// Build the set once from the static migration source, ignoring line comments.
fn constraint_names() -> std::collections::HashSet<&'static str> {
    use std::collections::HashSet;
    let mut names = HashSet::new();
    for migration in crate::db::MIGRATOR.iter() {
        let mut words = migration
            .sql
            .as_str()
            .lines()
            .map(|line| line.split_once("--").map_or(line, |(sql, _)| sql))
            .flat_map(str::split_ascii_whitespace);
        while let Some(word) = words.next() {
            if word.eq_ignore_ascii_case("constraint")
                && let Some(id) = words.next()
                && id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c == b'_' || c.is_ascii_digit())
            {
                names.insert(id);
            }
        }
    }
    names
}
