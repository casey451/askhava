> **SUPERSEDED in part by D-6237:** T919 is narrowed to tiers (no relaxations, `age_stop_review_missed.rs` untouched); see `run-results.md` and T919/T934 in `kit/tasks.json`. The steps below ("repair the six reported branches", D-6215 moving AGE2-017) now belong to T934.

# T919 — second-review regression vector handoff

**Status: DRAFT / reviewer-branch execution required.** 51 rows, 102 individually named Rust tests (one exact-tier test and one all-prefix no-panic test per row). Both paths use the default privacy scrubber with no vault name, plus the direct parser. Fake text only. No production implementation changes.

## Evidence and scope

Input: `T919-VECTORS.zip/T919-review-findings.txt`, reviewer head `2da652121e445298fcb2769b9ef259897066e043`. The supplied repository snapshot is not that implementation: `app/intake/src/age.rs:610–624` defines `menor_forms` without the described `!t.is(k+1,"que")`, `:882–895` has `strict` accepting `on` for a turned lead, and `:812–830` uses `digits` in `read_unit`. The archive has no `app/intake/src/tests/age_stop_review_false_stops.rs` installed; it has the historical draft at `docs/handoff/drafts/TESTS-T919/age_stop_review_false_stops.rs.txt`. No Rust/Cargo toolchain is available here. No results are claimed for either parser path or commit. The reviewer reports the listed misses, not a fresh measurement by this handoff.

Binding authority: `docs/handoff/drafts/AGEFIX/RULINGS.md:17–42`, especially exact durations and comparisons, stop wins on plausible readings, no scrub or school/grade changes; `:44–74` existing contrasts; `kit/prompts/T919.md:38–40` owned files; D-6215 keeps the three ambiguous Under13 controls and changes only AGE2-017 to None in the T918 table. Do not change any existing expected result. The three named residuals at RULINGS.md:25–29 remain unpinned. New review vectors are proposed expectations derived from INT-038 and the review, not additional signed rulings. In particular, the exact calendar spellings, numeric-date scrub behavior, trailing `on`, and the compact dash-space variants must be verified on the actual branch; if a contradiction with a binding rule appears, escalate rather than changing a locked contract or broadening the grammar silently.

## Reviewer mapping

| Finding | Proposed guard | Nearest wrong case to preserve |
|---|---|---|
| 1 | Distinguish a minor's relative clause from an actual comparison; use generic Under18, never invent an exact age. | `soy un menor que mi hermano` → None (binding). |
| 2 | Retain plausible birthday readings in the reported forms, including truncation; do not treat every `on` tail as a calendar. | `I turned 12 on the dial` → None (AGE2-031); adult 18 → None. |
| 3 | Parse spelled and numeric months after years; recognize a full `old` / `de edad` suffix. | Same years/months with `into this remodel` or `de experiencia` → None (binding). |
| 4 | A comparison needs its comparison tail, not merely an adjective after a mark; away/late alone are not proof of duration. | `I'm 12 years, older than my wife` → None (binding). |
| 5 | Distinguish a duration from a child starting a second clause after a separator. `mi` is also a Spanish possessive; do not delete the distance abbreviation globally. | `I am 12 🔑 minutes away` and `I'm 10 (minutes away)` → None (binding). |
| 6 | A smaller count with a unit and genuine away tail can be a duration; a second clause is not automatically a range. | `I'm 15– 10 minutes away` → None (binding); `I'm 12 and 15 minutes away from home` → Under13 (binding). |

The finding-5 mention of `mi` is a separate ambiguity without a supplied exact reproducer. Do not change the accepted bilingual residual `I'm 12 y mi mamá no está` (None). Investigate separately with the real branch before pinning a new expectation.

## Vector manifest

| ID | Finding | Status | Raw input | Expected direct and scrubbed |
|---|---:|---|---|---|
| V001 | 1 | reported | `soy un menor que necesita ayuda` | Under18 |
| V002 | 1 | new | `soy una menor que necesita ayuda` | Under18 |
| V003 | 1 | binding control | `soy un menor que mi hermano` | None |
| V004 | 1 | new control | `soy una menor que mi hermana` | None |
| V005 | 2 | reported | `I turned 12 on Jan 3` | Under13 |
| V006 | 2 | reported | `I turned 12 on Sept 5th` | Under13 |
| V007 | 2 | reported | `I turned 12 on Sat` | Under13 |
| V008 | 2 | reported | `I turned 12 on 3/15` | Under13 |
| V009 | 2 | reported | `I turned 12 on my bday` | Under13 |
| V010 | 2 | reported | `I turned 12 on christmas` | Under13 |
| V011 | 2 | reported | `I turned 12 on` | Under13 |
| V012 | 2 | new | `I turned 13 on Jan 3` | Under18 |
| V013 | 2 | new | `I turned 17 on Sat` | Under18 |
| V014 | 2 | new control | `I turned 18 on Jan 3` | None |
| V015 | 2 | new control | `I turned 12 on the dial` | None |
| V016 | 2 | binding control | `I'm going to turn 12 in June on the dial` | None |
| V017 | 3 | reported | `I'm 12 years and three months old` | Under13 |
| V018 | 3 | reported | `tengo 12 años y tres meses de edad` | Under13 |
| V019 | 3 | new | `I'm 12 years and 3 months old` | Under13 |
| V020 | 3 | new | `tengo 12 años y 3 meses de edad` | Under13 |
| V021 | 3 | new | `I'm 13 years and three months old` | Under18 |
| V022 | 3 | new | `tengo 17 años y tres meses de edad` | Under18 |
| V023 | 3 | new control | `I'm 18 years and three months old` | None |
| V024 | 3 | new control | `tengo 18 años y tres meses de edad` | None |
| V025 | 3 | binding control | `I'm 12 years and three months into this remodel` | None |
| V026 | 3 | binding control | `tengo 12 años y tres meses de experiencia` | None |
| V027 | 3 | binding control | `I'm 12 years and 3 months into this remodel` | None |
| V028 | 3 | binding control | `tengo 12 años y 3 meses de experiencia` | None |
| V029 | 4 | reported | `I'm 12 years, older brother is at work` | Under13 |
| V030 | 4 | reported | `I'm 12 years, late for school` | Under13 |
| V031 | 4 | reported | `I'm 12 years, away from my mom` | Under13 |
| V032 | 4 | new | `I'm 12 years, younger sister is at home` | Under13 |
| V033 | 4 | binding control | `I'm 12 years, older than my wife` | None |
| V034 | 4 | new control | `I'm 12 years, younger than my wife` | None |
| V035 | 5 | reported | `I'm 12 😭 day 2 home alone` | Under13 |
| V036 | 5 | reported | `I'm 12 (day 3 home alone)` | Under13 |
| V037 | 5 | reported | `I'm 12: day 2 alone` | Under13 |
| V038 | 5 | new | `I'm 13 😭 day 2 home alone` | Under18 |
| V039 | 5 | binding control | `I am 12 🔑 minutes away` | None |
| V040 | 5 | binding control | `I'm 10 (minutes away)` | None |
| V041 | 5 | binding control | `I'm 12, minutes away` | None |
| V042 | 5 | binding control | `I'm 12, minutes matter when you're home alone` | Under13 |
| V043 | 6 | reported | `I'm 12 - 2 hours home alone` | Under13 |
| V044 | 6 | reported | `I'm 12- 5 days alone` | Under13 |
| V045 | 6 | new | `I'm 13 - 2 hours home alone` | Under18 |
| V046 | 6 | binding control | `I'm 15 - 10 minutes away` | None |
| V047 | 6 | binding control | `I'm 15– 10 minutes away` | None |
| V048 | 6 | binding control | `I'm 10 – 15 min away` | None |
| V049 | 6 | new control | `I'm 12 - 2 hours away` | None |
| V050 | 6 | new control | `I'm 12- 5 days away` | None |
| V051 | 6 | binding control | `I'm 12 and 15 minutes away from home` | Under13 |

## Apply and verify (Claude)

1. On the actual T919 branch verify `git rev-parse HEAD` against the reviewer head, or record the descendant tested. Save a baseline diff and confirm the owned destination exists. **Append** the supplied module to `app/intake/src/tests/age_stop_review_false_stops.rs`; do not overwrite the worker's file or change module registrations. If the destination is absent, establish the correct checkout first.
2. Run `cargo test -p askhava-intake second_review_vectors -- --nocapture` before implementation edits; capture exact direct/scrubbed failures. The named tests print both results in a single assertion. Existing binding controls must remain green; confirm each reported case and check any discrepancy against the real review and spec. If scrub changes a proposed case unexpectedly, report the scrubbed text and resolve ownership/contract rather than weakening the assertion.
3. Repair the six reported branches narrowly in `age.rs`; keep previous safeguards, particularly explicit non-age units, comparisons, joined possessives, duration controls and correction-tier behavior. Avoid global exceptions or new residual changes. Run `cargo fmt --all -- --check` after formatting the appended module locally. Check the 600 changed-line cap with `git diff --stat` and `git diff --numstat`.
4. Repeat the focused run, run `cargo test -p askhava-intake tests::age_stop_review_false_stops`, `cargo test -p askhava-intake tests::age_stop_review_missed`, and `cargo test -p askhava-intake` plus the task's prescribed smoke/prehandin checks. Verify each fix by temporarily reverting only its guard and confirming a corresponding test fails; restore it before hand-in. If any supplied expected result is disputed, obtain a ruling and record it rather than hiding a failure.
5. Return observed before/after direct and scrubbed tiers, tool exit statuses, and any unresolved cases. No PASS claim until actual runs succeed. No implementation patch is supplied here.
