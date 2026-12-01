# TESTS-11 — pre-claim Rust test handoff

**20 proposed PostgreSQL integration tests** in the three exact owned paths. No production files, existing tests, migrations or harness files changed. Source-only review against the uploaded snapshot; no claims of compilation, PostgreSQL execution, mutation results, branch coverage or rustfmt compliance. The runtime has no `cargo`, `rustc`, `rustfmt`, or `psql` executable. T892 is deliberately blocked at three explicit test-side adapters until its public storage API is defined; it is not a runnable acceptance suite yet.

## Coverage table

Paths in the path-driven column are real production entry points unless marked BLOCKED. Each test file lives under `tests/integration/tests/`.

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T736 | `td_int_58_other_trade_inside_window_joins` | TD-INT-58, 1:59:59 | `receive_raw_reply` → order dispatcher | Original open request and one original job, no new coverage | Clock measured from SEND at second 540; assert keyword trade |
| T736 | `td_int_58_exact_boundary_half_joins` | TD-INT-58, exactly 2h, 5/10 words | Same, real stored description | Same request and job, no new coverage | Extra synthetic scrubbed fixture words inserted; verify actual overlap at 50% and 51% |
| T736 | `td_int_58_exact_boundary_below_half_opens` | TD-INT-58, exactly 2h, 49/100 words | Same, durable job links and coverage | Distinct same-trade job, `job.handyman.none`, covered reply, no inherited bank answers | Exact overlap verified at 49% and 50% |
| T736 | `td_int_58_other_trade_outside_window_opens` | TD-INT-58, D-5670, 2:00:01 | Same, actual job state | New plumbing job, no property lookup, NotCovered and one coverage reply | Catches use of current turn's heard row as last |
| T736 | `td_int_58_waiting_question_keeps_precedence` | INT-043 pending ZIP | `receive_raw_reply` → ZIP | Existing job unchanged, ZIP stored, coverage advances | A pending question retains priority even after 2h |
| T736 | `td_int_58_trade_text_answers_open_details_question` | TD-INT-58, competing intent with pending free-text question | `receive_raw_reply` → question bank | Existing job's `details=text`, photo prompt, no new coverage | Stronger negative control than ZIP-only input; fixture copied from card flow |
| T736 | `td_int_58_previous_heard_restarts_window` | D-5670 clock source | `receive_raw_reply` twice after SEND | Both join; second turn more than 2h after approval, less than 2h after prior heard row | Guards against using job opening or card approval time alone |
| T760 | `also_before_zip_gets_coverage_once` | INT-032/017; existing TD-INT-54 path | `receive_raw_reply` → ALSO → ZIP | First and second coverage in ZIP turn, second NotCovered, no repeat | Existing two-job behavior is a pin, not presumed red on main |
| T760 | `linked_job_outside_tell_also_gets_coverage` | D-4777/D-5670 residual linked job | Real SMS ALSO; public `begin_job` seeds third linked job; real SMS ZIP | Three coverage lines, both uncovered jobs NotCovered, electrical demand once, no later duplicate | Third job via public fixture seam because ordinary ALSO supports max two trades; not a claim that a third ALSO works today |
| T760 | `already_checked_live_job_is_not_told_again` | No repeat for an already checked job | Real SMS through ZIP and subsequent answers | Covered live primary job's coverage count stays fixed | Avoids only testing a final job, which routing already skips |
| T892 | `asked_and_closed_once_per_request` | 11a asked/closed and no reopening | BLOCKED: public state writer + reader | One row per state, identical and distinct retries no duplicate, closed cannot be re-asked, no outbox | Test adapters `mark`, `has_mark`; caller transaction and durable read |
| T892 | `email_prompt_for_email_once` | D-6039 Email prompt | BLOCKED: state API | Email marker read back, Both absent, retry no row, zero outbox | Same adapters |
| T892 | `email_prompt_for_both_once` | D-6039 Both prompt | BLOCKED: state API | Both marker read back, Email absent, retry no row, zero outbox | Same adapters |
| T892 | `bad_address_marker_once` | One bad address seen | BLOCKED: state API | One marker, not closed, zero outbox | Same adapters |
| T892 | `text_unavailable_marker_once` | One extra reply while texting unavailable | BLOCKED: state API | One marker, not closed, zero outbox | Same adapters |
| T892 | `email_store_commits_three_writes` | Atomic store, TXT-018, INT-050 | BLOCKED: combined store; real SQL and public vault readers | Both sealed address rows, `web_chat` source, Email channel, one row each; both decrypt correctly after commit | T862 reader signature from draft §2b |
| T892 | `caller_rollback_removes_all_three_writes` | Caller owns transaction | BLOCKED: combined store → real caller rollback | Both address rows and explicit channel row visible in tx then absent after rollback | Both channel control |
| T892 | `malformed_addresses_store_nothing` | Shape rejection | BLOCKED: combined store | Five invalid shapes, no address/channel rows inside tx or after commit, zero outbox | Invalid must not be swallowed database error |
| T892 | `latest_explicit_channel_and_address_win` | Email then Both, replacement; invalid preserves good state | BLOCKED: combined store and real readers | One row in each address table, latest address and Both retained, no outbox | Replacement control and invalid input after valid store |
| T892 | `under_13_page_stop_purges_both_addresses` | INT-038, T874 page stop | BLOCKED: combined store; `stop_if_under_18_for_page` from T874 draft | Both address rows removed, Under13 result, zero homeowner outbox | T874 draft line 31; T862 migration/table and T877 web source needed |

## Ambiguities and claim-time decisions

- **T736 — `kit/prompts/T736.md:9`, `docs/test-design.md:940`.** The task says every job past card step or no step marker waiting; the fixture uses real approval via SEND (the `sent.` card marker, not actual worker delivery). If the merged dispatcher defines past-card as delivery rather than approval, adapt the fixture using `intake_order_flow.rs:191–231` and its real worker harness, without moving the last homeowner timestamp. The test seeds extra *already scrubbed* words to guarantee exact overlap; this is a fixture, not an assertion about raw scrubber behavior. The new-job helper pins durable request links, no-property link, coverage, and fresh bank answers. The precise next question for a new same-trade job is not named in TD-INT-58; full subsequent order is not proven by these tests. The configurable setting interface is not exposed by current `rules::Settings` (`rules.rs:46–51`); default two-hour and 50% vectors tested, nondefault setting path not guessed.
- **T760 — `kit/prompts/T760.md:9`, `order_dispatch.rs:693–716` and `:789–805`.** Current `tell_also` already checks one second job. Ordinary ALSO cannot create a third distinct trade; public `begin_job` creates a realistic extra link before ZIP without pretending it was a third ALSO. If merged dependencies provide a real pre-ZIP third-link SMS path, replace that fixture setup with it. The public helper does not create a third trade-reading row; the residual contract is for *each linked job*. Current `tell_also` also chooses the first non-primary UUID, not necessarily the second trade's actual job. The two final-status checks plus electrical demand assertion detect that association bug. Repeated same-template replies may need job-specific idempotency keys; do not weaken the requirement to one reply per request. The exact per-job coverage marker spelling is unspecified; don't invent it in tests. The already-checked live-job control verifies subsequent turns, not a synthetic pre-ZIP checked marker.
- **T892 — `kit/prompts/T892.md:9`, `:37–38`; no `docs/handoff/drafts/T892.md`.** The snapshot defines neither an exported T892 API, marker names, a state read result type, nor a combined store signature. `mark`, `has_mark`, and `store` are explicit test adapters with `// BLOCKED` and deliberate panic. They must call the actual public T892 implementation when available; do not implement the three writes inside the test adapter. The logical marker enum is test vocabulary, not SQL codes. The state reader must distinguish historical/present markers consistently with the accepted contract; if a repeat with a *different* POST is permitted for a prompt transition, clarify that against once-per-request requirements before altering the test. T874's draft line 31 provides the page-age stop API. T862 draft §2b gives `read_conversation_for_pick_code` and `ConversationAddress::into_secret`; T877 draft line 28 gives `store_web_chat_address`, but the combined T892 store must be exercised rather than its pieces. All T892 test bodies are blocked until adapters are wired; imports from T862/T874 may not compile on this snapshot. Public exports needed in `app/intake/src/api.rs` are shared, not owned production changes in this handoff.
- **T892 branch coverage — `kit/prompts/T892.md:9` and `BUILD_BRIEF.md:481`.** 95% is an acceptance floor, not a measured result. After implementation inspect actual uncovered branches, add error/fault-injection cases for the real return types as needed, and attach actual `cargo llvm-cov --branch` output. No claims of coverage from test count. The current rollback test verifies caller rollback, not injected failure of the third write. Add a failure-on-later-write test once error seam and actual implementation are known. State replay tests are sequential storage tests, not proof of concurrent POST safety.

## Worker run order

From merged task base; ensure dependencies and all migrations exist. Follow repo's actual PostgreSQL setup and SQLx metadata procedure. Do not copy handoff over an already-populated owned file without retaining every existing test.

```sh
rustfmt --edition 2024 tests/integration/tests/intake_follow_up_joins.rs tests/integration/tests/intake_also_coverage.rs tests/integration/tests/web_update_store.rs
cargo test -p askhava-integration --test intake_follow_up_joins
cargo test -p askhava-integration --test intake_also_coverage
# After wiring T892 adapters and landing T862/T874/T877:
cargo test -p askhava-integration --test web_update_store
cargo llvm-cov -p askhava-integration --test web_update_store --branch
cargo test -p askhava-intake td_int_35
cargo test -p askhava-integration --test intake_order --test intake_order_card --test intake_order_flow --test intake_order_two_jobs --test intake_order_two_jobs_rules --test intake_order_trade_questions --test intake_order_area_trade --test intake_order_corrections --test intake_order_photos --test intake_order_timing
```

Use repository-defined coverage tooling and flags if the local llvm-cov setup differs. Do not edit unowned tests or `tests/coverage_floor.json` to achieve a pass.

## Static review results (not run results)

- Requirements compared against `kit/tasks.json`, each task prompt, TD-INT-58/35/54 and relevant drafts/production symbols. T760 and T892 have no assigned new TD row in their task entries.
- Fixture and database-path review against existing `intake_order_card.rs`, `intake_order_two_jobs_rules.rs`, `guarded_direct_callers.rs`, migrations 0053, 0089, 0154, 0165, 0213, 0215 and T862/T877 draft migrations.
- Static SQLx review: fixed string literals/constant SQL only, `&'static str` helper parameters, bound values, no `AssertSqlSafe`, no new `query!` metadata, no sleeps or `#[ignore]`; deterministic input UUIDs; fake data. No existing tests replaced. Every Rust function is documented. Formatting is hand-written; run actual rustfmt and compiler at claim. No compiled/tested claim.
- Main expectations are hypotheses: T736 two opening regressions expected red if prior behavior still present; join and pending-step tests are controls; T760 residual third-link regression expected red, ordinary path may already pass. T892 intentionally not runnable on supplied snapshot. Re-evaluate after dependencies merge.
