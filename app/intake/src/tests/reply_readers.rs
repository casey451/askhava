//! Reads of a homeowner's short safety answers: negated, unsure, questioning and reordered ones.
//! Requirements: INT-006, INT-015, INT-025, INT-030, INT-037, INT-039.
//! Decisions: D-982, D-2836, D-7406. Tests: TD-INT-01, TD-INT-10, TD-INT-13, TD-INT-16, TD-INT-21.
//!
//! Pure cases only. The SAFE reply, the emergency-or-regular choice, "How soon?", the INT-037
//! beep answer and a question-bank Yes or No are each read by their own function, all sharing
//! `reply_words`; [`READS`] runs one table of replies through every one of them, so an unclear
//! reply is never read as the safe, affirmative or chosen answer anywhere. Fake words only.

use laftly_ai::api::WriteSources;
use laftly_catalog::api::question_bank;
use laftly_privacy::api::{CommonWords, Known, NameMemory, scrub};

use crate::api::{AiTurn, BankRun, BankSettings, Given, Heard, Next};
use crate::emergency::{
    BEEP_TWO_LISTS, Choice, Urgency, beep_is_alarm, choice, is_safe_reply, urgency,
};

/// TD-INT-10 (INT-025, D-982, D-7406), L-1674: a Spanish "no" several words before the safe word,
/// or a "nobody" or "nadie", is a negation; a plain Spanish or English safe reply still counts.
#[test]
fn td_int_10_a_far_negation_is_not_safe() {
    for words in [
        "No me siento segura",
        "No nos sentimos seguros",
        "No creo que estemos seguros",
        "nadie esta seguro aqui",
        "nobody feels safe",
    ] {
        assert!(!is_safe_reply(words), "{words}");
    }
    for words in ["estamos seguros", "sí, estoy segura", "we are safe now"] {
        assert!(is_safe_reply(words), "{words}");
    }
}

/// TD-INT-10 (INT-025, D-982, D-7406), L-1676: a one-word reply asked as a question is not the
/// safe reply; nor, since D-7635, is the same word without the mark, which may only mean "got it".
#[test]
fn td_int_10_a_one_word_question_is_not_safe() {
    for words in ["ok?", "Yes?", "¿sí?", "¿si?", "okay??"] {
        assert!(!is_safe_reply(words), "{words}");
    }
    for words in ["ok", "Yes", "si", "sí"] {
        assert!(!is_safe_reply(words), "{words}");
    }
}

/// TD-INT-10 (INT-025, D-7406), L-1677: a safe or ok word negated or taken back later in the
/// reply ends nothing. Decided here: "we're safe outside now" is safe, and "safe, not sure what
/// to do next" is not (a not-sure reply keeps the hold; she can still reply SAFE).
#[test]
fn td_int_10_a_later_denial_takes_the_safe_word_back() {
    for words in [
        "I'm ok but we are not safe",
        "safe, well not really",
        "we're safe, but not ok",
        "estamos seguros, pero no",
        "safe, not sure what to do next",
    ] {
        assert!(!is_safe_reply(words), "{words}");
    }
    assert!(is_safe_reply("we're safe outside now"));
    assert!(is_safe_reply("we're safe, don't worry"));
}

/// TD-INT-16 (INT-006, INT-015, D-982, D-7406), L-1665: a negated "normal" or "regular" never
/// reads as Regular, in either order; a reply that still names both is asked again.
#[test]
fn td_int_16_the_choice_reads_negations_in_either_order() {
    for words in [
        "this isn't normal, it's an emergency",
        "no es normal, es una emergencia",
        "emergency, not regular",
        "not regular, emergency",
        "No, it's an emergency",
    ] {
        assert_eq!(choice(words), Some(Choice::Emergency), "{words}");
    }
    for words in ["regular please", "2", "not an emergency, regular", "normal"] {
        assert_eq!(choice(words), Some(Choice::Regular), "{words}");
    }
    for words in ["regular or emergency", "not sure", "no sé", "isn't normal"] {
        assert_eq!(choice(words), None, "{words}");
    }
}

/// TD-INT-01 (INT-037, D-361, D-7406), L-1668: answer 2 in its other forms sends the 911 text.
#[test]
fn td_int_01_beep_answer_two_in_any_form() {
    for words in [
        "it won't stop",
        "keeps beeping",
        "two",
        "dos",
        "sigue sonando",
        "it's ringing nonstop",
        "la alarma no para",
        "it keeps going off",
        "2",
        "No, it keeps going off",
        "No, it's going off",
    ] {
        assert!(beep_is_alarm(words), "{words}");
    }
}

/// TD-INT-01 (INT-037, D-361, D-7406), L-1664: a negated alarm, a chirp said with the word
/// "alarm" and answer 1 are a chirp.
#[test]
fn td_int_01_beep_negated_or_chirp_is_not_answer_two() {
    for words in [
        "not an alarm, just a chirp",
        "1, the smoke alarm chirps",
        "it's not going off",
        "no esta sonando",
        "1",
        "just a chirp",
        "every minute or so",
        "the alarm",
    ] {
        assert!(!beep_is_alarm(words), "{words}");
    }
}

/// TD-INT-01 (INT-002, INT-037, D-7406), class guard: every going-off phrase the 911 list knows,
/// and every other answer-2 phrase, reads as answer 2 by itself and in a sentence.
#[test]
fn td_int_01_every_going_off_phrase_is_answer_two() {
    for phrase in BEEP_TWO_LISTS.iter().flat_map(|list| list.iter()) {
        assert!(beep_is_alarm(phrase), "{phrase}");
        assert!(
            beep_is_alarm(&format!("the alarm {phrase} now")),
            "{phrase}"
        );
    }
}

/// One reply and what each safety-answer reader makes of it: the SAFE reply, a question-bank Yes
/// or No (the electrical `danger` question), the choice, the INT-037 answer and "How soon?".
struct Read {
    words: &'static str,
    safe: bool,
    yes_no: Option<Given>,
    choice: Option<Choice>,
    beep_two: bool,
    soon: Option<Urgency>,
}

const NO: Option<Given> = Some(Given::Option(2));
const YES: Option<Given> = Some(Given::Option(1));
const UNSURE: Option<Given> = Some(Given::NotSure);

/// A row of [`READS`].
const fn read(
    words: &'static str,
    safe: bool,
    yes_no: Option<Given>,
    (choice, beep_two, soon): (Option<Choice>, bool, Option<Urgency>),
) -> Read {
    Read {
        words,
        safe,
        yes_no,
        choice,
        beep_two,
        soon,
    }
}

/// Negated, unsure, questioning and reordered replies, English and Spanish, and plain controls.
const READS: &[Read] = &[
    read("not safe", false, None, (None, false, None)),
    read("no I'm not", false, NO, (None, false, None)),
    read("No, I'm not ok", false, NO, (None, false, None)),
    read("we're not ok", false, None, (None, false, None)),
    read("I think so?", false, None, (None, false, None)),
    read("I think so", false, None, (None, false, None)),
    read("maybe yes", false, None, (None, false, None)),
    read("creo que sí", false, None, (None, false, None)),
    read(
        "not sure",
        false,
        UNSURE,
        (None, false, Some(Urgency::NotSure)),
    ),
    read(
        "no sé",
        false,
        UNSURE,
        (None, false, Some(Urgency::NotSure)),
    ),
    read(
        "no lo sé",
        false,
        UNSURE,
        (None, false, Some(Urgency::NotSure)),
    ),
    read(
        "No estoy seguro",
        false,
        UNSURE,
        (None, false, Some(Urgency::NotSure)),
    ),
    read(
        "no idea",
        false,
        UNSURE,
        (None, false, Some(Urgency::NotSure)),
    ),
    read("ok?", false, None, (None, false, None)),
    read("Yes?", false, None, (None, false, None)),
    read("¿sí?", false, None, (None, false, None)),
    read("safe, well not really", false, None, (None, false, None)),
    read(
        "I'm ok but we are not safe",
        false,
        None,
        (None, false, None),
    ),
    read("No me siento segura", false, NO, (None, false, None)),
    read("No, it's not sparking", false, NO, (None, false, None)),
    read(
        "emergency, not regular",
        false,
        None,
        (Some(Choice::Emergency), false, None),
    ),
    read(
        "not regular, emergency",
        false,
        None,
        (Some(Choice::Emergency), false, None),
    ),
    read(
        "not an emergency, regular",
        false,
        None,
        (Some(Choice::Regular), false, None),
    ),
    read(
        "not an alarm, just a chirp",
        false,
        None,
        (None, false, None),
    ),
    read("it's not going off", false, None, (None, false, None)),
    read("No, it keeps going off", false, NO, (None, true, None)),
    read("la alarma no para", false, None, (None, true, None)),
    read("yes", false, YES, (None, false, None)),
    read("Yes, we're safe", true, YES, (None, false, None)),
    read("no", false, NO, (None, false, None)),
    read(
        "not today, in a few days",
        false,
        None,
        (None, false, Some(Urgency::FewDays)),
    ),
];

/// The electrical `danger` question's reading of `reply` (Yes, No, Not sure), or `None` when it
/// is asked again.
fn yes_no(reply: &str) -> Option<Given> {
    let bank = question_bank().expect("the shipped bank loads");
    let mut run = BankRun::new(
        &bank.sets["electrical"],
        false,
        true,
        BankSettings::default(),
    );
    let common = CommonWords::default();
    let known = Known {
        common: &common,
        vault_name: None,
    };
    let words = scrub("outlet buzzing", &known, &mut NameMemory::default());
    let sources = WriteSources {
        words: &words,
        answers: &[],
        photo_notes: &[],
        business_names: &[],
    };
    let Next::Ask(prompt) = run.next("", &AiTurn::default(), &sources) else {
        panic!("the danger question is asked");
    };
    assert_eq!(prompt.id, "danger");
    match run.hear(reply) {
        Heard::Stored(given) => Some(given),
        _ => None,
    }
}

/// TD-INT-01, TD-INT-10, TD-INT-13, TD-INT-16, TD-INT-21 (INT-006, INT-015, INT-025, INT-030,
/// INT-037, INT-039, D-7406), class guard: every safety-answer reader reads each row of [`READS`]
/// as the row says, so no negated, unsure or questioning reply is the safe reply or a Yes.
#[test]
fn every_safety_reader_reads_unclear_replies_as_unclear() {
    for row in READS {
        let w = row.words;
        assert_eq!(is_safe_reply(w), row.safe, "safe: {w}");
        assert_eq!(yes_no(w), row.yes_no, "yes or no: {w}");
        assert_eq!(choice(w), row.choice, "choice: {w}");
        assert_eq!(beep_is_alarm(w), row.beep_two, "beep: {w}");
        assert_eq!(urgency(w), row.soon, "how soon: {w}");
    }
}

/// INT-006, INT-015, D-7406, L-1666: a direct adjective stays with its
/// emergency answer. A new clause and a leading numeric choice still decide.
#[test]
fn td_int_16_negated_emergency_modifiers_do_not_dispatch() {
    for words in [
        "not a real emergency",
        "this isn't an actual emergency",
        "not really an emergency",
        "not actually an emergency",
        "not actually a real emergency",
        "not really a genuine emergency",
        "no es una verdadera emergencia",
        "no es una emergencia real",
    ] {
        assert_eq!(choice(words), None, "{words}");
        let regular = format!("{words}, regular");
        assert_eq!(choice(&regular), Some(Choice::Regular), "{regular}");
    }
    for words in [
        "It's a real emergency",
        "No, it's an actual emergency",
        "No, actually an emergency",
        "not a real emergency earlier, now an emergency",
        "1 not an actual emergency",
    ] {
        assert_eq!(choice(words), Some(Choice::Emergency), "{words}");
    }
    assert_eq!(choice("2 a real emergency"), Some(Choice::Regular));
}

/// INT-006, INT-015, D-7406, L-3402: a questioned or hedged "regular" is never a sure choice; a
/// questioned or hedged emergency, or a leading number, still reads as its answer.
#[test]
fn l3402_question_or_hedged_choice_is_unclear() {
    for words in [
        "regular?",
        "¿normal?",
        "maybe regular",
        "I think regular",
        "probably normal",
        "tal vez regular",
        "is it regular",
        "maybe 1",
    ] {
        assert_eq!(choice(words), None, "{words}");
    }
    for (words, want) in [
        ("regular", Choice::Regular),
        ("1", Choice::Emergency),
        ("2", Choice::Regular),
        ("emergency", Choice::Emergency),
        ("1?", Choice::Emergency),
        ("1, how soon can they come?", Choice::Emergency),
        ("es una emergencia", Choice::Emergency),
        ("it's an emergency, can they come now?", Choice::Emergency),
        ("I think it's an emergency", Choice::Emergency),
    ] {
        assert_eq!(choice(words), Some(want), "{words}");
    }
}
