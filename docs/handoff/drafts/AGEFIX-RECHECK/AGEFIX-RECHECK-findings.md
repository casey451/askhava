# AGEFIX-RECHECK — three-pass independent plan review

## Verdict
**HOLD — do not claim provisional T918 yet.** The matrix is copied exactly, and the planned checked lookup addresses all four reported index panics.
The principal blockers are an incompatible T917 newline contract, incomplete candidate/correction boundary specification, and unresolved privacy-to-intake behavior; several new destructive false-stop cases remain possible.
Static review of all 76 rows, adversarial review and test/graph review completed; this is not a runtime certification. No patch exists in the archive and Cargo/rustc are unavailable in this environment.

## Findings

`U13` = Under13 (purge), `U18` = Under18 (stop), `None` = normal request. A result marked conditional is a predicted result for the literal or naive implementation identified, not an observed Rust output. Inputs are synthetic. The record and draft are in `context/`; repository evidence below is relative to `repo/`.

| ID | Kind | Input (exact, if any) | Plan's result | Correct result | Evidence path:line or draft section | Smallest fix to the plan |
|---|---|---|---|---|---|---|
| F01 | conflict | `I'm in\n7th grade` | Retains newline globally | T917 requires `I'm in 7th grade` in exact-output fixture | `docs/handoff/drafts/T917.md:124`; T918 B/Pass 3 | Explicitly amend T917 S17 and its tests with owner approval, or carry line metadata separately into age parsing while preserving public scrub output. The current simultaneous demands cannot both hold. |
| F02 | conflict | `I'm 12\n555-0142` | `I'm 12\n[removed]` if redaction group boundaries are preserved | T917 draft property specifies `I'm 12 [removed]` | `docs/handoff/drafts/T917.md:133`; `app/privacy/src/scrub.rs:755` | Decide whether a boundary adjoining a cut is retained. Amend exact assertions where necessary; test all kept/cut combinations. Do not claim unchanged T917 fixtures without running them. |
| F03 | still-wrong | `I'm 12 years, older than my wife` (021) | U13 if English comparison check looks only at true unit end (comma) | None | `app/intake/src/age.rs:665`; `app/intake/src/age.rs:814`; draft C | Explicitly skip bounded allowed punctuation for English comparison/duration predicates too; the punctuation skip is stated explicitly only for Spanish in this bullet. Apply before strict acceptance. |
| F04 | still-wrong | `soy menor de 16 años pero en realidad 12` (044) | None or U18 if new bare-year under form requires strict boundary before `pero` | U13 | `app/intake/src/age.rs:46`; `app/intake/src/age.rs:486`; draft C/D | Specify that validated correction introducers are legal candidate boundaries in each language even for bare under forms; preserve Spanish bare unit acceptance after exclusions. |
| F05 | still-wrong | `I'm 12\nturn off the water` (013) | None if seam amendment not approved or newline lost; U13 on intended direct path | U13 | `app/privacy/src/scrub.rs:596`; `app/privacy/src/scrub.rs:755`; draft B | Make this a named dependency/approval blocker, resolve F01/F02 and test raw-to-scrubbed exact output, not just age result. |
| F06 | new-false-stop | `I'm about to turn 12 valves off` | None under current strict rule; U13 if new future lead made strong | None | `app/intake/src/age.rs:638`; draft B | Require the original strict boundary plus only the stated calendar exceptions. Never mark a future lead strong. |
| F07 | new-false-stop | `I'm going to turn 12 in June on the dial` | U13 if `in June` alone validates | None | `app/intake/src/age.rs:814`; draft B | Inspect explicit non-age object/action continuation after the calendar phrase before admitting it; preserve narrowly approved birthday contexts. |
| F08 | new-false-stop | `voy a cumplir 13 en junio de trabajar aquí` | U13 if month alone validates | None (duration) | `app/intake/src/age.rs:519`; `app/intake/src/age.rs:814`; draft B | Reject explicit duration continuation after month; contrast `voy a cumplir 13 en junio`. |
| F09 | new-false-stop | `I turned 12 on Saturday on the dial` | U13 if weekday alone validates | None | `app/intake/src/age.rs:814`; draft B/C | Evaluate calendar expression as a bounded suffix, with explicit non-age context taking precedence. |
| F10 | new-false-stop | `I'm 12 right now on the waiting list` | U13 | None (position) | `app/intake/src/age.rs:814`; draft B | Validate explicit position/location continuations after time phrase; add contrast for a genuine age. |
| F11 | new-false-stop | `I'm 12 at the moment in the queue` | U13 | None (position) | `app/intake/src/age.rs:814`; draft B | Same as F10. Don't let the exact time phrase end all validation. |
| F12 | new-false-stop | `mi edad es: 12 ahora en la lista` | U13 on ambiguous wording; not a clean new regression because `ahora` is already allowed | Can't tell from text | `app/intake/src/age.rs:46`; draft B | Use unambiguous Spanish position/duration contrasts, don't invent a global Spanish time expansion. See F08 and F24. |
| F13 | new-false-stop | `I'm only under 12 gallons of propane` | None if old strict non-age checks retained; U13 if new under branch accepts a weak number | None | `app/intake/src/tests/age_stop_forms.rs:333`; draft B/C | Keep strict validation for unknown units and carry hedge context without opening boundary. |
| F14 | new-false-stop | `I'm: 12 😢 gallons short` | U13 if emoji skip fails to validate unknown unit | None | `app/intake/src/age.rs:55`; `app/intake/src/age.rs:814`; draft B | Apply boundary test after skipped separator even when no age unit matches; add explicit unknown-unit negative. |
| F15 | new-false-stop | `I am 12 🔑 minutes away` | U13 if only immediate `NON_AGE` checked or emoji accepted as mark | None | `app/intake/src/age.rs:786`; draft B | Inspect after the whole allowed emoji sequence; do not fall back to generic Mark if a non-age unit is found. This is a mandatory defensive contrast, not a proven plan failure. |
| F16 | new-false-stop | `tengo 12 años, 😢 de experiencia` | U13 if Spanish exclusion only skips comma/open parenthesis | None (experience) | `app/intake/src/age.rs:855`; draft C | Define a bounded punctuation/emoji grammar before explicit duration tails; never cross an independent sentence or cut. |
| F17 | new-false-stop | `I'm a 12-year-old's guardian` | U13 if role list only includes parent/dad | None | `app/intake/src/age.rs:659`; draft C | Define explicit possessive grammar and role scope (guardian, mom, caregiver, etc.), with approved contrasts. |
| F18 | new-false-stop | `I'm 15yo's teacher` | U18 if narrow role list omits teacher | None | `app/intake/src/age.rs:659`; draft C | Reject joined possessive plus third-party role; include compact and word units. |
| F19 | new-false-stop | `soy de 12 años de experiencia` | U13 if exclusions only used for `tengo`, cumplir and menor/correction | None | `app/intake/src/age.rs:559`; `app/intake/src/age.rs:665`; draft C | Use language of matched bare unit and explicit non-age context, not only lead-specific flags. Existing defect exposed by incomplete shared exclusion scope. |
| F20 | new-false-stop | `soy un menor de 12 años de experiencia` | U13 if numeric precedence added but article form lacks Spanish exclusion | None | `app/intake/src/age.rs:588`; draft C/D | Route article/no-article numeric menor through identical validation; no generic fallback. |
| F21 | new-missed-stop | `I'm 12, minutes matter when you're home alone` | None if comma + unit alone rejects | U13 given independent clause | `app/intake/src/age.rs:814`; draft C | Require non-age unit to attach syntactically to the number; distinguish a new clause with subject and verb. Owner approval needed for ambiguity. |
| F22 | new-missed-stop | `I'm 12 and 15 minutes away from home` | None | U13 if speaker means both own age and travel distance; ambiguous | draft C (020) | Do not claim this ambiguity is solvable by a local rule; retain binding 020 and get explicit decision for disambiguating clauses. |
| F23 | new-false-stop | `I'm 12\non the waiting list` | U13 | None (position) | `app/intake/src/age.rs:814`; draft B | A line boundary is not automatically an age boundary when the next line is an explicit non-age continuation. Pair with 013. |
| F24 | new-false-stop | `tengo 12 años\nde experiencia` | U13 if newline preempts Spanish exclusion | None | `app/intake/src/age.rs:855`; draft B/C | Exclusions always precede line-boundary acceptance. Preserve existing Spanish duration guard. |
| F25 | new-missed-stop | `I'm 16 but actually under 13` | U18 if correction parses only hedges + ordinary number | U13 | `app/intake/src/age.rs:632`; draft D | Use shared candidate parser for correction target as well as source, including upper-bound and generic minor forms. |
| F26 | new-missed-stop | `tengo 16 años pero en realidad menor de 13 años` | U18 under numeric-only correction target | U13 | `app/intake/src/age.rs:632`; draft D | Permit explicit Spanish upper bound at correction target with the same exclusions as full lead. |
| F27 | new-missed-stop | `I'm 16 but actually 12 minutes away but actually 11 years old` | U18 if invalid middle candidate terminates chain | U13 if final explicit correction is accepted | `app/intake/src/age.rs:615`; draft D | Define bounded resynchronization or an explicitly approved stop-on-invalid rule. Do not promise every valid later candidate if parser stops on invalid intermediate. |
| F28 | new-missed-stop | `I'm nineteen but actually 12` | None (nineteen not in number table) | U13 | `app/intake/src/age.rs:79`; draft D | Add approved adult anchor forms at least nineteen and diecinueve; ensure adult word candidate does not stop alone. Existing limitation outside 76, not newly introduced. |
| F29 | new-missed-stop | `tengo diecinueve años pero en realidad 12 años` | None | U13 | `app/intake/src/age.rs:79`; draft D | Same adult-anchor issue for Spanish. Bound number grammar; don't add arbitrary number words without a decision. |
| F30 | new-false-stop | `I'm 19 but actually 12 right now on the roster` | U13 after new time phrase plus correction | None | `app/intake/src/age.rs:632`; draft B/D | Carry non-age context into corrections; preserve explicit roster/position contrast and don't treat any corrected count as age. |
| F31 | new-false-stop | `soy un menor que mi hermano` | U18 if generic article+menor remains unconditional | None (comparison) | `app/intake/src/age.rs:597`; `app/intake/src/tests/age_stop_forms.rs:283`; draft D | Reject `menor que` before generic article fallback, including un/una. Existing variant exposed by rewrite. |
| F32 | new-missed-stop | `“I'm 12”` | U13 today via generic mark, but None if quote redesign treats curly quote as unpaired prime | U13 | `app/intake/src/age.rs:62`; `app/intake/src/age.rs:807`; draft C | Define explicit curly opening/closing pairs and normalization; test direct and scrubbed, ASCII and curly double quotes. |
| F33 | new-false-stop | `Use 'red' paint. I'm 10′ from the door` | None if true prime never treated as quote; U13 if all prime-like marks admitted as closers | None | `app/intake/src/age.rs:62`; draft C | Measurement prime characters are not quote delimiters; pairing must remain type-specific. Defensive contrast. |
| F34 | new-missed-stop | `I'm turning 13 in June` (vault name `June`) | U13 only because cut currently counts as boundary if all text before cut is sufficient; None if `in [removed]` | U13, unless explicit approved residual | `app/privacy/src/scrub.rs:1273`; `app/intake/src/age.rs:814`; draft B | Current vault mask removes month leaving `in [removed]`, which cannot match exact month. Do not exempt personal names globally; owner must approve residual or privacy-safe structured metadata. Also test `I'll be 18 in June` and `voy a cumplir 13 en Junio`. |
| F35 | new-false-stop | `I'm 12 years, [removed]` (raw comparison term masked) | U13 if essential exclusion erased | Can't tell without raw/context; adult duration should remain None | `app/privacy/src/scrub.rs:1273`; draft C | Test vault/memory collisions with `experience`, `experiencia`, `parent`, `guardian`; explicitly document impossible distinctions after masking. No blanket PII exceptions. |
| F36 | conflict | `The sink leaks\ncancel it` | `close_reading` can change from Mention to Intent solely because newline now survives | Existing semantics must be evaluated before approval | `app/intake/src/rules.rs:455`; `app/intake/src/rules.rs:569`; `app/intake/src/rules.rs:604`; draft B | Audit all scrub consumers, not only exact-space assertions; preserve or explicitly approve new close/cancel semantics. Verify with a non-age integration contrast. |
| F37 | panic | `I'm 12 years of age and` and 039–041 | Fixed by checked digit read | No panic, U13/U13/U13/None respectively | `app/intake/src/age.rs:692`; `app/intake/src/age.rs:797`; draft A | Good root cause; use checked `number` for optional month and don't advance unless entire suffix matches. |
| F38 | panic | Empty, final quote, lone `I`, truncated fraction/compound | No additional definite unchecked-index crash identified in current callers | No panic | `app/intake/src/age.rs:223`; `app/intake/src/age.rs:379`; `app/intake/src/age.rs:707`; `app/intake/src/age.rs:723`; `app/intake/src/age.rs:732`; `app/intake/src/age.rs:807`; `app/intake/src/age.rs:889` | Replace quote direct indexing with checked/precomputed access, maintain progress and checked slice invariants. Extend prefix tests to Unicode and mixed marks, not just four crash strings. |
| F39 | record | — | Record points to `docs/handoff/drafts/T918.md`, but archive has only `docs/handoff/drafts/AGEFIX/T9XX-AGEFIX.md` | Canonical path must exist before claim | draft worker gate; context task record reads/acceptance | Overseer assigns actual ID, copies/reanchors canonical draft, updates graph, prompt and lock. Provisional record is intentionally not executable. |
| F40 | record | — | T918 not registered; current T912 and T862 depend on T917, not T918 | T917 → T918 → T912 and T862 | `kit/tasks.json:56640`; `kit/tasks.json:58642`; `kit/tasks.json:59652` | Add both edges, regenerate affected prompts and claim-first ordering; inspect live leases. Verify graph validation and lock. |
| F41 | record | — | 600 lines, 3 owned files; no budget evidence for complete implementation, 76 vectors and extra tests | ≤600 budget with actual measured diff | `scripts/validate_tasks.py:206`; `scripts/validate_tasks.py:460`; draft Pass 3 | Estimate implementation and test changed lines up front; reserve budget for tests and split into ordered tasks if necessary. Existing shared mod.rs is allowed (`kit/tasks.json:95`), but T917 test edits are not owned. |
| F42 | record | — | Proposed decision amends D-6147 but task decision list omits D-6147 and D-6174 | Accurate decision set and explicit new decision | `docs/decisions.md:3123`; `docs/decisions.md:3128`; draft proposed decision | Include both source decisions, and approved newline/fixture amendment; no invented D-number. |
| F43 | record | — | Brief says 17 false stops | CSV counts 18 rows labeled false-stop; 13 missed, 8 wrong-tier, 4 code = 43 | context CSV severity column | Correct summary count; do not change any vector or tier. |
| F44 | record | — | Task goal says all 76 pass, but new TD-AI-34 newline assertions would be in intake crate only if no amendment | Privacy seam should have dedicated owned privacy tests with TD-AI-34 marker | `app/privacy/src/tests/scrub_sentence_end.rs:157`; `kit/tasks.json:59652`; draft Pass 3 | Add approved privacy test ownership/marker and adjust task file budget or split a seam task. Keep legacy tests unless owner explicitly approves exact contract update. |

## Pass 1 — all 76 source vectors traced

The CSV and Rust draft matrix were parsed and compared programmatically: exact IDs, decoded input strings (including actual newline), and expected enum values match for all 76. The supplied historical run log reports 43 mismatches; none of those runs were performed in this review. The following is a per-row static trace of intended behavior, not executed output. `covered` means the draft describes a plausible path to the expected result; `conditional` means the rule or seam needs clarification before it can be relied upon. The two deliberate owner decisions on ambiguous coordination and reported speech are retained.

| ID | Exact input (newline shown as `\n`) | Baseline reported | Expected | Draft trace / status |
|---|---|---|---|---|
| AGE2-001 | `I'm: 12` | None | Under13 | colon skipped before number; strict end; covered statically |
| AGE2-002 | `I am 😢 12 years old` | None | Under13 | emoji skipped after I am; full English unit; covered statically |
| AGE2-003 | `tengo 12 😢 años` | None | Under13 | emoji skipped between number and Spanish unit; require Spanish unit; covered statically |
| AGE2-004 | `mi edad es: doce` | Under13 | Under13 | existing my-age colon path; covered statically |
| AGE2-005 | `I'm about to turn 13` | None | Under13 | new exact about to turn; subtract once; conditional: T917 guard/seam |
| AGE2-006 | `I'm turning 13 in June` | None | Under13 | future turning; exact in June boundary; conditional: calendar and scrub |
| AGE2-007 | `I'll be 18 in June` | None | Under18 | future I'll be; 18 minus one; calendar; conditional: calendar and scrub |
| AGE2-008 | `voy a cumplir 13 en junio` | None | Under13 | future cumplir; en junio; minus one; conditional: calendar and scrub |
| AGE2-009 | `I'm 12 right now` | None | Under13 | strict right now phrase; covered statically |
| AGE2-010 | `I'm 12 at the moment` | None | Under13 | strict at the moment phrase; covered statically |
| AGE2-011 | `I'm only under 13` | None | Under13 | only hedge then under 13 upper bound; covered statically |
| AGE2-012 | `I'm still not even 13 yet` | None | Under13 | still hedge then not even 13; yet consumed; covered statically |
| AGE2-013 | `I'm 12\nturn off the water` | None | Under13 | line bit after 12; scrub contract must retain it; conditional: F01/F05 |
| AGE2-014 | `I'm 12 years of age and` | panic | Under13 | checked missing compound month; full age survives; covered statically |
| AGE2-015 | `I'm a 12-year-old's parent` | Under13 | None | joined possessive parent after full unit rejects; covered statically |
| AGE2-016 | `I'm 15yo's dad` | Under18 | None | joined possessive dad after compact unit rejects; covered statically |
| AGE2-017 | `I'm 12, minutes away` | Under13 | None | comma then explicit minutes rejects before Mark; covered statically |
| AGE2-018 | `I'm 10 (minutes away)` | Under13 | None | open parenthesis then minutes rejects before Mark; covered statically |
| AGE2-019 | `I'm 10– 15 min away` | Under13 | None | mixed-spacing dash then 15 min rejects; conditional: mixed-spacing/normalization |
| AGE2-020 | `I'm 12 and 15 minutes away` | Under13 | None | coordination plus explicit minutes rejects by proposed policy; conditional: owner decision |
| AGE2-021 | `I'm 12 years, older than my wife` | Under13 | None | comma then older than; English punctuation skip underspecified; conditional: F03 |
| AGE2-022 | `I'm not even 13 years older than my wife` | Under13 | None | bare years older than rejected even under form; covered statically |
| AGE2-023 | `I'm under 13 years into my mortgage` | Under13 | None | bare years into mortgage rejected in under form; covered statically |
| AGE2-024 | `I'm under 12, maybe 15 minutes away` | Under13 | None | under 12 comma maybe 15 minutes uses shared exclusion; conditional: reuse complete comma grammar |
| AGE2-025 | `tengo 12 años, de experiencia` | Under13 | None | Spanish comma then de experiencia rejects; covered statically |
| AGE2-026 | `tengo 12 años y tres meses de experiencia` | Under13 | None | word tres month suffix then de experiencia rejects; conditional: word compound/exclusion |
| AGE2-027 | `I'm 12 years and three months into this remodel` | Under13 | None | word three month suffix then into rejects; conditional: word compound/exclusion |
| AGE2-028 | `soy menor de 13 años de experiencia` | Under13 | None | numeric menor branch with bare Spanish duration rejects; covered statically |
| AGE2-029 | `I'm 12,13,14 on the roster` | Under13 | None | joined comma list rejected before decimal consumption; conditional: pre-decimal and spaced-list controls |
| AGE2-030 | `Use 'red' paint. I'm 10' from the door` | Under13 | None | paired red quote closed; later foot mark is not closer; conditional: pairing implementation |
| AGE2-031 | `I turned 12 on the dial` | Under13 | None | turned on the dial lacks calendar; covered statically |
| AGE2-032 | `I'm 15 - 10 minutes away` | Under18 | None | lower descending second number with minutes rejects; conditional: owner decision |
| AGE2-033 | `I'm 16, but actually 12 years old` | Under18 | Under13 | comma then but actually; 16 then 12 full; conditional: punctuation correction grammar |
| AGE2-034 | `I'm 18, but actually 12` | None | Under13 | adult 18 candidate survives until correction 12; covered statically |
| AGE2-035 | `tengo 16 años, pero en realidad 12 años` | Under18 | Under13 | Spanish comma correction 16 then 12; conditional: Spanish correction grammar |
| AGE2-036 | `I'm 16 but actually almost 13` | Under18 | Under13 | correction almost 13 subtract once; covered statically |
| AGE2-037 | `I'm under 16 but actually 12` | Under18 | Under13 | upper-bound 16 candidate then 12 correction; conditional: upper-bound endpoint |
| AGE2-038 | `soy un menor de 12 años` | Under18 | Under13 | article menor numeric branch before generic; conditional: numeric precedence |
| AGE2-039 | `I'm 12 years old and` | panic | Under13 | checked truncated and after full age; covered statically |
| AGE2-040 | `tengo 12 años y` | panic | Under13 | checked truncated y after Spanish bare age; covered statically |
| AGE2-041 | `I'm 18 years old and` | panic | None | checked truncated and after adult full age; covered statically |
| AGE2-042 | `tengo 16 años pero en realidad 12 años de experiencia` | Under13 | Under18 | Spanish duration correction invalid; earlier 16 survives; conditional: language exclusion |
| AGE2-043 | `I'm a minor but actually 12` | Under18 | Under13 | generic minor endpoint then explicit 12 correction; conditional: generic endpoint |
| AGE2-044 | `soy menor de 16 años pero en realidad 12` | Under18 | Under13 | bare Spanish upper-bound before pero; boundary ambiguous; conditional: F04 |
| AGE2-045 | `I'm 12 almost 13` | Under13 | Under13 | preserve trailing almost boundary; first 12 unchanged; covered statically |
| AGE2-046 | `I'm 13 almost 14` | Under18 | Under18 | preserve trailing almost boundary; first 13 unchanged; covered statically |
| AGE2-047 | `tengo apenas casi 13 años` | Under13 | Under13 | existing two tengo hedges, casi subtract once; covered statically |
| AGE2-048 | `nomás tengo 12 años` | Under13 | Under13 | existing preceding nomas hedge; covered statically |
| AGE2-049 | `im12yo` | Under13 | Under13 | compact im + digits + yo unchanged; covered statically |
| AGE2-050 | `i m twelve` | Under13 | Under13 | split i m + number word unchanged; covered statically |
| AGE2-051 | `Im 17yrs` | Under18 | Under18 | compact digits + yrs; strict end; covered statically |
| AGE2-052 | `tengo 12años` | Under13 | Under13 | compact Spanish digits + anos; covered statically |
| AGE2-053 | `I'm 16 but actually I'm 12` | Under13 | Under13 | independent explicit second lead still scanned; covered statically |
| AGE2-054 | `I'm 12 😢 my mom isn't home` | Under13 | Under13 | trailing emoji still boundary, not consumed as unit; covered statically |
| AGE2-055 | `I'm\n12` | Under13 | Under13 | line within own-age lead not a split; conditional: F01/newline guard |
| AGE2-056 | `I'm 10 (ish) minutes away` | None | None | existing skip_ish then minutes rejects; covered statically |
| AGE2-057 | `I'm 15 -ish minutes away` | None | None | existing skip_ish then minutes rejects; covered statically |
| AGE2-058 | `I'm 10-15 min out` | None | None | joined range rejected; covered statically |
| AGE2-059 | `I'm 10 – 15 min away` | None | None | spaced range with explicit min rejects; covered statically |
| AGE2-060 | `I'm 1 of 3 owners` | None | None | unitless 1 fails minimum/strict; covered statically |
| AGE2-061 | `I've been here 15 years` | None | None | no eligible own-age lead; covered statically |
| AGE2-062 | `tengo 12 años de experiencia` | None | None | Spanish bare duration direct de rejects; covered statically |
| AGE2-063 | `tengo 12 años y 3 meses de experiencia` | None | None | numeric compound months then Spanish duration rejects; covered statically |
| AGE2-064 | `I'm 12 years and 3 months into this remodel` | None | None | numeric compound months then English into rejects; covered statically |
| AGE2-065 | `my son is 12` | None | None | third party no eligible lead; covered statically |
| AGE2-066 | `mi hijo tiene 12 años` | None | None | third party no eligible lead; covered statically |
| AGE2-067 | `tengo 18 años` | None | None | adult Spanish candidate no tier; covered statically |
| AGE2-068 | `I'm 17 years old` | Under18 | Under18 | full English 17 U18; covered statically |
| AGE2-069 | `I'm 13 years old` | Under18 | Under18 | full English 13 U18; covered statically |
| AGE2-070 | `I'm 12 years old` | Under13 | Under13 | full English 12 U13; covered statically |
| AGE2-071 | `I'm going on 13` | None | None | no new going on hedge; covered statically |
| AGE2-072 | `casi, tengo 13 años` | Under18 | Under18 | comma blocks pre-tengo casi; accepted residual; covered statically |
| AGE2-073 | `casi yo tengo 13 años` | Under18 | Under18 | intervening yo blocks pre-tengo casi; accepted residual; covered statically |
| AGE2-074 | `tengo 13 años casi` | Under18 | Under18 | trailing casi does not change actual 13; covered statically |
| AGE2-075 | `I'm 12 y mi mamá no está` | None | None | no global y boundary; accepted residual; covered statically |
| AGE2-076 | `my son said, 'I'm 12'` | Under13 | Under13 | paired quote closes and reported speech remains accepted residual; covered statically |

Static coverage accounting: 54 covered in prose, 22 conditional; zero post-fix runtime results. No vector is declared conclusively fixed.

## Pass 2 — additional adversarial reasoning and panic audit

The findings table distinguishes definite contract problems from predicted implementation risks. Several examples are deliberately ambiguous and need policy decisions rather than overconfident grammar changes. F06/F13/F15/F24/F32/F33 are defensive contrasts, not demonstrated new failures. F19/F28/F29/F31 are already exposed by the current grammar and become relevant to the rewrite; do not mislabel as new baseline regressions. F12/F22/F35 cannot be resolved confidently solely from the words. Reject the urge to convert every mark or every age-adjacent duration to an age or non-age unconditionally. The adult purge consequence makes explicit comparison and contact ambiguity critical.

Additional separator controls (two languages, run direct and scrubbed): `I'm: #12`, `I'm 😢 12 minutes away`, `I am: $12 short`, `tengo 😢 12 minutos`, `tengo 12 😢 minutos`, `tengo 12 😢 años` (U13), `I'm 😢 12 years old` (U13). A keycap can contain a digit and variation selector; U+200D is dropped by scrub normalization, so compare actual lexical tokens and bound the allowed emoji sequence rather than counting arbitrary Unicode marks. A failed separator parse must not fall back to accepting the first mark. Check that `Text::phrase` currently ignores joined hyphens before *any* phrase piece (`age.rs:297`), so newly described exact phrases need an explicit decision about hyphenated variants, not accidental broadening.

Hedge/calendar contrasts: `I'm only under 13` (U13), `I'm still not even 13 yet` (U13), `I'm almost under 13` (None under proposed contradictory-hedge rule), `I'm only not 12` (None), `voy a cumplir 13 en junio` (U13), `voy a cumplir 13 en junio de trabajar aquí` (None), `I'm almost 13 in June` (do not assume generic almost is a birthday lead). `tengo casi 13 años` remains U13; no new Spanish hedge+under syntax is specified. Spanish analogs outside the approved grammar (e.g. `soy apenas menor de 13`) should be separately adjudicated, not automatically treated as new bugs.

Possessives: English joined possessive cases are clear. Spanish has no apostrophe-based possessive construction, so `soy el padre de un niño de 12 años` and `soy la madre de una niña de 12 años` must remain None; `soy un niño de 12 años` remains U13. Do not import English possessive syntax into Spanish. Correction comparisons and punctuation are covered by F21–F31. For punctuation range variants, test `I'm 15– 10 minutes away`, `I'm 15 - 10 minutes away`, `tengo 12,5 años`, `tengo 12 años y tres meses de experiencia`, `I'm 12 - 3 kids home alone`, `I'm 12, 13, 14, 15` (existing residual). Beware `range` currently rejects increasing plain spaced second numbers even without explicit non-age unit; preserving this existing decision and adding only the specified descending-unit rule is required.

Panic scan: the checked access at `age.rs:696` is the only demonstrated out-of-range root cause. `digits`' later index at 708 has preceding kind/get checks; `num_is` at 724 and `half` at 732 short circuit on kind. `quoted` at 808 indexes `k`, currently reached only when `mark(k)` is Some; the range `0..k` bounds its earlier index. `in_school` slice at 229 checks the left bound and window bounds the right; `gerund` at 890 subtracts a verified suffix byte length; `longest` indexes enumerate-owned tables. No second definite short-input panic was established. Recursion at 627 presents a separate stack-depth concern on long correction chains; the loop is the right repair but requires monotone cursor progress. `skip_ish` and `excluded` have unbounded mark scans (744, 864), and `phone_run` scans numeric tails (835): include adversarial repeated/overlapping candidate shapes, not just one long string. No runtime or complexity certification is implied.

## Pass 3 — tests, graph and release

- Existing age tests reviewed: English/Spanish positives, name/cut and boundary rows, correction tests, durations, age tiers, accepted residuals, vault grammar and property tests (`app/intake/src/tests/age_stop_forms.rs:39`, `:105`, `:157`, `:245`, `:264`, `:364`, `:390`, `:430`, `:444`). No definite conflict with an existing age assertion if the proposed guards are scoped correctly. The existing `soy menor que mi hermano` expected None at line 283 deserves an explicit article variant; do not read “preserve” in draft D as an instruction to stop it. Existing spaced comma list at 399 remains None even though scrub preserves its words. The vault test only covers old grammar words; adding names to global exemptions is not a safe way to satisfy new tests.
- Existing privacy sentence-end tests use exact equality for KEEP_ALL, substring checks for KEEP, and no-digit/contact checks for CUT_WHOLE (`app/privacy/src/tests/scrub_sentence_end.rs:160`, `:172`, `:188`). No definite clash with their literal newline inputs alone: the existing KEEP newline fixtures check substrings. The concrete planned T917 exact S17 conflict is separate (F01). T917 isn't implemented in this snapshot, so no claim of runtime failure of that future test.
- Separate pure parser, scrub seam and actual caller checks. For each regression fixture run both direct and real scrub; additionally test current default/replaced common lists, synthetic known names and two-turn memory. Add positive/negative paired vectors for every approved new rule; assert both stop result and privacy output, no raw PII logs, full phone/address/code cuts, no change to unrelated operations. A generic `cargo test -p askhava-intake age_stop` filter does not prove every downstream purge or emergency path; run the named integration tests and record their exit status, exact test counts and commit.
- T918 ownership set is internally three files; `tests/mod.rs` is shared. It does not own T917's future tests. T912 currently owns `age.rs`, T917 owns `scrub.rs`, and T862 owns `scrub.rs`; the proposed order avoids those known write overlaps only after graph changes are actually installed. Do not claim T918 with T912/T862 live. The 600-line budget is a cap, not a demonstrated estimate. New tests alone are likely substantial; actual changed lines depend on implementation. Split seam and detector if cap cannot be met, preserving ordered dependencies and owner decisions.

## Can't tell

- No compiled T918 implementation; no Rust toolchain available. Cannot prove post-fix outcomes, no panics, CI/Twin/Ally, coverage, or exact changed-line counts. The archive includes historical baseline output only.
- T917 implementation, final normalized output, live leases and canonical T918 ID are not present. The T917 newline conflict is with its supplied draft's required output, not a compiled test in this snapshot.
- Owner has not approved newline/PII contract changes, new ambiguity rules, or any new test expectation. A masked birthday month can be indistinguishable from a masked unrelated word; no safe inference from lost text.
- No full-repository audit or production deployment certification performed: scope is the supplied review brief and affected age/scrub seam, tests and task graph.

## Required before claim

1. Resolve F01/F02/F36 and approve a precise seam contract (prefer narrowly scoped metadata over global output changes if architecture permits; changing callers would itself require a plan amendment). Update T917-related test ownership and expectations only with explicit decisions.
2. Make F03/F04 and candidate/correction semantics unambiguous; freeze approved bilingual adversarial rows and distinguish known residuals from regressions. Reconcile explicit non-age tails, line/emoji separators, possessives, and invalid correction recovery.
3. Install the actual task graph, amend decisions and budget, regenerate prompts/lock, and rebase after T917. Prove all 76 original rows, new approved contrasts and existing suites with actual Rust test logs before merge.
