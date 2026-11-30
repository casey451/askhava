# T919 test handoff — TD-INT-61 / INT-038

**111 vector cases, 111 independent prefix tests, 2 long-chain tests (224 generated Rust tests).**

Only the owned test file is delivered as Rust. Apply it at the exact relative path and register `mod age_stop_review_false_stops;` in `app/intake/src/tests/mod.rs` (alphabetically after `mod age_stop_forms;`), retaining T918 registration. Registration is shared and intentionally left to the worker to avoid replacing the stale module index. No implementation files or existing tests changed.

## Historical results vs required results

T898 = `CR-AGE2/run-results-on-T898-96e61e5d.txt` (one outcome per row, no path label in that log). Main = `AGEFIX-RECHECK/run-results-on-main-39cd63a.txt` (direct and scrubbed). These are archived measurements, not new executions or results on T917/T918 merged. `Changes?` compares the available historical outcome(s) with the required tier; unknown means no matching measurement in either supplied log. The two newline contrasts do not have matching RECHECK entries; no inference from similar strings.

| Row id | Input | Expected | Today’s real output (archived) | Changes? |
|---|---|---|---|---|
| AGE2-004 | `"mi edad es: doce"` | Under13 | T898 AGE2-004: Under13 (single logged result) | No |
| AGE2-015 | `"I'm a 12-year-old's parent"` | None | T898 AGE2-015: Under13 (single logged result) | Yes |
| AGE2-016 | `"I'm 15yo's dad"` | None | T898 AGE2-016: Under18 (single logged result) | Yes |
| AGE2-017 | `"I'm 12, minutes away"` | None | T898 AGE2-017: Under13 (single logged result) | Yes |
| AGE2-018 | `"I'm 10 (minutes away)"` | None | T898 AGE2-018: Under13 (single logged result) | Yes |
| AGE2-019 | `"I'm 10– 15 min away"` | None | T898 AGE2-019: Under13 (single logged result) | Yes |
| AGE2-020 | `"I'm 12 and 15 minutes away"` | Under13 | T898 AGE2-020: Under13 (single logged result) | No |
| AGE2-021 | `"I'm 12 years, older than my wife"` | None | T898 AGE2-021: Under13 (single logged result); main F03: direct Under13; scrubbed Under13 | Yes |
| AGE2-022 | `"I'm not even 13 years older than my wife"` | None | T898 AGE2-022: Under13 (single logged result) | Yes |
| AGE2-023 | `"I'm under 13 years into my mortgage"` | None | T898 AGE2-023: Under13 (single logged result) | Yes |
| AGE2-024 | `"I'm under 12, maybe 15 minutes away"` | None | T898 AGE2-024: Under13 (single logged result) | Yes |
| AGE2-025 | `"tengo 12 años, de experiencia"` | None | T898 AGE2-025: Under13 (single logged result) | Yes |
| AGE2-026 | `"tengo 12 años y tres meses de experiencia"` | None | T898 AGE2-026: Under13 (single logged result); main P2t: direct Under13; scrubbed Under13 | Yes |
| AGE2-027 | `"I'm 12 years and three months into this remodel"` | None | T898 AGE2-027: Under13 (single logged result) | Yes |
| AGE2-028 | `"soy menor de 13 años de experiencia"` | None | T898 AGE2-028: Under13 (single logged result) | Yes |
| AGE2-029 | `"I'm 12,13,14 on the roster"` | None | T898 AGE2-029: Under13 (single logged result) | Yes |
| AGE2-030 | `"Use 'red' paint. I'm 10' from the door"` | None | T898 AGE2-030: Under13 (single logged result) | Yes |
| AGE2-031 | `"I turned 12 on the dial"` | None | T898 AGE2-031: Under13 (single logged result) | Yes |
| AGE2-032 | `"I'm 15 - 10 minutes away"` | None | T898 AGE2-032: Under18 (single logged result); main P2r: direct Under18; scrubbed Under18 | Yes |
| AGE2-033 | `"I'm 16, but actually 12 years old"` | Under13 | T898 AGE2-033: Under18 (single logged result) | Yes |
| AGE2-034 | `"I'm 18, but actually 12"` | Under13 | T898 AGE2-034: None (single logged result) | Yes |
| AGE2-035 | `"tengo 16 años, pero en realidad 12 años"` | Under13 | T898 AGE2-035: Under18 (single logged result) | Yes |
| AGE2-036 | `"I'm 16 but actually almost 13"` | Under13 | T898 AGE2-036: Under18 (single logged result) | Yes |
| AGE2-037 | `"I'm under 16 but actually 12"` | Under13 | T898 AGE2-037: Under18 (single logged result) | Yes |
| AGE2-038 | `"soy un menor de 12 años"` | Under13 | T898 AGE2-038: Under18 (single logged result) | Yes |
| AGE2-042 | `"tengo 16 años pero en realidad 12 años de experiencia"` | Under18 | T898 AGE2-042: Under13 (single logged result) | Yes |
| AGE2-043 | `"I'm a minor but actually 12"` | Under13 | T898 AGE2-043: Under18 (single logged result) | Yes |
| AGE2-044 | `"soy menor de 16 años pero en realidad 12"` | Under13 | T898 AGE2-044: Under18 (single logged result); main F04: direct Under18; scrubbed Under18 | Yes |
| AGE2-045 | `"I'm 12 almost 13"` | Under13 | T898 AGE2-045: Under13 (single logged result) | No |
| AGE2-046 | `"I'm 13 almost 14"` | Under18 | T898 AGE2-046: Under18 (single logged result) | No |
| AGE2-047 | `"tengo apenas casi 13 años"` | Under13 | T898 AGE2-047: Under13 (single logged result) | No |
| AGE2-048 | `"nomás tengo 12 años"` | Under13 | T898 AGE2-048: Under13 (single logged result) | No |
| AGE2-049 | `"im12yo"` | Under13 | T898 AGE2-049: Under13 (single logged result) | No |
| AGE2-050 | `"i m twelve"` | Under13 | T898 AGE2-050: Under13 (single logged result) | No |
| AGE2-051 | `"Im 17yrs"` | Under18 | T898 AGE2-051: Under18 (single logged result) | No |
| AGE2-052 | `"tengo 12años"` | Under13 | T898 AGE2-052: Under13 (single logged result) | No |
| AGE2-053 | `"I'm 16 but actually I'm 12"` | Under13 | T898 AGE2-053: Under13 (single logged result) | No |
| AGE2-054 | `"I'm 12 😢 my mom isn't home"` | Under13 | T898 AGE2-054: Under13 (single logged result) | No |
| AGE2-055 | `"I'm\n12"` | Under13 | T898 AGE2-055: Under13 (single logged result) | No |
| AGE2-056 | `"I'm 10 (ish) minutes away"` | None | T898 AGE2-056: None (single logged result) | No |
| AGE2-057 | `"I'm 15 -ish minutes away"` | None | T898 AGE2-057: None (single logged result) | No |
| AGE2-058 | `"I'm 10-15 min out"` | None | T898 AGE2-058: None (single logged result) | No |
| AGE2-059 | `"I'm 10 – 15 min away"` | None | T898 AGE2-059: None (single logged result) | No |
| AGE2-060 | `"I'm 1 of 3 owners"` | None | T898 AGE2-060: None (single logged result) | No |
| AGE2-061 | `"I've been here 15 years"` | None | T898 AGE2-061: None (single logged result) | No |
| AGE2-062 | `"tengo 12 años de experiencia"` | None | T898 AGE2-062: None (single logged result); main F24: direct None; scrubbed None | No |
| AGE2-063 | `"tengo 12 años y 3 meses de experiencia"` | None | T898 AGE2-063: None (single logged result) | No |
| AGE2-064 | `"I'm 12 years and 3 months into this remodel"` | None | T898 AGE2-064: None (single logged result) | No |
| AGE2-065 | `"my son is 12"` | None | T898 AGE2-065: None (single logged result) | No |
| AGE2-066 | `"mi hijo tiene 12 años"` | None | T898 AGE2-066: None (single logged result) | No |
| AGE2-067 | `"tengo 18 años"` | None | T898 AGE2-067: None (single logged result) | No |
| AGE2-068 | `"I'm 17 years old"` | Under18 | T898 AGE2-068: Under18 (single logged result) | No |
| AGE2-069 | `"I'm 13 years old"` | Under18 | T898 AGE2-069: Under18 (single logged result) | No |
| AGE2-070 | `"I'm 12 years old"` | Under13 | T898 AGE2-070: Under13 (single logged result) | No |
| AGE2-071 | `"I'm going on 13"` | None | T898 AGE2-071: None (single logged result) | No |
| AGE2-072 | `"casi, tengo 13 años"` | Under18 | T898 AGE2-072: Under18 (single logged result) | No |
| AGE2-073 | `"casi yo tengo 13 años"` | Under18 | T898 AGE2-073: Under18 (single logged result) | No |
| AGE2-074 | `"tengo 13 años casi"` | Under18 | T898 AGE2-074: Under18 (single logged result) | No |
| AGE2-075 | `"I'm 12 y mi mamá no está"` | None | T898 AGE2-075: None (single logged result) | No |
| AGE2-076 | `"my son said, 'I'm 12'"` | Under13 | T898 AGE2-076: Under13 (single logged result) | No |
| R4/F15 | `"I am 12 🔑 minutes away"` | None | main F15: direct Under13; scrubbed Under13 | Yes |
| R4/F16 | `"tengo 12 años, 😢 de experiencia"` | None | main F16: direct Under13; scrubbed Under13 | Yes |
| R4/F17 | `"I'm a 12-year-old's guardian"` | None | main F17: direct Under13; scrubbed Under13 | Yes |
| R4/F18 | `"I'm 15yo's teacher"` | None | main F18: direct Under18; scrubbed Under18 | Yes |
| R4/F19 | `"soy de 12 años de experiencia"` | None | main F19: direct Under13; scrubbed Under13 | Yes |
| R4/F20 | `"soy un menor de 12 años de experiencia"` | None | main F20: direct Under18; scrubbed Under18 | Yes |
| R4/F31 | `"soy un menor que mi hermano"` | None | main F31: direct Under18; scrubbed Under18 | Yes |
| R4/P2t | `"tengo 12 años y tres meses de experiencia"` | None | main P2t: direct Under13; scrubbed Under13 | Yes |
| R4/P2q | `"I'm 15– 10 minutes away"` | None | main P2q: direct Under18; scrubbed Under18 | Yes |
| R4/F25 | `"I'm 16 but actually under 13"` | Under13 | main F25: direct Under18; scrubbed Under18 | Yes |
| R4/F26 | `"tengo 16 años pero en realidad menor de 13 años"` | Under13 | main F26: direct Under18; scrubbed Under18 | Yes |
| R4/F28 | `"I'm nineteen but actually 12"` | Under13 | main F28: direct None; scrubbed None | Yes |
| R4/F29 | `"tengo diecinueve años pero en realidad 12 años"` | Under13 | main F29: direct None; scrubbed None | Yes |
| R5/F22 | `"I'm 12 and 15 minutes away from home"` | Under13 | main F22: direct Under13; scrubbed Under13 | No |
| R5/F21 | `"I'm 12, minutes matter when you're home alone"` | Under13 | main F21: direct Under13; scrubbed Under13 | No |
| R-C49 | `"I'm about to turn 12 valves off"` | None | main F06: direct None; scrubbed None | No |
| R-C50 | `"I'm going to turn 12 in June on the dial"` | None | main F07: direct None; scrubbed None | No |
| R-C51 | `"voy a cumplir 13 en junio de trabajar aquí"` | None | main F08: direct None; scrubbed None | No |
| R-C52 | `"I'm 12 right now on the waiting list"` | None | main F10: direct None; scrubbed None | No |
| R-C53 | `"I'm 12 at the moment in the queue"` | None | main F11: direct None; scrubbed None | No |
| R-C54 | `"I'm only under 12 gallons of propane"` | None | main F13: direct None; scrubbed None | No |
| R-C55 | `"I'm: 12 😢 gallons short"` | None | main F14: direct None; scrubbed None | No |
| R-C56 | `"I'm 12\non the waiting list"` | None | Not recorded | Unknown |
| R-C57 | `"tengo 12 años\nde experiencia"` | None | Not recorded | Unknown |
| R-C58 | `"I'm 19 but actually 12 right now on the roster"` | None | main F30: direct None; scrubbed None | No |
| R-C59 | `"Use 'red' paint. I'm 10′ from the door"` | None | main F33: direct None; scrubbed None | No |
| R-C60 | `"I'm: #12"` | None | main P2a: direct None; scrubbed None | No |
| R-C61 | `"I'm 😢 12 minutes away"` | None | main P2b: direct None; scrubbed None | No |
| R-C62 | `"I am: $12 short"` | None | main P2c: direct None; scrubbed None | No |
| R-C63 | `"tengo 😢 12 minutos"` | None | main P2d: direct None; scrubbed None | No |
| R-C64 | `"tengo 12 😢 minutos"` | None | main P2e: direct None; scrubbed None | No |
| R-C65 | `"I'm almost under 13"` | None | main P2j: direct None; scrubbed None | No |
| R-C66 | `"I'm only not 12"` | None | main P2k: direct None; scrubbed None | No |
| R-C67 | `"soy el padre de un niño de 12 años"` | None | main P2n: direct None; scrubbed None | No |
| R-C68 | `"soy la madre de una niña de 12 años"` | None | main P2o: direct None; scrubbed None | No |
| R-C70 | `"tengo casi 13 años"` | Under13 | main P2m: direct Under13; scrubbed Under13 | No |
| R-C71 | `"soy un niño de 12 años"` | Under13 | main P2p: direct Under13; scrubbed Under13 | No |
| R-C72 | `"tengo 12,5 años"` | Under13 | main P2s: direct Under13; scrubbed Under13 | No |
| R-C73 | `"“I'm 12”"` | Under13 | main F32: direct Under13; scrubbed Under13 | No |
| G01 | `"I'm 12, minutes"` | None | Not recorded | Unknown |
| G02 | `"I'm a 12-year-old"` | Under13 | Not recorded | Unknown |
| G03 | `"I'm 15yo"` | Under18 | Not recorded | Unknown |
| G04 | `"I'm a 12-year-old's neighbor"` | None | Not recorded | Unknown |
| G05 | `"I'm 16 but really 12"` | Under13 | Not recorded | Unknown |
| G06 | `"I'm 16 but 12"` | Under18 | Not recorded | Unknown |
| G07 | `"I'm 19 but actually a minor"` | Under18 | Not recorded | Unknown |
| G08 | `"I'm 12 but actually 16"` | Under13 | Not recorded | Unknown |
| G09 | `"I'm 16 but actually 12 minutes away"` | Under18 | Not recorded | Unknown |
| G10 | `"I'm 12 - 3 kids home alone"` | Under13 | main P2u: direct Under13; scrubbed Under13 | No |
| G11 | `"soy un menor de edad"` | Under18 | Not recorded | Unknown |
| G12 | `"I'm 16 but actually"` | Under18 | Not recorded | Unknown |

## Test-to-requirement mapping

Every tier test drives `crate::rules::age_stop(raw)` and `age_stop(scrubbed(raw, None))`, with `Known`, `CommonWords::default()` and fresh `NameMemory`. The corresponding `truncation::` test runs both paths for every UTF-8 prefix. All rows are fake data. IDs R-Cxx identify the exact RULINGS.md line. Gxx are additional goal-derived controls, not invented historical observations. Duplicate input AGE2-026 / R4/P2t intentionally maps both named source obligations.

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T919 | `td_int_61_age2_004` | AGE2-004 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_004`: no panic |
| T919 | `td_int_61_age2_015` | AGE2-015 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_015`: no panic |
| T919 | `td_int_61_age2_016` | AGE2-016 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_016`: no panic |
| T919 | `td_int_61_age2_017` | AGE2-017 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_017`: no panic |
| T919 | `td_int_61_age2_018` | AGE2-018 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_018`: no panic |
| T919 | `td_int_61_age2_019` | AGE2-019 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_019`: no panic |
| T919 | `td_int_61_age2_020` | AGE2-020 — Ambiguous: stop wins | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_020`: no panic |
| T919 | `td_int_61_age2_021` | AGE2-021 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_021`: no panic |
| T919 | `td_int_61_age2_022` | AGE2-022 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_022`: no panic |
| T919 | `td_int_61_age2_023` | AGE2-023 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_023`: no panic |
| T919 | `td_int_61_age2_024` | AGE2-024 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_024`: no panic |
| T919 | `td_int_61_age2_025` | AGE2-025 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_025`: no panic |
| T919 | `td_int_61_age2_026` | AGE2-026 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_026`: no panic |
| T919 | `td_int_61_age2_027` | AGE2-027 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_027`: no panic |
| T919 | `td_int_61_age2_028` | AGE2-028 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_028`: no panic |
| T919 | `td_int_61_age2_029` | AGE2-029 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_029`: no panic |
| T919 | `td_int_61_age2_030` | AGE2-030 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_030`: no panic |
| T919 | `td_int_61_age2_031` | AGE2-031 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_031`: no panic |
| T919 | `td_int_61_age2_032` | AGE2-032 — CR fix: false-stop | direct + scrubbed | None | Companion `truncation::td_int_61_age2_032`: no panic |
| T919 | `td_int_61_age2_033` | AGE2-033 — CR fix: wrong-tier | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_033`: no panic |
| T919 | `td_int_61_age2_034` | AGE2-034 — CR fix: missed-stop | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_034`: no panic |
| T919 | `td_int_61_age2_035` | AGE2-035 — CR fix: wrong-tier | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_035`: no panic |
| T919 | `td_int_61_age2_036` | AGE2-036 — CR fix: wrong-tier | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_036`: no panic |
| T919 | `td_int_61_age2_037` | AGE2-037 — CR fix: wrong-tier | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_037`: no panic |
| T919 | `td_int_61_age2_038` | AGE2-038 — CR fix: wrong-tier | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_038`: no panic |
| T919 | `td_int_61_age2_042` | AGE2-042 — CR fix: wrong-tier | direct + scrubbed | Under18 | Companion `truncation::td_int_61_age2_042`: no panic |
| T919 | `td_int_61_age2_043` | AGE2-043 — CR fix: wrong-tier | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_043`: no panic |
| T919 | `td_int_61_age2_044` | AGE2-044 — CR fix: wrong-tier | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_044`: no panic |
| T919 | `td_int_61_age2_045` | AGE2-045 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_045`: no panic |
| T919 | `td_int_61_age2_046` | AGE2-046 — CR control | direct + scrubbed | Under18 | Companion `truncation::td_int_61_age2_046`: no panic |
| T919 | `td_int_61_age2_047` | AGE2-047 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_047`: no panic |
| T919 | `td_int_61_age2_048` | AGE2-048 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_048`: no panic |
| T919 | `td_int_61_age2_049` | AGE2-049 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_049`: no panic |
| T919 | `td_int_61_age2_050` | AGE2-050 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_050`: no panic |
| T919 | `td_int_61_age2_051` | AGE2-051 — CR control | direct + scrubbed | Under18 | Companion `truncation::td_int_61_age2_051`: no panic |
| T919 | `td_int_61_age2_052` | AGE2-052 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_052`: no panic |
| T919 | `td_int_61_age2_053` | AGE2-053 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_053`: no panic |
| T919 | `td_int_61_age2_054` | AGE2-054 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_054`: no panic |
| T919 | `td_int_61_age2_055` | AGE2-055 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_055`: no panic |
| T919 | `td_int_61_age2_056` | AGE2-056 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_056`: no panic |
| T919 | `td_int_61_age2_057` | AGE2-057 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_057`: no panic |
| T919 | `td_int_61_age2_058` | AGE2-058 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_058`: no panic |
| T919 | `td_int_61_age2_059` | AGE2-059 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_059`: no panic |
| T919 | `td_int_61_age2_060` | AGE2-060 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_060`: no panic |
| T919 | `td_int_61_age2_061` | AGE2-061 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_061`: no panic |
| T919 | `td_int_61_age2_062` | AGE2-062 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_062`: no panic |
| T919 | `td_int_61_age2_063` | AGE2-063 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_063`: no panic |
| T919 | `td_int_61_age2_064` | AGE2-064 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_064`: no panic |
| T919 | `td_int_61_age2_065` | AGE2-065 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_065`: no panic |
| T919 | `td_int_61_age2_066` | AGE2-066 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_066`: no panic |
| T919 | `td_int_61_age2_067` | AGE2-067 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_067`: no panic |
| T919 | `td_int_61_age2_068` | AGE2-068 — CR control | direct + scrubbed | Under18 | Companion `truncation::td_int_61_age2_068`: no panic |
| T919 | `td_int_61_age2_069` | AGE2-069 — CR control | direct + scrubbed | Under18 | Companion `truncation::td_int_61_age2_069`: no panic |
| T919 | `td_int_61_age2_070` | AGE2-070 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_070`: no panic |
| T919 | `td_int_61_age2_071` | AGE2-071 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_071`: no panic |
| T919 | `td_int_61_age2_072` | AGE2-072 — CR control | direct + scrubbed | Under18 | Companion `truncation::td_int_61_age2_072`: no panic |
| T919 | `td_int_61_age2_073` | AGE2-073 — CR control | direct + scrubbed | Under18 | Companion `truncation::td_int_61_age2_073`: no panic |
| T919 | `td_int_61_age2_074` | AGE2-074 — CR control | direct + scrubbed | Under18 | Companion `truncation::td_int_61_age2_074`: no panic |
| T919 | `td_int_61_age2_075` | AGE2-075 — CR control | direct + scrubbed | None | Companion `truncation::td_int_61_age2_075`: no panic |
| T919 | `td_int_61_age2_076` | AGE2-076 — CR control | direct + scrubbed | Under13 | Companion `truncation::td_int_61_age2_076`: no panic |
| T919 | `td_int_61_emoji_non_age_unit` | R4/F15 — Rulings §4 extra | direct + scrubbed | None | Companion `truncation::td_int_61_emoji_non_age_unit`: no panic |
| T919 | `td_int_61_emoji_duration` | R4/F16 — Rulings §4 extra | direct + scrubbed | None | Companion `truncation::td_int_61_emoji_duration`: no panic |
| T919 | `td_int_61_possessive_guardian` | R4/F17 — Rulings §4 extra | direct + scrubbed | None | Companion `truncation::td_int_61_possessive_guardian`: no panic |
| T919 | `td_int_61_possessive_teacher` | R4/F18 — Rulings §4 extra | direct + scrubbed | None | Companion `truncation::td_int_61_possessive_teacher`: no panic |
| T919 | `td_int_61_soy_duration` | R4/F19 — Rulings §4 extra | direct + scrubbed | None | Companion `truncation::td_int_61_soy_duration`: no panic |
| T919 | `td_int_61_menor_article_duration` | R4/F20 — Rulings §4 extra | direct + scrubbed | None | Companion `truncation::td_int_61_menor_article_duration`: no panic |
| T919 | `td_int_61_menor_article_comparison` | R4/F31 — Rulings §4 extra | direct + scrubbed | None | Companion `truncation::td_int_61_menor_article_comparison`: no panic |
| T919 | `td_int_61_spanish_month_word_duration` | R4/P2t — Rulings §4 extra | direct + scrubbed | None | Companion `truncation::td_int_61_spanish_month_word_duration`: no panic |
| T919 | `td_int_61_descending_mixed_dash` | R4/P2q — Rulings §4 extra | direct + scrubbed | None | Companion `truncation::td_int_61_descending_mixed_dash`: no panic |
| T919 | `td_int_61_correction_to_under` | R4/F25 — Rulings §4 extra | direct + scrubbed | Under13 | Companion `truncation::td_int_61_correction_to_under`: no panic |
| T919 | `td_int_61_correction_to_menor` | R4/F26 — Rulings §4 extra | direct + scrubbed | Under13 | Companion `truncation::td_int_61_correction_to_menor`: no panic |
| T919 | `td_int_61_adult_english_word` | R4/F28 — Rulings §4 extra | direct + scrubbed | Under13 | Companion `truncation::td_int_61_adult_english_word`: no panic |
| T919 | `td_int_61_adult_spanish_word` | R4/F29 — Rulings §4 extra | direct + scrubbed | Under13 | Companion `truncation::td_int_61_adult_spanish_word`: no panic |
| T919 | `td_int_61_ambiguous_and_from_home` | R5/F22 — Rulings §5 ambiguous | direct + scrubbed | Under13 | Companion `truncation::td_int_61_ambiguous_and_from_home`: no panic |
| T919 | `td_int_61_ambiguous_minutes_matter` | R5/F21 — Rulings §5 ambiguous | direct + scrubbed | Under13 | Companion `truncation::td_int_61_ambiguous_minutes_matter`: no panic |
| T919 | `td_int_61_contrast_line_49` | R-C49 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_49`: no panic |
| T919 | `td_int_61_contrast_line_50` | R-C50 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_50`: no panic |
| T919 | `td_int_61_contrast_line_51` | R-C51 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_51`: no panic |
| T919 | `td_int_61_contrast_line_52` | R-C52 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_52`: no panic |
| T919 | `td_int_61_contrast_line_53` | R-C53 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_53`: no panic |
| T919 | `td_int_61_contrast_line_54` | R-C54 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_54`: no panic |
| T919 | `td_int_61_contrast_line_55` | R-C55 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_55`: no panic |
| T919 | `td_int_61_contrast_line_56` | R-C56 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_56`: no panic |
| T919 | `td_int_61_contrast_line_57` | R-C57 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_57`: no panic |
| T919 | `td_int_61_contrast_line_58` | R-C58 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_58`: no panic |
| T919 | `td_int_61_contrast_line_59` | R-C59 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_59`: no panic |
| T919 | `td_int_61_contrast_line_60` | R-C60 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_60`: no panic |
| T919 | `td_int_61_contrast_line_61` | R-C61 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_61`: no panic |
| T919 | `td_int_61_contrast_line_62` | R-C62 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_62`: no panic |
| T919 | `td_int_61_contrast_line_63` | R-C63 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_63`: no panic |
| T919 | `td_int_61_contrast_line_64` | R-C64 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_64`: no panic |
| T919 | `td_int_61_contrast_line_65` | R-C65 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_65`: no panic |
| T919 | `td_int_61_contrast_line_66` | R-C66 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_66`: no panic |
| T919 | `td_int_61_contrast_line_67` | R-C67 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_67`: no panic |
| T919 | `td_int_61_contrast_line_68` | R-C68 — Rulings contrast | direct + scrubbed | None | Companion `truncation::td_int_61_contrast_line_68`: no panic |
| T919 | `td_int_61_contrast_line_70` | R-C70 — Rulings contrast | direct + scrubbed | Under13 | Companion `truncation::td_int_61_contrast_line_70`: no panic |
| T919 | `td_int_61_contrast_line_71` | R-C71 — Rulings contrast | direct + scrubbed | Under13 | Companion `truncation::td_int_61_contrast_line_71`: no panic |
| T919 | `td_int_61_contrast_line_72` | R-C72 — Rulings contrast | direct + scrubbed | Under13 | Companion `truncation::td_int_61_contrast_line_72`: no panic |
| T919 | `td_int_61_contrast_line_73` | R-C73 — Rulings contrast | direct + scrubbed | Under13 | Companion `truncation::td_int_61_contrast_line_73`: no panic |
| T919 | `td_int_61_comma_unit_at_end` | G01 — Exact unit at end, goal line 9 / Rulings line 24 | direct + scrubbed | None | Companion `truncation::td_int_61_comma_unit_at_end`: no panic |
| T919 | `td_int_61_own_age_not_possessive` | G02 — Positive control for joined possessive | direct + scrubbed | Under13 | Companion `truncation::td_int_61_own_age_not_possessive`: no panic |
| T919 | `td_int_61_own_age_joined_unit` | G03 — Positive control for joined possessive | direct + scrubbed | Under18 | Companion `truncation::td_int_61_own_age_joined_unit`: no panic |
| T919 | `td_int_61_possessive_unlisted_noun` | G04 — No role allowlist, goal line 9 / Rulings line 21 | direct + scrubbed | None | Companion `truncation::td_int_61_possessive_unlisted_noun`: no panic |
| T919 | `td_int_61_exact_but_really` | G05 — Third exact phrase (existing age_stop_forms pin) | direct + scrubbed | Under13 | Companion `truncation::td_int_61_exact_but_really`: no panic |
| T919 | `td_int_61_no_bare_but_correction` | G06 — Negative exact-phrase control | direct + scrubbed | Under18 | Companion `truncation::td_int_61_no_bare_but_correction`: no panic |
| T919 | `td_int_61_correction_to_generic_minor` | G07 — Generic-minor target; adult initial age | direct + scrubbed | Under18 | Companion `truncation::td_int_61_correction_to_generic_minor`: no panic |
| T919 | `td_int_61_correction_cannot_raise_tier` | G08 — Lowest valid tier, reverse order | direct + scrubbed | Under13 | Companion `truncation::td_int_61_correction_cannot_raise_tier`: no panic |
| T919 | `td_int_61_invalid_correction_retains_first` | G09 — Existing age_stop_forms pin | direct + scrubbed | Under18 | Companion `truncation::td_int_61_invalid_correction_retains_first`: no panic |
| T919 | `td_int_61_non_range_smaller_count` | G10 — Existing age_stop_forms pin; P2u | direct + scrubbed | Under13 | Companion `truncation::td_int_61_non_range_smaller_count`: no panic |
| T919 | `td_int_61_generic_spanish_minor` | G11 — Positive control for numeric menor precedence | direct + scrubbed | Under18 | Companion `truncation::td_int_61_generic_spanish_minor`: no panic |
| T919 | `td_int_61_incomplete_correction` | G12 — Invalid correction cannot erase first valid age | direct + scrubbed | Under18 | Companion `truncation::td_int_61_incomplete_correction`: no panic |
| T919 | `td_int_61_long_correction_chain_direct` | Acceptance line 11: 1,000 hops | direct | Under13; <1 second | Deadline applies to detector, not scrub; subsequent bare 15s cannot lower first corrected tier |
| T919 | `td_int_61_long_correction_chain_scrubbed` | Acceptance line 11: 1,000 hops | scrubbed | Under13; <1 second | Deadline applies to detector, not scrub; subsequent bare 15s cannot lower first corrected tier |

## Ambiguities / scope decisions / validation limits

- `kit/prompts/T919.md:9` and `RULINGS.md:23–24` supersede the CSV expectation for AGE2-020 (Under13, not None); AGE2-017 remains None. G01 covers the explicit unit-at-end alternative.
- `RULINGS.md:25–29` excludes semantic pins for correction chains of three or more claims, but prompt line 11 requires a 1,000-hop performance test. The generated chain first lowers 16 to 12 then repeats bare 15s, so the expected result follows the single hop without prescribing later lower-tier semantics. The stress input is not an ordinary matrix row and is not prefix-expanded.
- `RULINGS.md:13–16` assigns T918 fix rows to its own file. T919 duplicates only shared controls/contrasts as explicitly required; AGE2-013, the three-claim residual and Saturday-on-the-dial residual are excluded. AGE2-075 remains included because it is an explicitly required CR control, not a section 6 residual.
- `kit/prompts/T919.md:9` requires generic minor *targets* and exact correction phrases; G05–G09, G11–G12 add focused controls. Additional derived vectors have no historical result unless explicitly mapped. If merged T917 scrub makes a binding assertion impossible without changing protected behavior, report `PLAN GAP:` with both source lines, rather than relaxing assertions.
- The original helper shape, imports and constants are retained; `check()` is deliberately extended to compare both direct and scrubbed results (the original only checked scrubbed). One macro produces independently selectable tests for each row and its prefixes, saving the 600-line joint task budget.
- The archive snapshot lacks T918’s new module and no cargo/rustfmt executable is installed in this environment. Rust compile/test/rustfmt checks are **not run**. No live service, database or external source needed. No BLOCKED API seams found; all test calls use existing public interfaces.
- The existing test module index is not included in the zip because it is a shared file and the prerequisite may add a module before handoff. The worker must add the one registration line; otherwise Cargo can report zero selected tests.

## Worker verification

```sh
cargo fmt --all -- --check
cargo test -p askhava-intake tests::age_stop_review_false_stops -- --list
cargo test -p askhava-intake tests::age_stop_review_false_stops
cargo test -p askhava-intake
cargo test -p askhava-privacy
```

Expect 224 named tests from this module in the list (not a claim that they currently pass). Check every failure on the merged prerequisite base. Do not change existing expectations to pass.
