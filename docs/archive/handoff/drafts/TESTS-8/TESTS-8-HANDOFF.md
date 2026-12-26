# TESTS-8 — Laftly test handoff

**Status: partial coverage, UNRUN.** Four complete source files at their owned repo-relative paths. This is a draft test handoff, not a certified passing suite. No production files modified. Existing `emergency.rs` assertions retained; only helper switches to `receive_text`, import/header and the new refusal test added under D-6145. Rust compiler, rustfmt and live PostgreSQL verification were unavailable here. No claim of compilation, red/green results, or complete TD coverage. Worker must adapt draft-only signatures to landed predecessor APIs and run all tests before hand-in.

## Test coverage

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T873 | `request_without_consent_still_holds_and_alerts` | D-6145 no consent | bare `on_text` | none stamp, High alert, audit, no text | existing owned emergency.rs; assertions retained |
| T873 | `page_keyword_hold_and_safe` | keyword, repeated hazard, SAFE | web_dispatch → hold/DB | page stamp, one active hold, zero card/SMS/email; SAFE clears | T864/T873 page seam |
| T873 | `page_beep_answers` | INT-037 2/1/non-answer | web_dispatch → screen | only 2 holds; no SMS/email | T864/T873 page seam |
| T873 | `page_wrong_session_rolls_back` | wrong session | web_dispatch | reject, no answer or hold | T864 draft API |
| T873 | `first_carrier_web_only_safety_then_consent` | carrier exemption | receive_text | safety then consent; text stamp | existing consent fixture |
| T873 | `page_hold_blocks_text_warning` | page hold then carrier | web_dispatch + receive_text | no repeated warning; SAFE clears | T864/T873 seam |
| T873 | `page_how_soon_and_date` | answer 4 and date | web_dispatch | date prompt and wed; no delivery | T864/T873 seam |
| T873 | `page_night_zero` | zero night count | web_dispatch | no choice; no delivery | existing after-hours fixture |
| T873 | `page_night_many` | positive night count | web_dispatch | count then choice; no delivery | existing after-hours fixture |
| T875 | `page_address_stored_no_card` | stored raw address | answer_name_address_for_page | Stored; marker; no revision/outbox | T875 draft API |
| T875 | `page_address_smoketree_is_not_hazard` | address negative hazard | answer_name_address_for_page | Stored; no event | T875 draft API |
| T875 | `page_address_gas_and_safe` | gas and SAFE reask | answer_name_address_for_page | warning, hold, new ask, no delivery | T875 draft API |
| T875 | `page_address_first_miss` | first invalid address | answer_name_address_for_page | reask; new marker, no storage | T875 draft API |
| T875 | `page_address_age_stop` | 15 and 11 | answer_name_address_for_page | closed; under-13 purge; consent preserved | T874/T875 draft API |
| T875 | `page_list_no_quotes` | LIST no quotes | web_dispatch | none then open question; no address | T864/T875 seam |
| T875 | `page_list_during_hold` | LIST during hold | web_dispatch | warning first, none, hold stays | T858 finish seam |
| T875 | `page_list_templates_not_updates` | TD-TXT-25 | NOT_UPDATE_TEXTS | both keys present | existing public constant |
| T875 | `page_card_commits_revision_without_shown_state` | page card commit | page_card_step | revision stored; no marker/timer/outbox | BLOCKED: draft public export required |
| T875 | `page_card_skips_while_held` | page card held | page_card_step | Skipped; no revision | BLOCKED: draft public export required |
| T875 | `page_lista_one_job` | one shown quote | quote API + web_dispatch | private quote link; no outbox | LISTA language copy not fully pinned |
| T875 | `page_list_several_jobs` | multiple quoted jobs | begin_job/quote API + web_dispatch | which job, no outbox | fixture needs worker validation |
| T723 | `unsure_all` | all-vs-partial intersection and fit marker | receive_raw_reply | one count; folded options; not_certain | fixture based on TD-INT-53 |
| T723 | `unsure_partial` | partial eligibility | receive_raw_reply | job_unsure; no close/card; notice | payload exact fields and dedupe |
| T723 | `unsure_none` | zero eligibility | receive_raw_reply | ordinary not-covered; one notice | negative control |
| T723 | `two_bad` | second unusable reply | receive_raw_reply | same fit ask then job_unsure | retry cap |
| T723 | `wait_then_replacement` | unusable reply then clarification | receive_raw_reply | silence then count; one job; notice remains | newest folded set |
| T723 | `licensed_clarification` | both required water-heater phrases | receive_raw_reply | licensed pair survives; one job | R-37 fixture |
| T723 | `pool_catalog` | no keyword job type | receive_raw_reply | four catalog labels; one eligible business | BLOCKED: actual card recipients not asserted |
| T723 | `job_unsure_is_not_update_text` | template classification | NOT_UPDATE_TEXTS | key present | TD-TXT-25 |
| T723 | `web_partial_job_unsure` | page partial coverage | web_dispatch | page reply and no homeowner outbox | T864 draft API |

## Remaining gaps and ambiguity (do not mistake for covered vectors)

| Task | Vector | Source | Blocker / next action |
|---|---|---|---|
| T873 | `hold_911` bank gas/burning, text refusal, alert failure/replay/actual retry | `kit/prompts/T873.md:11`; `docs/handoff/drafts/T873.md:98–111` | BLOCKED: land/inspect bank page and retry handler seam; exercise real queue, static trigger DDL, exact inbox key and retry. The normal refusal test does not prove savepoint failure. |
| T873 | migration invalid pairs, historical text stamp, one eligible night count, 2/3 and emergency vs regular post-SAFE release | `docs/handoff/drafts/T873.md:98–111` | Not covered; add migrated data/constraint and release vectors; existing text-path tests are regression controls, not new page tests. |
| T875 | refused card move | `docs/handoff/drafts/T875.md:98` | BLOCKED: needs eligible moving setup before card refusal; don't seed fake final status. |
| T875 | public card step | `docs/handoff/drafts/T875.md:19,35,45–59` | Draft says `pub(crate)` but explicitly allows public export for integration test. Both tests use that proposed export; worker needs to resolve the public API with landed code. |
| T875 | Spanish exact rendering and template JSON draft flags | `kit/prompts/T875.md:11`; draft `:33–37` | LISTA link shape tested; Spanish copy/flags and both language brand prefixes not fully pinned. Run copy and TD-TXT-25 checks. |
| T723 | actual card recipients (pool and handyman), pool gas heater read-back, bogus choice, photo, boundary replacement, ALSO/TAMBIÉN/SPLIT and question priority | `docs/test-design.md:909`; `docs/handoff/drafts/T723.md` test table | BLOCKED/partial: no completed recipient or photo/secondary-job fixture; do not treat coverage counts as proof of card recipient filtering. |
| T723 | literal English copy, Spanish draft and copy checks | `kit/prompts/T723.md:11`; `docs/test-design.md:909` | Key classification asserted; copy scripts and exact render not verified. |
| All | page predecessor timing, step routing and raw-address signatures | `docs/handoff/drafts/T864.md:165–195`; `T875.md:25,35`; `T873.md:98–111` | Can't tell which draft signatures landed from supplied snapshot; page tests use stated proposed public API. |

## Worker verification

- Apply files only to their owned paths. Do not overwrite any newer existing emergency assertions; compare the fixture-only diff if branch has changed.
- `cargo fmt --all -- --check` (format if required; rustfmt not available here).
- On claim branch, apply migrations and regenerate SQLx metadata as required by repo policy; run `cargo test -p askhava-integration --test web_timing_safety --test web_card_address_list --test intake_order_job_unsure -- --test-threads=2` once relevant tasks have landed. Individually run only the target owned by the current task; not all three depend on the same predecessors.
- Run intake crate emergency unit tests and all required earlier route tests unchanged; T723 requires all tests posting to `/webhooks/twilio/sms` or calling `receive_reply`/`receive_raw_reply`. Run copy checks and classify any unowned regression as PLAN GAP.
- All new queries use fixed literals or `&'static str` helpers. No AssertSqlSafe or sleeps. Fixture setup is copied/adapted from `consent_per_request.rs`, `intake_order_timing.rs`, `intake_order_trade_questions.rs`, `intake_order_card.rs`, and `quote_texts.rs`.
