# Build readiness: section 4 as it stood on October 29, 2026

Moved verbatim from `docs/build-readiness.md` (D-7332, D-7354).

## 4. Before the first build task (ordered)

| # | Item | Owner | Done when |
|---|---|---|---|
| 1 | Merge this audit's PR (D-479, D-480) | Claude | `Ci`, `Twin`, `Ally` green; merged |
| 2 | Ruleset settings (D-483): `Governance` required, GitHub Actions as the source of all four checks, "Require branches to be up to date", "Require review from Code Owners", a `claude/kit-state` ruleset (no deletion, no force-push): done October 29, 2026 in Casey's browser, verified by the ruleset JSON (D-494); a Repository-admin bypass added for plan-change pull requests Casey authors through a session (D-495) | Claude (done) | Ruleset JSON shows the four checks with the Actions integration, `strict: true` and code-owner review; the kit-state ruleset exists |
| 3 | The build's own identity (D-483): `claude setup-token` into the `CLAUDE_CODE_OAUTH_TOKEN` secret (done by Casey October 29, 2026, D-494); Casey turned `backup_runner` on October 29, 2026; the first Actions cycle stopped on tool permissions, fixed by allowing the session's tools in `backup-runner.yml` (D-496) | Casey (done) | A session-posted comment on an owner issue produces no inbox file; a cycle runs under the Actions runner |
| 4 | Model allocation (D-483): done in this PR | — | `validate_tasks.py` green |
| 5 | The Actions minutes quota read and logged (D-483): done October 29, 2026 from Casey's billing page (3,000 included minutes a month, about 430 used in October; D-494, `kit/pacing.json`) | Claude (done) | Decision entry with the figure and the pacing |
| 6 | **D-486** runner live: done October 29, 2026 on the build-optimization PR (`python3 -m runner`, the GitHub `Env`, `runner_sha` on state commits, `reviewed_sha` gating of `auto-pr`, auto-merge turned on by the runner, the merge trigger on `backup-runner.yml`, the red-`main` protocol with its drill, `scripts/stage_exit.py`, per-attempt history, the deviations register, `scripts/check_state.py`, the lease on `claude/lease`, pacing with `scripts/pacing.py` and `scripts/quota_probe.py`) | Claude (done) | Drills, runner, pacing and probe tests green; `--dry-run` idle against the live repository. **Open:** one rehearsal cycle under Casey's token (item 3), the real plan limits written into `kit/pacing.json`, and the usage endpoint's shape confirmed by that rehearsal |
| 7 | **P-1** plan change: done October 29, 2026 on the same PR (D-485): prompts carry requirement, test, decision and cited text with byte-based budgets; 41 tasks split into 83 parts (T175 to T216), T217 added; the validator's new checks; the 26 testability rewrites; the 10 brief lines; photos in object storage; the PII scanner's email and image rules; the threat model's inbound-email boundary | Claude (done) | `validate_tasks.py` 0 errors, `gen_prompts.py --check` 0 problems, `trace_spec.py` clean |
| 7a | Expertise files `docs/brains/` (D-487) and the 39 requirements adopted from them (D-490, CON-036, TXT-043 to TXT-046, TERMS-029 to TERMS-032, FEE-047 to FEE-053, SEC-049 to SEC-051, A11Y-025 to A11Y-035, BIZ-055 to BIZ-057, OPS-044 to OPS-047, WORD-030, PICK-057; T218 added) | Claude (done) | Every brain principle carries a source URL or `[inferred]`; `trace_spec.py` clean on the new requirements; R-19 open for the packs outside the repository |
| 7b | Build-loop optimizations (D-489): the merge trigger, compile-only-when-code-changed in `Ci`, the Rust skeleton trial folded into T009, T012, T168 and T169 (D-488) | Claude (done) | `docs/audit/process-review-2026-10-29.md` section 6 holds the measured figures |
| 7c | Pre-build sweep (D-491): every task prompt cold-read in build order by independent reviewers, five times (542 findings over the five passes, 90 of them tasks a worker could not have finished as written), every one repaired at the graph level; the most frequent defect shape (a test case on a task that cannot write it) is now validator rule V11 (D-492) and the crate-before-manifest shape rule V12 (D-493), and the second edition of the expertise files is folded into the spec (22 new requirements, 29 rewrites, D-492); a second Rust trial of the roles, the worker loop, the rules bridge, the migration checks and the Docker image folded in | Claude (done) | `docs/audit/prebuild-sweep-2026-10-29.md` and `docs/audit/rust-trial-2-2026-10-29.md`; `validate_tasks.py`, `gen_prompts.py --check`, `trace_spec.py` clean |
| 8 | Hand-run test, re-plan pass, Gate P | Casey | The test is dropped as a gate (D-495); Gate P opens on Casey's `approved to build` reply on issue #24 |
| 9 | Re-issue this file as READY: done October 29, 2026 (D-495) | Claude (done) | Every Critical and High risk closed or accepted in writing in D-495 |

## Stage task lists, section 3 rows before D-7354 (verbatim)

- **1. Twin and catalog** (11 tasks: T002 to T008, T154, T167, T170, T172)
- **2. Core, cards, quote page, pick** (77 tasks: T009 to T057, T152, T153, T156, T163, T168, T169, T173, T175 to T187, T208, T213, T217, T219, T220, T223, T226, T227)
- **3. Money** (25 tasks: T058 to T075, T094, T188 to T190, T192, T224, T225)
- **4. Calls, checks, portals** (93 tasks after D-1739, D-1761, D-1788, D-1835 and D-1866: T076 to T093, T095 to T100, T147 to T150, T155, T157, T162, T164, T165, T191, T193 to T199, T207, T209, T212, T214, T215, T228, T230 to T232, T248 to T290)
- **6. Real sandboxes and the test site** (26 tasks: T129 to T144, T159, T171, T234 to T239, T242, T243)

## Section 2 evidence rows as of October 28, 2026 (verbatim)

| Area | Evidence | Result |
|---|---|---|
| Inputs frozen | `sha256sum -c kit/sources.sha256`, 104 files | pass |
| Requirements traceable | `scripts/trace_spec.py`: 674 requirements (664 live, 10 withdrawn), 0 errors | pass |
| Requirements → tasks → tests | `scripts/validate_tasks.py`: every live requirement, every TD entry (332) and every journey (J1 to J4) owned by a task; withdrawn IDs rejected; 0 errors | pass |
| Requirements → test design | every live requirement appears in a test-design row or the accessibility table (WORD-029 through TD-OPS-20's docs test is the one process-class item) | pass |
| Task prompts current | `scripts/gen_prompts.py --check`: 166 prompts, 0 problems | pass |
| Blueprint locked | `scripts/check_plan_lock.py` | pass |
| Governance rules from `main` | `.github/workflows/governance.yml` (first run on this PR) | pending E-2 to become required |
| Per-change rules | `scripts/check_pr_change.py` on this branch | pass |
| Tooling tests | `pytest tests`: 380 before this audit, plus the 23 added here | pass |
| Rust path in `Ci` | D-476 spike: fmt, clippy, build, test against Postgres, audit, deny, 12 minutes | pass (1 crate only; see R-01) |
| Rust design reviewed | Independent review of every pin and the layout; eight design defects found and decided (D-481) | decided on paper, unproven until T009 |
| Runner rehearsed | K9 (D-171): one task passed end to end, one failed and never merged, one double-triggered and resumed after a simulated usage limit; paper rehearsal D-472 reached "Finished" | pass |
| Independent review of this audit's own PR | 16 defects found in the audit's changes and fixed (D-484) | pass |
| Fresh contradiction sweeps | D-477, D-478: 27 conflicts found and fixed by an independent Opus sweep; this audit's five reviewers' findings in `docs/audit/` | see the audit |
