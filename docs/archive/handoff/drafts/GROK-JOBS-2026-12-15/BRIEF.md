# Grok jobs, December 15, 2026 (Laftly, repo casey451/askhava)

Two read-only jobs. Use the repo through your GitHub connector, branch `main` (head ad4bc08 or newer). Do Job 1 first.

Rules for both jobs:
- Read only. Change nothing, and never ask for or print a secret value.
- Cite file:line for every claim.
- Mark anything you could not check as UNVERIFIED.
- Return one Markdown report with a section for each job.

---

## Job 1: GROK-ACCOUNTS-1, a verified account setup list for the account checkpoint

Goal: a checked, ordered list of the accounts Casey must set up at the account checkpoint (gate task T127, GitHub issue #2079).

Read:
- `docs/account-checklist.md`
- `docs/handoff/drafts/AUDIT-E-accounts/NOTES.md` (an unverified draft from an earlier session)
- `BUILD_BRIEF.md` lines 174–199 and 540–552, including the rule "no live Railway project, keys or phone numbers before Gate C"
- `docs/PREBUILD.md` lines 225–260
- `kit/tasks.json`, tasks T127 to T139
- the settings code that NOTES.md cites: `app/core/src/settings.rs`, `app/adapters/src/config.rs`, `app/server/src/lib.rs`

Produce:
1. For each row of the tables in NOTES.md: CONFIRMED, WRONG or STALE, with the current file:line.
2. Every environment variable or GitHub secret that the code reads but `docs/account-checklist.md` misses, and every checklist item that nothing in the code reads.
3. The accounts needed **now** (at the checkpoint, before Gate C) and the accounts needed later. Put them in setup order. For each, give the exact GitHub secret names to create and the account mode (test, sandbox or live).
4. The Twilio path. Casey has **no Twilio legacy test credentials**. Say what T129 and T131 need, what the options are (for example test credentials on a new subaccount, a trial account, or Verify only), and what each option would change in the plan.

---

## Job 2: PF-GROK-7, a pre-claim check of task T1000

Task T1000 in `kit/tasks.json` (prompt `kit/prompts/T1000.md`) is titled "server, intake and site: the AI reading called from the verified web chat". It owns:
- `app/server/src/chat_codes.rs`
- `app/intake/src/web_dispatch.rs`
- `app/site/src/chat.rs`
- `tests/integration/tests/ai_wiring_chat.rs`

It builds on T299, which is in progress. Read T299's goal in `kit/tasks.json` and its work-in-progress branch `claude/wip/T299-a4`.

Report, each finding with file:line:
1. Every goal or acceptance claim that no longer matches the code on main.
2. Any file T1000 must change but does not own.
3. Whether its context budget is realistic.
4. Any consent, privacy or 911-hold rule the goal leaves open (INT-005, AI-008, TD-AI-24, TD-AI-25).

Label each finding RED (blocks the task), AMBER (should fix) or NIT.
