# AUDIT-D: pull T296, T934, T987, T982 forward into stage 5

Base: origin/main 215005f (detached worktree /tmp/claude-0/wt-auditD); PR #2018 branch claude/plan-d7034-ui read; state from origin/claude/kit-state kit/state.json (read only).
Not run: cargo build/test, clippy, Playwright, tsc. Only `git apply --check` (read only), greps and reads.

## Applies to all four (plan edit, not a task finding)

G1 (blocker if missed). `scripts/validate_tasks.py:1058-1072` ties stage to phase: stage "5" must be `"phase": 1` (they are phase 2 today).
Phase-1 tasks must be ancestors of the account checkpoint (`validate_tasks.py` ~994). That holds through T971 -> T698/T972 -> T126 -> T127.
Edit for each task: `"stage": "5"`, `"phase": 1`, and these deps:
- T296: `[]`
- T934: `["T912","T919"]` (both DONE)
- T987: `[]`
- T982: `[]`

Add `"T296","T934","T982","T987"` to T971 deps. Regenerate kit/prompts/T296/T934/T987/T982.md: each header says "phase 2, stage 6". The prompt bodies never cite T126 or T127.

G2 (minor). PR #2018 also rewrites T971 deps (+T806-T809, T818) and T126/T972 acceptance. Land after #2018 or fold the two together, or tasks.json and plan.lock will conflict.

G3 ownership: PASS.
- No in-flight stage-5 task, and none of T806-T809/T818 in #2018, owns any of the 9 files.
- T971, T698 and T972 own `app/` or `app/server/`, but they wait on T971, which will now wait on these four.
- Stage-6 co-owners are all downstream: T236 and T394 (models.rs), T988 (owner_reports.rs), T237-T239 and T142 (app/, tests/integration/tests/).
- No dependency on unfinished stage-6 tasks. No credential, vendor, sandbox or migration need.
- Code hunks of STAGE6-A T296/T934/T982 and IMPL-E T987 apply cleanly on 215005f (`git apply --check`). Only the docs, NOTES and CLAUDE hunks are stale, as expected.
- No owned or read source file changed since the drafts' base 90ceb774d.

## T296: PASS

- Cites check out:
  - service.rs:183 is `tokio::time::timeout(config.timeout(), run)`.
  - models.rs:29 has default 20; models.rs:128 has max 120.
  - adapter_calls.rs:164-170 pins 20 s, and T296 owns that file.
- Only app/ai and docs name the setting.
- AiConfig and read_intake are not used in app/server/src, so no served, e2e or twin path changes.
- Integration tests use `from_pairs([])` with instant fake transports (prop_prompt_injection.rs:277, ai_zero_retention.rs:66, inbound_scrub_context.rs:170).
- reply_budget's `query_scalar!` is the same SQL as adapter_calls.rs:214, so its `.sqlx` file exists.
- Budget fine (about 140 lines).

Minor: app/ai/CLAUDE.md does not name the setting today, so "update where it names" means adding a line (the draft does). No edit needed.

## T934: PASS (one minor)

- Cites check out:
  - NOTES.md:485 `(never 75)`; the highest is now 131.
  - T934.patch.txt:276 is the away_period `NO`.
  - KEPT_UNTIL_T919 is at age_stop_review_missed.rs:156.
  - v027 is at false_stops.rs:322.
- Unowned pins checked: age_stop_forms.rs:252,256 and integration/e2e phrase greps. Nothing in a relaxed form expects a stop.

1 (minor). `claude/wip/T919-a3` no longer exists on origin (ls-remote).
Edit the goal: "The retained branch `claude/wip/T919-a3` is reference only." -> "T919's merged code is the reference."

- 95% branch for this child-safety code is not enforced: coverage_floor.json has no floor for age.rs, so it is the reviewer's duty.

## T987: PASS (one minor)

- owner_digest_route.rs:99 already sends `sec-fetch-site: same-origin`, so it stays green unchanged.
- a11y page_states.ts:632-637 checks the page renders only.
- The test draft has no raw SQL, and the server dev-deps already include hmac, sha1, totp-rs and tower.
- `tests/integration/tests/digest_rows.rs` exists.

1 (minor). tests/e2e/j4.ts:306 opens `/owner/digest` with `page.goto`. That is typed navigation, so after T987 it no longer marks the digest opened. J4 asserts only `#digest-lines`, so nothing pins this. The worker should confirm no J4 or sentinel_j4 run then sees an extra digest reminder. No plan edit.

## T982: PASS (one likely-fail risk, covered by acceptance)

- owner_reports_served.spec.ts never requests `/owner/money/csv`; it uses a fresh signInOwner session.
- a11y fixtures.ts:48 treats the CSV as not a page.
- owner_reports_route.rs:42,83 reads the CSV after `owner_sign_in` at now, so the factor is fresh.
- `OwnerAction::DataExport` (owner_auth.rs:120) and `require_owner_step_up(conn, principal, (action, route), now)` (owner_auth.rs:607) match the goal.

1 (likely fail risk). The required `tests/integration` copy (IMPL-AB) has never been compiled or run (IMPL-AB NOTES.md.txt:3). The 4/4 results in acceptance were for the forbidden `app/server/tests` copy.
- `totp-rs` is missing from tests/integration/Cargo.toml.
- The #[path] pattern is proven by task_registry.rs:45-51.

Acceptance already covers both (add the dependency, PLAN GAP on failure). Optional edit: append "The IMPL-AB copy was never compiled; the 4/4 results are for the old location."

- No coverage floor for owner_reports.rs. The llvm-cov run is `--workspace`, so the integration test counts.
