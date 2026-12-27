# Historical, October 2026: was the plan ready for the build to start? Not a statement about the product; for that, read [status.md](status.md)

**Issued:** October 28, 2026, pre-build engineering audit (D-479). **Re-issued at:** each stage boundary, the account checkpoint, and before Gate C (`docs/governance.md` section 10).

## 1. Verdict

**READY TO BUILD** (re-issued October 29, 2026, D-495). Casey decided on October 29 to build first and find the customers with the built product, so the hand-run test is no longer a gate (D-495). Every item in section 4 is done or accepted in writing: the rulesets, the build's own identity, the quota, the live runner, the plan cleanup, the expertise files, the five-pass prompt sweep and the two new validator rules. The risks still open are accepted in D-495 with their resolution criteria unchanged: R-14 closes on the first Actions cycle under Casey's token, R-02 and R-15 are closed by the build's own tasks, and the Medium and Low risks are measured in stage 1. Gate P opens on Casey's `approved to build` reply on issue #24.

The earlier verdict (October 28) read NOT READY for two deliberate reasons, the hand-run test and the open Critical and High risks; the first is dropped by D-495 and the second is resolved or accepted above. The technical blueprint is complete, consistent to the limit the checks can measure, and machine-guarded (section 2).

## 2. Evidence, as of this audit

| Area | Evidence | Result |
|---|---|---|
| Inputs frozen | `sha256sum -c kit/sources.sha256` | pass |
| Requirements traceable | `scripts/trace_spec.py`, 0 errors | pass |
| Requirements → tasks → tests | `scripts/validate_tasks.py`, 0 errors | pass |
| Requirements → test design | every live requirement in a test-design row or the accessibility table | pass |
| Task prompts current | `scripts/gen_prompts.py --check` | pass |
| Blueprint locked | `scripts/check_plan_lock.py` | pass |
| Governance rules from `main` | `.github/workflows/governance.yml`, required since E-2 (D-494) | pass |
| Per-change rules | `scripts/check_pr_change.py` on this branch | pass |
| Tooling tests | `pytest tests` | pass |
| Rust path in `Ci` | D-476 spike: fmt, clippy, build, test against Postgres, audit, deny | pass (R-01 closed, D-488) |
| Rust design reviewed | Independent review of every pin and the layout (D-481) | decided, built from T009 |
| Runner rehearsed | K9 (D-171) and the paper rehearsal (D-472) | pass |
| Independent review of this audit's own PR | defects fixed (D-484) | pass |
| Fresh contradiction sweeps | D-477, D-478; reviewers' findings in `docs/audit/` | see the audit |

## 3. Stage exit tests (milestone completion criteria)

A stage is complete only when every line in its row is true, verified by a tool run recorded in `PROGRESS.md`. The stage's cleanup task prompt names this row, and the runner will not mark the cleanup task DONE without the proof (`docs/governance.md` section 6). The rows of stages 1, 2 and 4 are all tests in the nightly suite, so the runner records those proofs itself once a green nightly run contains every merge of the stage, each clause's test file and the nightly jobs it needs (`runner/proof.py` `MACHINE_PROOFS`, D-551, D-1473). Stages 3, 5 and 6 each hold a clause no nightly result proves (stage 3's cargo-mutants clause while that job only reports, D-1286; stage 5's twin chaos run inside T126 and T125's audit; stage 6's sandboxes, test site, drills, review, war games and audits), so their proofs stay hand-recorded with `--record-proof` (`HAND_RECORDED`, D-1473).

The task list of each stage is the set of tasks whose `stage` value in `kit/tasks.json` equals the row (never a range); `python3 -c "import json;..."` or `scripts/progress.py --json` lists them (D-482).

| Stage (tasks by `stage` value) | Exit test (all must hold) |
|---|---|
| **1. Twin and catalog** (tasks with stage value 1) | Twin gate exits non-zero on any non-waived invariant failure (planted failure in T172's report); every worked example in `docs/catalog/worked_examples.yaml` and `matching_examples.yaml` passes `check_catalog.py`; stand-ins answer over HTTP at the vendors' URL shapes with every contract test green; `scripts/progress.py` shows every requirement owned only by stage-1 tasks verified |
| **2. Core, cards, quote page, pick** (tasks with stage value 2) | `cargo build -p laftly-server` refuses a planted cross-layer import and the session-proof compile-fail cases (T223) pass; migrations apply from empty in number order; a reduced J1 (T173: J1 steps 1 to 6, text in to the pick by code and the contact choice, with no photo, no review links and no share box, the two quotes seeded through the test-control router, and no payment or call, D-491) runs in Playwright against stand-ins with axe clean at 320/768/1280; coverage floors active in `Ci`; named mutants for license filter, consent, quiet hours all killed; a `timestamptz` round trip through jiff-sqlx; progress: every requirement owned only by stage ≤2 tasks verified |
| **3. Money** (tasks with stage value 3) | A planted `ReleaseProof` outside `payments` fails to compile (trybuild, no feature on, T192) and a second `release_mint()` call panics (D-491); Ledger reconciles to the Stripe mock over 1,000 simulated jobs with zero drift (T071); every fee worked example passes as a unit test; cargo-mutants on `payments` and `catalog` rules reports no surviving unequivalent mutant; `Twin` runs against the app's rules through `rules_bridge` and a planted 2-month rule turns it red (T074); progress: stage ≤3 requirements verified |
| **4. Calls, checks, portals** (tasks with stage value 4) | The stage-4 slices of J1 (through the paid release, the masked call and the day-3 feedback) and J2 (business) green (T098, T099; the full variants are stage 5's T222, D-491); authorization matrix test covers every route; masked call bridged through the fake Twilio with the PIN and the CALL-025 limits; license import and the live-lookup fixture both pass; the stage-2 sentinel scan still clean; progress: stage ≤4 requirements verified |
| **5. Website, owner tools, documents** (every task with stage `5` in `kit/tasks.json`: 143 on Nov 16, D-3893) | J1 and J2 in full (T222), J3 (operator) and J4 (vendor outage) green; every page passes `Ally` at three widths; `check_legal_docs.py`, `check_copy.py`, `check_ai_smell.py` clean on the built pages; twin chaos run (`python3 -m twin chaos --baseline twin/chaos_baseline.json`, inside T126, D-485) zero new problems against the committed baseline (T074 commits it, D-491); fresh Opus audit (T549, T550 and T125, D-3891) no Critical or High; handover drafts exist (T111, T112, T113, T117, T122, T123); progress: every Phase 1 requirement verified |
| **Account checkpoint** (T127) | Issue "Your turn: set up accounts" open; `WAITING_FOR_OWNER`; nothing else runs |
| **Stage 0.5** (T128) | Casey's `go` recorded; the static page set (T116) published at laftly.com with `Ally` green on it; nothing depends on it |
| **6. Real sandboxes and the test site** (tasks with stage value 6) | Every contract test green against the real sandboxes; J1 to J4 green on the test site (T136); accounts and contact sharing (T1031 to T1070, D-7705 to D-7707) merged, with J1 run on the test site once with a phone pick, once with an email pick, once from an account and once with a refund, and with `accounts_open` false every `/account` page but the freeze link answering 404 while a guest pick still works (TD-WEB-14); ZAP baseline no High; restore drill with switchover passed (T139); the pre-war-games competitive and feature readiness review (T242, D-1339) on `main` with its matrix, P0/P1/P2 priorities and answers to Casey's eight questions, and the war games held by the `war-games-go` gate (T243, D-1473) until Casey decides which P0 items to build (any he approves are added by a plan change, built and verified before T234) and replies 'war games go'; war games (T234 to T239, D-1154): the money war game reconciles ledger, Stripe test mode and the owner portal to the cent, and the final round of at least 5 simulated business days and 100 jobs finds nothing new, with 15 days and 300 jobs over the campaign; fresh Opus audit (T140) no Critical or High; cold-start drill (T171) recorded with its three changes on a throwaway branch and its documentation gaps merged; the stage-6 cleanup (T142) certifies this row before "Finished" (T143) and Gate B (T144), which follow it (D-491) |
| **Gate B** (T144) | Casey's click-through completes every J1 step and the business card-entry step with VoiceOver, with no step he could not finish and no violation he reports (the pass bar; D-482) |
| **7. Go live** (T145, T146) | Every item of OPS-042 and `docs/account-checklist.md` Part 2 ticked; the ROC list imported on the live service before the business sign-up opens (D-7682); live keys entered by Casey; the real-phone rehearsal completes J1 on his phone end to end (the script is T141's); the reviewed commit named (OPS-043); first live charge approved and reconciled to Stripe |

## 4. Before the first build task (ordered)

Moved verbatim to `docs/archive/build-readiness-2026-10-29.md`: every row is done (October 29, 2026; D-494, D-495).

## 5. What this assessment does not claim

It does not claim the business will work (that is the hand-run test's job), that Twilio or Stripe will say yes, or that the Rust estimates are right. It claims only that, once section 4 is done, every requirement has a task and a test, every rule a machine can check is checked, and a session that drifts from the blueprint cannot merge.
