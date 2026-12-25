//! The school and grade half of the INT-038 age check (T912; D-6090, D-6102, TD-INT-66).
//!
//! Every own-school and grade form, each right after an own-school lead, read from the same
//! scrubbed, unfolded words as `age::age_stop`. One deterministic grammar, no AI and no confirm
//! question (D-6047 A). Each candidate joins the lowest-wins choice in `age::age_stop`.
//!
//! The words are cut at whitespace, then at an inner `/` or dash (`high-school` reads as `high
//! school`; `pick-up` and `drop-off` stay one key); each token keeps a folded key (marks dropped,
//! so `6.º` is `6o` and `pick-up` is `pickup`), whether it is capitalised or the scrubber's `[removed]` (a
//! name word before a school), and whether a clause ends after it (`,` `.` `;` `:` `!` `?` `(` `)`, a dash, an emoji or other
//! non-ASCII mark but a quote). A token is also cut after any inner run of marks (`school😭my`).
//! A token with no letters or digits (an emoji, a lone mark) is dropped; if it ends a clause, it
//! ends the clause of the word before it.

use crate::age::{AgeStop, HEDGES, gerund};
use crate::rules::fold;
use laftly_privacy::api::REMOVED;

/// One scrubbed word as the grammar reads it.
struct Word {
    /// Folded key: lower case, accents folded, marks dropped, `º` read as `o`.
    key: String,
    /// Capitalised, or the scrubber's cut: may be a school's name word.
    name_like: bool,
    /// The scrubber's [`REMOVED`] itself: a cut name, or a cut street, so it is read as a person
    /// only where a place can't stand ([`names_person`], L-3388).
    cut: bool,
    /// A clause ends right after it.
    clause_end: bool,
    /// A `!` or `?` ends the sentence right after it.
    sentence_end: bool,
    /// One `.` stands right after it, which may end the sentence ([`one_dot`], [`own_sentence`]).
    dot: bool,
}

/// Hedges between `estoy` and `en` (D-6102), folded.
const ES_HEDGES: &[&str] = &["todavia", "apenas"];
/// English grade ordinals, first to twelfth (TD-INT-66).
#[rustfmt::skip]
const EN_ORDINALS: &[&str] = &[
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth",
    "eleventh", "twelfth",
];
/// Spanish ordinal words (TD-INT-66), folded, with their grade.
#[rustfmt::skip]
const ES_ORDINALS: &[(&str, u8)] = &[
    ("primer", 1), ("primero", 1), ("segundo", 2), ("tercer", 3), ("tercero", 3), ("cuarto", 4),
    ("quinto", 5), ("sexto", 6), ("septimo", 7), ("octavo", 8), ("noveno", 9), ("decimo", 10),
    ("undecimo", 11), ("duodecimo", 12),
];
/// Digit ordinal endings (TD-INT-66; `º` arrives as `o` after the scrubber's NFKC).
const ES_ENDINGS: &[&str] = &["o", "ro", "do", "er", "to", "mo", "vo", "no"];
/// English school forms after an own-school lead, with their tier.
const EN_SCHOOLS: &[(&[&str], AgeStop)] = &[
    (&["middle", "school"], AgeStop::Under18),
    (&["junior", "high"], AgeStop::Under18),
    (&["jr", "high"], AgeStop::Under18),
    (&["high", "school"], AgeStop::Under18),
    (&["elementary", "school"], AgeStop::Under13),
    (&["kindergarten"], AgeStop::Under13),
];
/// Spanish school levels (`secu` a short form, D-6102); `primaria` is the only Under13 one.
const ES_SCHOOLS: &[(&str, AgeStop)] = &[
    ("primaria", AgeStop::Under13),
    ("secundaria", AgeStop::Under18),
    ("secu", AgeStop::Under18),
    ("prepa", AgeStop::Under18),
    ("preparatoria", AgeStop::Under18),
    ("bachillerato", AgeStop::Under18),
];
/// First-person verbs whose clause, holding an errand, passes (D-6102); a lead on this list lends
/// its verb to a verbless `a` or `para` errand after it (D-7415).
const FIRST_PERSON: &[&str] = &["voy", "vengo", "vine", "ando", "estoy", "paso"];
/// Infinitives that make a clause or continuation a pick-up or drop-off, not the sender's school.
const ERRAND: &[&str] = &["recoger", "dejar"];
/// Infinitives that do so too, but only before a child they plainly name ([`carried_child`]), since
/// they also take a thing or anyone looked for ("llevar a mi hija", never "buscar a los niños",
/// "llevar mi bici"; L-3379, D-7684).
const ERRAND_CARRY: &[&str] = &["llevar", "traer", "buscar"];
/// First-person errand verbs: before the personal `a` they make a clause an errand by themselves
/// ("y recojo a mi hija", D-7415).
const ERRAND_FIRST: &[&str] = &["recojo", "dejo", "llevo", "traigo"];
/// The words a verbless errand continuation starts with ("a recoger", "para dejar", D-7415).
const ERRAND_LINKS: &[&str] = &["a", "para"];
/// Words that may stand between a first-person verb and its errand ("vengo ahora por mi hija",
/// L-3383), at most two of them.
const ERRAND_ADVERBS: &[&str] = &[
    "ya", "ahora", "ahorita", "hoy", "aqui", "luego", "rapido", "tambien", "solo",
];
/// The sender's own children: after "mi" or "mis" they make her a parent, so the verb may stand
/// further off ([`own_child`], D-7583).
#[rustfmt::skip]
const OWN_CHILDREN: &[&str] = &[
    "hijo", "hija", "hijos", "hijas", "nieto", "nieta", "nietos", "nietas", "hijastro", "hijastra",
    "hijastros", "hijastras", "hijito", "hijita", "hijitos", "hijitas", "mijo", "mija", "mijos",
    "mijas", "nietito", "nietita", "nietitos", "nietitas",
];
/// The possessives that make an [`OWN_CHILDREN`] noun the sender's own (D-7583).
const OWN: &[&str] = &["mi", "mis", "nuestro", "nuestra", "nuestros", "nuestras"];
/// Adults and groups only an adult collects at a school ("recoger a mi esposa", D-7583).
#[rustfmt::skip]
const COLLECTED: &[&str] = &[
    "esposa", "esposo", "marido", "mujer", "suegra", "suegro", "alumno", "alumna", "alumnos",
    "alumnas", "estudiantes",
];
/// Words that may stand between a determiner and any person noun ("a los dos niños", D-7583);
/// never an open list, so "mi hermano chico" stays a sibling.
const NOUN_MODIFIERS: &[&str] = &[
    "otro", "otra", "otros", "otras", "dos", "tres", "cuatro", "cinco",
];
/// Words that start another phrase, so they never stand between "mi" and an own child.
const PHRASE_WORDS: &[&str] = &[
    "a", "al", "de", "del", "y", "con", "por", "para", "el", "la", "los", "las",
];
/// Words that bring in another subject or clause: none may stand between a first-person verb and
/// its errand ("estoy esperando que pase mi mamá a recoger ...", D-7583); nor may a possessive.
#[rustfmt::skip]
const ERRAND_BLOCKERS: &[&str] = &[
    "que", "quien", "porque", "cuando", "si", "mientras", "viene", "vienen", "va", "van", "mama",
    "papa",
];
/// The most words between a first-person verb and its errand (D-7583).
const MAX_ERRAND_GAP: usize = 6;
/// The possessives of [`PERSON_DETERMINERS`]: a cut right after one is a name, never a street.
const POSSESSIVES: &[&str] = &["mi", "mis", "su", "sus", "tu", "tus"];
/// Words before a person noun after `por` or `a` ("por mi hija", "por los niños", D-7415).
const PERSON_DETERMINERS: &[&str] = &[
    "mi", "mis", "su", "sus", "tu", "tus", "el", "la", "los", "las", "un", "una", "unos", "unas",
];
/// The children a parent picks up or drops off, folded (D-7415). Never a sibling, niece or nephew:
/// a pupil takes one to school too, and a stated school level must still stop (L-3386, D-7583).
#[rustfmt::skip]
const PERSON_NOUNS: &[&str] = &[
    "hijo", "hija", "hijos", "hijas", "nino", "nina", "ninos", "ninas", "nieto", "nieta", "nietos",
    "nietas", "chico", "chica", "chicos", "chicas",
    "muchacho", "muchacha", "muchachos", "muchachas", "hijastro", "hijastra", "hijastros",
    "hijastras", "nene", "nena", "nenes", "nenas", "bebe", "bebes", "hijito", "hijita", "hijitos",
    "hijitas", "mijo", "mija", "mijos", "mijas", "nietito", "nietita", "nietitos", "nietitas",
    "ninito", "ninita", "ninitos", "ninitas",
];
/// Keys right after a school form that make it a pick-up, not the sender's school (D-6102).
const PICKUP: &[&str] = &["pickup", "dropoff"];
/// Dashes that join two words into one token (`high-school`, `5th-grader`, D-6283).
const DASHES: [char; 4] = ['-', '\u{2010}', '\u{2011}', '\u{2013}'];
/// ASCII marks that end a clause; any other non-ASCII mark but [`QUIET`] ends one too (an emoji,
/// an em dash, `¿`, D-6285).
const CLAUSE_MARKS: [char; 9] = [',', '.', ';', ':', '!', '?', '(', ')', '-'];
/// Words right after a school form that make it about other people, read only past a phone's `.`
/// ([`english_at`]); a word not here still stops: a typo, or one a pupil says of herself ("kid",
/// "girls soccer player", D-7635).
const OTHERS: &[&str] = &[
    "kids",
    "students",
    "teens",
    "teenagers",
    "children",
    "teacher",
    "teachers",
    "staff",
];
/// Words written with a dot that ends no sentence ("jr. high", "St. Test Elementary"); one letter
/// and a grade ordinal ("8th. grade") are read so too (L-1609, D-7632).
const DOTTED: &[&str] = &["jr", "sr", "st", "ste", "mt", "ft", "dr", "mr", "mrs", "ms"];
/// Non-ASCII marks that end no clause: quotes and the degree sign of `6°`.
const QUIET: [char; 7] = [
    '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '«', '»', '°',
];

/// The lowest school or grade stop the sender states in the scrubbed `words` (INT-038,
/// TD-INT-66): Under13 for kindergarten, grade 1 to 6, elementary school or `primaria`; Under18
/// for grade 7 to 12, middle school, junior high, high school and the Spanish levels.
pub(crate) fn school_stop(words: &str) -> Option<AgeStop> {
    let w = read(words);
    (0..w.len())
        .filter_map(|i| english_at(&w, i).or_else(|| spanish_at(&w, i)))
        .min_by_key(|s| *s == AgeStop::Under18)
}

/// Cuts the scrubbed words into [`Word`]s.
fn read(words: &str) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let pieces = words
        .split_whitespace()
        .flat_map(split_removed)
        .flat_map(|p| if p == REMOVED { vec![p] } else { cut_marks(p) })
        .flat_map(split_joined);
    for raw in pieces {
        let key = fold(raw).replace(' ', "").replace('º', "o");
        let tail = &raw[raw.trim_end_matches(|c: char| !c.is_alphanumeric()).len()..];
        let clause_end = ends_clause(tail);
        if key.is_empty() {
            if let Some(last) = out.last_mut().filter(|_| ends_clause(raw)) {
                last.clause_end = true;
                last.sentence_end |= raw.contains(['!', '?']);
                last.dot |= one_dot(&last.key, raw);
            }
            continue;
        }
        let sentence_end = tail.contains(['!', '?']);
        let dot = one_dot(&key, tail);
        let cut = raw == REMOVED;
        let name_like = cut || raw.chars().next().is_some_and(char::is_uppercase);
        out.push(Word {
            key,
            name_like,
            cut,
            clause_end,
            sentence_end,
            dot,
        });
    }
    out
}

/// Whether a run of marks ends a clause: it holds a [`CLAUSE_MARKS`] mark, or a non-ASCII mark
/// not in [`QUIET`] (an emoji, an em dash; INT-038, D-6285).
fn ends_clause(marks: &str) -> bool {
    marks
        .chars()
        .any(|c| CLAUSE_MARKS.contains(&c) || !(c.is_ascii() || QUIET.contains(&c)))
}

/// Whether the marks after the word `key` hold one `.` that is not an abbreviation's ([`DOTTED`]). An
/// ellipsis is a pause ("I'm in... high school"; L-1609, D-7632).
fn one_dot(key: &str, marks: &str) -> bool {
    let dotted = key.chars().count() == 1 || DOTTED.contains(&key) || en_ordinal(key).is_some();
    marks.matches('.').count() == 1 && !dotted
}

/// The words from the start to the end of the sentence word `i` stands in (L-1609, D-7632): a `!` or
/// `?`, or, unless `past_dots`, a `.` before a capitalised word and not after one, since a school's
/// name may be shortened ("I go to Wm. Penn High School") and "im in. high school" is one sentence
/// typed fast.
fn own_sentence(w: &[Word], i: usize, past_dots: bool) -> &[Word] {
    let new = |n: usize| w.get(n + 1).is_some_and(|next| next.name_like);
    let dot = |n: usize| !past_dots && w[n].dot && !w[n].name_like && new(n);
    let end = (i..w.len()).find(|&n| w[n].sentence_end || dot(n));
    &w[..end.map_or(w.len(), |n| n + 1)]
}

/// `raw` cut before and after each scrubber [`REMOVED`] inside it, so the cut stays one word.
fn split_removed(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = raw;
    while let Some(at) = rest.find(REMOVED) {
        let end = at + REMOVED.len();
        out.extend(
            [&rest[..at], &rest[at..end]]
                .into_iter()
                .filter(|p| !p.is_empty()),
        );
        rest = &rest[end..];
    }
    if !rest.is_empty() || out.is_empty() {
        out.push(rest);
    }
    out
}

/// Whether `c` is part of a word: a letter, a digit or an apostrophe (`I'm`).
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\'' | '\u{2019}')
}

/// `raw` cut after each run of non-word marks a word follows (an emoji, a quote, `,`), the run kept
/// on the piece before it, so `school😭my` reads as `school😭` and `my`. A run of only `/` and
/// dashes is left to [`split_joined`]; a `.` after a digit stays when only digits or an ordinal
/// ending follow (`6.º`, `6.o`, `1.5`; INT-038, D-6285).
fn cut_marks(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut run) = (0, None);
    for (i, c) in raw.char_indices() {
        if !is_word(c) {
            run = run.or(Some(i));
            continue;
        }
        let Some(r) = run.take() else { continue };
        let joiner = raw[r..i].chars().all(|m| m == '/' || DASHES.contains(&m));
        if !joiner && !ordinal_dot(raw, r) {
            out.push(&raw[start..i]);
            start = i;
        }
    }
    out.push(&raw[start..]);
    out
}

/// Whether the mark at `i` in `raw` is the `.` of a digit ordinal or number (`6.º`, `6.o`, `1.5`).
fn ordinal_dot(raw: &str, i: usize) -> bool {
    if !raw[i..].starts_with('.') {
        return false;
    }
    let after_digit = raw[..i]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_ascii_digit());
    let rest = fold(&raw[i + 1..]).replace(' ', "").replace('º', "o");
    after_digit && (rest.chars().all(|c| c.is_ascii_digit()) || ES_ENDINGS.contains(&rest.as_str()))
}

/// `raw` cut at each inner `/` and after each dash, so `high-school` and `school/college` read as
/// two words and the dash ends its piece's clause (`primaria-mi`); a piece that folds to `pickup`
/// or `dropoff` stays whole (INT-038, D-6283, D-6285).
fn split_joined(raw: &str) -> Vec<&str> {
    raw.split('/')
        .flat_map(|piece| {
            let joined = fold(piece).replace(' ', "");
            if PICKUP.contains(&joined.as_str()) {
                vec![piece]
            } else {
                piece.split_inclusive(DASHES).collect()
            }
        })
        .collect()
}

/// The key at `i`, or `""` past the end.
fn key(w: &[Word], i: usize) -> &str {
    w.get(i).map_or("", |x| x.key.as_str())
}

/// The tier of grade `n`: 1 to 6 Under13, 7 to 12 Under18.
fn grade_tier(n: u8) -> Option<AgeStop> {
    match n {
        1..=6 => Some(AgeStop::Under13),
        7..=12 => Some(AgeStop::Under18),
        _ => None,
    }
}

/// The index after an `I'm` form at `i` (`im`, `iam`, `i am`, `i m`), as T898 reads it.
fn im_form(w: &[Word], i: usize) -> Option<usize> {
    match (key(w, i), key(w, i + 1)) {
        ("im" | "iam", _) => Some(i + 1),
        ("i", "am" | "m") => Some(i + 2),
        _ => None,
    }
}

/// The index after up to two of T898's `I'm` hedges at `j` (each may be several words).
fn skip_hedges(w: &[Word], mut j: usize) -> usize {
    for _ in 0..2 {
        let len = HEDGES
            .iter()
            .map(|(h, _)| h.split(' ').collect::<Vec<_>>())
            .filter(|p| p.iter().enumerate().all(|(n, s)| key(w, j + n) == *s))
            .map(|p| p.len())
            .max();
        let Some(len) = len else { break };
        j += len;
    }
    j
}

/// An English form whose lead starts at `i`: `I'm in`, `I'm in the`, `I'm attending`, `I'm a`,
/// `I go to` or `I attend` (INT-038), read to the end of its own sentence (L-1609, D-7632). A phone
/// turns two spaces into a `.` and a capital, so a form past such a `.` still counts unless it goes
/// on about [`OTHERS`]: "I'm in. High school", never "I'm in. High school kids broke my fence".
fn english_at(w: &[Word], i: usize) -> Option<AgeStop> {
    // Only a lead reads on to the end of its sentence, so a long message stays linear.
    let lead = key(w, i) == "i" && matches!(key(w, i + 1), "go" | "attend");
    if !lead && im_form(w, i).is_none() {
        return None;
    }
    english_in(own_sentence(w, i, false), i).or_else(|| {
        let far = own_sentence(w, i, true);
        let stop = english_in(far, i)?;
        let last = (i..far.len()).find(|&n| english_in(&far[..=n], i).is_some())?;
        let next = last + 1 + usize::from(key(far, last + 1) == "school");
        let others = !far[next - 1].clause_end && OTHERS.contains(&key(far, next));
        (!others).then_some(stop)
    })
}

/// [`english_at`] in the words `w` alone.
fn english_in(w: &[Word], i: usize) -> Option<AgeStop> {
    if let Some(j) = im_form(w, i) {
        let k = skip_hedges(w, j);
        return match key(w, k) {
            "in" if key(w, k + 1) == "the" => en_grade(w, k + 2).map(|(s, _)| s),
            "in" => en_school(w, k + 1, true).map(|(s, _)| s),
            "attending" => attended(w, k + 1, true),
            "a" => im_a(w, k + 1),
            _ => None,
        };
    }
    match (key(w, i), key(w, i + 1), key(w, i + 2)) {
        ("i", "go", "to") => attended(w, i + 3, false),
        ("i", "attend", _) => attended(w, i + 2, false),
        _ => None,
    }
}

/// After `I go to`, `I attend`, `I'm attending` or `I'm a student at`: up to three name words
/// (capitalised or `[removed]`), then a school form or `<Name> Elementary`; `to pick`, `to drop`,
/// `to pick-up` or `to drop-off` right after it is no stop (D-6285), and `graduation` only when
/// `graduation_ok` (the `I'm attending` lead; D-6087, D-6102, D-6284).
fn attended(w: &[Word], at: usize, graduation_ok: bool) -> Option<AgeStop> {
    let form = |k: usize| en_school(w, k, false).or_else(|| named_elementary(w, at, k));
    let mut k = at;
    while k < at + 3 && w.get(k).is_some_and(|x| x.name_like) && form(k).is_none() {
        k += 1;
    }
    let (stop, end) = form(k)?;
    let passes = (key(w, end) == "to"
        && matches!(key(w, end + 1), "pick" | "drop" | "pickup" | "dropoff"))
        || (graduation_ok && key(w, end) == "graduation");
    (!passes).then_some(stop)
}

/// `<Name> Elementary` at `k`, after at least one name word, counts as elementary school.
fn named_elementary(w: &[Word], at: usize, k: usize) -> Option<(AgeStop, usize)> {
    let named = k > at && key(w, k) == "elementary" && w[k].name_like;
    // A full "Elementary School" form already passed through en_school, including its errands.
    (named && key(w, k + 1) != "school" && !pickup_after(w, k + 1))
        .then_some((AgeStop::Under13, k + 1))
}

/// After `I'm a`: an `-er` form (`Nth grader`, `middle`, `high` or `elementary schooler`),
/// `freshman` or `sophomore in high school`, `student at` or `in` then a school, or a school form
/// then `student`. A teacher stays a request; `junior` and `senior` are never read (D-6090).
fn im_a(w: &[Word], k: usize) -> Option<AgeStop> {
    let er = match (key(w, k), key(w, k + 1)) {
        ("middle" | "high", "schooler") => Some(AgeStop::Under18),
        ("elementary", "schooler") => Some(AgeStop::Under13),
        (n, "grader") => en_ordinal(n).and_then(grade_tier),
        ("freshman" | "sophomore", "in") => {
            (key(w, k + 2) == "high" && key(w, k + 3) == "school").then_some(AgeStop::Under18)
        }
        ("student", "at" | "in") => attended(w, k + 2, false),
        _ => None,
    };
    er.or_else(|| {
        en_school(w, k, false)
            .filter(|(_, e)| key(w, *e) == "student")
            .map(|(s, _)| s)
    })
}

/// An English school or grade form at `k` and the index after it; `hs` and a bare `grade N` only
/// right after `I'm in`. A pick-up word right after it makes it none (D-6102).
fn en_school(w: &[Word], k: usize, after_im_in: bool) -> Option<(AgeStop, usize)> {
    let found = EN_SCHOOLS
        .iter()
        .find(|(form, _)| form.iter().enumerate().all(|(n, f)| key(w, k + n) == *f))
        .map(|(form, s)| (*s, k + form.len()))
        .or_else(|| (after_im_in && key(w, k) == "hs").then_some((AgeStop::Under18, k + 1)))
        .or_else(|| en_grade(w, k))
        .or_else(|| bare_grade(w, k, after_im_in))?;
    (!pickup_after(w, found.1)).then_some(found)
}

/// `Nth grade` at `k`: N in digits (`5th`) or `first` to `twelfth`.
fn en_grade(w: &[Word], k: usize) -> Option<(AgeStop, usize)> {
    let n = en_ordinal(key(w, k))?;
    (key(w, k + 1) == "grade").then_some(())?;
    grade_tier(n).map(|s| (s, k + 2))
}

/// `grade N` at `k`, only right after `I'm in`.
fn bare_grade(w: &[Word], k: usize, after_im_in: bool) -> Option<(AgeStop, usize)> {
    (after_im_in && key(w, k) == "grade").then_some(())?;
    grade_tier(key(w, k + 1).parse().ok()?).map(|s| (s, k + 2))
}

/// The number of an English ordinal: `1st`, `2nd`, `3rd`, `5th` or `first` to `twelfth`.
fn en_ordinal(t: &str) -> Option<u8> {
    if let Some(n) = EN_ORDINALS.iter().position(|o| *o == t) {
        return u8::try_from(n + 1).ok();
    }
    let digits = t.trim_end_matches(char::is_alphabetic);
    matches!(&t[digits.len()..], "st" | "nd" | "rd" | "th").then_some(())?;
    digits.parse().ok()
}

/// A Spanish lead at `i`: the index after it and whether a bare clause-end ordinal may follow
/// (only right after `estoy en` or `voy en`, no article). Leads: `estoy` (`todavía`, `apenas`)
/// `en`, `voy a la`, `voy en`, `ando en`, `estudio en` (each with an optional `la` or `el`) and
/// `soy` (`un`, `una`) `estudiante de`.
fn es_lead(w: &[Word], i: usize) -> Option<(usize, bool)> {
    let after_en = |j: usize| (key(w, j) == "en").then_some(j + 1);
    let (k, bare_ok) = match key(w, i) {
        "estoy" => {
            let j = i + 1 + usize::from(ES_HEDGES.contains(&key(w, i + 1)));
            (after_en(j)?, true)
        }
        "voy" if key(w, i + 1) == "a" && key(w, i + 2) == "la" => return Some((i + 3, false)),
        "voy" => (after_en(i + 1)?, true),
        "ando" | "estudio" => (after_en(i + 1)?, false),
        "soy" => {
            let j = i + 1 + usize::from(matches!(key(w, i + 1), "un" | "una"));
            let lead = key(w, j) == "estudiante" && key(w, j + 1) == "de";
            return lead.then_some((j + 2, false));
        }
        _ => return None,
    };
    Some(match key(w, k) {
        "la" | "el" => (k + 1, false),
        _ => (k, bare_ok),
    })
}

/// A Spanish form whose lead starts at `i`; `escuela` may stand before the level.
fn spanish_at(w: &[Word], i: usize) -> Option<AgeStop> {
    let (k, bare_ok) = es_lead(w, i)?;
    let k = k + usize::from(key(w, k) == "escuela");
    let lead_first = FIRST_PERSON.contains(&key(w, i));
    es_grade(w, k, bare_ok).or_else(|| es_level(w, k, lead_first))
}

/// A Spanish grade at `k`: an ordinal (or bare digits) before `grado`, `de primaria` or `de
/// secundaria`, the named level winning, whatever follows; a bare ordinal only at the message end
/// right after `estoy en` or `voy en` (D-6090, D-6102).
fn es_grade(w: &[Word], k: usize, bare_ok: bool) -> Option<AgeStop> {
    let (n, ordinal) = es_ordinal(key(w, k))?;
    match (key(w, k + 1), key(w, k + 2)) {
        ("grado", _) => grade_tier(n),
        ("de", "primaria") => Some(AgeStop::Under13),
        ("de", "secundaria") => Some(AgeStop::Under18),
        ("", _) if bare_ok && ordinal => grade_tier(n),
        _ => None,
    }
}

/// The grade of a Spanish ordinal word, a digit ordinal (`5o`, `6to`, `3er`) or bare digits 1 to
/// 12; the flag says it is an ordinal, not bare digits.
fn es_ordinal(t: &str) -> Option<(u8, bool)> {
    if let Some((_, n)) = ES_ORDINALS.iter().find(|(o, _)| *o == t) {
        return Some((*n, true));
    }
    let digits = t.trim_end_matches(char::is_alphabetic);
    let n: u8 = digits.parse().ok().filter(|n| (1..=12).contains(n))?;
    match &t[digits.len()..] {
        "" => Some((n, false)),
        e => ES_ENDINGS.contains(&e).then_some((n, true)),
    }
}

/// A named Spanish level at `k` (D-6090, D-6102, D-7415). After a clause end (`y`, `pero`, a mark)
/// it counts unless the next clause passes ([`clause_passes`]; `lead_first` says the lead's verb
/// is first person). Otherwise `primaria` counts only at the message end or before a grade; the
/// others count unless a gerund, `a`, `de`, `por` before a person ([`names_person`]), `para` and
/// an errand with its person ([`infinitive_errand`]) or a pick-up word follows
/// (`por ahora`, `por la tarde` count).
fn es_level(w: &[Word], k: usize, lead_first: bool) -> Option<AgeStop> {
    let (_, stop) = ES_SCHOOLS.iter().find(|(s, _)| *s == key(w, k))?;
    let next = key(w, k + 1);
    if w[k].clause_end || matches!(next, "y" | "pero") {
        return (!clause_passes(w, k + 1, lead_first)).then_some(*stop);
    }
    if *stop == AgeStop::Under13 {
        return (next.is_empty() || es_ordinal(next).is_some()).then_some(*stop);
    }
    let passes = gerund(next)
        || matches!(next, "a" | "de")
        || (next == "por" && !w[k + 1].clause_end && names_person(w, k + 2, PERSON_NOUNS))
        || (next == "para" && !w[k + 1].clause_end && infinitive_errand(w, k + 2))
        || PICKUP.contains(&next);
    (!passes).then_some(*stop)
}

/// Whether the clause from `from` (after an optional `y` or `pero`, to the next clause end) is a
/// pick-up or drop-off (D-6102, D-7415, D-7583): a first-person verb that leads to its errand
/// ([`near_errand`], [`far_errand`]; never words that only share the clause, L-3383) or, after a
/// first-person lead (`lead_first`), a verbless `a` or `para` errand ("a recoger a mi hijo").
fn clause_passes(w: &[Word], from: usize, lead_first: bool) -> bool {
    let start = (from + usize::from(matches!(key(w, from), "y" | "pero"))).min(w.len());
    let end = (start..w.len())
        .find(|&j| w[j].clause_end)
        .map_or(w.len(), |j| j + 1);
    (start..end).any(|j| near_errand(w, j) || far_errand(w, j))
        || (lead_first && linked_errand(w, start))
}

/// Whether a first-person verb at `j` stands right before its errand (INT-038, L-3383, L-3384): an
/// [`ERRAND_FIRST`] verb and the personal `a` ("recojo a mi hija", never "llevo a cabo"), or a
/// [`FIRST_PERSON`] verb, at most two [`ERRAND_ADVERBS`], then `por` before a person or a linked
/// errand ("vengo por la niña", "voy a recoger a mi hijo").
fn near_errand(w: &[Word], j: usize) -> bool {
    if ERRAND_FIRST.contains(&key(w, j)) {
        return !w[j].clause_end && personal_a(w, j + 1, PERSON_NOUNS);
    }
    if !FIRST_PERSON.contains(&key(w, j)) {
        return false;
    }
    let adverbs = (j + 1..w.len().min(j + 3))
        .take_while(|&n| ERRAND_ADVERBS.contains(&key(w, n)))
        .count();
    let at = j + 1 + adverbs;
    if w[j..at].iter().any(|x| x.clause_end) {
        return false;
    }
    let por = key(w, at) == "por" && !w[at].clause_end && names_person(w, at + 1, PERSON_NOUNS);
    por || linked_errand(w, at)
}

/// Whether a first-person verb at `j` reaches its errand over at most [`MAX_ERRAND_GAP`] words of
/// the clause, none of them a [`blocks`] word (INT-038, D-7583): her own child ([`own_child`],
/// "paso a las 3 por mi hijo") or, after a [`FIRST_PERSON`] verb, a linked errand with the
/// personal `a` ("estoy esperando para recoger a mi hija").
fn far_errand(w: &[Word], j: usize) -> bool {
    let going = FIRST_PERSON.contains(&key(w, j));
    if !(going || ERRAND_FIRST.contains(&key(w, j))) || w[j].clause_end {
        return false;
    }
    let gap = w[j + 1..]
        .iter()
        .take(MAX_ERRAND_GAP)
        .take_while(|x| !blocks(x))
        .count();
    (j + 1..=j + 1 + gap).any(|at| {
        own_child(w, at)
            || (going
                && linked_errand(w, at)
                && (matches!(key(w, at + 2), "a" | "al") || w[at + 2].cut))
    })
}

/// Whether `x` ends the reach of a first-person verb (D-7583): an [`ERRAND_BLOCKERS`] word, a
/// possessive, a scrubber cut or a clause end.
fn blocks(x: &Word) -> bool {
    let key = x.key.as_str();
    x.cut
        || x.clause_end
        || [ERRAND_BLOCKERS, POSSESSIVES, OWN]
            .iter()
            .any(|list| list.contains(&key))
}

/// `por`, `a` or `de` at `j` right before an [`OWN`] possessive and one of [`OWN_CHILDREN`]
/// ("por mi hijo", "los papeles de mi hija"; INT-038, D-7583).
fn own_child(w: &[Word], j: usize) -> bool {
    matches!(key(w, j), "por" | "a" | "de") && !w[j].clause_end && own_noun(w, j + 1)
}

/// An [`OWN`] possessive at `j` right before one of [`OWN_CHILDREN`] ("mis hijos").
fn own_noun(w: &[Word], j: usize) -> bool {
    OWN.contains(&key(w, j)) && !w[j].clause_end && OWN_CHILDREN.contains(&key(w, j + 1))
}

/// `a` or `para` at `j`, then an errand with its person ("a recoger a mi hijo", INT-038, D-7415).
fn linked_errand(w: &[Word], j: usize) -> bool {
    ERRAND_LINKS.contains(&key(w, j)) && !w[j].clause_end && infinitive_errand(w, j + 1)
}

/// `recoger` or `dejar` at `j` right before its person, with or without the personal `a`; never
/// `dejar de` (to quit) or a thing left or collected (INT-038, L-3387). After `recoger` the
/// personal `a` may also name a [`COLLECTED`] adult or group (D-7583). An [`ERRAND_CARRY`] verb at
/// `j` needs a [`carried_child`] (L-3379, D-7684).
fn infinitive_errand(w: &[Word], j: usize) -> bool {
    let verb = key(w, j);
    let to_child = if ERRAND.contains(&verb) {
        personal_a(w, j + 1, PERSON_NOUNS)
            || personal_a(w, j + 1, objects(verb))
            || names_person(w, j + 1, PERSON_NOUNS)
    } else {
        ERRAND_CARRY.contains(&verb) && carried_child(w, j + 1)
    };
    to_child && !w[j].clause_end
}

/// Whether the words from `j`, right after an [`ERRAND_CARRY`] verb, name the sender's own child
/// (INT-038, L-3379, D-7684): with or without the personal `a`, an [`OWN`] possessive and one of
/// [`OWN_CHILDREN`], with at most two [`NOUN_MODIFIERS`] between ("a mis dos hijos"). A pupil says
/// "los niños", "mi nena" and "mi chica" of friends, and a scrubber cut may be a friend or a street,
/// so none of those count; in doubt the stop stays.
fn carried_child(w: &[Word], j: usize) -> bool {
    let at = j + usize::from(key(w, j) == "a" && !w[j].clause_end);
    let between = (at + 1..w.len().min(at + 3))
        .take_while(|&n| NOUN_MODIFIERS.contains(&key(w, n)) && !w[n].clause_end)
        .count();
    OWN.contains(&key(w, at))
        && !w[at].clause_end
        && OWN_CHILDREN.contains(&key(w, at + 1 + between))
}

/// The nouns the personal `a` may name after the infinitive `verb` besides [`PERSON_NOUNS`].
fn objects(verb: &str) -> &'static [&'static str] {
    if verb == "recoger" {
        COLLECTED
    } else {
        PERSON_NOUNS
    }
}

/// The personal `a` at `j` before one of `nouns`, or `al` ("al niño", D-7583); a bare scrubber cut
/// after `a` is a name ("dejo a [removed]"; INT-038, L-3384), and a cut right before the noun is an
/// "al" the scrubber took for the name Al ("recoger [removed] niño").
fn personal_a(w: &[Word], j: usize, nouns: &[&str]) -> bool {
    if w.get(j).is_none_or(|x| x.clause_end) {
        return false;
    }
    match key(w, j) {
        "a" => names_person(w, j + 1, nouns) || w.get(j + 1).is_some_and(|x| x.cut),
        "al" => noun_after(w, j, nouns),
        _ => w[j].cut && nouns.contains(&key(w, j + 1)),
    }
}

/// Whether the words from `j` name one of `nouns`, inside one clause (D-7415): alone, after a
/// [`PERSON_DETERMINERS`] word ("mi hija", "los niños"), or as a scrubber cut right after a
/// possessive. A bare cut or one after an article may be a street ("por [removed]"), so it names
/// none (L-3388); nor do "favor", "ahora", "eso", "la tarde".
fn names_person(w: &[Word], j: usize, nouns: &[&str]) -> bool {
    if nouns.contains(&key(w, j)) {
        return true;
    }
    let own = OWN.contains(&key(w, j));
    if !(own || PERSON_DETERMINERS.contains(&key(w, j))) || w[j].clause_end {
        return false;
    }
    let cut = POSSESSIVES.contains(&key(w, j)) && w.get(j + 1).is_some_and(|x| x.cut);
    cut || noun_after(w, j, nouns)
}

/// Whether one of `nouns` follows the determiner at `j` with at most two words between (D-7583):
/// [`NOUN_MODIFIERS`] before any noun ("mis dos hijos"), any word but a [`PHRASE_WORDS`] or
/// [`blocks`] one between an [`OWN`] possessive and an own child ("mi querido hijo").
fn noun_after(w: &[Word], j: usize, nouns: &[&str]) -> bool {
    let mine = OWN.contains(&key(w, j));
    let closed = |x: &Word| !x.clause_end && NOUN_MODIFIERS.contains(&x.key.as_str());
    let open = |x: &Word| !blocks(x) && !PHRASE_WORDS.contains(&x.key.as_str());
    (j + 1..=j + 3).any(|at| {
        let noun = key(w, at);
        nouns.contains(&noun)
            && (w[j + 1..at].iter().all(closed)
                || (mine && OWN_CHILDREN.contains(&noun) && w[j + 1..at].iter().all(open)))
    })
}

/// INT-038, D-6102, L-1611: only a complete errand immediately after the school
/// in the same clause qualifies. A later instruction cannot erase a school statement.
fn pickup_after(w: &[Word], end: usize) -> bool {
    if w[end - 1].clause_end {
        return false;
    }
    PICKUP.contains(&key(w, end))
        || (matches!(
            (key(w, end), key(w, end + 1)),
            ("pick", "up") | ("drop", "off")
        ) && !w[end].clause_end)
}
