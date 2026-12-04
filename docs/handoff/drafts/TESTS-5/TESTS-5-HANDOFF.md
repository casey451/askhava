# TESTS-5 handoff — T897, T891, T864, T858

**Status: partial, pre-claim tests; not a green hand-in.** Four new files at requested paths. No existing tests or non-test production files changed. Only the supplied snapshot was used. No external dependencies installed. Python tests were executed against the supplied implementation; the Rust toolchain (`cargo`, `rustfmt`) is unavailable in this environment, and the T849/T864 predecessor APIs are not present in the snapshot. Rust files are therefore uncompiled and not rustfmt-verified. Re-anchor signatures, format and run on claim base; do not claim a pass. The copied fixtures and extensive test cases may exceed the task line budgets (T891 in particular); request budget adjustment instead of discarding requirements.

## Results

T897: 28 passed, 4 failed on snapshot; all four failures were the expected missing quiet-proof positives (ordinary quiet, 300-second boundary, zero-second boundary and amend). No implementation was modified. Negative tests passing on current main do not establish that a future fallback is fail-closed; rerun after implementation. T864/T858/T891: no execution or mutation proof. No source files changed.

## Coverage matrix

Path abbreviations: P = `runner.review_proof.check` with real Git and JSONL; Z = `intake::api::check_code_replay` + `web_dispatch` on migrated PostgreSQL; O = same page API, TD-INT-30; M = server route, fake payments, real ledger; W = registered worker tasks. Every Rust row is unrun. T864/T858 API spellings from the pre-claim drafts, not present on main. Notes describe gaps, not passing results.

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T897 | test_quiet_worker_commit_proven | Valid call and quiet commit | P | accepted | expected red |
| T897 | test_quiet_commit_wrong_actor | reviewer only, overlap, symlink alias, session | P | (b) refused | 4 cases |
| T897 | test_quiet_commit_window | 300, 301, after, 0 seconds | P | inclusive 0–300 only | two expected red; non-UTC |
| T897 | test_quiet_commit_result_binding | missing, wrong ID, duplicate, error | P | refused | failed-call vector included |
| T897 | test_quiet_commit_intervening_commit | intervening commit, retained/reset | P | refused | 2 cases |
| T897 | test_quiet_commit_subject_mismatch | wrong subject or unrelated argument | P | refused | 2 cases |
| T897 | test_quiet_commit_duplicate_subject | same subject, other plain-proven | P | refused | plain control |
| T897 | test_quiet_commit_expired_reflog | no reflog | P | refused | real expire |
| T897 | test_quiet_commit_duplicate_reflog_entry | duplicate exact entry | P + Git answer override | refused | real reflog duplicated in test adapter |
| T897 | test_quiet_commit_not_a_commit_command | echo/comment/log/dry-run/commit-tree | P | refused | 5 cases |
| T897 | test_quiet_merge_not_proven | edited versus clean main merge | P | edited refused, clean accepted | 2 cases |
| T897 | test_quiet_amend_proven | amended commit | P | accepted | expected red |
| T897 | test_plain_commit_still_proven | legacy plain line | P | accepted | expired reflog |
| T897 | test_quiet_proof_malformed_data | invalid/naive timestamp, wrong command type | P | refused | malformed JSON / malformed reflog not yet independently injected |
| T891 | statement_csv_stays_on_real_arizona_month_after_100_days | signed-in real month, advanced evidence | M | real CSV equals ledger, not advanced statement | BLOCKED: advanced ledger positive control contradicts DB time; this is a proposed partial alternative, not acceptance |
| T891 | accepted_quote_task_runs_at_release_instant_after_advance | same-pick charge and release | M + signed fake Stripe webhook | connected; one exact accepted task | also called for CSV pick; re-anchor T849 |
| T891 | registered_sweep_and_prune_keep_real_rows_after_advance | live and stale sessions/windows; next schedule | W | live survive, old removed; Done, advanced next day | re-anchor T849 |
| T864 | replayed_job_reaches_the_coverage_line_on_the_page_with_no_new_outbox_rows | replay to coverage, first message identity | Z | ZIP, count, property, kept once | plumbing fixture from trade-question tests |
| T864 | an_out_of_area_zip_closes_with_its_page_reply | invalid area | Z | closed, no property, refusal later | no new texts |
| T864 | no_zip_is_asked_again_once_on_the_page_then_waits | invalid ZIP twice | Z | reask then wait | no property/texts |
| T864 | a_trade_not_open_gets_the_not_covered_line_on_the_page | disabled category | Z | not covered | add explicit job status check if no job is opened on this branch |
| T864 | no_trade_read_gets_trade_ask_then_the_answer_reaches_the_count | vague description then plumbing | Z | trade ask then count | vague words not kept |
| T864 | which_fits_is_asked_on_the_page_before_the_count | candidate fit | Z | which fits then count | existing handyman fixture |
| T864 | another_session_an_sms_request_or_another_contact_gets_unknown_request | three refusal actors | Z + receive_text | UnknownRequest; no writes | SMS fixture follows existing direct-caller patterns |
| T864 | the_replayed_description_is_scrubbed_and_kept_once | vault name and duplicate check | Z | scrubbed; one description | no plaintext in assertion messages |
| T864 | a_stated_name_and_a_cued_address_in_a_911_replay_persist_nothing | EN/ES safety | Z | safety, no descriptions/names/markers | BLOCKED: `privacy.conversation_email` not in migrations; re-anchor actual persistence seam; address/email controls incomplete |
| T864 | a_forged_age_line_opens_no_request | ages 12/16/15 and third-person | Z | stop or open | consent-specific row proof still needed |
| T864 | a_failure_after_the_open_leaves_no_request_and_the_retry_replays | failed insert then retry | Z | no request, retry once | consent-specific row proof still needed |
| T864 | the_attach_path_replays_nothing | existing web request, new session | Z | same request, no new words | no new texts |
| T864 | a_missing_empty_or_over_cap_said_gets_one_description_request | empty normalized input | Z | describe-again | BLOCKED: served raw 20/21-line, us-only, malformed lines and max-length controls not covered by normalized API; Spanish rendered body not yet tested |
| T858 | td_int_30_regular_runs_the_web_column_in_order | regular | O | literal golden and public order; markers | no release |
| T858 | td_int_30_urgent_regular_runs_the_web_column_in_order | urgent regular | O | choice, no release, golden | no texts |
| T858 | td_int_30_emergency_releases_before_the_questions | emergency | O | release plus questions, golden | task growth observed at turn boundary; cannot alone prove internal within-turn ordering |
| T858 | td_int_30_night_with_safe_runs_the_web_column_in_order | night and SAFE | O | warning/SAFE markers and golden | depends T873 page warning semantics |
| T858 | td_int_30_design_category_asks_the_look_questions | look ask/describe | O | golden and look markers | existing painting fixture approach |
| T858 | td_int_30_any_swap_fails | pairwise distinct cites | pure | swapped list differs | supports literal golden comparison |
| T858 | page_hold_every_reply_starts_with_the_int_004_words | timing and photo hold | O | first exact safety words; no progress | LIST absence not separately asserted |
| T858 | page_under_13_stop_forgets_the_session_in_the_turn | under 13 | O | purge, session gone, fresh start | BLOCKED: full served retry after session recreation not driven |
| T858 | page_under_18_stop_keeps_the_session | age 15 | O | closed, session retained | boundary |
| T858 | page_retry_reshows_the_current_question_and_stores_nothing | 3 retries | O | same prompt, no new answers | address marker remains zero |
| T858 | page_failed_render_rolls_back_and_asks_once | SMS conflict and retry | O | rollback then one ask | early guard may refuse before render; add late render failure seam if needed |
| T858 | page_unusable_timing_or_choice_reply_asks_again | invalid answers | O | same template, no marker | D-6101 |

## Ambiguities and blockers requiring resolution

- **T891 PLAN GAP** — `kit/prompts/T891.md:9–11`, `docs/handoff/drafts/T891.md:5–13`: acceptance requires actual charge ledger row to be advanced-dated. `migrations/0090_payments_ledger.sql:21` uses `DEFAULT now()`, `app/payments/src/ledger.rs:301–317` omits `recorded_at`, `app/payments/src/charge.rs:703–732,760–786` dates evidence with app time. Portal reads real ledger `recorded_at` (`business_portal.rs:356–369`). No authorized synthetic future row. Actual row present in real month and different empty advanced month is a useful but not acceptance-complete mutation control. Obtain ruling, then assert future row exists, same business, strictly inside advanced month, distinct job/charge identity. No ledger mutation outside approval.
- **T891** `docs/handoff/drafts/T891.md` Change map and tests: `build_router_with_clock` signature illustrative; no retained `clock_composition.rs` in snapshot. Session/charge/worker fixtures copied from public API examples. Reconcile real owner authentication and exact clock parameters on claim base.
- **T864** `docs/handoff/drafts/T864.md:250–275,300–328,352–355`: code replay draft consumes normalized `said`, while test table uses raw `you`/`us` and max raw line counts. Tests pass normalized words; raw-cap cases need the served site code POST or the private unit module. This package intentionally does not edit `app/site/src/chat.rs` or any other non-test file. The stated email table does not exist in supplied migrations; do not invent it. Additional tests required for explicit consent absence, Spanish body and raw line length/count.
- **T858** `docs/handoff/drafts/T858.md:10,160,174,178–190`: predecessor page variants and `WebTurn` are proposals. Check final `warned_by`, `safe_at`, exact golden sequences and durable markers. For emergency order, a final task-count observation alone is weaker than proving order within the transaction; add appropriate observed seam if available. The existing page guard can refuse the SMS conflict before later rendering; test no marker now, but verify late render fault independently if a public seam exists. Full served retry is still open.
- **T897** `docs/handoff/drafts/T897.md` implementation design / plan gap: exact subject uniqueness universe, same-second chronological ambiguity, and accepted shell syntax are unresolved. Duplicate reflog simulated using Git wrapper; all other primary proofs use real Git. Additional malformed JSON, malformed reflog and a second quiet-only duplicate-subject vector would strengthen coverage.

## Claim-base checks

1. Reconcile T849/T864/T873/T874 landed API names. Run `rustfmt` on new Rust files; check functions and line budget, split only test helpers if needed. No new production APIs in this delivery.
2. Run `python -m pytest tests/test_runner_quiet_commit.py tests/test_runner_review_proof.py -q`, and the focused Cargo test binaries with a disposable migrated PostgreSQL database. Run existing integration regressions unchanged. Capture compiler errors and fix test-only mistakes before implementation.
3. T891 must receive an explicit ruling before claiming the full CSV acceptance. The other noted incomplete vectors need completion; no green signoff from this archive.
