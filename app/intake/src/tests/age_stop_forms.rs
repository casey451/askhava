//! TD-INT-61 (INT-038; T898, D-6047, D-6062, D-6087, D-6090, D-6102, D-6147 to D-6151): every
//! own-age vector goes through `privacy::api::scrub` (default common words) and then `age_stop`;
//! fake words only. The school and grade vectors are TD-INT-66's (T912).

use crate::rules::{AgeStop, age_stop};
use askhava_privacy::api::{CommonWords, Known, NameMemory, REMOVED, scrub};
use secrecy::SecretString;

const U13: Option<AgeStop> = Some(AgeStop::Under13);
const U18: Option<AgeStop> = Some(AgeStop::Under18);
const NO: Option<AgeStop> = None;

/// The scrubbed words of `raw`, with `vault` as the vault name.
fn scrubbed(raw: &str, vault: Option<&str>) -> String {
    let common = CommonWords::default();
    let vault = vault.map(|v| SecretString::from(v.to_owned()));
    let known = Known {
        common: &common,
        vault_name: vault.as_ref(),
    };
    scrub(raw, &known, &mut NameMemory::default())
        .as_str()
        .to_owned()
}

/// Asserts every row's tier after the scrub; lists every wrong row at once.
fn check(rows: &[(&str, Option<AgeStop>)], vault: Option<&str>) {
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|(raw, want)| {
            let words = scrubbed(raw, vault);
            let got = age_stop(&words);
            (got != *want).then(|| format!("{raw:?} -> {words:?}: got {got:?}, want {want:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The `td_int_61_age_stop_english_leads_and_numbers` rows of TD-INT-61.
const ENGLISH: &[(&str, Option<AgeStop>)] = &[
    ("I'm fifteen", U18),
    ("I'm only 12", U13),
    ("My age is 11", U13),
    ("I just turned 12", U13),
    ("I'm 12.5", U13),
    ("I'm 12 and a half", U13),
    ("I'm a 12-year-old", U13),
    ("I'm 11-years-old", U13),
    ("I'm under 13", U13),
    ("I'm under 16", U18),
    ("I'm a minor", U18),
    ("I'm almost 13", U13),
    ("I'm almost eighteen", U18),
    ("I'm turning 13", U13),
    ("I'm nearly 13", U13),
    ("I'm turning 14", U18),
    ("I'm nearly eighteen", U18),
    ("I'm actually 12", U13),
    ("I'm really 11", U13),
    ("I'm currently 16", U18),
    ("I'm going to be 13 next week", U13),
    ("I just turned thirteen yesterday", U18),
    ("I turned twelve last week", U13),
    ("I am not 18 yet", U18),
    ("I am not even 13 yet", U13),
    ("I'm not even 13", U13),
    ("I'm 12 years", U13),
    ("I'm 12 y.o.", U13),
    ("I'm 12 years old now", U13),
    ("I'm gonna be 13", U13),
    ("I'm bout to be 13", U13),
    ("I'm turnin 13", U13),
    ("I'm about to be 13", U13),
    ("I'm going to turn 13", U13),
    ("I'll be 13 soon", U13),
    ("I will be 13 next month", U13),
    ("I'm literally 12", U13),
    ("I'm kinda 12", U13),
    ("I'm lowkey 12", U13),
    ("I'm still 12", U13),
    ("I'm only like 12", U13),
    ("I´m 12", U13),
    ("I`m 12", U13),
    ("Iam 12", U13),
    ("i m 12", U13),
    ("Im12", U13),
    ("I'm underage", U18),
    ("I'm still a minor", U18),
    ("im 12yrs old", U13),
    ("I have 12 years old", U13),
    ("I'm 12½", U13),
    ("I'm 12 1/2", U13),
    ("My age: 12", U13),
    ("I'm age 12", U13),
    ("I'm 12 years and 3 months", U13),
    ("my age is almost 13", U13),
];

/// TD-INT-61: the English leads, hedges, contractions, N-minus-1 forms, numbers and minor forms.
#[test]
fn td_int_61_age_stop_english_leads_and_numbers() {
    check(ENGLISH, None);
}

/// INT-038, L-1594: only `casi` moves a child-noun age to the year before.
#[test]
fn age_stop_spanish_child_nouns_keep_the_hedge() {
    check(
        &[
            ("soy casi una niña de 13 años", U13),
            ("soy casi un niño de 13 años", U13),
            ("soy casi una niña de 14 años", U18),
            ("soy casi un niño de 14 años", U18),
            ("soy casi una niña de 18 años", U18),
            ("soy casi un niño de 18 años", U18),
            ("soy una niña de 13 años", U18),
            ("soy un niño de 13 años", U18),
            ("soy una niña de 14 años", U18),
            ("soy un niño de 14 años", U18),
            ("soy una niña de 18 años", NO),
            ("soy un niño de 18 años", NO),
            ("soy solo una niña de 13 años", U18),
            ("yo soy casi niño de trece años", U13),
        ],
        None,
    );
}

/// TD-INT-61: the Spanish leads, hedges, child nouns, number words and units.
#[test]
fn td_int_61_age_stop_spanish_leads_and_numbers() {
    check(
        &[
            ("tengo doce años", U13),
            ("tengo 12,5 años", U13),
            ("soy menor de 13 años", U13),
            ("soy menor de edad", U18),
            ("tengo casi 13 años", U13),
            ("cumplí 12", U13),
            ("solo tengo 12 años", U13),
            ("apenas tengo 12 años", U13),
            ("soy una niña de 12 años", U13),
            ("soy un niño de 11 años", U13),
            ("tengo 12 años de edad", U13),
            ("tengo 12 años en este momento", U13),
            ("tengo 12 ano", U13),
            ("tengo 12 año", U13),
            ("soy un niño de 12", U13),
            ("soy una niña de 11", U13),
            ("tengo 12 años en casa sola", U13),
            ("soy menor", U18),
            ("soy un menor de edad", U18),
            ("tengo solamente 12 años", U13),
            ("tengo nomás 12 años", U13),
            ("tengo como 12 años", U13),
            ("cumplí los 12 años", U13),
            ("voy a cumplir 13", U13),
            ("estoy por cumplir 13", U13),
            ("casi cumplo 13", U13),
            ("soy niña de 11 años", U13),
            ("soy niño de 12 años", U13),
            ("tengo onse años", U13),
            ("tengo diez y seis años", U18),
            ("tengo 12 años y medio", U13),
            ("tengo 12 años y 3 meses", U13),
            ("tengo 11 años ya", U13),
            ("tengo 12años", U13),
            ("mi edad 11", U13),
            ("soy de 12 años", U13),
            ("tengo 11 años en la casa sola", U13),
            ("tengo 11 años en mi casa solita", U13),
            ("tengo apenas casi 13 años", U13),
            ("casi, tengo 13 años", U18),
            ("casi yo tengo 13 años", U18),
            ("tengo 13 años casi", U18),
        ],
        None,
    );
}

/// The `td_int_61_age_stop_boundary_and_scrubbed_names` rows of TD-INT-61.
const BOUNDARY: &[(&str, Option<AgeStop>)] = &[
    ("I'm 12, please help", U13),
    ("I'm Zelda, 12 years old", U13),
    ("I'm 12 please help", U13),
    ("im 12 i need help", U13),
    ("my son said, 'I'm 12'", U13),
    ("I'm Zelda twelve years old", U13),
    ("soy Zelda menor de edad", U18),
    ("I'm Zelda under 16", U18),
    ("soy Zelda menor de 13 años", U13),
    ("I'm 11 years old at home alone", U13),
    ("tengo 11 años de edad en casa sola", U13),
    ("I'm 12 rn", U13),
    ("im 11 btw", U13),
    ("I'm 12 next month", U13),
    ("I'm 16 now", U18),
    ("I'm 12 years, help", U13),
    ("I'm 12 mom isn't home", U13),
    ("im 11 what do i do", U13),
    ("I'm 11 alone", U13),
    ("I'm 11 at home alone", U13),
    ("I'm 12 dad isnt here", U13),
    ("im 11 nobody is home", U13),
    ("I'm 12 😭 my mom isn't home", U13),
    ("im 11 🙏 help", U13),
    ("Gate code? I turned 12 3 weeks ago", U13),
    ("im 12 n my mom isnt home", U13),
    ("I'm 12 do u fix sinks", U13),
    ("im 12 tbh", U13),
    ("Hi, I'm Zelda, 11", U13),
    ("soy niña de 11", U13),
    ("I'm 12 928 555 0134", U13),
    ("I'm 12 I'm home alone", U13),
    ("I'm 12 lol", U13),
    ("I'm 12 is that ok", U13),
    ("I'm 12 thanks", U13),
    ("I'm 12 cuz my mom is out", U13),
    ("I'm turning 13 soon", U13),
    ("I turned 12 on Saturday", U13),
    ("Gracias, cumplí 12", U13),
    ("cumplí 12 ayer", U13),
    ("soy una niña de 11 y mi mamá no está", U13),
    ("I'm 12 almost 13", U13),
    ("I'm 13 almost 14", U18),
    ("I'm 13 (almost 14)", U18),
    ("I'm 12 - 7th grade", U13),
    ("I'm 14 / 9th grade", U18),
    ("I'm 12 - 2nd time asking", U13),
    ("I'm 12 —1st time texting", U13),
    ("I'm 12 - #1 problem is the ac", U13),
    ("I'm 12 - 3 kids home alone", U13),
    ("I'm 12 - sorry", U13),
    ("I'm 12 ~ sorry", U13),
    ("I'm 12 -- my mom is at work", U13),
    ("I am 11 - help", U13),
    ("I'm 12 :(", U13),
    ("I'm 10 at the gate", NO),
    ("I'm 2 🙏", NO),
    ("I turned 2 on and they won't light", NO),
    ("I turned 3 but it's still dripping", NO),
    ("I turned 2.", NO),
    ("I have 12 years old water heater", NO),
    ("I have 2 years old AC unit", NO),
    ("soy Zelda de 30 años", NO),
    ("I turned 2 valves off", NO),
    ("I just turned 3 breakers back on", NO),
    ("Hi, I'm Zelda, 12 year old AC quit cooling", NO),
    ("I'm Testperson 15 yr old water heater leaking", NO),
    ("I'm a minor league umpire", NO),
];

/// TD-INT-61: the boundary after a number (`AFTER_AGE`, marks, symbols, cuts, phone runs) and
/// the cut names, with exact tiers.
#[test]
fn td_int_61_age_stop_boundary_and_scrubbed_names() {
    check(BOUNDARY, None);
    check(
        &[
            ("I'm 11 Zelda", U13),
            ("fix 2 Zelda sinks", NO),
            ("I'm 7 Zelda", U13),
            ("I'm 2 Zelda", NO),
        ],
        Some("Zelda Testperson"),
    );
}

/// TD-INT-61: conflicting ages, the lowest deciding, and a second claim after `but actually`.
#[test]
fn td_int_61_age_stop_lowest_valid_claim() {
    check(
        &[
            ("I'm 12, 13 in March", U13),
            ("I'm 15 but actually I'm 12", U13),
            ("I'm 15 minutes away, I'm 11 years old", U13),
            ("I'm 12, 13 next month", U13),
            ("I'm 16 but actually 12 years old", U13),
            ("tengo 16 años pero en realidad 12 años", U13),
            ("I'm 16 but actually 12 minutes away", U18),
            ("I'm 18 but actually 12", U13),
            ("I'm 16 but really 12", U13),
        ],
        None,
    );
}

/// The `td_int_61_age_stop_durations_and_non_age_units` rows of TD-INT-61.
const DURATIONS: &[(&str, Option<AgeStop>)] = &[
    ("tengo 12 años y necesito ayuda", U13),
    ("tengo 12 años así que no sé qué hacer", U13),
    ("tengo 12 años, así que no sé", U13),
    ("tengo 12 años, cuando llega mi mamá le digo", U13),
    ("tengo 12 años cuando salgo de la escuela", U13),
    ("I'm 15 years older than my wife", NO),
    ("I'm 12 years into remodeling this house", NO),
    ("tengo 20 años trabajando aquí", NO),
    ("Tengo 3", NO),
    ("tengo uno, el otro no enfría", NO),
    ("cumplí 3 meses", NO),
    ("I'm 12,000 dollars over", NO),
    ("I'm 15-20 minutes away", NO),
    ("I'm 12/15", NO),
    ("I'm 12.5 miles away", NO),
    ("I'm under 21", NO),
    ("I'm under 18 minutes away", NO),
    ("soy menor que mi hermano", NO),
    ("my 12yo broke the door", NO),
    ("the 12yo next door", NO),
    ("12yo", NO),
    ("12 years old", NO),
    ("12 años", NO),
    ("15 years old", NO),
    ("cumplí 12 años en esta casa", NO),
    ("cumplí 10 años de casada", NO),
    ("I'm like 5, 10 minutes away", NO),
    ("I'm like 5, 10 mins away", NO),
    ("I'm like 5, 10 yards away", NO),
    ("I'm 2 and a half hours away", NO),
    ("I'm 2 and a half hrs away", NO),
    ("tengo 5 años, viviendo en esta casa", NO),
    ("I'm 12 years sober", NO),
    ("tengo 2 años así", NO),
    ("I'm 10 years married", NO),
    ("cumplí 12 años casado", NO),
    ("acabo de cumplir 12 años en esta casa", NO),
    ("my 15-year-old broke the door", NO),
    ("tengo 2 y uno no enfria", NO),
    ("I'm one year older than my wife", NO),
    ("I'm 1 year away", NO),
    ("I'm 2 yrs older", NO),
    ("I'm nearly 19", NO),
    ("I'm turning 40 next week", NO),
    ("I'm nearly 5 minutes away", NO),
    ("I'm actually 15 minutes away", NO),
    ("I'm currently 20", NO),
    ("I'm going to be 19", NO),
    ("I'm going to be 10 minutes late", NO),
    ("I'm 20 now", NO),
    ("I turned 40 last week", NO),
    ("I just turned 5 miles back", NO),
    ("tengo 1 año trabajando aquí", NO),
    ("soy un chico de 25", NO),
    ("I am not 12", NO),
    ("I'm not 21 yet", NO),
    ("tengo 12 años en esta casa", NO),
    ("I'm 12 years clean", NO),
    ("I'm 10 years cancer free", NO),
    ("I'm 12% done with the remodeling", NO),
    ("tengo 2 años batallándole con el aire", NO),
    ("tengo 3 años esperándolo", NO),
    ("I'm 12 years and 3 months into this remodel", NO),
    ("soy de Kingman", NO),
    ("I'm age 40", NO),
    ("Two owners, I'm one.", NO),
    ("I'm 5' and can't reach the smoke detector", NO),
    ("I'm under 10 gallons of propane", NO),
    ("Which space? I'm #12.", NO),
    ("I'm 12yrs into this remodel", NO),
    ("Tengo 2 yo creo, uno no enfría", NO),
    ("cumplí 1 año en la casa", NO),
    ("tengo 2 años y medio con esta gotera", NO),
    ("tengo 5 años acá", NO),
    ("tengo 3 años ahí", NO),
    ("tengo 5 años ya con esto", NO),
    ("tengo 4 años desde que compré", NO),
    ("tengo 12 años en la casa", NO),
    ("voy a cumplir 10 años en esta casa", NO),
    ("tengo como 20 años trabajando aquí", NO),
    ("I'm 2 1/2 hours away", NO),
    ("I'll be 10 minutes late", NO),
    ("I'm about to be 10 minutes late", NO),
    ("I'm not even 5 minutes away", NO),
    ("soy chico de 25", NO),
    ("I'm 10 (ish) minutes away", NO),
    ("I'm 15 -ish minutes away", NO),
    ("I'm 10 – 15 min away", NO),
    ("im 15 -20 min out", NO),
];

/// TD-INT-61: durations, comparisons, non-age units, joined numbers and the Spanish exclusions
/// stay requests; the exclusions that let an age through stop.
#[test]
fn td_int_61_age_stop_durations_and_non_age_units() {
    check(DURATIONS, None);
}

/// TD-INT-61: 12 and 13, 17 and 18 at the tier boundary, in digits and in number words.
#[test]
fn td_int_61_age_stop_tier_boundaries() {
    let en = [
        ("12", "twelve", U13),
        ("13", "thirteen", U18),
        ("17", "seventeen", U18),
    ];
    let es = [
        ("12", "doce", U13),
        ("13", "trece", U18),
        ("17", "diecisiete", U18),
    ];
    let mut rows: Vec<(String, Option<AgeStop>)> = Vec::new();
    for (digits, word, want) in en.into_iter().chain([("18", "eighteen", NO)]) {
        rows.push((format!("I'm {digits} years old"), want));
        rows.push((format!("I'm {word} years old"), want));
    }
    for (digits, word, want) in es.into_iter().chain([("18", "dieciocho", NO)]) {
        rows.push((format!("tengo {digits} años"), want));
        rows.push((format!("tengo {word} años"), want));
    }
    let rows: Vec<(&str, Option<AgeStop>)> = rows.iter().map(|(r, w)| (r.as_str(), *w)).collect();
    check(&rows, None);
}

/// TD-INT-61: the accepted residuals keep their listed outcome.
#[test]
fn td_int_61_age_stop_accepted_residuals() {
    check(
        &[
            ("I'm twelf", NO),
            ("I'm 12 y mi mamá no está", NO),
            ("Soy cliente de 10 años", U13),
            ("I'm 10 u there?", U13),
            ("I'm 12, 13, 14, 15", NO),
        ],
        None,
    );
}

/// The alphabetic words of TD-INT-61's word lists (D-6102).
#[rustfmt::skip]
const GRAMMAR_WORDS: &[&str] = &[
    "only", "just", "like", "almost", "nearly", "turning", "barely", "actually", "really",
    "currently", "going", "to", "be", "please", "pls", "plz", "i", "help", "now", "rn", "btw",
    "last", "next", "yesterday", "today", "older", "younger", "into", "behind", "ago", "away",
    "in", "at", "of", "late", "out", "from", "with", "sober", "married", "minute", "minutes",
    "min", "mins", "hour", "hours", "hr", "hrs", "second", "seconds", "sec", "secs", "day", "days",
    "week", "weeks", "month", "months", "mile", "miles", "mi", "block", "blocks", "yard", "yards",
    "yd", "foot", "feet", "ft", "inch", "inches", "pound", "pounds", "lb", "lbs", "dollars",
    "bucks", "minutos", "horas", "días", "semanas", "meses", "millas", "cuadras", "yardas", "pies",
    "pulgadas", "libras", "dólares", "percent", "por", "ciento", "still", "literally", "kinda",
    "lowkey", "solo", "apenas", "casi", "solamente", "nomás", "nomas", "como", "gonna", "bout",
    "turnin", "about", "turn", "ill", "will", "voy", "a", "cumplir", "cumplo", "estoy", "cumplí",
    "acabo", "de", "los", "niño", "niña", "chico", "chica", "muchacho", "muchacha", "minor",
    "underage", "under", "age", "menor", "edad", "un", "una", "que", "what", "how", "where", "who",
    "why", "dont", "cant", "mom", "mommy", "dad", "parents", "alone", "nobody", "home", "n", "do",
    "does", "u", "you", "if", "tbh", "idk", "lol", "cuz", "bc", "because", "ok", "tho", "im", "is",
    "thanks", "thx", "soon", "ayer", "hoy", "ahora", "porfa", "onse", "dose", "trese", "catorse",
    "quinse", "diesiseis", "diesisiete", "diesiocho", "diez", "y", "seis", "siete", "ocho", "años",
    "years", "old", "year", "yrs", "yr", "yo", "o", "medio", "año", "con", "en", "este", "momento",
    "casa", "la", "sola", "mi", "solita", "aquí", "acá", "ahí", "allí", "allá", "desde", "así",
    "sin", "casado", "casada", "cumpliré", "cumplire",
];

/// TD-INT-61 (D-6102): each grammar-table word set as the vault name survives the scrub.
#[test]
fn td_int_61_age_stop_vault_grammar_words() {
    let cut: Vec<&str> = GRAMMAR_WORDS
        .iter()
        .copied()
        .filter(|w| {
            let words = scrubbed(&format!("the sink {w} leaks"), Some(w));
            !words.split(' ').any(|t| t == *w)
        })
        .collect();
    assert!(cut.is_empty(), "cut: {cut:?}");
}

proptest::proptest! {
    /// INT-038 (R17): `age_stop` reads any words without a panic, and a message holding no digit
    /// and no grammar word never stops.
    #[test]
    fn td_int_61_age_stop_any_words(words in "[a-z0-9 ,.'#/½⁄-]{0,40}", plain in "[bcfgkpqvwxz ]{0,30}") {
        let _ = age_stop(&words);
        proptest::prop_assert_eq!(age_stop(&plain), None);
    }
}

/// Own-age statements a reply to the name-and-address question may open with (INT-038).
const AGE_OPENINGS: &[(&str, Option<AgeStop>)] = &[
    ("I'm 15,", U18),
    ("I'm 15 years old", U18),
    ("im 12,", U13),
    ("tengo 14 años,", U18),
    ("I'm in 8th grade,", U18),
    ("estoy en la secundaria,", U18),
];
/// Address shapes that `reads_as_address` takes as her answer when they stand alone.
const ADDRESS_TAILS: &[&str] = &["21 Sample Dr", "300 Test Dr", "Testa 12 Sample Ave"];

/// TD-INT-42, TD-INT-61, D-7414 (L-1848): the INT-038 screen reads the same verdict whether or
/// not a reply is taken as her name-and-address answer: an age beside an address shape keeps its
/// scrubbed words (`hides_as_address` is false), and a plain answer, which states no age, is the
/// only kind whose words become `[removed]`.
#[test]
fn td_int_42_the_age_screen_reads_the_same_words_whether_or_not_she_answers() {
    for (opening, want) in AGE_OPENINGS {
        for tail in ADDRESS_TAILS {
            let raw = format!("{opening} {tail}");
            let words = scrubbed(&raw, None);
            let hidden = crate::api::hides_as_address(&raw, &words);
            let seen = if hidden { REMOVED } else { words.as_str() };
            assert_eq!(age_stop(&words), *want, "{raw:?} -> {words:?}");
            assert_eq!(age_stop(seen), age_stop(&words), "{raw:?} hidden: {hidden}");
        }
    }
    for tail in ADDRESS_TAILS.iter().filter(|t| t.starts_with("Testa")) {
        let words = scrubbed(tail, None);
        assert!(crate::api::hides_as_address(tail, &words), "{tail}");
    }
}

/// INT-038, L-1593: a joined hedge includes the dash token. Keep the same
/// threshold, optional "yet" and non-age exclusions before and after scrubbing.
#[test]
fn td_int_61_not_even_uses_the_end_of_the_hedge() {
    let cases = [
        ("I'm not even 13", U13),
        ("I'm not-even 13", U13),
        ("I'm not-even 13 yet", U13),
        ("I am not-even 14", U18),
        ("I'm not-even 14 yet", U18),
        ("I'm not-even 5 minutes away", NO),
        ("I'm not-even 13 years older than my wife", NO),
    ];
    for (words, expected) in cases {
        assert_eq!(age_stop(words), expected, "{words}");
    }
    check(&cases, None);
    check(&cases, Some("Not-Even"));
}

/// INT-038, D-6149, L-1600: a completed quotation cannot lend its opening
/// mark to a later height. A contraction inside quoted speech keeps the quote open.
#[test]
fn td_int_61_closed_quotes_do_not_turn_heights_into_ages() {
    let cases = [
        ("I'm 6' 2", NO),
        ("They called it 'large'. I'm 6' 2", NO),
        ("It's 'blue', and I'm 6' 2\"", NO),
        ("Use 'red' paint. I am 5' 11\".", NO),
        ("Use 'red' paint. I am 7' 11\".", NO),
        ("Use 'red' paint. I'm 10' from the door", U13),
        ("Use 'red' paint. I'm 6' 2. I'm home alone", U13),
        ("Use 'red' paint. I'm 6' 12", U13),
        ("Use 'red' paint. I'm 12' 2", U13),
        ("She said 'I'm 6' 2", U13),
        ("She said 'fine', then 'I'm 12'", U13),
        ("He said, 'I'm 16'", U18),
        ("They said \"I'm 12\"", U13),
    ];
    for (words, expected) in cases {
        assert_eq!(age_stop(words), expected, "{words}");
    }
    check(&cases, None);
}

/// INT-038, L-1604: a name can end in -ando. Keep genuine durations with
/// punctuation, coordinated predicates, or one or two attached clitics.
#[test]
fn td_int_61_spanish_subject_after_years_is_not_a_duration() {
    let cases = [
        ("tengo 11 años, Fernando y yo necesitamos ayuda", U13),
        ("tengo 11 años, Fernando y yo no tenemos ayuda", U13),
        ("tengo 15 años, armando y yo estamos solos", U18),
        ("tengo 12 años fernando es mi hermano", U13),
        ("tengo 5 años armando muebles", NO),
        ("tengo 5 años, armando muebles", NO),
        ("tengo 5 años, trabajando y yo pago todo", NO),
        ("tengo 5 años, trabajando y yo no pago renta", NO),
        ("tengo 5 años, cuidándola", NO),
        ("tengo 5 años explicándoselo", NO),
    ];
    for (words, expected) in cases {
        assert_eq!(age_stop(words), expected, "{words}");
    }
    check(&cases, None);
    check(&cases, Some("Fernando"));
}
