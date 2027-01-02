# Build operator's log: pausing and resuming the build

For whoever restarts or runs the automated build. If you want to know what the product does and what is missing, read [status.md](status.md) instead. If you want to change the code, read [CONTRIBUTING.md](../CONTRIBUTING.md). Before restarting the build, read this page, then `CLAUDE.md` (the rules) and `AGENTS.md` (map and commands). Times are Arizona time (MST, UTC-7).

## 1. Where the build stands (December 31, 2026)

**Resumed on December 31, 2026 (D-7733).** Casey's words, 10:58 am: "Schedule a new session to resume the build". That is his go for `backup-runner` and `nightly-main` only; every stop in section 8 still waits for him. Where this page and D-7730 to D-7733 differ, those decisions win.

- **Order:** the 74 early war-games fixes (T1090 to T1155, T1191 to T1194, T1312 to T1315), then the retest T1156, then the rebuilt December 27 packs, then the check T1183, then the rest.
- **One lane** at first, measured again after 10 merges (`lanes_note` in `kit/runner.json`).
- **T1020** is queued, so skip the requeue in section 4. **T1023** is retired. **T511** is blocked on purpose.
- To see whether the build is paused now, look at whether those two workflows are enabled in GitHub Actions. This page can lag.

The rest of this section and sections 2 to 4 describe the pause of December 20 to 31. They apply again if the build is paused again.

**December 29 local review.** Snapshot b809a9cc7 (updated Dec 28 15:06 UTC) has 915 done, 111 queued, one skipped, one blocked and one owner wait. Against 1,059 plan entries there are 49 plan-only and 19 state-only IDs. T1011 is absent from state and must pass independent review and be recorded DONE before T127. T1020 is queued with intake off, so skip the requeue advice. Ignore retired T1023. T511 still lacks stage 6 proof. T507 and T625 now fit locally. Recheck at claim. See [draft gates](gap-amendment.md). The following counts and instructions are historical.

- **During a pause, only the owner restarts the build**, in their own words or with their own click in GitHub Actions. It was paused on December 20, 2026, so that reported bugs could be fixed first. That fix phase finished on December 25 with #2445.
- 915 tasks are done, 112 are queued, 1 is blocked (T511) and 1 waits for the owner (T127, the accounts). The last build task to merge was T1000 (#2234, December 20). On December 27, 40 tasks for contact sharing and customer accounts (T1031 to T1070) joined stage 6 and T403 was retired (D-7705, D-7706; start at `docs/accounts/README.md`).
- Work since then is ordinary pull requests, each merged with its checks green: first the fixes, now making the repository readable for an outside engineer.
- When it runs, the build runs on GitHub Actions: the `backup-runner` workflow claims a task per free lane, a worker builds it, a separate reviewer checks it, the runner tests it and merges it. `nightly-main` runs the nightly suite on `main`; it is off during the pause and last ran on December 19. State lives on branch `claude/kit-state` and is written only by the runner (`python3 -m runner ...`).
- How it was paused (Fable's ruling, checked against the runner code): the `backup-runner` and `nightly-main` workflows were disabled in GitHub Actions after T1000's PR had auto-merge on, and T1000 then merged and was marked DONE with `python3 -m runner --resolve-merges` (which never claims or smokes). There is no in-repo pause switch: `lanes` below 1 is read as 1 (`runner/__main__.py:413`), `build_hold` is only Gate P's and holds only T### tasks, and the `backup_runner` flag lives in kit-state with no CLI.
- **While paused, never run a plain `python3 -m runner`** (a full cycle claims work and can start FIX-MAIN). Read-only status: `git show origin/claude/kit-state:kit/state.json`.

## 2. Rules for changes made during the pause

- Never edit `claude/kit-state`, `claude/lease` or `claude/wip/*`.
- Avoid locked files (`kit/plan.lock` lists them, including `CLAUDE.md`, `kit/runner.json`, `docs/governance.md` section 1). If one must change, rewrite the lock (`python3 scripts/check_plan_lock.py --write`) and log a `docs/decisions.md` entry, or `Ci` and `Governance` fail.
- Decision numbers come from `python3 -m runner --reserve-decision --reason "..."` (it only reserves a number; it claims nothing). `docs/decisions.md` is append-only.
- Never weaken a test. A test that is wrong changes only with a logged spec change (`CLAUDE.md` rule 6).
- Fake data only in code, tests, fixtures and logs. No secrets anywhere.
- Every fix keeps `main` green: `Ci`, `Twin`, `Ally` and `Governance`.

## 3. The fix phase (finished December 25, 2026)

The owner paused the build so that reported bugs could be checked and fixed first ("Fix everything", December 23). Outside AI tools had read the code and filed reports. Each report was checked against `main` before anything was changed, because many were wrong, repeated or already fixed.

- **Outcome:** the work ended with #2445. Issue #2213 is the working board; the later comments there hold the outcomes, so its older totals are out of date.
- **How fixes were made (D-7631):** one pull request per module or per root cause, a test that failed first, and a separate review. Anything touching money, consent, quiet hours, contact details or a migration went alone.
- **Still true:** a bug that is found later is fixed the same way, following `CONTRIBUTING.md`.

## 3a. Rules left over from the fix phase

**The clean-up of December 23 is finished.** The rename is done (D-7603), and no more long files are split before the build resumes (D-7627): a task that owns a file at its ceiling also owns the folder beside it. The portals and site files wait for the site redesign. Moving history out of `main` must leave every file that a queued task reads where it is. On December 26 the papers that nothing names moved to `docs/archive/` (`docs/handoff/INDEX.md` lists the hand-offs). How it went is in `docs/archive/reviews/cold-start-drill-2026-12-23.md` and D-7616 to D-7631.

**Two rules for every change (D-7613).** No code file may pass 800 lines, and the files listed in `CEILINGS` in `scripts/check_file_size.py` may not pass the length given there: put new code in a new module. A new migration takes the next free number below 0281, because queued tasks hold 0281 to 0292.

## 4. Held items to pick up on resume

- **T1020** (runner: Hermes HX tasks in the cycle) was BLOCKED on a plan gap. The plan fix, D-7471, merged on December 21 (#2354): T1020 wires everything with the `hermes_intake` switch off, and **T1025** turns it on. (T1024 is a different task, the check on the optional leaving reason.) On resume, if kit-state still shows T1020 as BLOCKED: `--requeue T1020 --plan-fix D-7471`.
- **T1023** (harness, D-7464) is retired by D-7654: D-7647 already made its fix and its test. kit-state may still list it as QUEUED; the claim check refuses it, so nothing is to be done.
- **Known gap** (Fable, D-7464): when a reviewer-approved attempt's hand-in smoke goes red and the task is requeued (not BLOCKED), the runner keeps no WIP (`runner/cycle.py` `_ending_kind`). Plan it if another reviewed attempt is lost this way. A related loss: a WIP save is skipped when the PII scan matches a test's fake sentinel data (T1000 attempt 1, `wip_skipped`).
- PR #2231 (D-7465, a T1000 cite) was closed as moot: T1000 is DONE.

- **New website copy** (Casey approved the slogan "Good work starts with a good fit." on Dec 21, 2026): the words are in `docs/brand/WEBSITE_COPY.md`, which lists the rule changes (section 15) and the order of work with files and tests (section 18). **On hold: do not put it on the site yet.** Casey said on Dec 21, 2026 that a UI rework comes first and this copy is being kept ready for it. When that starts, it needs a plan change first (WEB-004, WORD-024 and others). Rule change 4 (BIZ-030) waits for a legal read.

## 5. Still to do before the accounts

1. The old-name sweep is done (D-7603): one pull request ran `scripts/old_brand_rename.py --apply`, so there is no T1010. **T1011**, the repo-wide guard, is queued for the runner, and T127 waits for it. Until T1011 is DONE, run `python3 scripts/old_brand_rename.py --check` on `main` after each merge; exit 1 means an old name came back.
2. The account checklist plan PR (`docs/handoff/2026-12-16-1230.md` "Accounts": Lob, UptimeRobot, Claude Console and about 20 missing settings in `docs/account-checklist.md`).
3. Tell Casey the account checkpoint is reached.

## 6. The account walkthrough (Casey's own step, never delegated)

- Start from issue **#2079** and the open **Twilio-path question** (one trial number vs the 10-number pool that needs a paid account). One account per message, phone-friendly, wait for his reply.
- Test accounts go in Casey's own name; the LLC, EIN and carrier texting registration are only for Gate C. Resend and SendGrid need laftly.com DNS records.
- Never create accounts, accept terms or handle secrets for him.
- He clears the checkpoint by commenting "accounts done" on #2079 **only after T1011 is DONE**; tell him when he may.

## 7. Resuming the build

1. `main`'s head has `Ci`, `Twin` and `Ally` green, `bash scripts/smoke.sh` green, and `python3 scripts/check_plan_lock.py` matching.
2. The files in `CEILINGS` (`scripts/check_file_size.py`) that queued tasks own are split, or each such task has in its `owns` a new module path or the file's own folder (`x/` beside `x.rs`, D-7627). Otherwise a task can need more lines than its file has left, with nowhere allowed to put them.
3. Re-enable `backup-runner` and `nightly-main` in GitHub Actions (Casey's click, or his named words to an overseer).
4. The overseer watches the first cycle; then the held items in section 4.
5. ROC list imported on the test site before anyone tries the business sign-up there (`licensing.list_import` holds a row with source `roc`). Until then every sign-up in a licensed trade answers 503, its number kept and bound at that browser's next step once a list exists (D-7682).

Two late tasks measured over their context limit on December 23: T507 (48% of 45%) and T625 (73% of 65%), because the crate notes grew. The runner holds them by itself; split each by crate when it is next in line, not before, since the notes will have changed again. T511 is BLOCKED on purpose: it waits for stage 6's proof, and since D-7704 only T143 waits for it.

## 8. Never (without Casey's explicit go)

Nothing live: no sign-ups, purchases, outreach, publishing, real texts, charges or production deploys. Never push to `main` from the runner's lanes, force-push, clear a lease, or weaken a test. Casey's own stops: hands-on tasks, the account checkpoint (and the Twilio path), real texts to his phone, the laftly.com go, Gate C and the first live charge, and the T243 war-games go.
