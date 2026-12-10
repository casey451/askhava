# AUDIT-B: pre-claim plan-gap audit of T120, T971, T698, T972, T549, T550, T125, T126

Base: detached worktree of `origin/main` 215005f (December 10, 2026), `kit/state.json` read from `claude/kit-state` (read only).
Format: PF10E's (`docs/handoff/drafts/PF10E/CHATGPT-JOB.md`): severity BLOCKER / RED / MINOR, kind 1 to 7. Fake data only.

## Summary

| Task | Verdict | Blocker | Red | Minor | Not claimable yet because |
|---|---|---|---|---|---|
| T120 | CLEAR | 0 | 0 | 0 | T968 BLOCKED (waits T709), T969 MERGE_PENDING |
| T971 | GAPS | 0 | 0 | 2 | T533 BLOCKED (waits T703, T709) |
| T698 | CLEAR | 0 | 0 | 1 (hint) | T971 |
| T972 | GAPS | 0 | 0 | 2 | T971, T698 |
| T549 | GAPS | 0 | 1 | 0 | T120, T533, T972 |
| T550 | GAPS | 0 | 1 | 0 | same as T549 |
| T125 | GAPS | 0 | 0 | 1 | T549, T550 |
| T126 | GAPS | 0 | 1 | 0 | T120, T125, T533, T972 |

Earlier fixes D-7005 to D-7009 re-checked on 215005f: all still hold (details per task). No unfinished task owns a file of T971/T698/T972/T120 without a `deps` order (computed transitively from `kit/tasks.json`).

## T120: CLEAR

Checked: `tests/e2e/j1_full.ts:945` is `runSentinelJourney`; `tests/e2e/sentinel_helpers.ts:28` is the J1 canary (148); `runSentinel` at `:334` has the `(name, page, browser, control, journey, verify?)` signature; `detectorControls` `:385` and `captureControls` `:437` are exported; `verifyCheckpoint` at `tests/e2e/sentinel_inventory.ts:224`. T968's spec on its branch (7b13c1c, `tests/e2e/sentinel_j2.spec.ts`) has the shape D-7006 names. A probe `sentinel.spec.ts` of that shape (J1) typechecks (`npx tsc --noEmit` exit 0) and Playwright lists its 3 tests under `late` (`--project late --no-deps --list`); probe deleted. `scripts/e2e_late.sh` exists; Ci E2e limit is 120 (`.github/workflows/ci.yml:746`, T697 done). D-7032's clock cause does not reach J1: `seedHvac` writes `license_check.checked_at` from the app clock (`tests/e2e/j1_full.ts:268`). The J1 sentinel uses only the J1 seeding path (no business sign-up), so D-6794's own-IP routing is likely unneeded. T703 changes only `journey_proof.ts`/its spec (optional arg), no conflict. Not run: the journey itself (never run end to end through `runSentinel`, as D-7006 says).

## T971: GAPS (2 MINOR)

Re-checked: `python3 scripts/check_duplicates.py --strict` on 215005f prints the same 25 groups, 4 kept, 21 findings as D-7009, same lines; the eight T971 groups are unchanged. D-7007 greps: (1) and (2) print nothing, (3) the same 8 migration lines. `check_rust_rules.py`, `check_code_docs.py`, `check_crates.py`: 0 problems each. `scripts/check_duplicates.py` is locked (`kit/plan.lock:59`); `check_plan_lock.py`: 86 items match. `app/businesses/src/tests/account_status.rs:283-305` holds the 2-to-1 case; `plan_release` at `app/messaging/src/rules.rs:341`; `app/ops/src/help_requests.rs:4` is the "only writer and reader" sentence. Cited lines `docs/build-readiness.md:42`, `kit/prompts/T126.md:9`, `scripts/check_duplicates.py:28` hold.

1. MINOR, kind 1. A merge that removes a name breaks callers T971 cannot edit. `receives_cards` (`app/businesses/src/status.rs:77`) is called in `app/server/src/business_portal.rs:1492` (`.receives_cards();`), `:1501` and `app/server/src/business_signup.rs:1347` (`if status.receives_cards() {`); `template_version` (`app/messaging/src/spanish_switch.rs:144`) is called by 11 `tests/integration/tests/*.rs` files (e.g. `text_pick.rs`, `spanish_switch.rs`). T971 no longer edits `app/server/` and edits no tests. Fix, append to acceptance: "A merge keeps every name that code under `app/server/` or `tests/` calls (`receives_cards`: `app/server/src/business_portal.rs:1492,1501`, `business_signup.rs:1347`; `template_version`: `tests/integration/`); the kept name may delegate to the shared one."
2. MINOR, kind 5. "Run full E2E on first shared core change" names no command; the full suite locally is the `main` project plus every late journey, past the runner's 30-minute hand-in limit (`runner/handin_suites.py:47`). Fix, append: "Full E2E is Ci's E2e job on the hand-in head (`main`, then `scripts/e2e_late.sh`); locally run only the journeys whose crates changed, with `scripts/e2e_late.sh <spec>` for a late one."

## T698: CLEAR (1 MINOR hint)

Checked: `AuditEntry` at `app/ops/src/models.rs:97`; messaging, server and portals all depend on ops (`Cargo.toml` lines 13/23/20). The three `note_site` bodies and their private `Site { request_id, client }` structs are identical; `security_event_client` is public in `app/portals/src/security.rs:129`, and server already depends on portals, so a merge stays within owned files. The privacy `record` pair differ in `SUBJECT` (`app/privacy/src/conversation_email.rs:38` `"privacy.conversation_email"`, `update_email.rs:42` `"privacy.update_email"`): not identical binding, so it is a KEEP by meaning or a merge with the subject as a parameter.

1. MINOR, kind 4 (hint). `percent_decode` is pinned by the inline test at `app/recovery/src/backup.rs:609` (`assert_eq!(percent_decode("%zz"), None);`, in `mod tests` at `:455`). Fix, append: "If `percent_decode` merges, the helper stays in `backup.rs` (its inline test at `:609` calls it) and `restore.rs` uses it."

## T972: GAPS (2 MINOR)

1. MINOR, kind 5. D-7009's count is now off by one: on 215005f the server-only groups are 9 groups on 13 `app/server/` files (`action_links`, `address_changes`, `business_guarded_changes`, `business_portal`, `business_settings_routes`, `business_step_up`, `cant_take_route`, `help_forms`, `job_page_route`, `owner_portal`, `owner_signin`, `phone_approval`, `text_consent`); with `scripts/check_duplicates.py` for any KEEP that is exactly 14, so no slack for a group T698 hands over. Fix: replace "touch exactly 14 files under `app/server/`" with "touch 13 files under `app/server/` (main 215005f), 14 with the script".
2. MINOR, kind 5. The goal still says "Resolve server-member cross-crate groups deferred by T971" and "Close or explicitly block all outstanding cross-shard groups"; since D-7009 T698 closes them. The acceptance's D-7009 sentence wins but the goal invites rework. Fix: replace those two goal phrases with "Cross-shard groups are T698's (D-7009); only one T698's report names is left here."

## T549 and T550: GAPS (1 RED each)

Cited items hold: `app/payments/src/service.rs:149` `insert_card`, `:277` `accept_authorization`; `app/intake/src/rules.rs:420` `split_name_address`; `docs/threat-model.md:5,11`, `docs/decisions.md:2845` (D-5567); `docs/handoff/drafts/T549.md`, `T550.md` exist; `trace_spec.py` exit 0; `docs/audits/` does not exist yet (created by the part file).

1. RED, kind 4. "Rerun unchanged suite if the earlier run used a different code tree": T120 does not depend on T971/T698/T972, so its sentinel evidence is always from an earlier tree and the rerun is certain. An audit task owns one doc, no e2e harness duty, and four sentinel journeys run up to 30 minutes each, past `runner/handin_suites.py:47`'s 1800 s. Ci already provides it: on `main` the E2e job always runs (`.github/workflows/ci.yml:788-789`), `main` then `scripts/e2e_late.sh` with all four sentinel specs. Fix, append to both acceptances: "The sentinel rerun on the final code is Ci's E2e job on the `main` commit this part reads (always run on `main`, `ci.yml:788-789`; all four sentinel specs via `scripts/e2e_late.sh`): cite its run ID and result; do not run the journeys locally. A red or missing run is reported at the top for a plan change."

## T125: GAPS (1 MINOR)

1. MINOR, kind 5. "If runner cannot account for copy exemption, block for plan/harness fix": no runner code counts lines (`grep` of `runner/` finds no budget-lines check; only plan-time caps at `scripts/validate_tasks.py:225`; D-7009 says the same for files). A worker may block for nothing. Fix, append: "No runner check counts lines; the D-5567 copy exemption is applied by the reviewer. Report the copied and new line counts; do not block on it."

Also gets T549's RED item by inheritance ("Inherit both audit barriers"): add the same Ci E2e sentence.

## T126: GAPS (1 RED)

Checked: `scripts/split_arch_notes.py --check` 0 problems; `twin/__main__.py:50` is the `PYTHONHASHSEED` check; `runner/proof.py:220-225`, `docs/build-readiness.md:32,42`, `kit/prompts/T126.md:9,11` hold; the five architecture parts exist.

1. RED, kind 5. The acceptance's progress evidence is "`python3 scripts/progress.py --json` and `owned_up_to`". In a task worktree `kit/state.json` is absent (it lives on `claude/kit-state`), so the script reads every task as pending: run here it prints `requirements_verified: 0` of 736 and `tasks_done: 0`. With `--state`/`--nightly` from `claude/kit-state` it prints 466 verified, 838 tasks done. The row-5 progress clause would be reported as all-unverified. Fix, append: "Progress is read with the state branch's files, read only: `git show origin/claude/kit-state:kit/state.json >/tmp/state.json; git show origin/claude/kit-state:kit/nightly.json >/tmp/nightly.json; python3 scripts/progress.py --json --state /tmp/state.json --nightly /tmp/nightly.json` (reading the branch is not touching it)."

## Not run / can't tell

- No e2e journey, smoke, cargo build or twin chaos run.
- Whether T709/T533 (not yet merged) add new duplicate groups in `app/licensing/` or elsewhere before T971's claim: can't tell; T971 re-runs the scan and owns them.
- Whether the audit-type runner environment has Postgres and browsers for e2e: can't tell; the T549/T550 fix avoids needing it.
