# T533 attempt-4 repro (helper, 2026-12-10 11:40-12:15Z, local only, nothing committed or pushed)

Tree: /tmp/claude-0/wt-t533 = 747645058d + `git merge origin/main` (c4800c16; clean, no conflicts; uncommitted)
+ `docs/handoff/drafts/T533-REPRO3/T533-spec.patch.txt` (J1 first), applied cleanly with `git apply` (+10 -6).
Diff vs origin/main: T533-final.diff (docs/decisions.md +4, tests/e2e/j1_j2_web_email.spec.ts +599 new file).

Env: Postgres 16 (was down; started, trust on 127.0.0.1/::1, roles and askhava_ci already present, no pgsetup migrations
since e2e_late makes its own empty DBs), CARGO_TARGET_DIR=/tmp/claude-0/target, CARGO_BUILD_JOBS=2, npm ci + build,
stripe-mock on 12111, untracked tests/e2e/local.config.ts (executablePath only).

## Results

| Run | Result |
|---|---|
| static | `npx tsc --noEmit -p .` clean; eslint on the spec clean |
| run1 `e2e_late.sh j1_j2_web_email j1_full j2_full` (e2e_late.log) | web-email 8 pass / 1 FAIL (J2); j1_full 1/1 pass (96 s); j2_full 1/1 pass (452 s) |
| diag1 (web-email, + DIAG prints) | 9/9 pass |
| diag2 (web-email x3, + DIAG prints) | 9/9 pass each |

## run1 J2 failure

`expect(locator('main')).toBeVisible()` failed at spec :30 (scanPage) via axePage :58 / DRIVE.press :85 / emailPick :261
(the first press after `p.goto(BASE + j.path)` with `j.path = newestQuoteLink(...)`). Page had no `main`.

Likely cause (inferred, not caught in the act): the quote link read by `newestQuoteLink` (spec ~:239-251) was revoked by a
later re-issue before the goto. A revoked/unknown token gets a bare 404 with no `main` (`app/portals/src/quote_page.rs:555-573`,
`respond`: "a bare 404 for None"). diag1 J1 shows re-issues 5 s apart right at the drain (`jobs.quote_token` issued
00:03:07.627 and 00:03:12.126 app time), so a read between them gets a link that dies. `newestQuoteLink` only waits for
`messaging.email_outbox` queued/sending rows and `messaging.email_due` tasks; a link-issuing task (issue at send time:
`app/intake/src/job_texts.rs:554,818`, `app/intake/src/replies.rs:828`, `app/picks/src/service.rs:492`) that has not yet
queued its email is not waited for. Owner: T533 (its own spec). Fix idea: after the drain, poll until the job has no due
undone task, or goto the link and on 404 re-read the newest delivered link (bounded retry).

Flake rate observed: 1 fail in 5 runs.
