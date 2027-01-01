//! T912, TD-INT-66, INT-038 (D-6047, D-6062, D-6087, D-6090, D-6102).
//! Fake data only; each vector read direct and through `privacy::api::scrub` (D-6240).

use crate::rules::{AgeStop, age_stop};
use laftly_privacy::api::{CommonWords, Known, NameMemory, scrub};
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

/// Asserts the real age classifier before and after the normal privacy scrub.
fn check(raw: &str, want: Option<AgeStop>) {
    assert_eq!(age_stop(raw), want, "direct school vector");
    assert_eq!(
        age_stop(&scrubbed(raw, None)),
        want,
        "scrubbed school vector"
    );
}

// Each row expands into a separately selectable test with its own requirement name.
macro_rules! school_vectors {
    ($( $name:ident: $raw:literal => $want:ident; )*) => {
        $(
            /// TD-INT-66: one direct and scrubbed school vector.
            #[test]
            fn $name() { check($raw, $want); }
        )*
    };
}

school_vectors! {
    td_int_66_estoy_en_quinto_grado: "estoy en quinto grado" => U13;
    td_int_66_estoy_en_sexto_de_primaria: "estoy en sexto de primaria" => U13;
    td_int_66_estoy_en_sexto_de_primaria_y_mi_mam_no_est: "estoy en sexto de primaria y mi mamá no está" => U13;
    td_int_66_im_in_5th_grade: "I'm in 5th grade" => U13;
    td_int_66_i_go_to_elementary_school: "I go to elementary school" => U13;
    td_int_66_voy_a_la_primaria: "voy a la primaria" => U13;
    td_int_66_im_16_and_i_m_in_5th_grade: "I'm 16 and I'm in 5th grade" => U13;
    td_int_66_i_am_in_fifth_grade: "I am in fifth grade" => U13;
    td_int_66_estoy_en_5_grado: "Estoy en 5º grado" => U13;
    td_int_66_estoy_en_6to_grado: "estoy en 6to grado" => U13;
    td_int_66_i_am_in_elementary_school_parking_lot_fixing_a_leak: "I am in elementary school parking lot fixing a leak" => U13;
    td_int_66_im_in_the_6th_grade: "I'm in the 6th grade" => U13;
    td_int_66_estoy_en_la_primaria_y_necesito_ayuda: "estoy en la primaria y necesito ayuda" => U13;
    td_int_66_estoy_en_la_primaria_mi_mam_no_est: "estoy en la primaria, mi mamá no está" => U13;
    td_int_66_estoy_en_la_primaria_pero_no_s: "estoy en la primaria pero no sé" => U13;
    td_int_66_im_a_5th_grader: "I'm a 5th grader" => U13;
    td_int_66_im_a_3rd_grader: "I'm a 3rd grader" => U13;
    td_int_66_im_only_in_5th_grade: "I'm only in 5th grade" => U13;
    td_int_66_voy_en_sexto_grado: "voy en sexto grado" => U13;
    td_int_66_estoy_en_5_grado_20: "estoy en 5° grado" => U13;
    td_int_66_estoy_en_6_grado: "estoy en 6.º grado" => U13;
    td_int_66_estoy_en_5_grado_22: "estoy en 5 grado" => U13;
    td_int_66_estoy_en_la_escuela_primaria: "estoy en la escuela primaria" => U13;
    td_int_66_estoy_en_quinto: "estoy en quinto" => U13;
    td_int_66_i_go_to_test_elementary: "I go to Test Elementary" => U13;
    td_int_66_voy_en_sexto: "voy en sexto" => U13;
    td_int_66_estoy_en_la_primaria_y_me_va_a_recoger_mi_t_a: "estoy en la primaria y me va a recoger mi tía" => U13;
    td_int_66_i_attend_high_school: "I attend high school" => U18;
    td_int_66_im_in_8th_grade: "I'm in 8th grade" => U18;
    td_int_66_estoy_en_la_secundaria: "Estoy en la secundaria" => U18;
    td_int_66_estoy_en_primero_de_secundaria: "estoy en primero de secundaria" => U18;
    td_int_66_voy_a_la_prepa: "voy a la prepa" => U18;
    td_int_66_estoy_en_el_bachillerato: "estoy en el bachillerato" => U18;
    td_int_66_im_a_high_school_student: "I'm a high school student" => U18;
    td_int_66_im_a_7th_grade_student: "I'm a 7th grade student" => U18;
    td_int_66_estoy_en_la_secundaria_y_necesito_ayuda: "estoy en la secundaria y necesito ayuda" => U18;
    td_int_66_voy_a_la_prepa_en_la_ma_ana: "voy a la prepa en la mañana" => U18;
    td_int_66_im_in_twelfth_grade: "im in twelfth grade" => U18;
    td_int_66_i_am_a_high_school_student: "I am a high school student" => U18;
    td_int_66_im_attending_middle_school: "I'm attending middle school" => U18;
    td_int_66_i_go_to_middle_school_with_my_brother: "I go to middle school with my brother" => U18;
    td_int_66_i_attend_middle_school_for_the_games: "I attend middle school for the games" => U18;
    td_int_66_i_go_to_high_school_with_her_lunch: "I go to high school with her lunch" => U18;
    td_int_66_estoy_en_7mo_grado: "estoy en 7mo grado" => U18;
    td_int_66_estoy_en_8vo_grado: "estoy en 8vo grado" => U18;
    td_int_66_voy_a_la_secundaria_para_estudiar: "voy a la secundaria para estudiar" => U18;
    td_int_66_estoy_en_la_prepa_con_mis_compa_eros: "estoy en la prepa con mis compañeros" => U18;
    td_int_66_im_a_freshman_in_high_school: "I'm a freshman in high school" => U18;
    td_int_66_im_a_sophomore_in_high_school: "I'm a sophomore in high school" => U18;
    td_int_66_estoy_en_la_secundaria_soy_maestra: "Estoy en la secundaria, soy maestra" => U18;
    td_int_66_im_a_middle_schooler: "I'm a middle schooler" => U18;
    td_int_66_im_a_high_schooler: "I'm a high schooler" => U18;
    td_int_66_im_still_in_high_school: "I'm still in high school" => U18;
    td_int_66_estoy_todav_a_en_la_secundaria: "estoy todavía en la secundaria" => U18;
    td_int_66_i_go_to_testville_middle_school: "I go to Testville Middle School" => U18;
    td_int_66_voy_en_la_secundaria: "voy en la secundaria" => U18;
    td_int_66_soy_estudiante_de_secundaria: "soy estudiante de secundaria" => U18;
    td_int_66_soy_una_estudiante_de_prepa: "soy una estudiante de prepa" => U18;
    td_int_66_im_in_jr_high: "I'm in jr high" => U18;
    td_int_66_im_in_hs: "I'm in hs" => U18;
    td_int_66_ando_en_la_secundaria: "ando en la secundaria" => U18;
    td_int_66_estudio_en_la_prepa: "estudio en la prepa" => U18;
    td_int_66_estoy_en_la_secu: "estoy en la secu" => U18;
    td_int_66_estoy_en_la_secundaria_mi_mam_viene_por_m: "estoy en la secundaria, mi mamá viene por mí" => U18;
    td_int_66_im_attending_testville_middle_school: "I'm attending Testville Middle School" => U18;
    td_int_66_im_attending_removed_middle_school: "I'm attending [removed] Middle School" => U18;
    td_int_66_im_in_the_high_school_parking_lot: "I'm in the high school parking lot" => NO;
    td_int_66_estoy_en_tercer_a_o: "estoy en tercer año" => NO;
    td_int_66_estoy_en_el_cuarto_el_aire_no_enfr_a: "estoy en el cuarto, el aire no enfría" => NO;
    td_int_66_estoy_en_el_segundo_piso: "estoy en el segundo piso" => NO;
    td_int_66_im_a_high_school_teacher: "I'm a high school teacher" => NO;
    td_int_66_estoy_en_la_primaria_recogiendo_a_mi_hijo: "estoy en la primaria recogiendo a mi hijo" => NO;
    td_int_66_voy_a_la_primaria_por_mis_hijos: "voy a la primaria por mis hijos" => NO;
    td_int_66_the_high_school: "the high school" => NO;
    td_int_66_i_work_at_the_high_school: "I work at the high school" => NO;
    td_int_66_fence_by_the_elementary_school: "fence by the elementary school" => NO;
    td_int_66_grade_5_bolts: "grade 5 bolts" => NO;
    td_int_66_grade_8_bolts: "grade 8 bolts" => NO;
    td_int_66_i_go_to_elementary_school_to_pick_up_my_son: "I go to elementary school to pick up my son" => NO;
    td_int_66_i_go_to_middle_school_to_drop_off_my_daughter: "I go to middle school to drop off my daughter" => NO;
    td_int_66_i_go_to_high_school_to_pick_up_my_son: "I go to high school to pick up my son" => NO;
    td_int_66_voy_a_la_secundaria_para_recoger_a_mi_hija: "voy a la secundaria para recoger a mi hija" => NO;
    td_int_66_voy_a_la_prepa_para_dejar_a_mi_hijo: "voy a la prepa para dejar a mi hijo" => NO;
    td_int_66_voy_a_la_secundaria_por_mi_hijo: "voy a la secundaria por mi hijo" => NO;
    td_int_66_estoy_en_el_5o_piso: "estoy en el 5o piso" => NO;
    td_int_66_im_a_freshman: "I'm a freshman" => NO;
    td_int_66_im_a_junior_in_high_school: "I'm a junior in high school" => NO;
    td_int_66_im_a_senior_in_high_school: "I'm a senior in high school" => NO;
    td_int_66_estoy_en_la_secundaria_vengo_por_mi_hija: "Estoy en la secundaria, vengo por mi hija" => NO;
    td_int_66_i_go_to_elementary_school_pickup_at_3: "I go to elementary school pickup at 3" => NO;
    td_int_66_estoy_en_la_primaria_y_voy_a_recoger_a_mi_hijo: "estoy en la primaria y voy a recoger a mi hijo" => NO;
    td_int_66_my_son_is_a_5th_grader: "my son is a 5th grader" => NO;
    td_int_66_im_still_in_the_high_school_parking_lot: "I'm still in the high school parking lot" => NO;
    td_int_66_i_go_to_testville_middle_school_to_pick_up_my_son: "I go to Testville Middle School to pick up my son" => NO;
    td_int_66_voy_en_el_carro: "voy en el carro" => NO;
    td_int_66_estoy_en_el_2_piso: "estoy en el 2° piso" => NO;
    td_int_66_soy_maestra_de_secundaria: "soy maestra de secundaria" => NO;
    td_int_66_soy_estudiante_de_la_universidad: "soy estudiante de la universidad" => NO;
    td_int_66_the_jr_high_fence: "the jr high fence" => NO;
    td_int_66_ando_en_la_casa: "ando en la casa" => NO;
    td_int_66_estudio_en_la_noche: "estudio en la noche" => NO;
    td_int_66_im_attending_high_school_graduation_friday: "I'm attending high school graduation Friday" => NO;
    td_int_66_estoy_en_segundo_el_ba_o_de_arriba_gotea: "Estoy en segundo, el baño de arriba gotea" => NO;
    td_int_66_estoy_en_kinder: "estoy en kinder" => NO;
    td_int_66_estoy_en_el_kinder: "estoy en el kinder" => NO;
    td_int_66_im_in_6th_grade: "I'm in 6th grade" => U13;
    td_int_66_im_in_7th_grade: "I'm in 7th grade" => U18;
    td_int_66_im_in_sixth_grade: "I'm in sixth grade" => U13;
    td_int_66_im_in_seventh_grade: "I'm in seventh grade" => U18;
    td_int_66_estoy_en_sexto_grado: "estoy en sexto grado" => U13;
    td_int_66_estoy_en_s_ptimo_grado: "estoy en séptimo grado" => U18;
    td_int_66_im_in_8th_grade_and_i_m_11: "I'm in 8th grade and I'm 11" => U13;
    td_int_66_im_in_kindergarten: "I'm in kindergarten" => U13;
    td_int_66_fence_by_the_kindergarten: "fence by the kindergarten" => NO;
    td_int_66_im_in_grade_5: "I'm in grade 5" => U13;
    td_int_66_im_in_grade_8: "I'm in grade 8" => U18;
    td_int_66_im_a_student_at_testville_high_school: "I'm a student at Testville High School" => U18;
    td_int_66_im_a_teacher_at_testville_high_school: "I'm a teacher at Testville High School" => NO;
    td_int_66_estoy_en_la_preparatoria: "estoy en la preparatoria" => U18;
    td_int_66_estoy_en_bachillerato: "estoy en bachillerato" => U18;
    td_int_66_estudio_en_secundaria: "estudio en secundaria" => U18;
    td_int_66_my_son_is_an_elementary_schooler: "my son is an elementary schooler" => NO;
    td_int_66_estoy_en_1ro_grado: "estoy en 1ro grado" => U13;
    td_int_66_estoy_en_2do_grado: "estoy en 2do grado" => U13;
    td_int_66_estoy_en_3er_grado: "estoy en 3er grado" => U13;
    td_int_66_estoy_en_9no_grado: "estoy en 9no grado" => U18;
    td_int_66_estoy_en_9no_piso: "estoy en 9no piso" => NO;
    td_int_66_voy_en_el_s_ptimo_grado: "voy en el séptimo grado" => U18;
    td_int_66_voy_en_el_s_ptimo_piso: "voy en el séptimo piso" => NO;
    td_int_66_estoy_apenas_en_secundaria: "estoy apenas en secundaria" => U18;
    td_int_66_estoy_apenas_en_el_carro: "estoy apenas en el carro" => NO;
    td_int_66_i_go_to_elementary_school_pick_up_at_3: "I go to elementary school pick-up at 3" => NO;
    td_int_66_i_attend_middle_school_drop_off_at_3: "I attend middle school drop-off at 3" => NO;
    td_int_66_im_attending_high_school_dropoff_at_3: "I'm attending high school dropoff at 3" => NO;
    td_int_66_im_in_high_hyphen_school: "I'm in high-school" => U18;
    td_int_66_im_in_middle_hyphen_school: "I'm in middle-school" => U18;
    td_int_66_i_go_to_junior_hyphen_high: "I go to junior-high" => U18;
    td_int_66_i_am_in_high_hyphen_school: "I am in high-school" => U18;
    td_int_66_im_in_elementary_hyphen_school: "I'm in elementary-school" => U13;
    td_int_66_im_in_high_school_slash_college: "I'm in high school/college" => U18;
    td_int_66_im_a_5th_hyphen_grader: "I'm a 5th-grader" => U13;
    td_int_66_im_a_high_hyphen_schooler: "I'm a high-schooler" => U18;
    td_int_66_im_in_8th_hyphen_grade: "I'm in 8th-grade" => U18;
    td_int_66_im_in_6th_en_dash_grade: "I'm in 6th\u{2013}grade" => U13;
    td_int_66_i_go_to_high_hyphen_school_pick_up: "I go to high-school pick-up at 3" => NO;
    td_int_66_i_attend_middle_school_pick_up_slash_drop_off: "I attend middle school pick-up/drop-off" => NO;
    td_int_66_i_go_to_high_school_graduation: "I go to high school graduation" => U18;
    td_int_66_i_attend_middle_school_graduation: "I attend middle school graduation" => U18;
    td_int_66_i_attend_middle_school_graduation_tomorrow: "I attend middle school graduation tomorrow" => U18;
    td_int_66_im_a_student_at_high_school_graduation: "I'm a student at Testville High School graduation" => U18;
    td_int_66_im_attending_middle_school_graduation: "I'm attending middle school graduation" => NO;
    td_int_66_im_in_high_school_comma_glued: "I'm in high school,my mom is at work" => U18;
    td_int_66_im_in_middle_school_ellipsis_glued: "I'm in middle school...my mom is out" => U18;
    td_int_66_im_in_5th_grade_colon_glued: "I'm in 5th grade:my mom" => U13;
    td_int_66_estoy_en_la_primaria_comma_glued: "estoy en la primaria,mi mamá no está" => U13;
    td_int_66_im_in_high_school_paren_glued: "I'm in (high school)my mom" => U18;
    td_int_66_estoy_en_la_prepa_comma_glued_voy_por: "estoy en la prepa,voy por mi hijo" => NO;
    td_int_66_estoy_en_la_secundaria_comma_glued_voy_a_pintar: "estoy en la secundaria,voy a pintar" => U18;
    td_int_66_estoy_en_6_dot_o_grado_comma_glued: "estoy en 6.º grado,mi mamá no está" => U13;
    td_int_66_estoy_en_5_dot_o_grado: "estoy en 5.o grado" => U13;
    td_int_66_im_in_high_school_emoji_glued: "I'm in high school\u{1F62D}my mom is at work" => U18;
    td_int_66_im_in_5th_grade_emoji_glued: "I'm in 5th grade\u{1F62D}my mom" => U13;
    td_int_66_im_in_high_school_quote_glued: "I'm in high school\"my mom" => U18;
    td_int_66_estoy_en_la_primaria_spaced_hyphen: "estoy en la primaria - mi mamá no está" => U13;
    td_int_66_estoy_en_la_primaria_spaced_em_dash: "estoy en la primaria \u{2014} mi mamá no está" => U13;
    td_int_66_estoy_en_la_primaria_glued_hyphen: "estoy en la primaria-mi mamá no está" => U13;
    td_int_66_estoy_en_la_primaria_glued_em_dash: "estoy en la primaria\u{2014}mi mamá no está" => U13;
    td_int_66_estoy_en_la_primaria_spaced_colon: "estoy en la primaria: mi mamá no está" => U13;
    td_int_66_estoy_en_la_primaria_glued_colon: "estoy en la primaria:mi mamá no está" => U13;
    td_int_66_estoy_en_la_primaria_spaced_emoji: "estoy en la primaria \u{1F62D} mi mamá no está" => U13;
    td_int_66_estoy_en_la_primaria_glued_emoji: "estoy en la primaria\u{1F62D}mi mamá no está" => U13;
    td_int_66_estoy_en_la_primaria_paren: "estoy en la primaria (mi mamá no está)" => U13;
    td_int_66_estoy_en_la_primaria_spanish_question: "estoy en la primaria ¿y tú?" => U13;
    td_int_66_estoy_en_la_primaria_quote_mi: "estoy en la primaria\" mi mamá no está" => NO;
    td_int_66_estoy_en_la_secundaria_emoji_voy_por: "estoy en la secundaria \u{1F62D} voy por mi hijo" => NO;
    td_int_66_estoy_en_la_primaria_hyphen_voy_por: "estoy en la primaria - voy por mi hijo" => NO;
    td_int_66_estoy_en_la_secundaria_paren_voy_por: "estoy en la secundaria (voy por mi hijo)" => NO;
    td_int_66_estoy_en_6_degree_grado: "estoy en 6° grado" => U13;
    td_int_66_i_go_to_elementary_school_to_pick_hyphen_up: "I go to elementary school to pick-up my son" => NO;
    td_int_66_i_go_to_high_school_to_pickup: "I go to high school to pickup my son" => NO;
    td_int_66_i_attend_middle_school_to_drop_hyphen_off: "I attend middle school to drop-off my son" => NO;
    td_int_66_i_go_to_elementary_school_to_dropoff: "I go to elementary school to dropoff my son" => NO;
    td_int_66_i_go_to_elementary_school_to_paint: "I go to elementary school to paint" => U13;
    td_int_66_estoy_en_la_prepa_voy_por_mi_hijo: "estoy en la prepa, voy por mi hijo" => NO;
    td_int_66_estoy_en_la_preparatoria_y_vengo_a_recoger_a_mi_hija: "estoy en la preparatoria y vengo a recoger a mi hija" => NO;
    td_int_66_estoy_en_el_bachillerato_pero_paso_por_mi_hijo: "estoy en el bachillerato pero paso por mi hijo" => NO;
    td_int_66_estoy_en_la_escuela_secundaria: "estoy en la escuela secundaria" => U18;
    td_int_66_la_escuela_secundaria: "la escuela secundaria" => NO;
    td_int_66_im_a_elementary_schooler: "I'm a elementary schooler" => U13;
    td_int_66_im_in_first_grade: "I'm in first grade" => U13;
    td_int_66_im_in_second_grade: "I'm in second grade" => U13;
    td_int_66_im_in_third_grade: "I'm in third grade" => U13;
    td_int_66_im_in_fourth_grade: "I'm in fourth grade" => U13;
    td_int_66_im_in_fifth_grade: "I'm in fifth grade" => U13;
    td_int_66_im_in_eighth_grade: "I'm in eighth grade" => U18;
    td_int_66_im_in_ninth_grade: "I'm in ninth grade" => U18;
    td_int_66_im_in_tenth_grade: "I'm in tenth grade" => U18;
    td_int_66_im_in_eleventh_grade: "I'm in eleventh grade" => U18;
    td_int_66_im_in_twelfth_grade_150: "I'm in twelfth grade" => U18;
    td_int_66_estoy_en_primer_grado: "estoy en primer grado" => U13;
    td_int_66_estoy_en_primero_grado: "estoy en primero grado" => U13;
    td_int_66_estoy_en_segundo_grado: "estoy en segundo grado" => U13;
    td_int_66_estoy_en_tercer_grado: "estoy en tercer grado" => U13;
    td_int_66_estoy_en_tercero_grado: "estoy en tercero grado" => U13;
    td_int_66_estoy_en_cuarto_grado: "estoy en cuarto grado" => U13;
    td_int_66_estoy_en_septimo_grado: "estoy en septimo grado" => U18;
    td_int_66_estoy_en_octavo_grado: "estoy en octavo grado" => U18;
    td_int_66_estoy_en_noveno_grado: "estoy en noveno grado" => U18;
    td_int_66_estoy_en_d_cimo_grado: "estoy en décimo grado" => U18;
    td_int_66_estoy_en_decimo_grado: "estoy en decimo grado" => U18;
    td_int_66_estoy_en_und_cimo_grado: "estoy en undécimo grado" => U18;
    td_int_66_estoy_en_undecimo_grado: "estoy en undecimo grado" => U18;
    td_int_66_estoy_en_duod_cimo_grado: "estoy en duodécimo grado" => U18;
    td_int_66_estoy_en_duodecimo_grado: "estoy en duodecimo grado" => U18;
    td_int_66_estoy_en_1_grado: "estoy en 1 grado" => U13;
    td_int_66_estoy_en_2_grado: "estoy en 2 grado" => U13;
    td_int_66_estoy_en_3_grado: "estoy en 3 grado" => U13;
    td_int_66_estoy_en_4_grado: "estoy en 4 grado" => U13;
    td_int_66_estoy_en_6_grado_170: "estoy en 6 grado" => U13;
    td_int_66_estoy_en_7_grado: "estoy en 7 grado" => U18;
    td_int_66_estoy_en_8_grado: "estoy en 8 grado" => U18;
    td_int_66_estoy_en_9_grado: "estoy en 9 grado" => U18;
    td_int_66_estoy_en_10_grado: "estoy en 10 grado" => U18;
    td_int_66_estoy_en_11_grado: "estoy en 11 grado" => U18;
    td_int_66_estoy_en_12_grado: "estoy en 12 grado" => U18;
    td_int_66_estoy_en_13o_grado: "estoy en 13o grado" => NO;
    td_int_66_im_in_grade_13: "I'm in grade 13" => NO;
    td_int_66_im_a_13th_grader: "I'm a 13th grader" => NO;
    td_int_66_estoy_en_sexto_piso: "estoy en sexto piso" => NO;
    td_int_66_voy_en_sexto_piso: "voy en sexto piso" => NO;
    td_int_66_i_go_to_hs: "I go to hs" => NO;
    td_int_66_i_go_to_grade_5: "I go to grade 5" => NO;
    td_int_66_estoy_en_la_secundaria_trabajando: "estoy en la secundaria trabajando" => NO;
    td_int_66_voy_a_la_secundaria_de_mi_hijo: "voy a la secundaria de mi hijo" => NO;
    td_int_66_voy_a_la_secundaria_a_recoger: "voy a la secundaria a recoger a mi hijo" => NO;
    td_int_66_estoy_en_la_secundaria_voy_a_pintar: "Estoy en la secundaria, voy a pintar" => U18;
    td_int_66_estoy_en_la_primaria_ella_va_por_mi: "estoy en la primaria, ella va por mi hijo" => U13;
    td_int_66_estoy_en_la_primaria_y_voy_por_mi_hijo: "estoy en la primaria y voy por mi hijo" => NO;
    td_int_66_im_a_student_in_middle_school: "I'm a student in middle school" => U18;
    td_int_66_i_attend_testville_elementary_school: "I attend Testville Elementary School" => U13;
}

// D-7415 (amends D-6102; L-1612, L-1613, L-1614): `por` after a level is an errand only when a
// person follows it, and an errand clause may lean on the lead's own verb or say its own
// first-person errand verb.
school_vectors! {
    td_int_66_secundaria_then_estoy_buscando_por_favor: "Estoy en la secundaria. Estoy buscando un plomero por favor" => U18;
    td_int_66_primaria_then_voy_a_ocupar_ayuda_por_favor: "Estoy en la primaria, voy a ocupar ayuda por favor" => U13;
    td_int_66_estoy_en_la_secundaria_por_ahora: "estoy en la secundaria por ahora" => U18;
    td_int_66_voy_en_prepa_por_la_tarde: "voy en prepa por la tarde" => U18;
    td_int_66_estoy_en_la_secundaria_por_eso_necesito_ayuda: "estoy en la secundaria por eso necesito ayuda" => U18;
    td_int_66_voy_a_la_primaria_a_recoger_a_mi_hijo: "Voy a la primaria, a recoger a mi hijo" => NO;
    td_int_66_voy_a_la_secundaria_y_recojo_a_mi_hija: "Voy a la secundaria y recojo a mi hija" => NO;
    td_int_66_voy_a_la_primaria_y_dejo_a_mi_hijo: "Voy a la primaria y dejo a mi hijo" => NO;
    td_int_66_estoy_en_la_secundaria_para_dejar_a_mi_hija: "Estoy en la secundaria, para dejar a mi hija" => NO;
    td_int_66_voy_a_la_primaria_tengo_9_anos: "Voy a la primaria, tengo 9 años" => U13;
    td_int_66_voy_a_la_secundaria_por_los_ninos: "voy a la secundaria por los niños" => NO;
    td_int_66_estoy_en_la_secundaria_vengo_por_mis_nietos: "Estoy en la secundaria, vengo por mis nietos" => NO;
}

/// The Spanish school leads, each before a level.
const ES_LEADS: &[&str] = &["Estoy en la", "Voy a la", "voy en la", "ando en la"];
/// The Spanish levels with their tier.
const ES_LEVELS: &[(&str, Option<AgeStop>)] = &[
    ("primaria", U13),
    ("secundaria", U18),
    ("secu", U18),
    ("prepa", U18),
    ("preparatoria", U18),
    ("bachillerato", U18),
];
/// Continuations whose `por` names no person: a polite, time or reason phrase (L-1612, L-1613).
const NOT_AN_ERRAND: &[&str] = &[
    ". Estoy buscando un plomero por favor",
    ", voy a ocupar ayuda por favor",
    " y estoy sola por ahora",
    ", paso por la tarde",
    ". Vengo por fin",
];
/// Continuations that are a pick-up or drop-off (D-6102, L-1614).
const ERRANDS: &[&str] = &[
    ", vengo por mi hija",
    " y voy por mi hijo",
    ", a recoger a mi hijo",
    " y recojo a mi hija",
    " y dejo a mi hijo",
    ", llevo a mis hijos",
    ", traigo a mi nieta",
    ", para dejar a los niños",
    " y paso por los niños",
];

/// TD-INT-66, D-7415 (L-1612, L-1613, L-1614): every lead and level, after a clause end, keeps
/// its stop before a `por` that names no person and passes before a pick-up or drop-off, read
/// direct and scrubbed.
#[test]
fn td_int_66_every_level_reads_por_and_errand_clauses_alike() {
    for lead in ES_LEADS {
        for (level, stop) in ES_LEVELS {
            for tail in NOT_AN_ERRAND {
                check(&format!("{lead} {level}{tail}"), *stop);
            }
            for tail in ERRANDS {
                check(&format!("{lead} {level}{tail}"), NO);
            }
        }
    }
}

macro_rules! vault_vectors {
    ($( $name:ident: $word:literal; )*) => {
        $(
            /// TD-INT-66: the grammar word survives as a vault name.
            #[test]
            fn $name() {
                let got = scrubbed(&format!("the sink {} leaks", $word), Some($word));
                assert!(got.split_whitespace().any(|token| token == $word));
            }
        )*
    };
}

vault_vectors! {
    td_int_66_vault_primer: "primer";
    td_int_66_vault_primero: "primero";
    td_int_66_vault_segundo: "segundo";
    td_int_66_vault_tercer: "tercer";
    td_int_66_vault_tercero: "tercero";
    td_int_66_vault_cuarto: "cuarto";
    td_int_66_vault_quinto: "quinto";
    td_int_66_vault_sexto: "sexto";
    td_int_66_vault_s_ptimo: "séptimo";
    td_int_66_vault_septimo: "septimo";
    td_int_66_vault_octavo: "octavo";
    td_int_66_vault_noveno: "noveno";
    td_int_66_vault_d_cimo: "décimo";
    td_int_66_vault_decimo: "decimo";
    td_int_66_vault_und_cimo: "undécimo";
    td_int_66_vault_undecimo: "undecimo";
    td_int_66_vault_duod_cimo: "duodécimo";
    td_int_66_vault_duodecimo: "duodecimo";
    td_int_66_vault_o_alone: "o";
    td_int_66_vault_do_alone: "do";
    td_int_66_vault_to_alone: "to";
    td_int_66_vault_no_alone: "no";
    td_int_66_vault_first: "first";
    td_int_66_vault_second: "second";
    td_int_66_vault_third: "third";
    td_int_66_vault_fourth: "fourth";
    td_int_66_vault_fifth: "fifth";
    td_int_66_vault_sixth: "sixth";
    td_int_66_vault_seventh: "seventh";
    td_int_66_vault_eighth: "eighth";
    td_int_66_vault_ninth: "ninth";
    td_int_66_vault_tenth: "tenth";
    td_int_66_vault_eleventh: "eleventh";
    td_int_66_vault_twelfth: "twelfth";
    td_int_66_vault_grade: "grade";
    td_int_66_vault_grader: "grader";
    td_int_66_vault_grado: "grado";
    td_int_66_vault_primaria: "primaria";
    td_int_66_vault_secundaria: "secundaria";
    td_int_66_vault_secu: "secu";
    td_int_66_vault_prepa: "prepa";
    td_int_66_vault_preparatoria: "preparatoria";
    td_int_66_vault_bachillerato: "bachillerato";
    td_int_66_vault_escuela: "escuela";
    td_int_66_vault_kindergarten: "kindergarten";
    td_int_66_vault_elementary: "elementary";
    td_int_66_vault_middle: "middle";
    td_int_66_vault_high: "high";
    td_int_66_vault_junior: "junior";
    td_int_66_vault_jr: "jr";
    td_int_66_vault_hs: "hs";
    td_int_66_vault_school: "school";
    td_int_66_vault_schooler: "schooler";
    td_int_66_vault_student: "student";
    td_int_66_vault_estudiante: "estudiante";
    td_int_66_vault_freshman: "freshman";
    td_int_66_vault_sophomore: "sophomore";
    td_int_66_vault_in: "in";
    td_int_66_vault_the: "the";
    td_int_66_vault_attending: "attending";
    td_int_66_vault_attend: "attend";
    td_int_66_vault_go: "go";
    td_int_66_vault_im: "im";
    td_int_66_vault_am: "am";
    td_int_66_vault_i: "i";
    td_int_66_vault_m: "m";
    td_int_66_vault_still: "still";
    td_int_66_vault_todav_a: "todavía";
    td_int_66_vault_todavia: "todavia";
    td_int_66_vault_apenas: "apenas";
    td_int_66_vault_estoy: "estoy";
    td_int_66_vault_en: "en";
    td_int_66_vault_el: "el";
    td_int_66_vault_la: "la";
    td_int_66_vault_voy: "voy";
    td_int_66_vault_ando: "ando";
    td_int_66_vault_estudio: "estudio";
    td_int_66_vault_soy: "soy";
    td_int_66_vault_un: "un";
    td_int_66_vault_una: "una";
    td_int_66_vault_pero: "pero";
    td_int_66_vault_vengo: "vengo";
    td_int_66_vault_vine: "vine";
    td_int_66_vault_paso: "paso";
    td_int_66_vault_recoger: "recoger";
    td_int_66_vault_dejar: "dejar";
    td_int_66_vault_por: "por";
    td_int_66_vault_para: "para";
    td_int_66_vault_con: "con";
    td_int_66_vault_pick: "pick";
    td_int_66_vault_drop: "drop";
    td_int_66_vault_pickup: "pickup";
    td_int_66_vault_dropoff: "dropoff";
    td_int_66_vault_graduation: "graduation";
    td_int_66_vault_a: "a";
    td_int_66_vault_de: "de";
    td_int_66_vault_y: "y";
    td_int_66_vault_at: "at";
    td_int_66_vault_recojo: "recojo";
    td_int_66_vault_dejo: "dejo";
    td_int_66_vault_llevo: "llevo";
    td_int_66_vault_traigo: "traigo";
}

// A digit ordinal ending is no word of its own: it is kept inside the ordinal that holds it, and
// the vector keeps its tier. `senior` is no table word (D-6090 never reads it): with it as the
// vault name the vector still stays a request.
macro_rules! vault_messages {
    ($( $name:ident: $word:literal in $raw:literal keeps $token:literal => $want:ident; )*) => {
        $(
            /// TD-INT-66: a vault name the grammar reads leaves the vector's verdict as listed.
            #[test]
            fn $name() {
                let got = scrubbed($raw, Some($word));
                assert!(got.split_whitespace().any(|token| token == $token), "{got}");
                assert_eq!(age_stop(&got), $want, "{got}");
            }
        )*
    };
}

vault_messages! {
    td_int_66_vault_ro: "ro" in "estoy en 1ro grado" keeps "1ro" => U13;
    td_int_66_vault_er: "er" in "estoy en 3er grado" keeps "3er" => U13;
    td_int_66_vault_mo: "mo" in "estoy en 7mo grado" keeps "7mo" => U18;
    td_int_66_vault_vo: "vo" in "estoy en 8vo grado" keeps "8vo" => U18;
    td_int_66_vault_to: "to" in "estoy en 6to grado" keeps "6to" => U13;
    td_int_66_vault_no: "no" in "estoy en 9no grado" keeps "9no" => U18;
    td_int_66_vault_do: "do" in "estoy en 2do grado" keeps "2do" => U13;
    td_int_66_vault_o: "o" in "estoy en 5o grado" keeps "5o" => U13;
    td_int_66_vault_senior: "senior" in "I'm a senior in high school" keeps "high" => NO;
}

// L-1611: immediate errands, including named school forms, and independent age statements.
school_vectors! {
    td_int_66_in_elementary_pickup: "I'm in elementary school pickup line, call me" => NO;
    td_int_66_in_elementary_pick_hyphen_up: "I'm in elementary school pick-up line, call me" => NO;
    td_int_66_in_elementary_pick_up: "I'm in elementary school pick up line, call me" => NO;
    td_int_66_in_high_dropoff: "I'm in high school dropoff" => NO;
    td_int_66_in_high_drop_hyphen_off: "I'm in high school drop-off" => NO;
    td_int_66_in_high_drop_off: "I'm in high school drop off" => NO;
    td_int_66_named_elementary_pick_up: "I go to Testville Elementary pick up" => NO;
    td_int_66_named_elementary_school_drop_off: "I go to Testville Elementary School drop off" => NO;
    td_int_66_school_before_pick_up: "I'm in elementary school. Pick up the phone" => U13;
    td_int_66_school_before_dropoff: "I'm in middle school, dropoff is later" => U18;
    td_int_66_school_before_incomplete_pair: "I'm in middle school pick. Up next is math" => U18;
    td_int_66_school_before_unrelated_drop: "I'm in high school drop in classes" => U18;
    td_int_66_declared_school_after_pick_up: "I'm in high school pick up line. I'm in elementary school" => U13;
}

vault_messages! {
    td_int_66_vault_pick_up: "Up" in "I'm in elementary school pick up line" keeps "up" => NO;
    td_int_66_vault_drop_off: "Off" in "I'm in high school drop off" keeps "off" => NO;
}

// L-1615: the attendance lead reaches the same immediate errand check as L-1611.
school_vectors! {
    td_int_66_attendance_pick_up: "I go to high school pick up at 3" => NO;
    td_int_66_attendance_pickup: "I go to high school pickup at 3" => NO;
    td_int_66_attendance_pick_hyphen_up: "I go to high school pick-up at 3" => NO;
    td_int_66_attendance_drop_off: "I go to elementary school drop off at 8" => NO;
    td_int_66_attendance_dropoff: "I go to elementary school dropoff at 8" => NO;
    td_int_66_attendance_drop_hyphen_off: "I go to elementary school drop-off at 8" => NO;
    td_int_66_attendance_plain: "I go to high school" => U18;
    td_int_66_attendance_before_instruction: "I go to elementary school. Pick up the phone" => U13;
    td_int_66_attendance_after_errand: "I go to high school pick up at 3. I'm 12" => U13;
}

// L-3383, L-3384, L-3386, L-3387, L-3388 (narrows D-7415): an errand is one run of words that ends
// in the person fetched or left; words that only share the clause keep the stated school's stop.
school_vectors! {
    l3383_waiting_for_a_pickup: "estoy en la primaria y estoy esperando que pase mi mamá a recoger a mi hija" => U13;
    l3383_alone_until_someone_comes: "Estoy en la secundaria, estoy sola y mi papá viene por mi bebé" => U18;
    l3383_por_across_a_clause: "Estoy en la secundaria, estoy aquí, por mi hija pregunto" => U18;
    l3383_parent_here_now: "Estoy en la secundaria, estoy aquí por mi hijo" => NO;
    l3383_parent_already_going: "Estoy en la primaria y ya voy ahora a recoger a mi hija" => NO;
    l3384_llevo_a_cabo: "Estoy en la secundaria y llevo a cabo un proyecto" => U18;
    l3384_dejo_a_un_lado: "Estoy en la primaria, dejo a un lado la tarea" => U13;
    l3384_traigo_a_end: "Estoy en la prepa y traigo a" => U18;
    l3386_takes_a_brother: "Estoy en la secundaria y llevo a mi hermano" => U18;
    l3386_fetches_a_sister: "Estoy en la prepa, voy por mi hermana" => U18;
    l3386_takes_a_niece: "Estoy en la secundaria y llevo a mi sobrina" => U18;
    l3387_quits_studying: "Estoy en la secundaria y voy a dejar de estudiar" => U18;
    l3387_verbless_quit: "Voy a la primaria, a dejar de jugar" => U13;
    l3387_para_quit: "voy a la secundaria para dejar de trabajar" => U18;
    l3387_leaves_homework: "Estoy en la primaria y voy a dejar la tarea" => U13;
    l3387_leaves_a_child: "Estoy en la secundaria y voy a dejar mi hija" => NO;
    l3388_por_a_cut_place: "Estoy en la secundaria, estoy por [removed]" => U18;
    l3388_level_por_a_cut_place: "voy a la secundaria por [removed]" => U18;
    l3388_article_before_a_cut_place: "Estoy en la prepa, voy por la [removed]" => U18;
    l3388_possessive_before_a_cut_name: "Estoy en la prepa, vengo por mi [removed]" => NO;
    l3388_personal_a_before_a_cut_name: "Estoy en la primaria y dejo a [removed]" => NO;
}

/// L-3388, INT-038: a street the scrubber really cuts after `por` keeps the school stop.
#[test]
fn l3388_a_scrubbed_street_is_no_person() {
    let got = scrubbed("Estoy en la secundaria, estoy por 2150 Mesquite", None);
    assert!(got.contains("por [removed]"), "{got}");
    assert_eq!(age_stop(&got), U18, "{got}");
}

// D-7583 (narrows D-7415 and D-6102): a parent's errand may stand further from its verb; a pupil's
// sentence about someone else's errand, a sibling, niece or nephew or an unnamed person stops.
school_vectors! {
    l3383_own_child_after_a_time: "Estoy en la primaria, paso a las 3 por mi hijo" => NO;
    l3383_own_child_gets_lunch: "Estoy en la secundaria y voy a dejar el almuerzo a mi hijo" => NO;
    l3383_own_children_today_at_two: "Estoy en la prepa, vengo hoy a las 2 por mis hijas" => NO;
    l3383_own_grandchild_gets_uniform: "Estoy en la primaria y llevo el uniforme a mi nieto" => NO;
    l3383_brother_gets_lunch: "Estoy en la secundaria y voy a dejar el almuerzo a mi hermano" => U18;
    l3383_cut_after_a_time: "Estoy en la primaria, paso a las 3 por [removed]" => U13;
    l3383_no_person: "Estoy en la primaria, vengo a recoger" => U13;
    l3383_with_her_mother: "Estoy en la secundaria, voy con mi mamá por mi hijo" => U18;
    l3383_que_blocks: "Estoy en la prepa, voy a decirle que no a mi hijo" => U18;
    l3383_six_word_gap: "Estoy en la prepa, paso hoy muy temprano a las 3 por mi hijo" => NO;
    l3383_seven_word_gap: "Estoy en la prepa, paso hoy muy muy temprano a las 3 por mi hijo" => U18;
    l3383_waiting_to_collect: "Estoy en la primaria, estoy esperando para recoger a mi hija" => NO;
    l3383_going_to_go_collect: "Estoy en la primaria y voy a ir a recoger a mi hija" => NO;
    l3383_collected_by_a_cut_name: "Estoy en la secundaria, estoy lista y me va a recoger mi [removed]" => U18;
    l3384_al_nino: "Estoy en la primaria, voy a recoger al niño" => NO;
    l3384_para_recoger_al_nino: "voy a la secundaria para recoger al niño" => NO;
    l3384_dejo_al_nino: "Estoy en la primaria y dejo al niño" => NO;
    l3384_dejar_al_otro_nino: "Estoy en la primaria y voy a dejar al otro niño" => NO;
    l3384_al_place: "Estoy en la secundaria y llevo al parque mi bici" => U18;
    l3384_two_children: "Estoy en la primaria y recojo a mis dos hijos" => NO;
    l3384_other_child: "Estoy en la primaria, voy a recoger a mi otro hijo" => NO;
    l3386_little_brother: "Estoy en la secundaria y llevo a mi hermano chico" => U18;
    l3386_fetches_a_nephew: "Estoy en la prepa, voy por mi sobrino" => U18;
    l3386_collects_a_sister: "Estoy en la prepa, voy a recoger a mi hermana" => U18;
    l3387_collects_a_wife: "Estoy en la secundaria, vengo a recoger a mi esposa" => NO;
    l3387_collects_pupils: "Estoy en la primaria y voy a recoger a los alumnos" => NO;
    l3387_leaves_a_wife: "Estoy en la secundaria y voy a dejar a mi esposa" => U18;
}

vault_vectors! {
    l3383_vault_porque: "porque";
    l3383_vault_cuando: "cuando";
    l3383_vault_si: "si";
    l3383_vault_mientras: "mientras";
    l3383_vault_quien: "quien";
    l3383_vault_otro: "otro";
    l3383_vault_otra: "otra";
    l3383_vault_otros: "otros";
    l3383_vault_otras: "otras";
    l3383_vault_hijo: "hijo";
    l3383_vault_hija: "hija";
    l3383_vault_hijos: "hijos";
    l3383_vault_hijas: "hijas";
    l3383_vault_hijastro: "hijastro";
    l3383_vault_hijastra: "hijastra";
    l3383_vault_hijastros: "hijastros";
    l3383_vault_hijastras: "hijastras";
    l3383_vault_esposa: "esposa";
    l3383_vault_esposo: "esposo";
    l3383_vault_marido: "marido";
    l3383_vault_mujer: "mujer";
    l3383_vault_suegra: "suegra";
    l3383_vault_suegro: "suegro";
    l3383_vault_alumno: "alumno";
    l3383_vault_alumna: "alumna";
    l3383_vault_alumnos: "alumnos";
    l3383_vault_alumnas: "alumnas";
    l3383_vault_estudiantes: "estudiantes";
    l3383_vault_ahorita: "ahorita";
    l3383_vault_luego: "luego";
    l3383_vault_rapido: "rapido";
    l3383_vault_tambien: "tambien";
}

/// L-3383, AI-003, D-7583: the vault name "Al" is still cut, and the cut right before the child
/// after an errand verb reads as "al".
#[test]
fn l3383_vault_al() {
    for (raw, want) in [
        ("Estoy en la primaria, voy a recoger al niño", NO),
        ("Estoy en la primaria y dejo al niño", NO),
        ("Estoy en la secundaria y llevo al parque mi bici", U18),
    ] {
        let got = scrubbed(raw, Some("Al"));
        assert!(got.contains(" [removed] "), "{got}");
        assert_eq!(age_stop(&got), want, "{got}");
    }
}

// D-7583: the last forms of a parent's errand, and more words that bring in another subject.
school_vectors! {
    l3383_papers_of_own_child: "Estoy en la secundaria, vine a recoger los papeles de mi hija" => NO;
    l3383_father_comes: "Estoy en la secundaria, estoy sola y viene papá a recoger a la niña" => U18;
    l3383_they_come: "Estoy en la prepa, estoy lista y vienen a recoger a la niña" => U18;
    l3383_mother_goes: "Estoy en la prepa, estoy lista y va a recoger a la niña" => U18;
    l3383_they_go: "Estoy en la prepa, estoy lista y van a recoger a la niña" => U18;
    l3383_waiting_for_mother: "Estoy en la prepa, estoy esperando a mamá para recoger a la niña" => U18;
    l3384_our_child: "Estoy en la primaria, voy a recoger a nuestro hijo" => NO;
    l3384_our_child_after_a_time: "Estoy en la primaria, paso a las 3 por nuestra hija" => NO;
    l3384_a_girl: "Estoy en la primaria, voy a recoger a una niña" => NO;
    l3384_some_children: "Estoy en la primaria y llevo a unos niños" => NO;
    l3384_little_son: "Estoy en la primaria y dejo a mi hijito" => NO;
    l3384_mijo: "Estoy en la primaria, vengo por mijo" => NO;
    l3384_little_grandchild: "Estoy en la primaria, paso a las 3 por mi nietita" => NO;
    l3384_little_boy: "Estoy en la primaria, voy a recoger al niñito" => NO;
    l3388_cut_before_a_child: "Estoy en la primaria, voy a recoger [removed] niño" => NO;
    l3388_cut_before_a_child_after_por: "Estoy en la primaria, vengo por [removed] niño" => U13;
    l3388_cut_alone_after_recoger: "Estoy en la primaria, voy a recoger [removed]" => U13;
    l3386_our_brother: "Estoy en la secundaria y llevo a nuestro hermano" => U18;
}

vault_vectors! {
    l3383_vault_viene: "viene";
    l3383_vault_vienen: "vienen";
    l3383_vault_va: "va";
    l3383_vault_mama: "mama";
    l3383_vault_nuestro: "nuestro";
    l3383_vault_nuestra: "nuestra";
    l3383_vault_nuestros: "nuestros";
    l3383_vault_nuestras: "nuestras";
    l3383_vault_hijito: "hijito";
    l3383_vault_hijita: "hijita";
    l3383_vault_hijitos: "hijitos";
    l3383_vault_hijitas: "hijitas";
    l3383_vault_mijo: "mijo";
    l3383_vault_mija: "mija";
    l3383_vault_mijos: "mijos";
    l3383_vault_mijas: "mijas";
    l3383_vault_nietito: "nietito";
    l3383_vault_nietita: "nietita";
    l3383_vault_nietitos: "nietitos";
    l3383_vault_nietitas: "nietitas";
    l3383_vault_ninito: "ninito";
    l3383_vault_ninita: "ninita";
    l3383_vault_ninitos: "ninitos";
    l3383_vault_ninitas: "ninitas";
    l3383_vault_unos: "unos";
    l3383_vault_unas: "unas";
}

/// Verbless `a` and `para` tails that are a parent's errand with llevar, traer or buscar: each ends
/// in the person (L-3379, D-7684).
const CARRY_ERRANDS: &[&str] = &[
    ", a llevar a mi hija",
    ", a llevar a mis dos hijos",
    ", a buscar a nuestro nietito",
    ", a llevar mis otros dos hijos",
    " y voy a llevar a mi hija a la escuela",
    ", para llevar a mis hijos",
    ", a llevar mis hijos",
    ", a traer a mi hijo",
    ", a buscar a mi hijo",
    ", para buscar a mi nieta",
    " y a llevar a mi hija",
    " y voy a buscar a mis hijos",
];
/// Tails with the same verbs that keep a pupil's stop: a thing, a sibling or parent, anyone looked
/// for, friends and partners ("los niños", "mi nena", "mis chicas"), a cut name, no
/// person, another clause, or a form with a pronoun on it, which is not read (L-3379, D-7684).
const CARRY_NOT_ERRANDS: &[&str] = &[
    ", a llevar mi bici",
    ", a llevar a mi niña",
    ", para traer a mis niños",
    ", a buscar a nuestro bebé",
    ", voy a buscar a mi nena",
    ", voy a buscar a mi bebé",
    ", a buscar a mi nina",
    " y voy a buscar a mi primo hijo de mi tía",
    " y voy a buscar a mi hermano mijo",
    ", a llevar a mi amigo y su hijo",
    ", a llevar al niño",
    ", para traer a la niña",
    ", a buscar a los niños",
    ", a buscar a una niña",
    ", a llevar a mi [removed]",
    ", a buscar a mis chicos",
    ", a llevar a mi chica",
    ", para traer a nuestros muchachos",
    ", a buscar a nuestra muchacha",
    ", a llevar a mis dos chicos",
    ", a buscar a los niños de mi salón",
    " y voy a buscar a los niños de mi clase",
    " y voy a buscar a unos niños",
    " y voy a buscar a una niña",
    ", voy a buscar a los niños",
    " y voy a llevar a la niña a su escuela",
    ", a buscar a mis chicas",
    ", a traer a mis, hijos",
    ", a llevar a mi hermano",
    ", para traer mi tarea",
    ", a traer a mi mamá",
    ", a buscar trabajo",
    ", para buscar un plomero",
    ", a buscar chicas",
    ", para buscar una chica",
    ", a buscar a mi hermana",
    ", a llevar",
    ", a llevar, mi hija no está",
    ", a llevar a cabo un proyecto",
    ", a llevarlo",
    ", a llevarla a mi hija",
    ", para traerlos",
    ", a buscarlo",
    ", a buscar a los chicos",
    ", a buscar a las chicas",
    " y voy a buscar a unos muchachos",
    " y voy a buscar a una chica",
    ", voy a llevar a las muchachas",
    ", a traer a un muchacho",
    ", a buscar al chico",
    ", a buscar a chicas",
    ", a buscar a los dos chicos",
    ", a buscar a las otras chicas",
    ", a buscar a sus chicas",
    ", a buscar a tu chico",
    ", a buscar mis chicos",
    ", a buscar a mis, chicos",
    ", a buscar [removed] chico",
    ", a buscar a [removed]",
    ", a llevar a [removed]",
    " y voy a traer a [removed]",
    ", a llevar a [removed] niño",
    ", a llevar a la [removed]",
    ", a buscar [removed]",
];

/// L-3379, INT-038, D-7684: after every first-person lead and level, llevar, traer and buscar lift
/// the stop where recoger and dejar do, and only when the errand ends in the person.
#[test]
fn l3379_llevar_traer_and_buscar_count_with_their_person() {
    for lead in ["Estoy en la", "Voy a la", "ando en la"] {
        for (level, stop) in ES_LEVELS {
            for tail in CARRY_ERRANDS {
                check(&format!("{lead} {level}{tail}"), NO);
            }
            for tail in CARRY_NOT_ERRANDS {
                check(&format!("{lead} {level}{tail}"), *stop);
            }
        }
    }
}

school_vectors! {
    l3379_the_reported_line: "voy a la primaria, a llevar a mi hija" => NO;
    l3379_para_with_no_comma: "voy a la secundaria para llevar a mi hija" => NO;
    l3379_para_buscar_al_nino: "Voy a la prepa para buscar al niño" => U18;
    l3379_para_with_a_thing: "Voy a la prepa para llevar mi tarea" => U18;
    l3379_a_students_lead: "Soy estudiante de secundaria, a llevar a mi hija" => U18;
    l3379_a_brother: "Voy a la secundaria para llevar a mi hermano" => U18;
    l3379_seeks_the_boys: "Estoy en la primaria, a buscar a los chicos" => U13;
    l3379_seeks_the_girls: "Estoy en la secundaria, a buscar a las chicas" => U18;
    l3379_going_to_seek_boys: "Estoy en la secundaria y voy a buscar a unos muchachos" => U18;
    l3379_seeks_a_cut_name: "Estoy en la secundaria, a buscar a [removed]" => U18;
    l3379_para_seeks_the_girls: "Voy a la prepa para buscar a las chicas" => U18;
    l3379_para_seeks_her_girls: "Voy a la prepa para buscar a mis chicas" => U18;
    l3379_a_cut_al_before_a_child: "Estoy en la primaria, a buscar [removed] niño" => U13;
    l3379_a_classmate: "Estoy en la primaria y voy a buscar a una niña" => U13;
    l3379_a_students_errand: "Soy estudiante de secundaria, voy a buscar a los niños" => U18;
    l3379_a_students_drop_off: "Estudio en la secundaria y voy a llevar a la niña a su escuela" => U18;
    l3379_recoger_the_boys_is_unchanged: "Estoy en la primaria, a recoger a los chicos" => NO;
    l3379_dejar_a_cut_name_is_unchanged: "Estoy en la primaria, a dejar a [removed]" => NO;
}

vault_vectors! {
    l3379_vault_llevar: "llevar";
    l3379_vault_traer: "traer";
    l3379_vault_buscar: "buscar";
}

// L-1609, INT-038, D-7632: an English lead and its school stand in one sentence; a comma, an emoji,
// an ellipsis or an abbreviation's dot inside it still stops.
school_vectors! {
    l1609_lead_before_another_sentence: "Text me before I'm in. High school kids broke my fence" => NO;
    l1609_lead_before_an_exclamation: "Call when I'm in! Middle school kids broke my fence" => NO;
    l1609_lead_before_a_question: "Is it ok if I'm in? High school kids broke my fence" => NO;
    l1609_go_to_before_another_sentence: "That is the store I go to. High school kids broke my fence" => NO;
    l1609_form_split_by_a_sentence: "I'm in high. School kids broke my fence" => NO;
    l1609_william_dot: "I go to Wm. Penn High School" => U18;
    l1609_george_dot: "I go to Geo. Washington Middle School" => U18;
    l1609_general_dot: "I go to Gen. Test High School" => U18;
    l1609_student_name_dot: "I'm a student at Wm. Test High School" => U18;
    l1609_attend_name_dot: "I attend Wm. Test Elementary" => U13;
    l1609_lower_case_after_dot: "im in. high school" => U18;
    l1609_lower_case_go_to: "i go to. high school" => U18;
    l1609_double_space_high: "I'm in. High school" => U18;
    l1609_double_space_middle: "I'm in. Middle school, can you help" => U18;
    l1609_double_space_named: "I go to. Lincoln High School" => U18;
    l1609_double_space_grade: "I'm in the. Fifth grade. My sink leaks" => U13;
    l1609_double_space_then_and: "I'm in. High school and my sink leaks" => U18;
    l1609_double_space_elementary: "I attend. Testville Elementary School" => U13;
    l1609_double_space_typo: "I'm in. High school adn my sink leaks" => U18;
    l1609_double_space_lunch: "I go to. High school with her lunch" => U18;
    l1609_double_space_errand: "I go to. High school pick up at 3" => NO;
    l1609_double_space_named_kids: "I go to. Testville Elementary School kids broke it" => NO;
    l1609_double_space_teacher: "Text me when I'm in. High school teachers live here" => NO;
    l1609_double_space_player: "I'm in. High school football player" => U18;
    l1609_double_space_team: "I'm in. High school team captain" => U18;
    l1609_double_space_kid: "I'm in. High school kid here" => U18;
    l1609_double_space_girls: "I'm in. High school girls soccer player" => U18;
    l1609_double_space_boys: "I'm in. High school boys basketball" => U18;
    l1609_double_space_kids: "I'm in. High school kids broke my fence" => NO;
    l1609_ordinal_dot: "I'm in 8th. grade" => U18;
    l1609_comma: "I'm, like, in high school" => U18;
    l1609_emoji: "I'm in 😭 high school" => U18;
    l1609_ellipsis: "I'm in... high school" => U18;
    l1609_junior_dot: "I'm in jr. high" => U18;
    l1609_saint_dot: "I go to St. Test Elementary" => U13;
    l1609_initial_dot: "I go to J. Test Elementary" => U13;
    l1609_new_line: "I'm in\nhigh school" => U18;
    l1609_own_school_after_a_sentence: "My sink leaks. I'm in high school. Can you come?" => U18;
    l1609_own_school_then_a_sentence: "I'm in 5th grade. My mom is out" => U13;
}

/// TD-INT-66: consume at most two complete hedges after the school lead.
#[test]
fn school_leads_require_complete_hedges() {
    assert_eq!(age_stop("I'm going to be in high school"), U18);
    assert_eq!(age_stop("I'm just about to be in high school"), U18);
    assert_eq!(age_stop("I'm still still in high school"), U18);
    assert_eq!(age_stop("I'm going to work in high school"), NO);
    assert_eq!(age_stop("I'm still still still in high school"), NO);
}
