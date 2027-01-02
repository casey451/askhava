//! The 911-list screen, the SAFE hold, the INT-037 question, "How soon?" and the night count's
//! texts (TD-INT-01, TD-INT-10, TD-INT-13, TD-INT-15, TD-INT-16: INT-002 to INT-006, INT-024 to
//! INT-026, INT-030, INT-033, INT-037, D-436).
//!
//! Pure cases call the matcher and the offer rule; database cases run `on_text` and
//! `receive_answer` on a fresh database with fake IDs only. The whole urgent-emergency flow with
//! a business in the night count is `tests/integration/tests/emergency_flow.rs`. A request texted
//! mid-conversation opens through the carrier entry that writes its `sms` record, as production
//! does; bare `on_text` stays only for the no-record refusal case (T873, D-6145).

use jiff::{SignedDuration, Timestamp};
use laftly_messaging::api::{Language, Registry, render};
use secrecy::SecretString;
use sqlx::types::Uuid;

use crate::api::{
    Asked, CHOICE_TEMPLATE, Handled, NIGHT_MANY_TEMPLATE, NIGHT_NONE_TEMPLATE, NIGHT_ONE_TEMPLATE,
    Screened, TextIn, emergency_events, is_night, offer, on_text, receive_answer, receive_text,
    safe_hold,
};
use crate::emergency::{Check, Choice, Hazard, Urgency, check, choice, is_safe_reply, urgency};
use crate::rules::{CONSENT_TEMPLATE, Inbound, SAFETY_TEMPLATE, Settings};
use crate::service::BEEP_TEMPLATE;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

/// TD-INT-01 (INT-002, INT-004, D-436): the 911 list in English and Spanish.
const MATCHES: &[(&str, Hazard)] = &[
    ("smell gas", Hazard::Gas),
    ("gas leak", Hazard::Gas),
    ("gas line is hissing", Hazard::Gas),
    ("rotten egg smell", Hazard::Gas),
    ("huele a gas", Hazard::Gas),
    ("propane smell by the tank", Hazard::Gas),
    ("CO alarm going off", Hazard::CoAlarm),
    ("la alarma está sonando", Hazard::CoAlarm),
    ("smoke in the kitchen", Hazard::SmokeFire),
    ("outlet caught fire", Hazard::SmokeFire),
    (
        "There is a fire. Alarming heat in the hallway.",
        Hazard::SmokeFire,
    ),
    ("I see smoke. Alarming noise outside.", Hazard::SmokeFire),
    ("fire alarms and a fire", Hazard::SmokeFire),
    ("smoke by the smoke detectors", Hazard::SmokeFire),
    ("Hay humo junto al detector de humos", Hazard::SmokeFire),
    ("Las alarmas de humos fallan. Hay humo.", Hazard::SmokeFire),
    ("en llamas", Hazard::SmokeFire),
    ("outlet is sparking", Hazard::Electrical),
    ("breaker panel is smoking", Hazard::Electrical),
    ("power line down in the yard", Hazard::PowerLine),
];

/// TD-INT-01, TD-INT-10 (INT-002, INT-026, INT-037, D-436): no stem matches these.
const CLEAR: &[&str] = &[
    "pipe burst, water everywhere",
    "AC died, 92 inside",
    "no heat",
    "dizzy and head hurts",
    "gas water heater not working",
    "need a gas line for my new stove",
    "fire pit install",
    "my smoke detector chirps",
    "pool shock",
    "the breaker panel is buzzing and hot to the touch",
    "my sink is leaking",
];

/// TD-INT-01 (INT-002, INT-037): every 911-list phrase matches its entry, nothing else does, and
/// "smoke detector beeping" gets the INT-037 question.
#[test]
fn td_int_01_the_911_list_matches_by_stem() {
    for (words, hazard) in MATCHES {
        assert_eq!(check(words, false), Check::Match(*hazard), "{words}");
    }
    for words in CLEAR {
        assert_eq!(check(words, false), Check::Clear, "{words}");
    }
    assert_eq!(check("smoke detector beeping", false), Check::BeepQuestion);
    assert_eq!(
        check("CO detector beeping, low battery", false),
        Check::Clear
    );
    assert_eq!(check("smoke alarm beeps every minute", false), Check::Clear);
}

/// INT-037: distinguish a location from a battery clue. A real alarm takes precedence.
#[test]
fn beeping_alarm_requires_a_whole_battery_clue() {
    for words in [
        "smoke alarm beeping on the lower floor",
        "smoke alarm beeping upstairs",
        "CO alarm beeping by the lowest stair",
    ] {
        assert_eq!(check(words, false), Check::BeepQuestion, "{words}");
    }
    for words in [
        "CO alarm beeping, display reads LOW!",
        "smoke alarm beeping once a minute downstairs",
        "smoke alarm beeping, battery's dead",
        "smoke alarm beeping, battery’s dead",
        "smoke detector beeping, changed batteries",
        "la alarma de humo pita, batería baja",
        "el detector de humo está pitando, cambié las baterías",
        "la alarma de humo pita cada minuto",
    ] {
        assert_eq!(check(words, false), Check::Clear, "{words}");
    }
    assert_eq!(
        check("smoke alarm beeping, low battery, now going off", false),
        Check::Match(Hazard::CoAlarm)
    );
}

/// TD-INT-01 (INT-002, D-165): street names never match: not in the name-and-address answer, and
/// not as an address pattern inside another message, while a real hazard beside one still does.
#[test]
fn td_int_01_addresses_are_not_hazards() {
    for answer in [
        "Pat, 100 Smoketree Test Ave",
        "Burst Test Ln",
        "Smoketree Ave",
    ] {
        assert_eq!(check(answer, true), Check::Clear, "{answer}");
        assert_eq!(check(answer, false), Check::Clear, "{answer}");
    }
    let real = check("I smell gas at 100 Smoketree Test Ave", false);
    assert_eq!(real, Check::Match(Hazard::Gas));
    assert_eq!(check("smell gas", true), Check::Clear);
}

/// TD-INT-01 (INT-002, D-165, D-982): an all-caps or title-case message keeps its hazard words
/// beside a street name; only the street name (up to three words and a house number) goes.
#[test]
fn td_int_01_street_removal_keeps_hazard_words() {
    let real = [
        ("GAS LEAK AT HOUSE ON MAIN ST", Hazard::Gas),
        ("SMELL GAS NEAR THE TANK BY OAK DR", Hazard::Gas),
        (
            "There Is Smoke Coming From The Panel On Elm St",
            Hazard::Electrical,
        ),
        ("Smell Gas 100 Smoketree Test Ave", Hazard::Gas),
        ("OUTLET SPARKING AT 12 PALM LN", Hazard::Electrical),
    ];
    for (words, hazard) in real {
        assert_eq!(check(words, false), Check::Match(hazard), "{words}");
    }
    assert_eq!(
        check("Leaking Faucet On Burst Test Ln", false),
        Check::Clear
    );
}

/// TD-INT-01 (INT-002, D-982): the power line in its other word orders.
#[test]
fn td_int_01_power_line_word_orders() {
    for words in [
        "sparking power line by the road",
        "there is a sparking wire in the yard",
        "power line fell on the fence",
        "a power line is down",
        "the wires are sparking",
        "downed wire out back",
    ] {
        assert_eq!(
            check(words, false),
            Check::Match(Hazard::PowerLine),
            "{words}"
        );
    }
}

/// TD-INT-01 (INT-002, D-982): everyday words near a 911-list stem do not match.
#[test]
fn td_int_01_no_false_matches() {
    for words in [
        "need a new spark plug for the mower",
        "the stove burner won't light",
        "fix the smoker on my patio",
        "mount a fire extinguisher in the garage",
        "car alarm going off next door",
        "phone line down since Monday",
        "my fire alarm keeps chirping",
        "fire alarm fire alarm",
        "fire alarms and smoke detectors",
        "fire pits, fire tables, fire sprinklers and fire extinguishers",
        "detectores de humo y alarmas de humo",
        "Cambiar el detector de humos",
        "Cambiar los detectores de humos",
        "Cambiar la alarma de humos",
        "Cambiar las alarmas de humos",
        "spark plugs and shock absorbers",
        "car alarms going off",
        "internet lines down",
        "El quemador de la estufa no prende, revisen el cable",
        "cambiar los quemadores y un interruptor",
        "Install a sparkling new outlet",
        "I want the switch plates sparkling clean",
        "Cuanto tiempo toma arreglar el quemador?",
        "¿Cuánto tiempo toma cambiar un foco quemado?",
        "el foco está quemado, puedo tomar una foto",
        "planta de tomate quemada por el sol",
        "ya hemos tomado fotos del foco quemado",
        "la alarma del carro está sonando",
        "la alarma de mi coche no para, suena toda la noche",
        "la alarma contra robo está sonando",
        "la alarma del despertador suena",
        "my car alarm keeps beeping",
        "alarm clock beeping",
        "la alarma del carro está pitando",
        "non-smoking household, need a painter",
        "Non smoking home, the switch plate is cracked",
        "no smoking please, need a painter",
        "replace the no-smoking sign by the outlet",
        "I smoked a brisket and now the sink drain is clogged",
        "smoked ribs grease clogged my drain",
        "casa de no fumar, necesito pintor",
    ] {
        assert_eq!(check(words, false), Check::Clear, "{words}");
    }
}

/// INT-002, D-7632 (L-1650): "no smoking" and smoked food hide no smoke said beside them, and a bare
/// "smoked" or "smoking" is still smoke, in English and Spanish.
#[test]
fn td_int_01_no_smoking_and_smoked_food_hide_no_smoke() {
    for (words, hazard) in [
        ("the oven is smoking", Hazard::SmokeFire),
        ("the dryer smoked and then quit", Hazard::SmokeFire),
        ("my oven smoked up the kitchen", Hazard::SmokeFire),
        ("the oven smoked the turkey", Hazard::SmokeFire),
        (
            "I smoked a brisket and the vent is smoking",
            Hazard::SmokeFire,
        ),
        ("non-smoking house but I see smoke", Hazard::SmokeFire),
        ("non smoking house, outlet is smoking", Hazard::Electrical),
        ("No. Smoking outlet in the hall", Hazard::Electrical),
        ("is it hot? no, smoking", Hazard::SmokeFire),
        ("the outlet smoked", Hazard::Electrical),
        ("casa de no fumar pero hay humo", Hazard::SmokeFire),
        ("sale humo del horno", Hazard::SmokeFire),
    ] {
        assert_eq!(check(words, false), Check::Match(hazard), "{words}");
    }
}

/// INT-002, INT-037, D-982, D-7632 (L-1654, L-1657): a car, burglar or security alarm said in either
/// language hides no home alarm beside it, and one that senses carbon monoxide counts.
#[test]
fn td_int_01_a_car_or_security_alarm_hides_no_home_alarm() {
    for words in [
        "la alarma está sonando",
        "la alarma de la casa está sonando",
        "la alarma de la cocina suena, no es la alarma del carro",
        "suena la alarma del garaje",
        "la alarma de monóxido está sonando",
        "suena la alarma de seguridad",
        "las alarmas de seguridad están sonando",
        "My security alarm says CO and is going off",
        "the burglar alarm panel reads carbon and is going off",
        "la alarma de seguridad de monóxido está sonando",
        "la alarma de seguridad de CO está sonando",
        "the security alarm says carbon monoxide and is going off",
        "car alarm and CO alarm going off",
        "el detector está sonando",
    ] {
        assert_eq!(
            check(words, false),
            Check::Match(Hazard::CoAlarm),
            "{words}"
        );
    }
    for words in [
        "the smoke alarm beeps, not my car alarm",
        "la alarma pita",
        "la alarma de seguridad está pitando",
        "My security alarm keeps beeping CO",
        "My security alarm keeps beeping carbonmonoxide",
        "My security alarm keeps beeping C.O.",
        "My security alarm keeps beeping CO2",
        "My security alarm keeps beeping C0",
        "My security alarm keeps beeping carbo nmonoxide",
        "la alarma del carro no, la alarma de humo está pitando",
        "the security alarm for carbon monoxide is beeping",
    ] {
        assert_eq!(check(words, false), Check::BeepQuestion, "{words}");
    }
}

/// INT-002, D-7632 (L-1653, L-1655): a burner, "sparkling new" and the verb "tomar" never hide a
/// sparking, smoking or burning part said beside them, and a scorch mark still counts.
#[test]
fn td_int_01_words_near_an_electric_stem_hide_no_hazard() {
    for words in [
        "el quemador echa chispas por el cable",
        "el quemador funciona pero el cable se quema",
        "el enchufe tiene marcas de quemaduras",
        "la toma echa chispas",
        "las tomas están quemadas",
        "la tomada echa chispas",
        "el tomarcorriente echa chispas",
        "la tomar corriente saca chispas",
        "la tomar de corriente saca chispas",
        "la tomar echa chispas",
        "la toman echa chispas",
        "las tomara estan quemadas",
        "No Smoking outlet in the hall",
        "el tomarcoriente echa chispas",
        "el tomacorriente se está quemando",
        "¿cuánto tiempo toma venir? la toma echa chispas",
        "my outlet is sparkling",
        "the outlet is sparkling white and hot",
        "the outlet is sparkling water got in it",
        "the new outlet sparks",
        "sparkling new outlet is sparking",
        "the outlet is sparkling. New smell too",
    ] {
        assert_eq!(
            check(words, false),
            Check::Match(Hazard::Electrical),
            "{words}"
        );
    }
}

/// TD-INT-01 (INT-002, D-4777): Spanish gas reports with a sign word anywhere, in English and
/// Spanish pairs, match `Gas`; the gas not-list stays clear.
#[test]
fn td_int_01_spanish_gas_signs_match() {
    for (english, spanish) in [
        ("I smell gas in the kitchen", "huelo gas en la cocina"),
        (
            "there is a leak in the gas pipe",
            "hay una fuga en la tubería de gas",
        ),
        ("it smells strongly of gas", "huele mucho a gas"),
        (
            "gas is escaping from the meter",
            "se escapa el gas del medidor",
        ),
        ("strong gas odor outside", "olor fuerte de gas afuera"),
        (
            "gas water heater leak",
            "calentador de gas con fuga de agua",
        ),
    ] {
        assert_eq!(
            check(english, false),
            Check::Match(Hazard::Gas),
            "{english}"
        );
        assert_eq!(
            check(spanish, false),
            Check::Match(Hazard::Gas),
            "{spanish}"
        );
    }
    for words in [
        "calentador de gas no funciona",
        "la estufa de gas no prende",
        "el gas está caro",
        "cambiar el tanque de gas",
    ] {
        assert_eq!(check(words, false), Check::Clear, "{words}");
    }
}

/// TD-INT-01 (INT-002, D-4777): something burning with no electric part named is a smoke or fire
/// report in English and Spanish, any burning smell erring toward 911; a burned-out bulb, fuse or
/// motor with no smell stays clear.
#[test]
fn td_int_01_burning_smells_match_smoke_fire() {
    for (english, spanish) in [
        ("smell of burning", "huele a quemado"),
        ("something is burning", "se está quemando la casa"),
        ("burning smell in the house", "olor a quemado en la casa"),
        ("smells like burning", "huele a quemado en la cocina"),
        ("there is fire in the kitchen", "hay fuego"),
        ("there is smoke in the hall", "hay humo"),
        ("burnt toast smell", "olor a quemado en la sala"),
        ("something burning in here", "algo se quema en la cocina"),
    ] {
        let fire = Check::Match(Hazard::SmokeFire);
        assert_eq!(check(english, false), fire, "{english}");
        assert_eq!(check(spanish, false), fire, "{spanish}");
    }
    for words in [
        "huele a algo quemándose",
        "algo se quemó y hay mucho olor",
        "se quema la casa",
        "se quema mi casa",
        "se quema algo en la cocina",
        "my house is burning",
        "the garage is burning",
        "the house's burning down",
    ] {
        assert_eq!(
            check(words, false),
            Check::Match(Hazard::SmokeFire),
            "{words}"
        );
    }
    for words in [
        "se quema el foco",
        "se quema el fusible",
        "se quemó el motor",
        "el motor está quemado",
        "the bulb burned out",
        "se quema la bombilla",
        "se quema la luz",
        "se quema mi foco",
        "I burned my hand on the pan",
        "the toast burned",
        "el quemador huele raro",
    ] {
        assert_eq!(check(words, false), Check::Clear, "{words}");
    }
}

/// TD-INT-01 (INT-002, D-4777, D-4802): a place burning, an English possessive or a Spanish place
/// before "se" and a burning word, is `SmokeFire`; a bulb or light burning out stays clear.
#[test]
fn td_int_01_places_burning_match_smoke_fire() {
    for words in [
        "the kitchen's burning",
        "the garage's burning",
        "mi casa se quema",
        "la casa se quema",
        "la cocina se está quemando",
        "el techo se quemó",
    ] {
        assert_eq!(
            check(words, false),
            Check::Match(Hazard::SmokeFire),
            "{words}"
        );
    }
    for words in ["el foco se quemó", "la luz se quemó", "se quema mi foco"] {
        assert_eq!(check(words, false), Check::Clear, "{words}");
    }
}

/// TD-INT-10 (INT-025, D-982): a negated or questioning reply is never the safe reply.
#[test]
fn td_int_10_negated_and_questions_are_not_safe() {
    for words in [
        "I don't feel safe",
        "dont think we are safe",
        "is it safe to go back in?",
        "is it safe to go back in",
        "can we go back in, is it safe",
        "we're not ok",
        "I don't think we're fine",
        "no estamos seguros",
        "estamos seguros?",
    ] {
        assert!(!is_safe_reply(words), "{words}");
    }
    for words in [
        "we're safe outside now",
        "I'm ok",
        "estamos seguros",
        "Safe now",
    ] {
        assert!(is_safe_reply(words), "{words}");
    }
}

/// TD-INT-13 (INT-030, INT-006, D-982): a negated "Today" or emergency never reads as one, and a
/// "by <day>" is answer 4.
#[test]
fn td_int_13_negated_answers_are_not_today() {
    assert_ne!(urgency("not urgent"), Some(Urgency::Today));
    assert_ne!(urgency("not urgently"), Some(Urgency::Today));
    assert_eq!(urgency("not today, in a few days"), Some(Urgency::FewDays));
    assert_eq!(urgency("by 12/1"), Some(Urgency::ByDay));
    assert_eq!(urgency("by Friday please"), Some(Urgency::ByDay));
    assert_eq!(urgency("by May"), Some(Urgency::ByDay));
    assert_eq!(urgency("by Friday"), Some(Urgency::ByDay));
    assert_eq!(urgency("by Fri"), Some(Urgency::ByDay));
    assert_eq!(urgency("para mayo"), Some(Urgency::ByDay));
    assert_eq!(urgency("by tomorrow"), Some(Urgency::ByDay));
    assert_eq!(urgency("by next week"), Some(Urgency::ByDay));
    assert_ne!(urgency("by maybe"), Some(Urgency::ByDay));
    assert_ne!(urgency("by maybe next week"), Some(Urgency::ByDay));
    assert_eq!(urgency("1) today"), Some(Urgency::Today));
    assert_eq!(choice("not an emergency, regular"), Some(Choice::Regular));
    assert_eq!(choice("not an emergency"), None);
    assert_eq!(choice("emergency please"), Some(Choice::Emergency));
}

/// TD-INT-13 (INT-030, D-7632, L-1667): a "today" or "urgent" word with a negation on it in its own
/// clause is not Today; a negation of something else leaves it Today.
#[test]
fn td_int_13_a_negation_near_urgent_is_read_in_its_clause() {
    for words in [
        "not very urgent",
        "not super urgent",
        "it's not all that urgent",
        "nothing urgent",
        "doesn't need to be today",
        "it doesn't have to be today, not very urgent",
        "I don't need it today",
        "no es muy urgente",
        "no es tan urgente",
        "nada urgente",
        "no tiene que ser hoy",
        "not today, sure",
    ] {
        assert_eq!(urgency(words), None, "{words}");
    }
    assert_eq!(
        urgency("not very urgent, in the next few days"),
        Some(Urgency::FewDays)
    );
    for words in [
        "very urgent",
        "it's not just urgent, it's an emergency",
        "no water, urgent",
        "no hot water today",
        "I can't wait, it's urgent",
        "toilet does not flush, need it today",
        "no, it's urgent",
        "not sure what broke but it's urgent",
        "no tengo agua, es urgente",
        "no puedo esperar, hoy",
        "es muy urgente",
    ] {
        assert_eq!(urgency(words), Some(Urgency::Today), "{words}");
    }
}

/// TD-INT-10 (INT-025, D-128, D-7635): the safe replies, and what does not count.
#[test]
fn td_int_10_safe_replies() {
    for words in [
        "safe",
        "SAFE",
        "seguro",
        "segura",
        "we're safe",
        "we're fine",
        "we're ok",
    ] {
        assert!(is_safe_reply(words), "{words}");
    }
    // D-7635: a bare yes or ok may only mean "got it", so she is asked again.
    for words in ["ok", "OK", "yes", "Yes"] {
        assert!(!is_safe_reply(words), "{words}");
    }
    for words in [
        "not safe",
        "no seguro",
        "help",
        "the smell is worse",
        "yes the gas is on",
    ] {
        assert!(!is_safe_reply(words), "{words}");
    }
}

/// TD-INT-13, TD-INT-16 (INT-030, INT-006, D-208, D-292): the four "How soon?" answers and the
/// emergency-or-regular choice.
#[test]
fn td_int_13_how_soon_and_the_choice_are_read() {
    let read = [
        ("1", Urgency::Today),
        ("Today, it's urgent", Urgency::Today),
        ("2", Urgency::FewDays),
        ("3", Urgency::NoRush),
        ("4", Urgency::ByDay),
    ];
    for (words, want) in read {
        assert_eq!(urgency(words), Some(want), "{words}");
    }
    assert_eq!(urgency("what?"), None);
    assert_eq!(choice("1"), Some(Choice::Emergency));
    assert_eq!(choice("Emergency"), Some(Choice::Emergency));
    assert_eq!(choice("2"), Some(Choice::Regular));
    assert_eq!(choice("hmm"), None);
}

fn az(time: &str) -> Timestamp {
    format!("2026-11-02T{time}:00-07:00").parse().expect("time")
}

/// TD-INT-15, TD-INT-13 (INT-033, INT-006, D-271, D-324, D-346): at 22:40 the count text comes
/// before the choice; with 0 the zero text goes alone and no choice is offered; at 14:00 only the
/// daytime choice goes, whatever the count.
#[test]
fn td_int_15_night_count_comes_before_the_choice() {
    assert!(is_night(az("22:40")) && is_night(az("07:59")) && is_night(az("20:00")));
    assert!(!is_night(az("14:00")) && !is_night(az("08:00")));
    let one = offer(az("22:40"), 1);
    assert_eq!(one.templates, [NIGHT_ONE_TEMPLATE, CHOICE_TEMPLATE]);
    assert!(one.offered);
    let many = offer(az("22:40"), 3);
    assert_eq!(many.templates, [NIGHT_MANY_TEMPLATE, CHOICE_TEMPLATE]);
    let none = offer(az("22:40"), 0);
    assert_eq!(
        (none.templates.as_slice(), none.offered),
        ([NIGHT_NONE_TEMPLATE].as_slice(), false)
    );
    for n in [0, 1, 5] {
        assert_eq!(offer(az("14:00"), n).templates, [CHOICE_TEMPLATE]);
    }
}

fn en(id: &str, values: &[(&str, &str)]) -> String {
    render(id, Language::En, false, values)
        .expect("render")
        .body
}

/// `text` with the brand file's names in place of its brand tokens, the Spanish names when
/// `spanish` (WORD-001, WORD-008, D-1932).
fn branded(text: &str, spanish: bool) -> String {
    laftly_core::api::brand()
        .fill(text, spanish)
        .expect("the brand fills")
}

/// TD-INT-15 (INT-006, INT-033, D-324, D-346, D-436): the count texts are INT-033's words, "1 HVAC
/// business ... gets" for one; the zero text is INT-033's exactly; the daytime choice names the
/// email marked EMERGENCY and the 60 minutes, and never a phone call or "reach you tonight".
#[test]
fn td_int_15_count_and_choice_wording() {
    let hvac = [("count", "3"), ("trade", "HVAC")];
    assert_eq!(
        en(NIGHT_MANY_TEMPLATE, &hvac),
        branded(
            "{brand_short}: 3 HVAC businesses on {brand} get emergency requests at night.",
            false
        )
    );
    assert_eq!(
        en(NIGHT_ONE_TEMPLATE, &hvac),
        branded(
            "{brand_short}: 1 HVAC business on {brand} gets emergency requests at night.",
            false
        )
    );
    assert_eq!(
        en(NIGHT_NONE_TEMPLATE, &hvac),
        branded(
            "{brand_short}: No HVAC business on {brand} gets emergency requests at night yet. Your request goes out at 8 a.m.",
            false
        )
    );
    let day = en(CHOICE_TEMPLATE, &[]);
    assert!(day.contains(
        "Emergency: businesses get your request by email marked EMERGENCY, and the business you \
         pick has 60 minutes to confirm. Businesses that get emergency requests at night may be \
         able to come tonight. After-hours work usually costs more."
    ));
    let lower = day.to_lowercase();
    assert!(!lower.contains("call") && !lower.contains("reach you tonight"));
}

/// TD-INT-01 (INT-004, D-436): none of this task's texts gives a number, 211, a utility, a
/// shutoff, a fan, "drink water" or a symptom word, in either language.
#[test]
fn td_int_01_no_advice_in_any_emergency_template() {
    let reg = Registry::embedded().expect("registry");
    let banned = [
        "211",
        "utility",
        "shutoff",
        "shut off",
        "fan ",
        "drink water",
        "dizzy",
        "headache",
    ];
    let ids = [
        BEEP_TEMPLATE,
        CHOICE_TEMPLATE,
        NIGHT_MANY_TEMPLATE,
        NIGHT_ONE_TEMPLATE,
        NIGHT_NONE_TEMPLATE,
        SAFETY_TEMPLATE,
    ];
    for id in ids {
        for language in [Language::En, Language::Es] {
            let (raw, _) = reg.template(id, language).expect("template");
            let lower = raw.to_lowercase();
            for word in banned {
                assert!(!lower.contains(word), "{word} in {id}");
            }
        }
    }
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

fn words(words: &str) -> Inbound<'_> {
    Inbound {
        words,
        opt_out: false,
        help: false,
        emergency: false,
        ai_spanish: None,
    }
}

fn text(contact: Uuid, minute: i64, inbound: Inbound<'_>) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(0x3900 + u128::from(minute.unsigned_abs())),
        contact,
        inbound,
        received_at: az("22:40") + SignedDuration::from_mins(minute),
    }
}

fn templates(handled: &Handled) -> Vec<&'static str> {
    handled.texts.iter().map(|q| q.template).collect()
}

async fn send(db: &mut Db, contact: Uuid, minute: i64, said: &str) -> Handled {
    receive_text(
        db,
        &secret(),
        &text(contact, minute, words(said)),
        Settings::default(),
    )
    .await
    .expect("handled")
}

/// TD-INT-01, TD-INT-16 (INT-002, INT-003, INT-005, INT-024, D-436): a match mid-conversation gets
/// the 911 text and holds the cards until SAFE; the request continues after SAFE; a new number's
/// "smell gas" gets the 911 text first, the consent text second.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_01_a_match_mid_conversation_holds_cards_until_safe(mut db: Db) {
    let first = Uuid::from_u128(0x391);
    let opened = send(&mut db, first, 0, "my sink is leaking").await;
    assert_eq!(templates(&opened), [CONSENT_TEMPLATE]);
    let id = opened.conversation.expect("request");
    assert!(!safe_hold(&mut db, id).await.expect("hold"));
    let smoke = send(&mut db, first, 2, "now there is smoke in the kitchen").await;
    assert_eq!(templates(&smoke), [SAFETY_TEMPLATE]);
    assert_eq!(smoke.screened, Screened::Matched(Hazard::SmokeFire));
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    let still = send(&mut db, first, 3, "what do I do").await;
    assert_eq!((still.texts.len(), still.screened), (0, Screened::Clear));
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    // D-7635: a bare "ok" may only mean "got it", so the hold stays.
    let ok = send(&mut db, first, 4, "ok").await;
    assert_eq!(ok.screened, Screened::Clear);
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    let safe = send(&mut db, first, 5, "we're ok").await;
    assert_eq!(safe.screened, Screened::Safe);
    assert!(
        safe.texts.is_empty(),
        "no gas-company or other text after SAFE"
    );
    assert!(!safe_hold(&mut db, id).await.expect("hold"));
    assert_eq!(
        safe.conversation,
        Some(id),
        "the request continues (INT-024)"
    );
    let events = emergency_events(&mut db, id).await.expect("events");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].matched, "smoke_fire");
    assert!(events[0].safe_at.is_some());
    let new = send(&mut db, Uuid::from_u128(0x392), 0, "smell gas").await;
    assert_eq!(templates(&new), [SAFETY_TEMPLATE, CONSENT_TEMPLATE]);
}

/// TD-INT-10 (INT-026, D-477): the caller's emergency flag (the AI reading) never sends the 911
/// text when no stem matches; a stem match sends it even when the flag is off.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_10_the_ai_flag_never_stands_in_for_the_stem_match(mut db: Db) {
    let ai_says = Inbound {
        emergency: true,
        ..words("the breaker panel is buzzing and hot to the touch")
    };
    let contact = Uuid::from_u128(0x393);
    let handled = on_text(
        &mut db,
        &secret(),
        &text(contact, 0, ai_says),
        Settings::default(),
    )
    .await
    .expect("handled");
    assert_eq!(templates(&handled), [CONSENT_TEMPLATE]);
    assert_eq!(handled.screened, Screened::Clear);
    let gas = send(
        &mut db,
        Uuid::from_u128(0x394),
        0,
        "huele a gas en la cocina",
    )
    .await;
    assert_eq!(templates(&gas), [SAFETY_TEMPLATE, CONSENT_TEMPLATE]);
}

/// TD-INT-01 (INT-002, D-165): the name-and-address answer is never screened.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_01_the_address_answer_is_never_screened(mut db: Db) {
    let contact = Uuid::from_u128(0x395);
    send(&mut db, contact, 0, "my sink is leaking").await;
    let answer = text(contact, 5, words("Pat, smoke house on Main"));
    let handled = receive_answer(
        &mut db,
        &secret(),
        &answer,
        Settings::default(),
        Asked::NameAndAddress,
    )
    .await
    .expect("answer");
    assert_eq!(
        (handled.texts.len(), handled.screened),
        (0, Screened::Clear)
    );
}

/// TD-INT-01 (INT-037, D-361): "smoke detector beeping" gets the INT-037 question after the
/// consent text; answer 2 sends the 911 text and holds the cards; answer 1 continues as regular.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_01_a_beeping_alarm_gets_the_question(mut db: Db) {
    let alarm = Uuid::from_u128(0x396);
    let asked = send(&mut db, alarm, 0, "smoke detector beeping").await;
    assert_eq!(templates(&asked), [CONSENT_TEMPLATE, BEEP_TEMPLATE]);
    assert_eq!(asked.screened, Screened::BeepAsked);
    let id = asked.conversation.expect("request");
    assert!(!safe_hold(&mut db, id).await.expect("hold"));
    let two = send(&mut db, alarm, 1, "2").await;
    assert_eq!(templates(&two), [SAFETY_TEMPLATE]);
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    let chirp = Uuid::from_u128(0x397);
    let asked = send(&mut db, chirp, 0, "smoke detector beeping").await;
    let id = asked.conversation.expect("request");
    let one = send(&mut db, chirp, 1, "1").await;
    assert!(one.texts.is_empty());
    assert!(!safe_hold(&mut db, id).await.expect("hold"));
    let later = send(&mut db, chirp, 2, "2").await;
    assert!(later.texts.is_empty(), "the question is answered once");
    let quiet = send(
        &mut db,
        Uuid::from_u128(0x398),
        0,
        "my smoke detector chirps",
    )
    .await;
    assert_eq!(templates(&quiet), [CONSENT_TEMPLATE]);
}

/// TD-INT-01 (INT-037, D-361, D-7405, L-1901): a second beeping-alarm text in the same request asks
/// the INT-037 question again, and the answer after that newest ask is heard: "2" sends the 911
/// text and holds the cards, though the first ask's "1" is still stored.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_01_a_reasked_beep_question_hears_its_new_answer(mut db: Db) {
    let contact = Uuid::from_u128(0x3a2);
    let asked = send(&mut db, contact, 0, "smoke detector beeping").await;
    let id = asked.conversation.expect("request");
    let one = send(&mut db, contact, 1, "1").await;
    assert_eq!(one.screened, Screened::Clear);
    let again = send(&mut db, contact, 5, "now the CO detector is beeping").await;
    assert_eq!(again.screened, Screened::BeepAsked);
    assert!(templates(&again).contains(&BEEP_TEMPLATE));
    let two = send(&mut db, contact, 6, "2").await;
    assert_eq!(two.screened, Screened::Matched(Hazard::CoAlarm));
    assert_eq!(templates(&two), [SAFETY_TEMPLATE]);
    assert!(safe_hold(&mut db, id).await.expect("hold"));
}

/// TD-INT-01 (INT-037, D-7405, L-1901), class guard: whatever the order of asks and answers in one
/// request, only the first reply after the newest ask is its answer. Each row is a run of replies
/// (`?` a beeping-alarm text that asks) and the `Screened` of its last reply.
const BEEP_RUNS: &[(&[&str], Screened)] = &[
    (&["?", "2"], Screened::Matched(Hazard::CoAlarm)),
    (&["?", "1"], Screened::Clear),
    (&["?", "1", "2"], Screened::Clear),
    (&["?", "1", "?", "2"], Screened::Matched(Hazard::CoAlarm)),
    (&["?", "1", "?", "1"], Screened::Clear),
    (&["?", "1", "?", "1", "2"], Screened::Clear),
    (&["?", "?", "2"], Screened::Matched(Hazard::CoAlarm)),
    (
        &["?", "1", "?", "1", "?", "2"],
        Screened::Matched(Hazard::CoAlarm),
    ),
    (&["?", "1", "?", "2", "2"], Screened::Clear),
    (
        &["?", "1", "?", "it keeps going"],
        Screened::Matched(Hazard::CoAlarm),
    ),
];

/// TD-INT-01 (INT-027, INT-037, D-7405, L-1901), class guard: the one open-question rule that
/// both re-askable ask-and-answer questions (the INT-037 question and the INT-027 name-and-address
/// question) use. Open only when asked and the newest ask is later than the newest answer.
#[test]
fn td_int_01_a_question_is_open_only_after_its_newest_ask() {
    let at = |minute: i64| Some(az("22:40") + SignedDuration::from_mins(minute));
    let rows = [
        (None, None, false),
        (None, at(1), false),
        (at(0), None, true),
        (at(0), at(1), false),
        (at(2), at(1), true),
        (at(1), at(1), false),
    ];
    for (asked, answered, open) in rows {
        let got = crate::models::asked_since_answer(asked, answered);
        assert_eq!(got, open, "asked {asked:?}, answered {answered:?}");
    }
}

/// TD-INT-01 (INT-037, D-7405, L-1901): sweeps [`BEEP_RUNS`], each in its own request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_01_every_beep_ask_is_answered_by_the_next_reply(mut db: Db) {
    for (n, (run, want)) in BEEP_RUNS.iter().enumerate() {
        let contact = Uuid::from_u128(0x3b00 + n as u128 * 0x10);
        let mut last = None;
        for (minute, said) in run.iter().enumerate() {
            let words = if *said == "?" {
                "smoke alarm beeping"
            } else {
                said
            };
            let minute = n as i64 * 100 + minute as i64;
            last = Some(send(&mut db, contact, minute, words).await.screened);
        }
        assert_eq!(last, Some(*want), "run {run:?}");
    }
}

/// TD-INT-01, TD-INT-10 (INT-004, INT-005, D-982): while the hold is on, another match sends no
/// second 911 text; "we're safe outside but still smell gas" keeps the hold and sends nothing;
/// a later plain SAFE ends it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_01_one_911_text_while_the_hold_is_on(mut db: Db) {
    let contact = Uuid::from_u128(0x399);
    let opened = send(&mut db, contact, 0, "smell gas").await;
    assert_eq!(templates(&opened), [SAFETY_TEMPLATE, CONSENT_TEMPLATE]);
    let id = opened.conversation.expect("request");
    let again = send(&mut db, contact, 1, "the gas smell is really strong").await;
    assert_eq!(again.screened, Screened::Matched(Hazard::Gas));
    assert!(again.texts.is_empty(), "one INT-004 text per hold");
    let outside = send(
        &mut db,
        contact,
        2,
        "we're safe outside but still smell gas",
    )
    .await;
    assert!(outside.texts.is_empty());
    assert!(
        safe_hold(&mut db, id).await.expect("hold"),
        "the hazard is still there"
    );
    let safe = send(&mut db, contact, 3, "SAFE").await;
    assert_eq!(safe.screened, Screened::Safe);
    assert!(!safe_hold(&mut db, id).await.expect("hold"));
    let events = emergency_events(&mut db, id).await.expect("events");
    let queued = events.iter().filter(|e| e.text_queued_at.is_some()).count();
    assert_eq!((events.len(), queued), (3, 1));
}

/// T873, D-6145: deliberately bare on_text has no SMS consent; refusal still holds and alerts.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn request_without_consent_still_holds_and_alerts(mut db: Db) {
    let contact = Uuid::from_u128(0x3a1);
    let opened = on_text(
        &mut db,
        &secret(),
        &text(contact, 0, words("my sink leaks")),
        Settings::default(),
    )
    .await
    .expect("open");
    let id = opened.conversation.expect("request");
    let records = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM intake.consent_record WHERE conversation_id = $1"#,
        id
    )
    .fetch_one(&mut *db)
    .await
    .expect("records");
    assert_eq!(records, 0);
    let got = on_text(
        &mut db,
        &secret(),
        &text(contact, 1, words("smell gas")),
        Settings::default(),
    )
    .await
    .expect("screen");
    assert!(got.texts.is_empty());
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    let source = sqlx::query_scalar!(
        "SELECT warned_by FROM intake.emergency_event \
         WHERE conversation_id = $1 AND text_queued_at IS NOT NULL",
        id
    )
    .fetch_one(&mut *db)
    .await
    .expect("warning source");
    assert_eq!(source.as_deref(), Some("none"));
    let her = ("privacy.contact", contact);
    let alert = laftly_messaging::api::CALL_BACK_ALERT;
    assert!(
        laftly_ops::api::alert_open(&mut db, alert, her)
            .await
            .expect("alert")
    );
    let request = ("intake.conversation", id);
    let action = "intake.emergency_matched";
    assert!(
        laftly_ops::api::audited(&mut db, action, request)
            .await
            .expect("audit")
    );
}

/// L-1662, INT-002, INT-037, CALL-022: naming equipment near a switch supplies no smoke.
#[test]
fn smoke_equipment_near_wiring_does_not_trigger_an_electrical_emergency() {
    for (words, expected) in [
        ("Install a smoke detector by the switch", Check::Clear),
        ("Replace smoke-detector next to outlet", Check::Clear),
        ("Switch and smoke‑alarm installation", Check::Clear),
        ("100 Smoketree\nAve", Check::Clear),
        ("Replace smoke alarms near the breaker panel", Check::Clear),
        (
            "Cambiar detector de humo junto al interruptor",
            Check::Clear,
        ),
        ("Smoke alarm beeping by the outlet", Check::BeepQuestion),
        ("Smoke detector by switch chirps, low battery", Check::Clear),
    ] {
        assert_eq!(check(words, false), expected, "{words}");
        assert!(!crate::emergency::safety_call_trigger(words), "{words}");
    }
}

/// Independent danger evidence still takes precedence over the equipment name.
#[test]
fn smoke_equipment_keeps_active_electrical_and_alarm_reports() {
    for (words, hazard) in [
        (
            "Smoke detector by the switch is smoking",
            Hazard::Electrical,
        ),
        ("Smoke alarm and smoke from the panel", Hazard::Electrical),
        ("A plug is burning under a smoke alarm", Hazard::Electrical),
        ("Smoke detector by a sparking outlet", Hazard::Electrical),
        ("Smoke alarm by the switch going off", Hazard::CoAlarm),
    ] {
        assert_eq!(check(words, false), Check::Match(hazard), "{words}");
        assert!(crate::emergency::safety_call_trigger(words), "{words}");
    }
}

/// INT-002, L-1662: punctuation folded to a space must not turn a smoke
/// report and an independent sentence into a device name.
#[test]
fn smoke_equipment_exclusions_stop_at_clause_boundaries() {
    for words in [
        "Outlet emitting smoke. Detector is broken",
        "Switch producing smoke, alarm is dead",
        "Smoke\nDetector broken near the switch",
        "Smoke! Alarm by outlet failed",
        "Breaker giving off smoke; detector needs service",
    ] {
        assert_eq!(
            check(words, false),
            Check::Match(Hazard::Electrical),
            "{words}"
        );
        assert!(crate::emergency::safety_call_trigger(words), "{words}");
    }
    let report = "I see smoke. Alarm is broken.";
    assert_eq!(check(report, false), Check::Match(Hazard::SmokeFire));
    assert!(crate::emergency::safety_call_trigger(report));
}

/// INT-002: a tree, branch, limb, palm or frond on a power line, wire or cable gets the tree line,
/// only when the 911 list is clear; phone, internet and TV lines and cables and street names never
/// do.
#[test]
fn a_tree_on_a_power_line_is_the_tree_line_only_when_the_list_is_clear() {
    use crate::api::{danger_line, danger_line_body};
    for words in [
        "my palm is touching the power line",
        "the palm is touching the powerline",
        "palm fronds are in the powerlines",
        "a branch is resting on the wire by the street",
        "tree limb hanging on the electric line",
        "the tree grew into the electrical wire",
        "a big branch is on the cable to the house",
    ] {
        assert_eq!(check(words, false), Check::Clear, "{words}");
        assert!(danger_line(words), "{words}");
    }
    for words in [
        "Cable TV is out",
        "a branch knocked out my cable tv",
        "tree near my phone line",
        "a branch is on the internet cable",
        "the palm is touching the tv cable",
        "trim the palm trees please",
        "the power line needs a new meter",
        "a wire on Palm Dr",
        "the palmetto is by the wire",
    ] {
        assert!(!danger_line(words), "{words}");
    }
    for words in [
        "a tree took the power line down",
        "the branch is on a sparking wire",
    ] {
        assert_eq!(
            check(words, false),
            Check::Match(Hazard::PowerLine),
            "{words}"
        );
        assert_eq!(Hazard::PowerLine.template(), SAFETY_TEMPLATE, "{words}");
        assert!(!danger_line(words), "{words}");
    }
    let body = danger_line_body(Language::En, false);
    let short = laftly_core::api::brand().short_name();
    assert_eq!(
        body,
        format!("{short}: Stay away from the line and anything touching it. Call 911 now.")
    );
    assert_eq!(danger_line_body(Language::Es, false), body);
    assert_ne!(danger_line_body(Language::Es, true), body);
}
