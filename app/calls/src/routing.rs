//! Decides who an incoming call to a masked number reaches.
//!
//! [`route_with`] is the rule with no database. A known caller with exactly one open line on the
//! number is connected. Anyone else must enter that job's 4-digit PIN: 3 tries a call and 6 a day,
//! then a hang-up and one High [`PIN_ALERT`]. After two wrong tries, a linked phone of the paid
//! business may hear the first name and street, and must confirm. [`answer_call`] reads what the
//! rule needs. Prompts are spoken words that wait [`PinWait`] and repeat once, so a relay operator
//! can keep up.
//!
//! Requirements: CALL-003, CALL-004, CALL-005, CALL-013, CALL-023, CALL-025.

use laftly_businesses::api::phone_standing;
use laftly_core::api::SettingsError;
use laftly_core::api::database_failure;
use laftly_messaging::api::{OutboxError, sender_line};
use laftly_ops::api::{NewAlert, Severity, raise_alert};
use laftly_privacy::api::{Readback, Vault, find_by_phone, read_for_readback};
use secrecy::{ExposeSecret, SecretString};
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::lifecycle::{PhoneStanding, gate};
use crate::models::{CallsError, contact_error};

/// PIN tries one call may make (CALL-025).
pub const TRIES_PER_CALL: u8 = 3;
/// PIN tries one calling number may make on one pool number in a day (CALL-025).
pub const TRIES_PER_DAY: u8 = 6;
/// Wrong tries after which a linked, A-attested caller hears the read-back (CALL-005).
pub const READBACK_AFTER: u8 = 2;
/// The High alert raised when a call is hung up for too many PIN tries (CALL-025).
pub const PIN_ALERT: &str = "calls.pin_tries_exceeded";

/// The STIR/SHAKEN attestation the carrier gave the call: how sure it is that the caller owns the
/// number shown. Anything below full trust may still use a PIN, but never hears a read-back
/// (CALL-025).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attestation {
    /// Full attestation: the carrier knows the caller and the number.
    A,
    /// Partial, gateway or missing: PIN routing only, never a read-back.
    Other,
}

impl Attestation {
    /// Reads the carrier's attestation value (`A`, `B`, `C`, or none); only `A` is [`Self::A`].
    #[must_use]
    pub fn parse(value: Option<&str>) -> Self {
        match value.map(str::trim) {
            Some("A") => Self::A,
            _ => Self::Other,
        }
    }
}

/// A job's 4-digit PIN. `Debug` hides the digits.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct JobPin(u16);

impl std::fmt::Debug for JobPin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("JobPin(****)")
    }
}

impl JobPin {
    /// Exactly four ASCII digits, else `None` (CALL-003).
    #[must_use]
    pub fn parse(digits: &str) -> Option<Self> {
        let ok = digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit());
        ok.then(|| digits.parse().ok().map(Self)).flatten()
    }

    /// The four digits, for the business portal and the release (CALL-003).
    #[must_use]
    pub fn digits(self) -> String {
        format!("{:04}", self.0)
    }

    /// The PIN numbered `n`, when `n` is below 10,000.
    pub(crate) fn from_number(n: u16) -> Option<Self> {
        (n < 10_000).then_some(Self(n))
    }
}

/// Who is calling, as the sender directory and the vault know the number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Party {
    /// A main or staff phone linked to this business.
    Business(Uuid),
    /// The homeowner with this vault contact ID.
    Homeowner(Uuid),
    /// A number neither knows.
    Unlinked,
}

/// One open line on the called pool number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutedLine {
    /// The line's `calls.number_pool` ID.
    pub line: Uuid,
    /// The homeowner's vault contact ID.
    pub homeowner: Uuid,
    /// The connected business.
    pub business: Uuid,
}

/// One turn of a call, as the voice handler tracks it (CALL-025).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallTurn {
    /// The carrier's attestation.
    pub attestation: Attestation,
    /// Wrong tries already made on this call.
    pub tries_call: u8,
    /// Tries already made today from this number on this pool number.
    pub tries_today: u8,
    /// The PIN entered this turn, if any.
    pub entered: Option<JobPin>,
}

/// What the line does next (CALL-003 to CALL-005, CALL-025).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Bridge to this line.
    Connect(Uuid),
    /// Ask for the 4-digit PIN.
    AskPin,
    /// Wrong PIN: say so and ask again.
    WrongPin,
    /// Read back this line's first name and street; connect only on the caller's confirm.
    ReadBack(Uuid),
    /// Too many tries: hang up and raise one alert.
    HangUp,
    /// The number used its tries today: refused before any prompt.
    Refuse,
}

/// The lines `party` may reach without a PIN: its own when it has any, else none.
fn own_lines(party: Party, lines: &[RoutedLine]) -> Vec<RoutedLine> {
    let mine = |l: &&RoutedLine| match party {
        Party::Business(b) => l.business == b,
        Party::Homeowner(h) => l.homeowner == h,
        Party::Unlinked => false,
    };
    lines.iter().filter(mine).copied().collect()
}

/// Decides one turn of a call, with no database (CALL-003, CALL-004, CALL-005, CALL-025).
///
/// `lines` are the open lines on the number called, in the order they were given out. `pin_of`
/// gives a line's stored PIN; a line without one can't be reached by PIN. The rules, in order:
///
/// 1. A caller with exactly one open line of their own on the number is connected.
/// 2. A number that used its [`TRIES_PER_DAY`] tries today is refused before any prompt.
/// 3. With no digits yet, the caller is asked for the PIN.
/// 4. A PIN that fits one line connects it. A caller with lines of their own can only reach
///    those; anyone else is checked against every line on the number.
/// 5. The third wrong try of the call, or the sixth of the day, hangs up and raises one alert.
/// 6. After the second wrong try, a linked phone of a business hears the first name and street of
///    its newest line, and is connected only if it confirms. The carrier must vouch for the
///    caller's number ([`Attestation::A`]), because a phone number is easy to fake.
/// 7. Any other wrong PIN is said to be wrong, and asked for again.
///
/// A wrong PIN never connects. A line opens only when a pick was paid or free, so the business in
/// rule 6 is always the one the homeowner picked.
#[must_use]
pub fn route_with(
    party: Party,
    lines: &[RoutedLine],
    turn: CallTurn,
    pin_of: impl Fn(&RoutedLine) -> Option<JobPin>,
) -> Step {
    route_rule(party, lines, (turn, false), pin_of)
}

/// [`route_with`] for a turn that may already have been asked for a PIN (CALL-003, CALL-004,
/// CALL-005, CALL-025). `required` is true for a signed Try callback (`try_no >=
/// 1`): the call was asked for a PIN, so the single-own-line shortcut never applies, only the line
/// whose PIN matches connects, and missing digits are a counted wrong try that never reads back.
pub(crate) fn route_rule(
    party: Party,
    lines: &[RoutedLine],
    (turn, required): (CallTurn, bool),
    pin_of: impl Fn(&RoutedLine) -> Option<JobPin>,
) -> Step {
    let mine = own_lines(party, lines);
    if let ([only], false) = (mine.as_slice(), required) {
        return Step::Connect(only.line);
    }
    if turn.tries_today >= TRIES_PER_DAY {
        return Step::Refuse;
    }
    if turn.entered.is_none() && !required {
        return Step::AskPin;
    }
    let reach = if mine.is_empty() { lines } else { &mine };
    let hits: Vec<_> = reach
        .iter()
        .filter(|l| turn.entered.is_some() && pin_of(l) == turn.entered)
        .collect();
    if let [hit] = hits.as_slice() {
        return Step::Connect(hit.line);
    }
    let (call, day) = (
        turn.tries_call.saturating_add(1),
        turn.tries_today.saturating_add(1),
    );
    if call >= TRIES_PER_CALL || day >= TRIES_PER_DAY {
        return Step::HangUp;
    }
    let paid = (matches!(party, Party::Business(_)) && turn.entered.is_some())
        .then(|| mine.last())
        .flatten();
    match paid {
        Some(line) if call == READBACK_AFTER && turn.attestation == Attestation::A => {
            Step::ReadBack(line.line)
        }
        _ => Step::WrongPin,
    }
}

/// The setting for how long each PIN prompt waits for digits, in seconds (CALL-013).
pub const PIN_WAIT_KEY: &str = "LAFTLY_PIN_WAIT_SECONDS";
/// The shortest wait CALL-013 allows and the default: a 711 relay operator needs the time.
pub const PIN_WAIT_MIN: u32 = 10;
/// The longest wait the setting accepts, Twilio's longest `Gather` timeout.
const PIN_WAIT_MAX: u32 = 60;
/// The spoken PIN prompt: words only, never a tone, for 711 relay (CALL-013).
pub const PIN_PROMPT: &str = "Please enter the 4 digit PIN you were given. Take your time.";
/// Said before the call ends when no digits came after the repeat (CALL-013).
pub const PIN_GOODBYE: &str =
    "We didn't get a PIN, so we'll hang up now. You can call back to try again. Goodbye.";

/// How long each PIN prompt waits for digits (CALL-013): [`PIN_WAIT_KEY`], at least 10 seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinWait(u32);

impl Default for PinWait {
    fn default() -> Self {
        Self(PIN_WAIT_MIN)
    }
}

impl PinWait {
    /// CALL-013: reads [`PIN_WAIT_KEY`] from the process's `LAFTLY_*` pairs; absent or empty keeps
    /// 10. Every other key is ignored (`Settings::from_pairs` checks the names).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Invalid`] naming the key, never the value, outside 10 to 60 seconds.
    pub fn from_pairs<I>(pairs: I) -> Result<Self, SettingsError>
    where
        I: IntoIterator<Item = (String, String)>,
    {
        let mut wait = Self::default();
        for (name, value) in pairs {
            let value = value.trim();
            if name == PIN_WAIT_KEY && !value.is_empty() {
                wait.0 = value
                    .parse::<u32>()
                    .ok()
                    .filter(|s| (PIN_WAIT_MIN..=PIN_WAIT_MAX).contains(s))
                    .ok_or(SettingsError::Invalid(PIN_WAIT_KEY))?;
            }
        }
        Ok(wait)
    }

    /// The wait in seconds.
    #[must_use]
    pub fn seconds(self) -> u32 {
        self.0
    }
}

/// What a PIN prompt hears, by when the first digit came (CALL-013).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinHeard {
    /// Digits came within the wait of a prompt: route them.
    Digits,
    /// None came by the end of the wait, after the repeat too: say goodbye and end the call.
    Ended,
}

/// CALL-013: digits are taken when they start within the wait of the first prompt or of its
/// one repeat (`first` and `second` are the seconds after each prompt when a digit came, if one
/// did); no digits after the repeat ends the call.
#[must_use]
pub fn pin_heard(wait: PinWait, first: Option<u32>, second: Option<u32>) -> PinHeard {
    let within = |at: Option<u32>| at.is_some_and(|s| s < wait.seconds());
    if within(first) || within(second) {
        PinHeard::Digits
    } else {
        PinHeard::Ended
    }
}

/// CALL-013, CALL-023: the PIN prompt's TwiML, the reply to the calling side's own webhook
/// only, so nothing plays to the other party: the spoken prompt inside a `Gather` that waits
/// `wait` seconds for 4 digits, the same prompt once more, then [`PIN_GOODBYE`] and a hang-up.
/// `action` is the app's own path that receives the digits, XML-escaped. No `Play`, so no tone-only prompt.
#[must_use]
pub fn pin_prompt_twiml(wait: PinWait, action: &str) -> String {
    let action = xml_escape(action);
    let gather = format!(
        "<Gather input=\"dtmf\" numDigits=\"4\" timeout=\"{}\" action=\"{action}\">\
         <Say>{PIN_PROMPT}</Say></Gather>",
        wait.seconds()
    );
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Response>{gather}{gather}\
         <Say>{PIN_GOODBYE}</Say><Hangup/></Response>"
    )
}

/// Said after the CALL-005 read-back: the caller confirms with 1.
pub const READBACK_CONFIRM: &str = "If this is the job you are calling about, press 1.";

/// CALL-005, CALL-023: the read-back's TwiML, the reply to the calling side's own webhook
/// only: her first name and street, then [`READBACK_CONFIRM`] in a `Gather` for one digit posted
/// to `action`, then a hang-up. Both values and `action` are XML-escaped. `None` when either is missing. The
/// result holds her first name and street: answer it, never log it (PRIV-016).
#[must_use]
pub fn readback_twiml(words: &Readback, wait: PinWait, action: &str) -> Option<SecretString> {
    let name = xml_escape(words.first_name()?.expose_secret());
    let street = xml_escape(words.street()?.expose_secret());
    let action = xml_escape(action);
    Some(SecretString::from(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Response><Gather input=\"dtmf\" \
         numDigits=\"1\" timeout=\"{}\" action=\"{action}\"><Say>{name}, {street}. \
         {READBACK_CONFIRM}</Say></Gather><Hangup/></Response>",
        wait.seconds()
    )))
}

/// CALL-025: the reply that ends a call with nothing said (too many tries, refused for the day).
#[must_use]
pub fn hangup_twiml() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Response><Hangup/></Response>".to_owned()
}

/// Escape markup and replace forbidden XML 1.0 characters with U+FFFD.
pub(crate) fn xml_escape(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            '\'' => "&apos;".to_owned(),
            '\0'..='\u{8}' | '\u{b}' | '\u{c}' => char::REPLACEMENT_CHARACTER.to_string(),
            '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => char::REPLACEMENT_CHARACTER.to_string(),
            other => other.to_string(),
        })
        .collect()
}

/// An incoming call: the pool number called and the caller's number (never logged).
pub struct IncomingCall<'a> {
    /// The pool number called.
    pub pool_number: &'a str,
    /// The caller's number.
    pub caller: &'a SecretString,
}

/// What [`answer_call`] decided, with the read-back words when it reads back.
#[derive(Debug)]
pub enum Answer {
    /// Any step but a read-back.
    Step(Step),
    /// Read these words back for this line; connect only on the caller's confirm (CALL-005).
    ReadBack(Uuid, Readback),
}

/// Answers one turn of `call` (CALL-003 to CALL-005, CALL-025): finds the caller, the open lines
/// on the number with their stored PINs, applies the routing rule, raises one High [`PIN_ALERT`]
/// on a hang-up and reads the first name and street from the vault for a read-back. Call it
/// outside a transaction.
///
/// # Errors
///
/// [`CallsError::Messaging`] or [`CallsError::Database`] when a lookup or the vault fails,
/// [`CallsError::Ops`] when the alert cannot be written.
pub async fn answer_call(
    db: &mut PgConnection,
    vault: &Vault,
    call: &IncomingCall<'_>,
    turn: CallTurn,
) -> Result<Answer, CallsError> {
    let party = party_of(db, vault, call.caller).await?;
    answer_for(db, vault, (party, call.pool_number), turn, true).await
}

/// One turn for a known `party` on `number`, routed on the stored PINs; the hang-up alert
/// only when `alert` (a repeated callback raises none, SEC-017).
pub(crate) async fn answer_for(
    db: &mut PgConnection,
    vault: &Vault,
    (party, number): (Party, &str),
    turn: CallTurn,
    alert: bool,
) -> Result<Answer, CallsError> {
    let stored = lines_on(db, number).await?;
    let lines: Vec<RoutedLine> = stored.iter().map(|(l, _)| *l).collect();
    let pin_of = |l: &RoutedLine| stored.iter().find(|(s, _)| s.line == l.line)?.1;
    match route_with(party, &lines, turn, pin_of) {
        Step::HangUp => {
            if alert {
                pin_alert(db, lines.first().map(|l| l.line)).await?;
            }
            Ok(Answer::Step(Step::HangUp))
        }
        Step::ReadBack(id) => {
            let line = lines.iter().find(|l| l.line == id);
            let homeowner = line.ok_or(CallsError::Database)?.homeowner;
            let words = read_for_readback(db, vault, homeowner)
                .await
                .map_err(contact_error)?;
            Ok(Answer::ReadBack(id, words))
        }
        step => Ok(Answer::Step(step)),
    }
}

/// Raises the High [`PIN_ALERT`] for a call hung up for too many tries, on the number's first open
/// line `first` when there is one (CALL-025).
pub(crate) async fn pin_alert(
    db: &mut PgConnection,
    first: Option<Uuid>,
) -> Result<(), CallsError> {
    let alert = NewAlert {
        kind: PIN_ALERT,
        severity: Severity::High,
        subject: first.map(|line| ("calls.number_pool", line)),
    };
    raise_alert(db, &alert).await.map_err(|_| CallsError::Ops)?;
    Ok(())
}

/// The caller's party: a linked business phone first, then a vault homeowner, else unlinked.
/// A directory hit whose staff phone row waits for the owner's approval is [`Party::Unlinked`]
/// through [`gate`], so it hears the PIN prompt and never connects as the business; a directory
/// line with no staff phone row keeps the business (CALL-012, BIZ-033).
pub(crate) async fn party_of(
    db: &mut PgConnection,
    vault: &Vault,
    caller: &SecretString,
) -> Result<Party, CallsError> {
    let phone = caller.expose_secret();
    match sender_line(db, vault, phone).await {
        Ok(Some((business, line))) => return business_party(db, business, line).await,
        Ok(None) | Err(OutboxError::BadPhone) => {}
        Err(_) => return Err(CallsError::Messaging),
    }
    Ok(match find_by_phone(db, vault, phone).await {
        Ok(Some(contact)) => Party::Homeowner(contact),
        Ok(None) | Err(laftly_privacy::api::VaultError::BadPhone) => Party::Unlinked,
        Err(_) => return Err(CallsError::Database),
    })
}

/// `business`'s party for its directory phone `line`, gated by the phone's standing: one fact,
/// `approved_at`, decides, since the owner's links are stored approved (CALL-012, BIZ-033).
async fn business_party(
    db: &mut PgConnection,
    business: Uuid,
    line: Uuid,
) -> Result<Party, CallsError> {
    let standing = phone_standing(db, line)
        .await
        .map_err(|_| CallsError::Database)?;
    let party = Party::Business(business);
    Ok(match standing {
        Some(owner_approved) => gate(
            party,
            PhoneStanding {
                linked_by_owner: false,
                owner_approved,
            },
        ),
        None => party,
    })
}

/// Line `line` when it is open on `number`: one row, however many lines the number carries
/// (CALL-002).
pub(crate) async fn open_line_on(
    db: &mut PgConnection,
    number: &str,
    line: Uuid,
) -> Result<Option<RoutedLine>, CallsError> {
    let row = sqlx::query!(
        "SELECT id, homeowner_id, business_id FROM calls.number_pool \
         WHERE id = $1 AND pool_number = $2 AND closed_at IS NULL",
        line,
        number
    )
    .fetch_optional(db)
    .await
    .map_err(database_failure(CallsError::Database))?;
    Ok(row.map(|r| RoutedLine {
        line: r.id,
        homeowner: r.homeowner_id,
        business: r.business_id,
    }))
}

/// The open lines on `number`, in assignment order, each with its stored PIN (`None` for a line
/// assigned before the migration, which no PIN reaches).
pub(crate) async fn lines_on(
    db: &mut PgConnection,
    number: &str,
) -> Result<Vec<(RoutedLine, Option<JobPin>)>, CallsError> {
    let rows = sqlx::query!(
        "SELECT id, homeowner_id, business_id, pin FROM calls.number_pool \
         WHERE pool_number = $1 AND closed_at IS NULL ORDER BY seq",
        number
    )
    .fetch_all(db)
    .await
    .map_err(database_failure(CallsError::Database))?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let line = RoutedLine {
                line: r.id,
                homeowner: r.homeowner_id,
                business: r.business_id,
            };
            (line, r.pin.as_deref().and_then(JobPin::parse))
        })
        .collect())
}
