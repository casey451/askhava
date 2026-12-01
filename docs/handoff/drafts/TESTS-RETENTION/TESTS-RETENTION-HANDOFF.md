# TESTS-RETENTION — draft regression handoff

**Base:** supplied `ec3a284` snapshot. **Status:** six new Rust test files, 21 test functions, static-only draft; no production modifications. Do not report the predictions as executed outcomes. Rust, rustfmt and PostgreSQL executables are unavailable in this environment. The test files are not compiled, rustfmt-checked or run. Fixture/role/registration errors may still require correction before a result is meaningful. Some requested vectors remain incomplete; see the explicit limitations below. This is not a passing launch gate.

## Expected outcomes on unchanged main

Red = proposed invariant expected to fail, not observed. Green = existing behavior expected to pass, not observed. R06 red and its D-5553 green pin deliberately specify different policies; only retain both while reproducing the discrepancy on unchanged main. After the ruling, revise/remove the losing policy assertion in the same change that implements the ruling. Nine predicted red, twelve predicted green, conditional on successful fixture construction and compilation.

| Finding | Test function | Vector | Actual path exercised | Expected main | Notes |
|---|---|---|---|---|---|
| R01 | `r01_dispute_after_scan_blocks_clear` | Open dispute committed between scan and final handoff | `record_dispute`, composed public stage steps, durable handoff, `run_purge_at` | RED | Source not resampled; sequential committed boundaries, not sleep-driven |
| R01 | `r01_dispute_before_scan_keeps_contact` | Reverse order | Same APIs | GREEN | Existing dispute materializes hold |
| R01 | `r01_no_source_clears` | Eligible unheld job | Same stage steps and final handler | GREEN | No-dispute control |
| R01 | `r01_materialized_hold_leaves_successor` | Place actual hold in handoff gap, then release | `place_hold`, final intake handler, `release_hold`, pending task query | RED | Checks durable debt, not full eventual sweep |
| R01 | `r01_complaint_after_scan_blocks_clear` | Public complaint writer after scan | `record_complaint`, stage steps and handoff | RED | Open reply box, source not resampled |
| R01 | `r01_complaint_before_scan_defers_handoff` | Complaint before scan | Same public APIs | GREEN | Hold event queued, handoff deferred |
| R02 | `r02_delete_removes_answers_and_properties` | Wrong then correct Verify, repeat, two closed requests, other contact | Assembled router `/h/my-data/request`, `/h/my-data/code` | RED | Inventory residual; consent and one confirmed audit pinned |
| R02 | `r02_download_excludes_deleted_answers` | New authorized download after successful deletion | Assembled router `/h/my-data` and Verify route | RED | Assumes fixture's job answers appear in download before delete |
| R02 | `r02_fault_rolls_back_confirmation` | Fixed trigger fails vault update for subject only | Assembled router, real delete transaction | GREEN | Audit, intake counts and vault rollback; no quote/feedback rollback assertion yet |
| R03 | `r03_delete_before_photo_commit` | Media fetch barrier; delete commits on separate connection before insert | Real `run_picture_text_at`, `take_picture_text`, local sealed store, `delete_her_data`, orphan and object-delete handlers | RED | Expected late photo row and object survive |
| R03 | `r03_photo_commit_before_delete` | Reverse order, positive upload then delete | Same | GREEN | Object-delete tasks driven directly |
| R04 | `r04_jobless_text_expires` | Real recognized short trade, synthetic abandonment, day 180 and day 1097 | `receive_raw_reply`, composed registry, `claim`/`Registry::run`, daily sweep | RED | Proposed request-only maximum; unrelated preexisting fixture timers marked done |
| R04 | `r04_fresh_draft_kept` | Recent live draft | Same | GREEN | Freshness control; no premature expiry |
| R05 | `r05_live_sibling_keeps_shared_contact` | Close A, leave B live at day 180 | `begin_job`, `close_from_page`, `current`, final `run_purge_at` | RED | Synthetic long-lived B with worker timer paused |
| R05 | `r05_both_final_clear` | Both final and prior stages settled | Same final intake handler | GREEN | Fixture settles old stage tasks |
| R05 | `r05_pending_sibling_stage_blocks` | Unfinished B contact task | Real enqueue and final intake handler | GREEN | Pending-task guard |
| R05 | `r05_sibling_hold_blocks` | Actual sibling hold | Real hold API and final handler | GREEN | Materialized hold pin |
| R05 | `r05_different_live_request_blocks` | Separate fresh request | Public request/job writer and final handler | GREEN | Existing liveness control |
| R06 | `r06_later_answers_survive_first_deadline` | A first, B closes 10 days later | `begin_job`, `close_from_page`, public text-stage handler sequence, `job_answers` | RED | Proposed independent deadline conflicts with approved decision |
| R06 | `r06_later_first_preserves_first_bank` | B first, then A and repeats | Same | GREEN | Reverse order and unrelated request pin |
| R06 | `r06_d5553_current_first_job_policy` | A first deletes all request answers | Same | GREEN | Explicit current-policy pin; supersede only after ruling |

## Finding-by-finding source verdict (not execution evidence)

- **R01 — confirmed at source level, regression unverified.** `app/server/src/lib.rs:3063–3087` samples dispute/complaint rows only at stage/recheck; `app/intake/src/purge.rs:155–175,217–242` final handler sees unfinished named tasks and materialized holds only. The held branch returns `Settled`, not `Waiting`. `app/payments/src/disputes.rs:87–146` records source evidence and queues picks tasks without materializing a retention hold. `app/businesses/src/complaint_holds.rs:26–46,64–80` queues holds when sampled.
- **R02 — confirmed residual inventory at source level; scope decision required.** `app/portals/src/data_download.rs:399–423,654–674` gathers jobs, deletes quote-side/feedback/privacy data but still reads `job_answers`. `app/quotes/src/job_text.rs:365–387` only deletes description/card rows. `migrations/0053_intake_tables.sql:26–33,64–72` establishes property and answer stores.
- **R03 — confirmed missing write fence at source level; regression unverified.** `app/intake/src/picture_text.rs:164–176,186–258` admits before fetch; `app/privacy/src/media_fetch.rs:168–190` and `app/privacy/src/photos.rs:370–402` fetch/write/insert without a deletion generation. `app/privacy/src/purge.rs:204–221,280–306` deletes currently known rows and excludes rowed objects from orphan sweep.
- **R04 — confirmed missing request-only text stage at source level; policy dependent.** `app/intake/src/order_dispatch.rs:259–275,1155–1175` holds words keyed by request; `app/intake/src/purge.rs:338–365,407–420` schedules only request contact; `app/jobs/src/purge_events.rs:67–103` scans final jobs, not jobless requests.
- **R05 — confirmed eligibility predicate at source level; reachability/contract conditional.** `app/intake/src/purge.rs:116–175` excludes the whole owning conversation and checks sibling pending stages, not live sibling status. `app/intake/src/closing.rs:292–310` allows individual cancellation and closes the conversation when all jobs are final. Long-lived B is an intentionally paused-timer fixture, not proof a normal job survives 180 days.
- **R06 — observed behavior confirmed; refuted as an unintended implementation bug under current D-5553.** `app/intake/src/purge.rs:265–285` explicitly deletes every answer for the first job. `docs/decisions.md:2842` explicitly approved that behavior; `app/jobs/src/purge_events.rs:42–54` computes each job's independent deadline. A policy inconsistency is not evidence of accidental code drift.

## Required decisions before fixes

| Scope | Authority | Ruling needed |
|---|---|---|
| R01 | PRIV-007 `docs/spec/privacy.md:11`; D-1799 `docs/decisions.md:1272`; complaint openness D-1800 | Define source-to-hold fence and durable reevaluation; do not broaden open complaint definition silently. |
| R02 | PRIV-011 `docs/spec/privacy.md:15`; draft `docs/legal/privacy-policy.md:97–99`; D-3189 `docs/decisions.md:1812`; D-4765 `:2518` | Explicit deletion rule names vault/photos and retained legal records; draft promises only necessary law/texting-choice records. Decide whether property/answers, open request facts and business quote wording remain, and whitelist required records. |
| R03 | PRIV-009/011 `docs/spec/privacy.md:13,15` | Decide old-generation write refusal vs explicitly new authorization on an ongoing request; durable cleanup for written-but-refused objects. |
| R04 | PRIV-008 `docs/spec/privacy.md:12`; D-1801 `docs/decisions.md:1274`; D-3189 `:1812` | Literal rule names job text. Adopt or reject three-year maximum for abandoned request-only drafts and specify anchor/generation. |
| R05 | PRIV-007 `docs/spec/privacy.md:11`; D-1799 `docs/decisions.md:1272`; D-5553 `:2842` | Decide contact retention for a shared request with live sibling, including timer-failure case. |
| R06 | D-5553 `docs/decisions.md:2842`; D-1801 `:1274`; PRIV-008 | D-5553 says first-job purge deletes every intake answer. Per-job answer lifetimes require superseding that decision and defining shared-answer ownership; update current-policy pin. |

## Remaining work and limitations

- R01 public stage sequence follows the server composition but does not use its actual registry claim/finish path; committed source-before/after handoffs are deterministic sequential orderings, not a simultaneous lock-wait test. Release-to-sweep eventual liveness remains incomplete; successor-count test is narrower.
- R02 needs the subject's suppression path (email-link confirmation when opted out), required ID-only financial records and explicit preservation checks, as well as quote/feedback fault rollback assertions. Route helpers and fixtures are copied from existing tests; review the artificial property fixture and app-role permissions. A repeated verified deletion is checked by audit count. No real account or provider used.
- R03 uses real deletion service with explicit transaction, not the authenticated Verify route (which R02 exercises). Remote media is faked; no real Twilio call. Durable object-delete handlers run directly, not on claimed clocked tasks. Child and normal 30-day variants remain incomplete. Both orders use barriers with bounded waits; no timing sleeps.
- R04 uses existing composed-worker inclusion technique, full due drain after isolating unrelated timers; held-word transfer on later opening and actual resumed-abandoned generation vector remain incomplete. Synthetic closure is a fixture. Confirm one-word `plumbing` produces retained description and structured reading before interpreting red.
- R05 uses actual final intake handler and clock, not all normal composed worker stages. Automatic clearance after B's own eligible stage is not tested end-to-end. Check that the fixture actually leaves B live and no sibling stage is pending; distinguish defensive invariant from an ordinarily reachable defect.
- R06 invokes public equivalent text-stage sequence, not the full claimed composed worker. A separate first-stage deadline pin is deliberately incompatible with the proposed independent deadline. No policy decision was made on the user's behalf.
- No `#[ignore]`, no production edits, no dynamically constructed SQL, no `AssertSqlSafe`. Static literal SQL and bound values only. Fixtures use fake data and existing public APIs, with synthetic DB seeding where needed. Formatting manually approximates project style; `cargo fmt` has not run. A static function-length scan before rustfmt found no top-level function at or above 50 physical lines; rustfmt may expand functions and require splitting. Compilation and fixture behavior remain unverified.

## Overseer run instructions

Copy only the six `.rs` files into the matching repository-relative paths in a clean worktree at `ec3a284`; do not change any application source to make an assertion green. Use the project's PostgreSQL test bootstrap/migration-role setup, SQLx settings and normal Rust toolchain. Run `cargo fmt --all -- --check` and review/split any formatting/lint issues in the new files first. Compile each test target with `--no-run` before executing. The following commands assume the environment used by the existing PostgreSQL tests is already configured:

```sh
cargo test -p askhava-integration --test retention_r01_hold_handoff --no-run
cargo test -p askhava-server --test retention_r02_explicit_delete --no-run
cargo test -p askhava-integration --test retention_r03_photo_write --no-run
cargo test -p askhava-integration --test retention_r04_jobless_text --no-run
cargo test -p askhava-integration --test retention_r05_sibling_contact --no-run
cargo test -p askhava-integration --test retention_r06_answer_deadlines --no-run
```

Then repeat each command without `--no-run`; record individual test names, actual results and exact failure sites. A fixture, compile, timeout or role failure is **not** a reproduction. Rerun race targets to confirm deterministic results. Resolve uncovered vectors and policy conflicts before moving any finding to a fix task or certifying retention.
