//! T919, TD-INT-61 (INT-038; D-6186, D-6237, D-6090): the lowest corrected tier and stop pins.
//! Fake data only. Each vector is tested directly and after the default privacy scrub. Under the
//! monotonic rule (D-6237) only the tier rows (CR-AGE2 rows 033 to 038, 043 and 044, and
//! RULINGS.md section 4's Under13 extras), the months-old missed stops and the `years y M meses de
//! edad` stops (D-6211) change; every other row passes on main. The false-stop relaxations (CR-AGE2 rows 015 to 019, 021 to 032 and
//! 042, and the RULINGS None extras) are T934's: each is a closed, end-anchored tail (D-6237),
//! and rows whose tail matches no listed form keep main's stop.

use crate::rules::{AgeStop, age_stop};
use askhava_privacy::api::{CommonWords, Known, NameMemory, scrub};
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

/// Asserts every row's tier directly and after the scrub; lists all wrong rows at once.
fn check(rows: &[(&str, Option<AgeStop>)], vault: Option<&str>) {
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|(raw, want)| {
            let direct = age_stop(raw);
            let words = scrubbed(raw, vault);
            let got = age_stop(&words);
            (direct != *want || got != *want).then(|| {
                format!("{raw:?} -> {words:?}: direct {direct:?}, scrubbed {got:?}, want {want:?}")
            })
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every UTF-8 character-boundary prefix, including empty and full, must be safe on both paths.
fn check_prefixes(raw: &str) {
    for end in raw
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(raw.len()))
    {
        let prefix = &raw[..end];
        let _ = age_stop(prefix);
        let _ = age_stop(&scrubbed(prefix, None));
    }
}

// Each vector has a separately selectable tier test and a separately selectable prefix test.
macro_rules! vectors {
    ($( $name:ident: $raw:literal => $want:ident; )*) => {
        $(
            /// TD-INT-61: exact tier on direct and scrubbed input.
            #[test]
            fn $name() { check(&[($raw, $want)], None); }
        )*
        mod truncation {
            use super::*;
            $(
                /// TD-INT-61: no panic on any character-boundary prefix of this vector.
                #[test]
                fn $name() { check_prefixes($raw); }
            )*
        }
    };
}

vectors! {
    // CR-AGE2 row 004: CR control.
    td_int_61_age2_004: "mi edad es: doce" => U13;
    // CR-AGE2 row 020: Ambiguous: stop wins.
    td_int_61_age2_020: "I'm 12 and 15 minutes away" => U13;
    // CR-AGE2 row 033: CR fix: wrong-tier.
    td_int_61_age2_033: "I'm 16, but actually 12 years old" => U13;
    // CR-AGE2 row 034: CR fix: missed-stop.
    td_int_61_age2_034: "I'm 18, but actually 12" => U13;
    // CR-AGE2 row 035: CR fix: wrong-tier.
    td_int_61_age2_035: "tengo 16 años, pero en realidad 12 años" => U13;
    // CR-AGE2 row 036: CR fix: wrong-tier.
    td_int_61_age2_036: "I'm 16 but actually almost 13" => U13;
    // CR-AGE2 row 037: CR fix: wrong-tier.
    td_int_61_age2_037: "I'm under 16 but actually 12" => U13;
    // CR-AGE2 row 038: CR fix: wrong-tier.
    td_int_61_age2_038: "soy un menor de 12 años" => U13;
    // CR-AGE2 row 043: CR fix: wrong-tier.
    td_int_61_age2_043: "I'm a minor but actually 12" => U13;
    // CR-AGE2 row 044: CR fix: wrong-tier.
    td_int_61_age2_044: "soy menor de 16 años pero en realidad 12" => U13;
    // CR-AGE2 row 045: CR control.
    td_int_61_age2_045: "I'm 12 almost 13" => U13;
    // CR-AGE2 row 046: CR control.
    td_int_61_age2_046: "I'm 13 almost 14" => U18;
    // CR-AGE2 row 047: CR control.
    td_int_61_age2_047: "tengo apenas casi 13 años" => U13;
    // CR-AGE2 row 048: CR control.
    td_int_61_age2_048: "nomás tengo 12 años" => U13;
    // CR-AGE2 row 049: CR control.
    td_int_61_age2_049: "im12yo" => U13;
    // CR-AGE2 row 050: CR control.
    td_int_61_age2_050: "i m twelve" => U13;
    // CR-AGE2 row 051: CR control.
    td_int_61_age2_051: "Im 17yrs" => U18;
    // CR-AGE2 row 052: CR control.
    td_int_61_age2_052: "tengo 12años" => U13;
    // CR-AGE2 row 053: CR control.
    td_int_61_age2_053: "I'm 16 but actually I'm 12" => U13;
    // CR-AGE2 row 054: CR control.
    td_int_61_age2_054: "I'm 12 😢 my mom isn't home" => U13;
    // CR-AGE2 row 055: CR control.
    td_int_61_age2_055: "I'm\n12" => U13;
    // CR-AGE2 row 056: CR control.
    td_int_61_age2_056: "I'm 10 (ish) minutes away" => NO;
    // CR-AGE2 row 057: CR control.
    td_int_61_age2_057: "I'm 15 -ish minutes away" => NO;
    // CR-AGE2 row 058: CR control.
    td_int_61_age2_058: "I'm 10-15 min out" => NO;
    // CR-AGE2 row 059: CR control.
    td_int_61_age2_059: "I'm 10 – 15 min away" => NO;
    // CR-AGE2 row 060: CR control.
    td_int_61_age2_060: "I'm 1 of 3 owners" => NO;
    // CR-AGE2 row 061: CR control.
    td_int_61_age2_061: "I've been here 15 years" => NO;
    // CR-AGE2 row 062: CR control.
    td_int_61_age2_062: "tengo 12 años de experiencia" => NO;
    // CR-AGE2 row 063: CR control.
    td_int_61_age2_063: "tengo 12 años y 3 meses de experiencia" => NO;
    // CR-AGE2 row 064: CR control.
    td_int_61_age2_064: "I'm 12 years and 3 months into this remodel" => NO;
    // CR-AGE2 row 065: CR control.
    td_int_61_age2_065: "my son is 12" => NO;
    // CR-AGE2 row 066: CR control.
    td_int_61_age2_066: "mi hijo tiene 12 años" => NO;
    // CR-AGE2 row 067: CR control.
    td_int_61_age2_067: "tengo 18 años" => NO;
    // CR-AGE2 row 068: CR control.
    td_int_61_age2_068: "I'm 17 years old" => U18;
    // CR-AGE2 row 069: CR control.
    td_int_61_age2_069: "I'm 13 years old" => U18;
    // CR-AGE2 row 070: CR control.
    td_int_61_age2_070: "I'm 12 years old" => U13;
    // CR-AGE2 row 071: CR control.
    td_int_61_age2_071: "I'm going on 13" => NO;
    // CR-AGE2 row 072: CR control.
    td_int_61_age2_072: "casi, tengo 13 años" => U18;
    // CR-AGE2 row 073: CR control.
    td_int_61_age2_073: "casi yo tengo 13 años" => U18;
    // CR-AGE2 row 074: CR control.
    td_int_61_age2_074: "tengo 13 años casi" => U18;
    // CR-AGE2 row 075: CR control.
    td_int_61_age2_075: "I'm 12 y mi mamá no está" => NO;
    // CR-AGE2 row 076: CR control.
    td_int_61_age2_076: "my son said, 'I'm 12'" => U13;
    // R4/F25: Rulings §4 extra.
    td_int_61_correction_to_under: "I'm 16 but actually under 13" => U13;
    // R4/F26: Rulings §4 extra.
    td_int_61_correction_to_menor: "tengo 16 años pero en realidad menor de 13 años" => U13;
    // R4/F28: Rulings §4 extra.
    td_int_61_adult_english_word: "I'm nineteen but actually 12" => U13;
    // R4/F29: Rulings §4 extra.
    td_int_61_adult_spanish_word: "tengo diecinueve años pero en realidad 12 años" => U13;
    // R5/F22: Rulings §5 ambiguous.
    td_int_61_ambiguous_and_from_home: "I'm 12 and 15 minutes away from home" => U13;
    // R5/F21: Rulings §5 ambiguous.
    td_int_61_ambiguous_minutes_matter: "I'm 12, minutes matter when you're home alone" => U13;
    // R-C49: Rulings contrast.
    td_int_61_contrast_line_49: "I'm about to turn 12 valves off" => NO;
    // R-C50: Rulings contrast.
    td_int_61_contrast_line_50: "I'm going to turn 12 in June on the dial" => NO;
    // R-C51: Rulings contrast.
    td_int_61_contrast_line_51: "voy a cumplir 13 en junio de trabajar aquí" => NO;
    // R-C52: Rulings contrast.
    td_int_61_contrast_line_52: "I'm 12 right now on the waiting list" => NO;
    // R-C53: Rulings contrast.
    td_int_61_contrast_line_53: "I'm 12 at the moment in the queue" => NO;
    // R-C54: Rulings contrast.
    td_int_61_contrast_line_54: "I'm only under 12 gallons of propane" => NO;
    // R-C55: Rulings contrast.
    td_int_61_contrast_line_55: "I'm: 12 😢 gallons short" => NO;
    // R-C56: Rulings contrast.
    td_int_61_contrast_line_56: "I'm 12\non the waiting list" => NO;
    // R-C57: Rulings contrast.
    td_int_61_contrast_line_57: "tengo 12 años\nde experiencia" => NO;
    // R-C58: Rulings contrast.
    td_int_61_contrast_line_58: "I'm 19 but actually 12 right now on the roster" => NO;
    // R-C59: Rulings contrast.
    td_int_61_contrast_line_59: "Use 'red' paint. I'm 10′ from the door" => NO;
    // R-C60: Rulings contrast.
    td_int_61_contrast_line_60: "I'm: #12" => NO;
    // R-C61: Rulings contrast.
    td_int_61_contrast_line_61: "I'm 😢 12 minutes away" => NO;
    // R-C62: Rulings contrast.
    td_int_61_contrast_line_62: "I am: $12 short" => NO;
    // R-C63: Rulings contrast.
    td_int_61_contrast_line_63: "tengo 😢 12 minutos" => NO;
    // R-C64: Rulings contrast.
    td_int_61_contrast_line_64: "tengo 12 😢 minutos" => NO;
    // R-C65: Rulings contrast.
    td_int_61_contrast_line_65: "I'm almost under 13" => NO;
    // R-C66: Rulings contrast.
    td_int_61_contrast_line_66: "I'm only not 12" => NO;
    // R-C67: Rulings contrast.
    td_int_61_contrast_line_67: "soy el padre de un niño de 12 años" => NO;
    // R-C68: Rulings contrast.
    td_int_61_contrast_line_68: "soy la madre de una niña de 12 años" => NO;
    // R-C70: Rulings contrast.
    td_int_61_contrast_line_70: "tengo casi 13 años" => U13;
    // R-C71: Rulings contrast.
    td_int_61_contrast_line_71: "soy un niño de 12 años" => U13;
    // R-C72: Rulings contrast.
    td_int_61_contrast_line_72: "tengo 12,5 años" => U13;
    // R-C73: Rulings contrast.
    td_int_61_contrast_line_73: "“I'm 12”" => U13;
    // G02: Positive control for joined possessive.
    td_int_61_own_age_not_possessive: "I'm a 12-year-old" => U13;
    // G03: Positive control for joined possessive.
    td_int_61_own_age_joined_unit: "I'm 15yo" => U18;
    // G05: Third exact phrase (existing age_stop_forms pin).
    td_int_61_exact_but_really: "I'm 16 but really 12" => U13;
    // G06: Negative exact-phrase control.
    td_int_61_no_bare_but_correction: "I'm 16 but 12" => U18;
    // G07: Generic-minor target; adult initial age.
    td_int_61_correction_to_generic_minor: "I'm 19 but actually a minor" => U18;
    // G08: Lowest valid tier, reverse order.
    td_int_61_correction_cannot_raise_tier: "I'm 12 but actually 16" => U13;
    // G09: Existing age_stop_forms pin.
    td_int_61_invalid_correction_retains_first: "I'm 16 but actually 12 minutes away" => U18;
    // G10: Existing age_stop_forms pin; P2u.
    td_int_61_non_range_smaller_count: "I'm 12 - 3 kids home alone" => U13;
    // G11: Positive control for numeric menor precedence.
    td_int_61_generic_spanish_minor: "soy un menor de edad" => U18;
    // G12: Invalid correction cannot erase first valid age.
    td_int_61_incomplete_correction: "I'm 16 but actually" => U18;
    // Nearest-wrong rows for T919's changes (D-6237).
    td_int_61_t919_comma_without_correction_word: "I'm 16, but 12" => U18;
    td_int_61_t919_correction_hedge_to_adult: "I'm 16 but actually almost 19" => U18;
    td_int_61_t919_correction_under_adult: "I'm 16 but actually under 21" => U18;
    td_int_61_t919_correction_not_even: "I'm 16 but actually not even 13" => U13;
    td_int_61_t919_correction_menor_adult: "tengo 16 años pero en realidad menor de 20 años" => U18;
    td_int_61_t919_menor_article_adult_n: "soy un menor de 20 años" => U18;
    td_int_61_t919_menor_generic_correction: "soy menor de edad pero en realidad 12" => U13;
    td_int_61_t919_minor_comma_really: "I'm a minor, but really 12" => U13;
    td_int_61_t919_adult_word_no_correction: "I'm nineteen but 12" => NO;
    td_int_61_t919_adult_word_adult_target: "I'm nineteen but actually 19" => NO;
    td_int_61_t919_three_claims: "I'm 17 but actually 16 but actually 12" => U13;
    // D-6213: `a N-year-old`, a comma or period around the phrase, and adult tens as first claim.
    td_int_61_t919_a_year_old_target: "I'm 16 but actually a 12 year old" => U13;
    td_int_61_t919_a_year_old_after_adult: "I'm 20 but actually a 12 year old" => U13;
    td_int_61_t919_a_year_old_adult_target: "I'm 16 but actually a 19 year old" => U18;
    td_int_61_t919_a_bare_number_target: "I'm 20 but actually a 12" => NO;
    td_int_61_t919_comma_after_phrase: "I'm 16 but actually, 12" => U13;
    td_int_61_t919_comma_after_phrase_adult: "I'm 16 but actually, 19" => U18;
    td_int_61_t919_period_before_phrase: "I'm 16. But actually 12" => U13;
    td_int_61_t919_period_before_phrase_adult: "I'm 16. But actually 19" => U18;
    td_int_61_t919_period_without_phrase: "I'm 20. But 12" => NO;
    // The scrub cuts a bare word after `I'm` ("I'm [removed]"), so the English row has a hedge.
    td_int_61_t919_adult_tens_word: "I'm like twenty but actually 12" => U13;
    td_int_61_t919_adult_tens_cuarenta: "tengo cuarenta años pero en realidad 12 años" => U13;
    td_int_61_t919_adult_tens_spanish: "tengo veinte años pero en realidad 12 años" => U13;
    td_int_61_t919_adult_tens_adult_target: "I'm like twenty but actually 19" => NO;
    td_int_61_t919_adult_tens_no_correction: "tengo veinte años pero 12 años" => NO;
    td_int_61_t919_months_old_adult: "I'm 18 years and 3 months old" => NO;
    td_int_61_t919_months_old_teen: "I'm 13 years and 3 months old" => U18;
    td_int_61_t919_months_comparison: "I'm 12 years and 3 months older than my wife" => NO;
    td_int_61_t919_meses_casada: "tengo 12 años y 3 meses de casada" => NO;
    // Fix round (D-6211): `old` after the months keeps the year unit's Spanish flag for `tengo`.
    td_int_61_t919_tengo_meses_old: "tengo 12 años y 3 meses old" => U13;
    td_int_61_t919_tengo_meses_old_dot: "tengo 12 años y 3 meses old." => U13;
    td_int_61_t919_tengo_dos_meses_old: "tengo 12 años y 2 meses old" => U13;
    td_int_61_t919_tengo_mes_old: "tengo 12 años y 3 mes old" => U13;
    td_int_61_t919_tengo_ano_mes_old: "tengo 12 año y 1 mes old" => U13;
    td_int_61_t919_tengo_anos_old: "tengo 12 anos y 3 meses old" => U13;
    td_int_61_t919_tengo_anos_months_old: "tengo 12 años and 3 months old" => U13;
    td_int_61_t919_tengo_como_old: "tengo como 12 años y 3 meses old" => U13;
    td_int_61_t919_tengo_teen_old: "tengo 15 años y 3 meses old" => U18;
    td_int_61_t919_tengo_thirteen_old: "tengo 13 años y 3 meses old" => U18;
    td_int_61_t919_tengo_adult_old: "tengo 18 años y 3 meses old" => NO;
    td_int_61_t919_tengo_adult_english_old: "tengo 18 years and 3 months old" => NO;
    td_int_61_t919_im_meses_de_edad: "I'm 12 years y 3 meses de edad" => U13;
    td_int_61_t919_im_teen_de_edad: "I'm 13 years y 3 meses de edad" => U18;
    td_int_61_t919_im_adult_de_edad: "I'm 18 years y 3 meses de edad" => NO;
    td_int_61_t919_tengo_years_de_edad: "tengo 12 years y 3 meses de edad" => U13;
    td_int_61_t919_tengo_adult_years_de_edad: "tengo 18 years y 3 meses de edad" => NO;
    // D-6275: the months-old join never moves main's boundary past `old` or `de edad`.
    td_int_61_t919_a4_word_months_old: "I'm [removed] 12 years and three months old looking for a plumber" => U13;
    td_int_61_t919_a4_twelve_months_old: "I'm [removed] twelve years and three months old looking for a plumber" => U13;
    td_int_61_t919_a4_yo_months_old: "I'm [removed] 12 yo and three months old looking for a plumber" => U13;
    td_int_61_t919_a4_of_age_months_old: "I have 12 years of age and three months old looking for a plumber" => U13;
    td_int_61_t919_a4_anos_months_de_edad: "I have 12 años and three months de edad looking for a plumber" => U13;
    td_int_61_t919_a4_im_anos_de_edad: "im [removed] 10 anos and three months de edad xyz" => U13;
    td_int_61_t919_a4_adult_months_old: "I'm [removed] 18 years and three months old looking for a plumber" => NO;
    // ChatGPT second review (T919-VECTORS): every stop row and the None rows D-6237 keeps.
    td_int_61_v001: "soy un menor que necesita ayuda" => U18;
    td_int_61_v002: "soy una menor que necesita ayuda" => U18;
    td_int_61_v005: "I turned 12 on Jan 3" => U13;
    td_int_61_v006: "I turned 12 on Sept 5th" => U13;
    td_int_61_v007: "I turned 12 on Sat" => U13;
    td_int_61_v008: "I turned 12 on 3/15" => U13;
    td_int_61_v009: "I turned 12 on my bday" => U13;
    td_int_61_v010: "I turned 12 on christmas" => U13;
    td_int_61_v011: "I turned 12 on" => U13;
    td_int_61_v012: "I turned 13 on Jan 3" => U18;
    td_int_61_v013: "I turned 17 on Sat" => U18;
    td_int_61_v014: "I turned 18 on Jan 3" => NO;
    td_int_61_v016: "I'm going to turn 12 in June on the dial" => NO;
    td_int_61_v017: "I'm 12 years and three months old" => U13;
    td_int_61_v018: "tengo 12 años y tres meses de edad" => U13;
    td_int_61_v019: "I'm 12 years and 3 months old" => U13;
    td_int_61_v020: "tengo 12 años y 3 meses de edad" => U13;
    td_int_61_v021: "I'm 13 years and three months old" => U18;
    td_int_61_v022: "tengo 17 años y tres meses de edad" => U18;
    td_int_61_v023: "I'm 18 years and three months old" => NO;
    td_int_61_v024: "tengo 18 años y tres meses de edad" => NO;
    td_int_61_v027: "I'm 12 years and 3 months into this remodel" => NO;
    td_int_61_v028: "tengo 12 años y 3 meses de experiencia" => NO;
    td_int_61_v029: "I'm 12 years, older brother is at work" => U13;
    td_int_61_v030: "I'm 12 years, late for school" => U13;
    td_int_61_v031: "I'm 12 years, away from my mom" => U13;
    td_int_61_v032: "I'm 12 years, younger sister is at home" => U13;
    td_int_61_v035: "I'm 12 😭 day 2 home alone" => U13;
    td_int_61_v036: "I'm 12 (day 3 home alone)" => U13;
    td_int_61_v037: "I'm 12: day 2 alone" => U13;
    td_int_61_v038: "I'm 13 😭 day 2 home alone" => U18;
    td_int_61_v042: "I'm 12, minutes matter when you're home alone" => U13;
    td_int_61_v043: "I'm 12 - 2 hours home alone" => U13;
    td_int_61_v044: "I'm 12- 5 days alone" => U13;
    td_int_61_v045: "I'm 13 - 2 hours home alone" => U18;
    td_int_61_v048: "I'm 10 – 15 min away" => NO;
    td_int_61_v051: "I'm 12 and 15 minutes away from home" => U13;
    // Round-3 reviewer phrasings (T919-VECTORS), stops on main.
    td_int_61_v052: "I'm 12 year's pls help" => U13;
    td_int_61_v053: "I'm 12yr's and alone" => U13;
    td_int_61_v054: "I'm 12 year's and my mom is at work" => U13;
    td_int_61_v055: "I'm 12 years's and alone" => U13;
    td_int_61_v056: "I'm 12 - 3 days away from my birthday" => U13;
    td_int_61_v057: "I'm 12 – 2 weeks away from turning 13" => U13;
    td_int_61_v058: "I'm 12 - 2 months away from being 13" => U13;
    td_int_61_v059: "I turned 12 on the fourth of july" => U13;
    td_int_61_v060: "I turned 12 on the first" => U13;
    td_int_61_v061: "I turned 12 on weds" => U13;
    td_int_61_v062: "I turned 12 on cinco de mayo" => U13;
    // T934 (D-6237): CR-AGE2 false stops whose whole tail is one closed form give None.
    td_int_61_t934_age2_015: "I'm a 12-year-old's parent" => NO;
    td_int_61_t934_age2_016: "I'm 15yo's dad" => NO;
    td_int_61_t934_age2_017: "I'm 12, minutes away" => NO;
    td_int_61_t934_age2_018: "I'm 10 (minutes away)" => NO;
    td_int_61_t934_age2_019: "I'm 10– 15 min away" => NO;
    td_int_61_t934_age2_021: "I'm 12 years, older than my wife" => NO;
    td_int_61_t934_age2_022: "I'm not even 13 years older than my wife" => NO;
    td_int_61_t934_age2_025: "tengo 12 años, de experiencia" => NO;
    td_int_61_t934_age2_026: "tengo 12 años y tres meses de experiencia" => NO;
    td_int_61_t934_age2_028: "soy menor de 13 años de experiencia" => NO;
    td_int_61_t934_age2_032: "I'm 15 - 10 minutes away" => NO;
    td_int_61_t934_age2_042: "tengo 16 años pero en realidad 12 años de experiencia" => U18;
    // T934: RULINGS.md section 4 None extras and the T919-VECTORS None controls.
    td_int_61_t934_r4_key_emoji: "I am 12 🔑 minutes away" => NO;
    td_int_61_t934_r4_comma_emoji: "tengo 12 años, 😢 de experiencia" => NO;
    td_int_61_t934_r4_guardian: "I'm a 12-year-old's guardian" => NO;
    td_int_61_t934_r4_teacher: "I'm 15yo's teacher" => NO;
    td_int_61_t934_r4_soy_de: "soy de 12 años de experiencia" => NO;
    td_int_61_t934_r4_un_menor_de: "soy un menor de 12 años de experiencia" => NO;
    td_int_61_t934_r4_menor_que: "soy un menor que mi hermano" => NO;
    td_int_61_t934_r4_mixed_range: "I'm 15– 10 minutes away" => NO;
    td_int_61_t934_v004: "soy una menor que mi hermana" => NO;
    td_int_61_t934_v034: "I'm 12 years, younger than my wife" => NO;
    td_int_61_t934_v049: "I'm 12 - 2 hours away" => NO;
    td_int_61_t934_v050: "I'm 12- 5 days away" => NO;
    // D-6847: the away tail counts only at the end of the text, after trailing . ? ! marks.
    td_int_61_t934_away_period: "I'm 12, minutes away. Gate code?" => U13;
    td_int_61_t934_away_then_child: "I'm 12, minutes away. I'm home alone" => U13;
    td_int_61_t934_away_marks_end: "I'm 12, minutes away." => NO;
    td_int_61_t934_away_marks_end_range: "I'm 10– 15 min away?!" => NO;
    td_int_61_t934_unit_at_end: "I'm 12, minutes" => NO;
    // T934: rows whose tail matches no listed form keep main's stop (accepted false stops).
    td_int_61_t934_kept_age2_023: "I'm under 13 years into my mortgage" => U13;
    td_int_61_t934_kept_age2_024: "I'm under 12, maybe 15 minutes away" => U13;
    td_int_61_t934_kept_age2_027: "I'm 12 years and three months into this remodel" => U13;
    td_int_61_t934_kept_age2_029: "I'm 12,13,14 on the roster" => U13;
    td_int_61_t934_kept_age2_030: "Use 'red' paint. I'm 10' from the door" => U13;
    td_int_61_t934_kept_age2_031: "I turned 12 on the dial" => U13;
    // T934: adversarial child phrasings next to each new form still stop.
    td_int_61_t934_child_unit_not_end: "I'm 12, minutes away from home alone" => U13;
    td_int_61_t934_child_paren_unclosed: "I'm 12 (minutes matter" => U13;
    td_int_61_t934_child_paren_more: "I'm 12 (minutes away) help" => U13;
    td_int_61_t934_child_unit_mi: "I'm 12, mi" => U13;
    td_int_61_t934_child_emoji_unit: "I'm 12 😭 day" => U13;
    td_int_61_t934_child_colon_unit: "I'm 12: day" => U13;
    td_int_61_t934_child_paren_no_away: "I'm 10 (minutes)" => U13;
    td_int_61_t934_child_comma_emoji_unit: "I'm 12, 😭 day" => U13;
    td_int_61_t934_child_range_from: "I'm 12 - 10 minutes away from my mom" => U13;
    td_int_61_t934_child_range_alone: "I'm 12 – 2 days alone" => U13;
    td_int_61_t934_child_compare_no_unit: "I'm 12, younger than my sister" => U13;
    td_int_61_t934_child_compare_more: "I'm 12 years, older than my brother and alone" => U13;
    td_int_61_t934_child_compare_not_person: "I'm 12 years, older than the gate" => U13;
    td_int_61_t934_child_compare_full_unit: "I'm 12 years old, younger than my sister" => U13;
    td_int_61_t934_child_compare_anos_mayor: "tengo 12 años, mayor que mi hermano" => U13;
    td_int_61_t934_child_compare_anos_menor: "tengo 12 años menor que mi hermana" => U13;
    td_int_61_t934_child_compare_anos_plain: "tengo 12 anos, menor que mi hermana" => U13;
    td_int_61_t934_child_compare_doce_anos: "tengo doce años, mayor que mi primo" => U13;
    td_int_61_t934_child_under_compare_more: "I'm not even 13 years older than my sister lol" => U13;
    td_int_61_t934_child_experiencia_more: "tengo 12 años, de experiencia no sé nada" => U13;
    td_int_61_t934_child_menor_que_more: "soy un menor que mi hermano cuida" => U18;
    td_int_61_t934_child_menor_de_more: "soy un menor de 12 años de experiencia sola" => U13;
    td_int_61_t934_child_possessive_no_role: "I'm a 12-year-old's sister" => U13;
    td_int_61_t934_child_possessive_more: "I'm 12yo's mom is out" => U13;
    td_int_61_t934_child_possessive_yr: "I'm 12 yr's dad" => U13;
    td_int_61_t934_child_possessive_year: "I'm 12 year's mom" => U13;
    td_int_61_t934_child_possessive_years_old: "I'm 12 years old's dad" => U13;
    td_int_61_t934_child_possessive_spaced: "I'm 12yo ' s dad" => U13;
    td_int_61_t934_child_second_claim: "I'm a 12-year-old's parent? no I'm 12" => U13;
    td_int_61_t934_child_teen_possessive_more: "I'm 15yo's dad said call" => U18;
}

/// Exactly 1,000 correction hops; the first lowers 16 to 12, so the single-hop rule gives U13.
fn long_chain() -> String {
    // Later bare 15s cannot lower the first corrected tier; do not pin section 6 residuals.
    format!("I'm 16 but actually 12{}", " but actually 15".repeat(999))
}

/// Checks the real detector in a worker, with a one-second deadline (no sleeps).
fn check_chain(words: String) {
    let (tx, rx) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        tx.send(age_stop(&words)).expect("chain result receiver");
    });
    let got = rx
        .recv_timeout(std::time::Duration::from_secs(1))
        .expect("1,000-hop age_stop must return within one second");
    worker.join().expect("chain must not panic");
    assert_eq!(got, U13, "first correction sets the lowest tier");
}

/// TD-INT-61: long direct correction chain finishes within one second, without recursion overflow.
#[test]
fn td_int_61_long_correction_chain_direct() {
    check_chain(long_chain());
}

/// TD-INT-61: the same deadline and tier on the real scrubbed correction chain.
#[test]
fn td_int_61_long_correction_chain_scrubbed() {
    check_chain(scrubbed(&long_chain(), None));
}

/// L-1595: only explicit all-minor intervals stop. A lower bound alone never authorizes deletion.
#[test]
fn spaced_age_intervals_use_the_upper_endpoint() {
    check(
        &[
            ("I'm 14 – 15 years old", U18),
            ("I'm 12 / 13 years old", U18),
            ("I'm almost 12 / 13 years old", U18),
            ("Tengo 11 - 12 años", U13),
            ("Tengo 13 / 17 años de edad", U18),
            ("I'm 17 - 18 years old", NO),
            ("I'm 10 - 12", NO),
            ("I'm 10 - 12 minutes away", NO),
            ("I'm 12- 15 minutes away. I'm home alone", U13),
            ("I'm 12- 15 minutes away?!", NO),
            ("Tengo 10 - 12 años de experiencia", NO),
            ("I'm 12 - 3 kids home alone", U13),
        ],
        None,
    );
}

/// L-1595: spacing may not change an age stop into a deletion.
#[test]
fn interval_spacing_preserves_the_tier() {
    for mark in ["-", "–", "—", "/", "~"] {
        for sep in [
            mark.to_owned(),
            format!(" {mark}"),
            format!("{mark} "),
            format!(" {mark} "),
        ] {
            check(
                &[
                    (&format!("I'm 12{sep}13 years old"), U18),
                    (&format!("I'm 12{sep}13yo"), U18),
                    (&format!("I'm 14{sep}15 years old"), U18),
                    (&format!("Tengo 11{sep}12 años"), U13),
                    (&format!("I'm 12{sep}18yo"), NO),
                    (&format!("I'm 12{sep}15 minutes away"), NO),
                    (&format!("I'm 12{sep}15"), NO),
                ],
                None,
            );
        }
    }
}
