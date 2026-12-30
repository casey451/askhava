//! Masks contact details in records held for a data request.
//! Requirements: CON-022, PRIV-016, PRIV-031, SEC-046.

use super::*;

/// One held record the composition read for the download, with the contact it belongs to.
/// `Debug` prints no words (PRIV-016).
#[derive(Clone, PartialEq, Eq)]
pub struct HeldItem {
    /// The vault contact the record belongs to.
    pub contact: Uuid,
    /// Which part of the file it goes in.
    pub section: Section,
    /// When it happened.
    pub at: Timestamp,
    /// What it says, in plain words.
    pub words: String,
}

impl fmt::Debug for HeldItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HeldItem")
            .field("contact", &self.contact)
            .field("section", &self.section)
            .field("at", &self.at)
            .field("words", &"[redacted]")
            .finish()
    }
}

/// SEC-046, PRIV-031: a phone on file and the same authenticated proof that read it.
/// Keeping both private prevents an export from labelling another proof's address as her own.
pub struct DownloadOwner {
    pub(super) on_file: OnFile,
    pub(super) proof: HomeownerSessionProof,
}

impl DownloadOwner {
    /// SEC-046: bind the own-record phone read to the proof that authorized it.
    ///
    /// # Errors
    /// As [`OnFile::read`]; `None` if no phone is on file.
    pub async fn read(
        db: &mut PgConnection,
        vault: &Vault,
        proof: HomeownerSessionProof,
    ) -> Result<Option<Self>, VaultError> {
        let on_file = OnFile::read(db, vault, &proof).await?;
        Ok(on_file.map(|on_file| Self { on_file, proof }))
    }

    /// The contact and phone already read through this proof.
    #[must_use]
    pub fn on_file(&self) -> &OnFile {
        &self.on_file
    }

    /// The existing phone-only view for routes that do not export data.
    #[must_use]
    pub fn into_on_file(self) -> OnFile {
        self.on_file
    }
}

/// PRIV-031, SEC-046: one audited own-record conversation-address read on
/// a bare connection, with no fallback. The item represents the current value at export time,
/// not its capture time (the vault reader does not return that timestamp).
///
/// # Errors
/// A fixed label when the audited vault read fails; no address in errors or Debug output.
pub async fn own_conversation_item(
    db: &mut PgConnection,
    vault: &Vault,
    owner: &DownloadOwner,
    at: Timestamp,
) -> Result<Option<HeldItem>, &'static str> {
    let address = read_own_conversation_email(db, vault, &owner.proof)
        .await
        .map_err(|_| "conversation address")?;
    Ok(address.map(|address| {
        let secret = address.into_secret();
        HeldItem {
            contact: owner.on_file.contact(),
            section: Section::Requests,
            at,
            words: format!("Conversation email: {}", secret.expose_secret()),
        }
    }))
}

impl HeldItem {
    /// PRIV-031: append the stored price range to a quote, using
    /// grouped dollars at each end. Both the original words and the result
    /// still pass through the usual masking when the file is written.
    #[must_use]
    pub fn quote_words(mut original: String, range: Option<(u64, u64)>) -> String {
        use crate::confirm_pay::money;
        if let Some((low, high)) = range {
            original.push_str(&format!(" Price range: {} to {}.", money(low), money(high)));
        }
        original
    }
}

/// What stands in for a masked contact detail.
const MASKED: &str = "[removed]";

/// PRIV-031: `words` with every run of 7 or more digits (joined by [`RUN_SEPARATORS`], any
/// whitespace, a Unicode dash or an invisible character), every word holding `@`, every web
/// address and every bare domain masked. Each check reads
/// through `core`'s one normalization (`unify_text`), so a phone in any script's digits, a
/// fullwidth `@`, an ideographic full stop and a domain ending in another script or punycode are
/// masked too; her other words stay exactly as written.
pub(crate) fn mask_contact_details(words: &str) -> String {
    let (mut out, mut run) = (String::new(), String::new());
    for ch in words.chars() {
        if digits_in(ch) > 0 || joins_run(ch) {
            run.push(ch);
        } else {
            flush_run(&mut out, &mut run);
            out.push(ch);
        }
    }
    flush_run(&mut out, &mut run);
    let (mut masked, mut word) = (String::new(), String::new());
    for ch in out.chars() {
        if ch.is_whitespace() {
            masked.push_str(if is_web(&word) { MASKED } else { &word });
            masked.push(ch);
            word.clear();
        } else {
            word.push(ch);
        }
    }
    masked.push_str(if is_web(&word) { MASKED } else { &word });
    masked
}

/// Whether one word, read through `core`'s `unify_text`, is an email, a web address or a bare
/// domain in one of its [`sentences`].
fn is_web(word: &str) -> bool {
    let read = laftly_core::api::unify_text(word);
    read.contains('@') || read.contains("://") || sentences(word).iter().any(|s| is_domain(s))
}

/// The Chinese, Japanese and Korean top labels in common use, so a host ending in one is a host
/// even after an ideographic full stop.
const CJK_TOP_LABELS: &[&str] = &[
    "中国",
    "中國",
    "香港",
    "台湾",
    "台灣",
    "公司",
    "网络",
    "網絡",
    "网址",
    "網址",
    "商店",
    "网店",
    "在线",
    "中文网",
    "みんな",
    "コム",
    "한국",
    "닷컴",
    "닷넷",
];

/// Whether `c` is a Chinese, Japanese or Korean letter (kana, Han or Hangul).
fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7AF}')
        || matches!(c, '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}')
}

/// PRIV-031: `word` as `unify_text` reads it, cut where an ideographic full stop ends a
/// sentence. Chinese and Japanese put no space after that stop, so a whole passage is one word.
/// The stop still joins a host's labels unless the label after it is in those scripts and is no
/// top label ([`CJK_TOP_LABELS`]).
fn sentences(word: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in laftly_core::api::visible_text(word).split('\u{3002}') {
        let label = part
            .split(|c: char| !c.is_alphanumeric() && c != '-')
            .next();
        let label = label.unwrap_or_default();
        let starts = label.chars().any(is_cjk) && !CJK_TOP_LABELS.contains(&label);
        let part = laftly_core::api::unify_text(part);
        match out.last_mut() {
            Some(host) if !starts => {
                host.push('.');
                host.push_str(&part);
            }
            _ => out.push(part),
        }
    }
    out
}

/// PRIV-031: some piece of the word, cut at every character a host name can't hold
/// (a scheme, port, path, comma, bracket, quote or any other mark) and at an ellipsis, is
/// two or more dot-separated labels of letters, digits or dashes (any script) whose last is 2 to 24
/// letters of any script or a punycode label (`core`'s `is_top_label`); "3.5",
/// "$1,250.00", "Dr.", "e.g." and "p.m." are not.
fn is_domain(word: &str) -> bool {
    word.split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '.'))
        .flat_map(|piece| piece.split(".."))
        .any(is_host)
}

/// Whether `piece`, without wrapping punctuation, is a host name of two or more labels, also with
/// words joined after it by a dash of any kind, each of which `unify_text` reads as `-`.
fn is_host(piece: &str) -> bool {
    let host = piece.trim_matches(|c: char| !c.is_alphanumeric());
    let labels: Vec<&str> = host.split('.').collect();
    let last = labels.last().copied().unwrap_or_default();
    labels.len() >= 2
        && labels
            .iter()
            .all(|l| !l.is_empty() && l.chars().all(|c| c.is_alphanumeric() || c == '-'))
        && [Some(last), last.split('-').next()]
            .into_iter()
            .flatten()
            .any(laftly_core::api::is_top_label)
}

/// The punctuation that continues a digit run; `,`, `:`, `$` and every other character
/// not named here or in [`joins_run`] end one, so money and durations are never joined.
const RUN_SEPARATORS: &[char] = &['(', ')', '+', '-', '.', '/', '_'];

/// PRIV-031: whether `ch` may sit inside a digit run: [`RUN_SEPARATORS`], any whitespace
/// (tab, non-breaking space and line breaks included), any dash or minus sign and any invisible
/// character (`core`'s `is_dash` and `is_invisible`).
fn joins_run(ch: char) -> bool {
    let (dash, invisible) = (laftly_core::api::is_dash, laftly_core::api::is_invisible);
    RUN_SEPARATORS.contains(&ch) || ch.is_whitespace() || dash(ch) || invisible(ch)
}

/// PRIV-031: the decimal digits `ch` stands for as `core`'s `unify_text` reads it:
/// one for a digit of any script, fullwidth, circled or superscript, two for a circled ten and so
/// on, none for anything else, a fraction or a Han numeral included.
fn digits_in(ch: char) -> usize {
    if ch.is_ascii() || ch.is_alphabetic() {
        return usize::from(ch.is_ascii_digit());
    }
    let read = laftly_core::api::unify_text(ch.encode_utf8(&mut [0; 4]));
    if read.bytes().all(|b| b.is_ascii_digit()) {
        read.len()
    } else {
        0
    }
}

/// PRIV-031: writes `run` to `out`, masked when it holds 7 or more digits, its outer whitespace kept.
fn flush_run(out: &mut String, run: &mut String) {
    if run.chars().map(digits_in).sum::<usize>() >= 7 {
        let lead = run.len() - run.trim_start().len();
        let tail = run.trim_end().len();
        out.push_str(&run[..lead]);
        out.push_str(MASKED);
        out.push_str(&run[tail..]);
    } else {
        out.push_str(run);
    }
    run.clear();
}

/// The rest of the homeowner's file: each job's scrubbed
/// description ([`Section::Jobs`]), its intake answers ([`Section::Answers`], never a contact
/// answer) and its feedback ([`Section::Feedback`]), then her opt-out, START and HELP records
/// ([`Section::Consent`]). Each job's items carry the opening time of the request it opened with,
/// else the job's status time. On the caller's connection; the error names the failed read
/// (PRIV-031, CON-022).
///
/// # Errors
/// The name of the read that failed.
pub async fn more_held_items(
    db: &mut PgConnection,
    contact: Uuid,
) -> Result<Vec<HeldItem>, &'static str> {
    let jobs = jobs_of_contact(db, contact).await.map_err(|_| "jobs")?;
    let times = job_times(db, contact, &jobs).await?;
    let held = JobsHeld::read(db, &jobs).await?;
    let mut items = Vec::new();
    for job in jobs {
        let at = *times.get(&job).ok_or("job")?;
        items.extend(held.items((contact, job), at));
    }
    items.extend(record_items(db, contact).await?);
    Ok(items)
}
