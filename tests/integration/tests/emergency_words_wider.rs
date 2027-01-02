//! INT-002, INT-004: the wider 911 list. Everyday Spanish for gas and fire ("guele a gas", "hay
//! lumbre en la cocina") matches and gets the Spanish INT-004 text; a Spanish match is never
//! answered in English; ordinary repair words, and the words of attacks, hits and thefts, stay
//! clear. Pure calls through `laftly_intake::api`; fake words only.

use laftly_intake::api::rules::{Check, Hazard, check, safety_language};
use laftly_intake::api::safety_text;
use laftly_messaging::api::Language;

/// Everyday Spanish that the list missed, with the entry each one is.
const EVERYDAY: &[(&str, Hazard)] = &[
    ("guele a gas en la cocina", Hazard::Gas),
    ("uele a gas", Hazard::Gas),
    ("huele a gaz", Hazard::Gas),
    ("la estufa esta tirando gas", Hazard::Gas),
    ("el tanque tira gas", Hazard::Gas),
    ("la pipa esta botando gas", Hazard::Gas),
    ("el boiler esta echando gas", Hazard::Gas),
    ("esta saliendo gas del medidor", Hazard::Gas),
    ("esta saliendo el gas", Hazard::Gas),
    ("hay lumbre en la cocina", Hazard::SmokeFire),
    ("el sillon agarró lumbre", Hazard::SmokeFire),
    ("la cochera esta con lumbre", Hazard::SmokeFire),
    ("se quema mi cocina", Hazard::SmokeFire),
    ("se prendió la casa", Hazard::SmokeFire),
    ("me quemó el cuarto", Hazard::SmokeFire),
    ("esta quemando nuestra sala", Hazard::SmokeFire),
    ("tengo la cocina con lumbre", Hazard::SmokeFire),
    ("mi cocina con lumbre", Hazard::SmokeFire),
    ("la cocina con lumbre, ayuda", Hazard::SmokeFire),
];

/// One message for each Spanish entry of the 911 lists, gas, alarm, fire, electric part, line and
/// person hurt alike.
const SPANISH_ENTRIES: &[&str] = &[
    "huelo el propano",
    "huele a gas",
    "olor a gas",
    "fuga de gas",
    "escape de gas",
    "sale gas",
    "huevo podrido",
    "el gas silba",
    "el gas sisea",
    "el gas chifla",
    "el gas se escapa",
    "la alarma de monóxido suena",
    "la alarma de humo esta sonando",
    "hay humo",
    "hay fuego",
    "un incendio",
    "la casa en llamas",
    "algo se quema",
    "se esta quemando",
    "huele a quemado",
    "mi casa se quema",
    "el enchufe echa chispas",
    "la toma se quema",
    "el interruptor echa chispa",
    "cable caído",
    "mi papá está atrapado",
    "se cayó de la escalera y está herido",
    "no puede respirar",
    "huelo gaz",
    "el gas sale con olor",
    "hay una fuga en la tuberia de gas",
    "algo se quema y hay olor",
    "se estan quemando las cortinas",
    "se quema algo",
    "se quema la casa",
    "se quema la cocina",
    "huele a quemada",
    "el cable de la toma de corriente echa humo",
];

/// Every Spanish harm word of the person-hurt list, each said of a person.
const HURT_ES: &[&str] = &[
    "atrapado",
    "atrapada",
    "atrapados",
    "atrapadas",
    "herido",
    "herida",
    "heridos",
    "heridas",
    "lastimado",
    "lastimada",
    "lastimados",
    "lesionado",
    "lesionada",
    "sangrando",
    "desangrando",
    "desangrandose",
    "inconsciente",
    "inconsiente",
    "inconciente",
    "desmayado",
    "desmayada",
    "electrocutado",
    "electrocutada",
    "ahogando",
    "ahogandose",
    "asfixiando",
    "aplastado",
    "aplastada",
    "prensado",
    "prensada",
];

/// Every Spanish word of harm done to a person, each said of one.
const STRUCK_ES: &[&str] = &[
    "golpeado",
    "golpeada",
    "atropellado",
    "atropellada",
    "mordido",
    "mordida",
    "quemado",
    "quemada",
    "picado",
    "picada",
];

/// INT-002, INT-004: the everyday Spanish words match and get the Spanish text.
#[test]
fn everyday_spanish_gets_the_spanish_911_text() {
    let spanish = safety_text(Language::Es).expect("the Spanish 911 text renders");
    for (words, hazard) in EVERYDAY {
        assert_eq!(check(words, false), Check::Match(*hazard), "{words}");
        let language = safety_language(words, None, None);
        assert_eq!(language, Language::Es, "{words}");
        assert_eq!(safety_text(language).expect("renders"), spanish, "{words}");
    }
}

/// INT-004: every Spanish entry of the 911 lists, once it matches, is answered in Spanish.
#[test]
fn spanish_match_is_never_answered_in_english() {
    for words in SPANISH_ENTRIES
        .iter()
        .chain(EVERYDAY.iter().map(|(w, _)| w))
    {
        assert!(matches!(check(words, false), Check::Match(_)), "{words}");
        assert_eq!(safety_language(words, None, None), Language::Es, "{words}");
    }
}

/// INT-002, INT-004: every Spanish harm word of the person-hurt list matches and is answered in
/// Spanish.
#[test]
fn every_spanish_person_hurt_word_is_answered_in_spanish() {
    let hurt = HURT_ES.iter().map(|w| format!("mi vecino esta {w}"));
    let struck = STRUCK_ES.iter().map(|w| format!("mi vecino fue {w}"));
    for words in hurt.chain(struck) {
        assert!(matches!(check(&words, false), Check::Match(_)), "{words}");
        assert_eq!(safety_language(&words, None, None), Language::Es, "{words}");
    }
}

/// INT-002: repair words, a stove flame and the words of T1093's lists stay clear.
#[test]
fn ordinary_repair_words_stay_clear() {
    for words in [
        "el calenton de gas no prende",
        "se quema mi foco de la cocina",
        "se prendió la luz de la cocina",
        "tirar una pared",
        "instalar una linea de gas",
        "need lumber for a fence",
        "cocino con lumbre de leña",
        "le estoy echando gasolina a la podadora",
        "estoy tirando gasolina vieja",
        "esta saliendo gasolina del carro",
        "la estufa no prende, no hay lumbre",
        "can he also attack the wasps nest outside",
        "stole the show lol",
        "my fence got hit by a truck",
        "fire ants in the yard",
        "install a fire pit",
        "smoke detector keeps chirping",
    ] {
        assert_eq!(check(words, false), Check::Clear, "{words}");
    }
}
