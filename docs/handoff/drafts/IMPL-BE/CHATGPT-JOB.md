# ChatGPT job IMPL-BE (T119): fix the four reviewer findings in the J4 outage journey

**This job needs code back: a patch file and a notes file (see Return).**

## Background

Laftly (Rust web app with Playwright end-to-end tests in TypeScript) connects homeowners with local businesses. Task T119 writes **journey J4**, the vendor-outage journey: Twilio, the email provider or Stripe fails, and the app falls back, retries or refunds correctly. The test runs against the real served app with stand-ins. Its prompt is `base/kit/prompts/T119.md` and **wins over anything here**.

Attempt 2 wrote the journey (`T119-a2-wip.diff`, against `main`; the files as they stand on that branch are under `base/`). Its Opus reviewer then found four problems, and the attempt ran out of budget before fixing them. `reviewer-findings.md` has them word for word:

1. **Privacy proof is incomplete.** `j4.ts:420-429` skips the web and worker logs and has no positive control. Use `journey_proof.ts`'s `logBoundary`, `captureLog` and `proveJourney`, as other journeys do. Only Sentry and the AI-stub input may be deferred (D-5712).
2. **Fake quote send.** `queueFirstQuote` (`j4.ts:162-173`) inserts a bare outbox row with an invented `/q/<hex>` link. Drive the real quote send instead: see `quoteFrom` in `j1_homeowner.spec.ts`, the `intake.request_job` row and the `job_texts` `first_quote` row. Then open the link that was actually emailed.
3. **Step 3 is missing its assertion.** At the 4-hour due time (`j4.ts:333-343`) the next-quote offer isn't asserted. Seed an alternative quote as `confirm_pay.spec.ts:92-95` does, then assert that `picks.pick` is `payment_failed`, the job is `quotes_ready`, and there is one `jobs.homeowner_text` task with template `pick_lapsed`.
4. **A check that can't fail.** The "no other number is used" check (`j4.ts:266`) passes trivially while the Twilio `suspended` fault is still set. Clear the fault after step 1 gives up, then assert that a later homeowner row stays unsent with zero attempts.

Also: the diff is 657 lines against T119's 600-line budget, so make it smaller where you can. Factor out repetition; don't drop coverage. The WIP also changed `kit/prompts/T915.md`, which T119 doesn't own: drop that change.

## Owned files (only these may change)

`tests/e2e/j4_outage.spec.ts`, `tests/a11y/j4_keyboard.spec.ts`, `tests/e2e/j4.ts`, `tests/e2e/webserver.ts`, `tests/e2e/intake_order_paths.spec.ts`. The other files under `base/` are read-only references.

## Rules

- **Never fake a journey step.** No SQL-seeded quote, pick or outbox row stands in for a step the app serves, no clock rewind, no loosened assertion. Seeding a precondition is fine where the prompt allows it (the alternative quote in finding 3 follows `confirm_pay.spec.ts`).
- Shared steps go in `j4.ts`, never in a `.spec.ts` (Playwright refuses to import a spec file).
- TypeScript strict and eslint clean. Fake data only (`+1202555xxxx` numbers, `example.com` addresses).
- Every assertion must be able to fail. For each new check, name in NOTES the wrong behaviour that would make it fail.
- Say "can't tell" in NOTES instead of guessing (for example a stand-in control call whose shape isn't shown in the package).

## Return (both required)

1. `T119.patch.txt`: one unified diff against the `base/` files (the WIP branch), with repo-relative paths.
2. `NOTES.md.txt`: how each of the four findings is fixed (file:line), the new changed-line count against `main`, and what you couldn't check.
