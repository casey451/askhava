# TESTS-3 — Laftly pre-claim test handoff

**Disposition: DRAFT / UNRUN — not merge-ready.** Only the supplied archive was used. All five requested files are present, including the full original `app/server/src/business_portal.rs` with a test-only module appended. No other production file was modified. T657 files are verification references, not authorization to replace the retained branch. No tests are ignored. Feature-only signup tests return before any live vendor access in a default build; a feature run is required for coverage.

## Coverage matrix

`timer` means `run_pay_timer` via real `confirm_and_pay` setup and PostgreSQL; `signup` means served GET and POST with the real router and fake Verify/mail; `parser` means public `parse_price`; `browser` means actual served form POST, with input-only fixture seeding for quotes. All results below are **expected**, not observed.

| Task | Test fn | Requirement/vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T896 | pause_set_while_stripe_is_asked_does_not_end_pick | FEE-038 Charging pause | timer | no pick end, timer saved at 0s, no charge | expected red on main |
| T896 | all_pause_set_while_stripe_is_asked_does_not_end_pick | All pause | timer | same | expected red |
| T896 | safe_mode_set_while_stripe_is_asked_does_not_end_pick | safe mode | timer | same | flag fixture, not safe-mode activation test |
| T896 | retimed_while_stripe_is_asked_does_not_end_pick | stale due | timer | exact +5 minutes, no end | expected red |
| T896 | stopped_timer_during_fetch_is_ignored | due cleared | timer | saved 0 seconds, no end | expected red |
| T896 | ended_timer_during_fetch_is_ignored | matching timer ended | timer | timer ended, pick not ended | expected red |
| T896 | new_success_while_stripe_is_asked_does_not_end_pick | D-6117 F7 latest paid | timer | decline try 1, success try 2, pick remains open | paid status fixture deliberately omits normal success effects |
| T896 | unchanged_card_fix_ends_once | valid due, duplicate delivery | timer | one end event, one fetch, zero charges | green control expected |
| T896 | unavailable_card_fix_retimes | Retime unchanged | timer | exact +5 minutes, no end | green control expected |
| T896 | stripe_down_answered_stays_open | Stay unchanged | timer | no end, one confirm and fetch | green control expected |
| T896 | intent_lock_wait_revalidates_fresh_snapshot | row lock and fresh snapshot | timer + observed pg_blocking_pids | writer commits retime, waiting handler sees change | no sleeps; bounded waits; unchanged control exercises timer-first order without a competing writer |
| T896 | owner_money_view_splits_ledger_at_arizona_midnight | Arizona half-open month | owner_money_view | Oct 2500, Nov 7500, Dec 0 cents | static input insert sets recorded_at; ledger_append has no timestamp input |
| T896 | statement_csv_dispute_and_reversal_labels | exact label and sign | statement_csv | +25.00 reversal, -75.00 dispute excluding fee | full CSV equality |
| T896 | this_month_changes_at_arizona_midnight | private month helper | appended test module | Oct 1 07:00Z then Nov 1 07:00Z | original source byte prefix preserved |
| T896 | BLOCKED (no fn) | missing intent with running timer | FK prohibits setup | no fabricated impossible state | draft conditional |
| T896 | BLOCKED (no fn) | DB error branch injection | timer | error propagated | approved fixture absent; changed-line 95% branch coverage unverified |
| T916 | td_biz_32_served_pair_survives_activation | exact allowlist, persist through activation | signup, identity, area, email code, review_links | active, same pair, one field audit | feature run only |
| T916 | td_biz_32_google_only | optional Yelp | signup | Google only, one row/audit | feature run only |
| T916 | td_biz_32_yelp_only | optional Google | signup | Yelp only, one row/audit | feature run only |
| T916 | td_biz_32_both_blank | optional both | signup | no review row/audit | default and feature |
| T916 | td_biz_32_wrong_host_nested_url_phone_refused | shape refusal before store | signup | Google error, no binding, unchanged counts | no live fetch expected |
| T916 | td_biz_32_closed_yelp_and_corrected_retry | closed Yelp, correction | signup | Yelp error then Google-only success | feature run only |
| T916 | td_biz_32_spanish_refusal | Spanish accessibility | signup lang=es | correct field, nonempty translated reason, not English | exact approved copy not yet present |
| T916 | td_biz_32_altered_fixture_and_swapped_site_refused | narrow allowlist, site shape | signup | rejects extra suffix and swapped site | feature run only |
| T916 | BLOCKED (no fn) | private selector and public constructor guard | private server functions | only compiled Dev/Ci; all other modes guarded | worker must add cfg(test) unit tests to owned business_signup.rs after implementation |
| T916 | BLOCKED (no fn) | first failure prevents other opener call | private opener | no second call | needs deterministic call observation seam; route tests prove first field, not call count |
| T916 | BLOCKED (no fn) | save failure, atomic link/audit and no success | proposed gated store seam | bare no-store 500, no binding, no activation | D-6167 prohibits ungated fault injection; seam absent on main |
| T657 | td_a11y_05_package_price_and_name_errors_identify_first_field | every package index, missing name/price/bad price | parser | exact IDs and old words | 9 vectors |
| T657 | td_a11y_05_empty_and_blank_skipped_packages | empty and whitespace skipping | parser | tier1_name; later valid tier accepted | exact cents |
| T657 | td_a11y_05_multiple_package_faults_report_first | first fault | parser | tier2_name then tier3_price | old wording |
| T657 | td_a11y_05_range_errors_identify_low_or_high | first bad range field | parser | exact low/high | 5 vectors |
| T657 | td_a11y_05_valid_range_preserves_cents_and_on_site | valid control | parser | 25001 and 150099 cents, on_site | no parser semantics change |
| T657 | td_a11y_05_malformed_amounts_remain_rejected | original parser rejection | parser | exact field and wording | 7 forms × 2 formats |
| T657 | quote package 3 unpriced (320/1280) | TD-A11Y-05 | browser, keyed quote POST | Error title, summary first/focused, only tier3_price, retained entries, axe | input seed only; verify actual claim harness |
| T657 | quote high price invalid (320/1280) | TD-A11Y-05 | browser, keyed quote POST | only high; same other checks | input seed only |
| T657 | owner wrong password (320/1280) | TD-A11Y-05 | browser /owner/sign-in POST | both factors marked, generic error, secrets cleared, axe | uses one password attempt per width; shared rate limit risk |
| T657 | owner step-up wrong code (320/1280) | TD-A11Y-05 | browser /owner/step-up POST | only code, no code reflected, axe | retained owner helper |
| T657 | business empty email (320/1280) | TD-A11Y-05 | browser /b/sign-in POST | only email, focus and axe | actual POST |

## Ambiguities, blockers and deviations (worker must resolve)

- **T896 draft, numbered timer case 6 / PLAN GAP:** lock revalidation is not global serialization of pause/retime writers. This suite demonstrates a lock wait with writer-first commit, not that every possible ordering is serialized. The unchanged and duplicate-delivery tests are not a full competing-writer reverse-order test. A reverse-order deterministic writer checkpoint and error injection remain incomplete. D-6117 explicitly records this residual. The fake success case is a guard-specific DB fixture, not a claim that a normal success leaves a timer open.
- **T896 draft month/label tests:** `app/payments/src/ledger.rs:301–315` exposes no timestamp argument and migration `payments.ledger_entry.recorded_at` defaults to DB now. To avoid modifying production or mutating an append-only row after creation, the test inserts two timestamped fake input rows with fixed SQL, then drives the public view. The `ledger_append` API itself is not tested by that case.
- **T916 draft status HOLD and tests #1–9:** D-6167 at `docs/decisions.md:3119` supersedes the older HOLD on copy/budget/read queries. Exact Spanish words remain a worker decision and native-speaker review. Tests use static read-only `sqlx::query_scalar` / `query_as` literals rather than macros; D-6167 specifically permits read-only macros with generated offline data. The worker should convert these reads to macros and prepare metadata on migrated PostgreSQL if the plan requires that strictly; no offline metadata was fabricated. Static SQL meets the archive's SQLx 0.9 lifetime restriction. No private selector or store-fault API exists on this snapshot, so those vectors are marked BLOCKED instead of guessed or ignored. The count comparisons prove no new rows; they do not prove no in-place mutation of unrelated preexisting rows, or absence of outbound Stripe calls. No external-network test execution occurred here. The new test file is approximately 538 lines before formatting, already above the 520-line total T916 task budget even without production code; obtain budget approval or compact before claim. Do not remove required vectors solely to fit the budget.
- **T657 draft, first section and PLAN GAP; D-5954 in task goal:** kept branch `claude/task/T657-portal-form-error-fields` is absent from the archive. The supplied two new tests are audit/reference candidates, not replacement instructions. Compare with retained files and preserve every retained test. If an actual retained test gap exists, obtain authorization before editing; do not recreate/rebase branch or edit `action_links_route.rs`. `app/quotes/src/tests/mod.rs` does not yet register `price_fields` on archived main (shared path); worker must verify retained registration. No product code edits.
- **T657 draft, earlier failures:** shared owner sign-in limit is not weakened. Two additional bad-password POSTs may contribute to the known shared IP limit. Run isolated then full suite with actual CI settings; do not claim a rate-limit fix. The earlier TD-SEC-44 random-substring failure is outside task ownership, and must be checked separately with T811 present. The browser spec checks native autofocus attributes and focus before axe, but does not run a separate JS-disabled browser (axe needs script execution). No browser suite was executed, so actual route/fixture responses and axe results remain unverified.
- **Formatting/build:** Rust, rustfmt, PostgreSQL and Playwright dependencies are absent in this execution environment. Tests have not been compiled, rustfmt has not run, and some long lines need formatting. The archive is not a claim-base worktree; no baseline red/green counts, branch coverage, or CI result are claimed. Static review only. Check function lengths after rustfmt. No new non-test production logic.

## Worker checks

Run on isolated migrated PostgreSQL and the actual retained/claim branch. Confirm `cargo fmt --check`, then:

```sh
cargo test --locked -p askhava-integration --test money_review_edges
cargo test --locked -p askhava-server --lib money_review_edges
cargo test --locked -p askhava-integration --test charge_attempts
cargo test --locked -p askhava-integration --test payment_jobs
cargo test --locked -p askhava-integration --test rebuild_charge_locks
cargo test --locked -p askhava-server --test business_signup_route
cargo test --locked -p askhava-server --test business_signup_review_links
cargo test --locked -p askhava-server --features askhava-core/test-control --test business_signup_review_links
cargo test --locked -p askhava-quotes tests::price_fields
cargo test --locked -p askhava-integration --test quote_whole_field_gate
cargo test --locked -p askhava-integration --test quote_formats
cargo test --locked -p askhava-server --test action_links_route td_sec_44
npx playwright test --config tests/e2e/playwright.config.ts tests/e2e/portal_form_errors.spec.ts
npx playwright test --config tests/a11y/playwright.config.ts
```

Then the task-specific unchanged suites, CI coverage (T896 changed-line 95% branch floor), and review rounds. Do not run manual smoke or claim results from these suggested commands.
