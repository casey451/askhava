# T533 repro (helper agent, 2026-12-08, local only, nothing pushed or committed outside the worktree)

Tree: `/tmp/claude-0/wt-T533repro` = `refs/keep/T533-a2` (d13e189) + `git merge origin/main` (dc28d19). The merge was clean and is a local commit in the worktree only.
Env: Postgres 16 (pg_hba 127.0.0.1/::1 trust), `pgsetup.sh`, `CARGO_TARGET_DIR=/tmp/claude-0/target` + `target` symlink, `cargo build -j 2`,
`npm ci`, `npm run build`, stripe-mock v0.206.0 (GitHub release binary, same tag Ci pins) on 127.0.0.1:12111, untracked
`tests/e2e/local.config.ts` (only `launchOptions.executablePath` = /opt/pw-browsers/chromium_headless_shell-1243/.../chrome-headless-shell).
All runs: `E2E_CONFIG=tests/e2e/local.config.ts scripts/e2e_late.sh <spec>` (own DB, own clock, Ci's order). Fake data only.

Untracked local-only files in the worktree (not deliverables): `tests/e2e/local.config.ts`, `tests/e2e/j1_j2_web_email_verify.spec.ts`
(the patched spec plus diagnostics and two LOCAL-ONLY relaxations, (a) and (b) below, used only to reach later steps).

## Results

| Run | Spec | Result | First failure |
|---|---|---|---|
| run1 | a2 spec as is | J1 FAIL, J2 FAIL (7 scan tests pass) | both: axe `incomplete` color-contrast at 320px on /request (spec :67), finding (a) |
| probe1-3 | a2 + diagnostics | FAIL | (b): `quotes.job_card` = 2 (J1) / 1 (J2) before SEND (a2 spec :187); then spec's own `preProof` web-log marker missing |
| verify1-8 | patched spec, local relaxations of (a) (b) | progressively further | see "Further failures" |
| final | `e2e_late.sh j1_j2_web_email.spec.ts j1_full.spec.ts j2_full.spec.ts` (final helpers + patched spec) | web spec FAIL (exit 1, 89 s), j1_full PASS (101 s), j2_full PASS (452 s) | web spec: J1 and J2 stop at (a), axe incomplete at 320px on /request, as in run1 |
| regress | `e2e_late.sh j1_full.spec.ts j2_full.spec.ts` (helpers mid-version) | both PASS (97 s, 455 s) | |
| tsc/eslint | `npx tsc --noEmit -p .`; `npx eslint` on the 3 files | clean | |

## Claimed causes

1. CONFIRMED, and deeper than reported: `j1_full.ts` `webMarker` (:715 on main) is `"request_id":"<private trace>"`, a UUID only `postForm` sends. But
   even the spec's own trace (sent as `x-request-id` on every page request, spec `startProof`) is never in the keyed-web log: the request span
   (`app/core/src/logging.rs:195-206`, `app/server/src/lib.rs:811`) only appears on lines emitted inside it, and the web-and-email journey's
   routes (chat, quote page, pick, portal, Confirm) emit none. Across 3 full runs, the only log lines carrying a span were J2's
   `auth_failed` on `/b/sign-in/{token}` and one `webhook_signature_failed` (decisive-lines.txt). The spec's own `preProof` failed with
   "journey proof: expected log activity missing" at its keyed-web `captureLog`. So no positive keyed-web marker exists for these journeys:
   the web log vector can only be narrowed (as j2_full's `PAID = [undefined, ...]` already does, residual T958) or the app must log a
   request-scoped line (new predecessor). Worker markers are real and positive (task run lines; J1 passed `capturePreRelease` with
   the worker marker `kind='intake.cards_approved'` once the web capture was skipped).
2. CONFIRMED: `j2_full.ts:533` `PICKED[0]` = `"route":"/webhooks/twilio/sms"`, used by `pay` (:265). A quote-page pick posts no Twilio form.

## Helper patch (T533-helpers.patch.txt, against origin/main; defaults unchanged)

- `j1_full.ts` (+40 -12): `ProofState.webActivity?`; `webMarker` returns the override when set, else today's request-ID marker;
  exported `webActivity(j, marker | undefined)`; `capturePreRelease` and `paidProof` skip only the keyed-web capture when the marker is
  `undefined`. `openBusiness`: only emails and Verify codes sent on this visit (new `verifyStarts`, T956's attempt log), and a code sent
  by Verify's email channel (a member with no texting line, as j2_full's own `signInByEmail` reads it, j2_full.ts:365).
  Needed because the J2 business (signed up in the journey) already holds a used sign-in email and a used Verify code on the record
  phone: before, `openBusiness` typed the stale signup code (auth_failed), and no "sign-in code" email exists for it.
- `j2_full.ts` (+9 -3): `pay(j, drive, picked = PICKED)`; exported `PICKED_ON_PAGE = [undefined, '"kind":"picks.pick_made"']`.
- Both docs say `D-####`: replace with the reserved number.
- Default behaviour: SMS journeys never call `webActivity` and `pay` defaults to `PICKED`; for seeded T222 businesses a sign-in code
  comes with a new Verify start, so the same code is read. Proved by j1_full and j2_full passing (regress and final runs).

## Spec patch (T533-spec.patch.txt, against refs/keep/T533-a2; +17 -6)

`j1.webActivity(j, undefined)`; `j2.pay(j, DRIVE, j2.PICKED_ON_PAGE)`; the spec's own `logs()` captures the worker log only (same
narrowing); name-and-address typed as the shared SMS helpers type it (`${name} ${address}`; with a comma the vault stored
"Kestrel Fernwick," and `capturePreRelease`'s exact vault sentinel failed); `dropClientIp(page)` before `j1.pay` (j1_full's
`replayPayment` posts through the page's request context, whose `x-real-ip` made `/webhooks/stripe` answer 403
`webhook_signature_failed`, SEC-049; j2_full already uses `fetch` for this reason).

## Finding (a): axe "incomplete" color-contrast at 320px on /request: APP DEFECT (reflow), not an axe limitation

Every `.said-ours` node: "background color could not be determined because it partially overlaps other elements". Geometry: the
transcript `ol` is 280px wide but its single grid track is 849-852px, every `li` 852px wide, `documentElement.scrollWidth` 873 at a 320px
viewport (horizontal scroll, WCAG 1.4.10 Reflow). Cause: `app/site/static/site.css:721-722` (`ol:has(> .said-ours ...) { display: grid }`,
items `max-width: none`, no `min-width: 0`/`overflow-wrap`), so an unbreakable token sets the track width. The measured min-content item is the
TXT-032 web line with the full quote URL (`https://laftly.com/q/<64 hex>`, `app/site/templates/request.html:60` renders it as text). In J1 the
overflow appears earlier (at the "Nothing else" turn), so another long token in the transcript window also does it. Fix belongs to the site
crate's owner (e.g. `minmax(0, 1fr)` track or `overflow-wrap: anywhere` on `.said-ours`); the spec's incomplete check is consistent with
`tests/a11y/fixtures.ts:33` (REVIEWED_INCOMPLETE empty) and must stay. Side note: every reply renders "Laftly: Laftly: ..." (template text
already starts with "Laftly:" and request.html:60 prefixes `{{ brand }}:`).

## Finding (b): request sent before SEND after the email-updates answer: APP (clock composition), spec is right

Audit shows `intake.card_auto_sent` (system actor), not `intake.card_approved`: the 30-minute auto-send timer fired. Timer
`intake.page_card_timer` run_at = card render + 30 min computed from the turn's `received_at`, which the site chat takes from
`Timestamp::now()` (system clock: `app/site/src/chat.rs:851`, also :718, :768, :934, :964), while the worker judges it on the advanced
test clock (D-5836; `docs/architecture.md:197` lists the routes on the injected clock, and the web chat is not among them). J1's
`seedHvac`/`importRoc` and J2's `daytime`/signup move the clock forward before intake, so the timer is already overdue when the card shows
(probe2: J1 run_at 20:56:25, app clock 21:00:22; J2 run_at 20:57:33, clock 00:05 next day). It is intermittent (it hit in 4 of 8 runs,
depending on how far the ROC slot advance moved the clock). Spec lines it tests: INT-050 (`docs/spec/intake.md:54`, "never holds the card:
the card's 30-minute wait starts at its render") and the step table rows 11a/12 (`docs/spec/intake.md:73-74`, SEND or 30-minute auto-send).
Production is unaffected (one clock). Options: (1) narrow app predecessor: the web binary passes its composed clock to the site chat so
`received_at` and every chat timestamp use `TestControl::clock()` (like T849 did for the pick flow); (2) spec-only workaround: none found; the clock is forward-only
and each journey must advance it (ROC slot, daytime, digest slot) before or during intake; (3) accept auto-send in the
spec: would drop the SEND assertion (weakening, rejected). Recommend (1).

## Further failures found after the helper fix (each with evidence in decisive-lines.txt / verify*.log)

- (c) J1, after a correct paid release: `messaging.outbox` holds `whos_calling|queued|homeowner` for her contact (never sent;
  `sentTexts` empty). The spec's `closingChecks` (`count = 0`) and `zeroTexts` (queued IDs unchanged) fail. Producer
  `app/calls/src/whos_calling.rs:193-245` enqueues after `send_window` though the request has only a `web_chat` consent record
  (D-5848: one predicate, an `sms` consent record for this request's conversation, decides every request text and the enqueue guard;
  TXT-021 stops all homeowner texts while texting is off). Looks like an app enqueue-guard gap; acceptance M11 requires no new queued
  carrier texts, so the spec is right.
- (d) J2 Confirm press: "This pick can't be confirmed anymore. Nothing was charged."; pick `cancelled/ineligible`. `check_at_confirm`
  (`app/picks/src/confirm.rs:195-219`) needs the business's latest ROC check under 24 hours old at the app clock; the J2 web journey moves
  the clock about 27 hours after sign-up (clock 2026-12-10T00:05Z, business created 2026-12-08T21:25Z). Spec-side: keep J2 within 24 h of
  its licence check or let the daily ROC run refresh it (as `j1_full.importRoc` does). T533's own work.
- (e) Flaky: once, the quote link from her update email answered 404 (two `quote_token_issued` per job; re-issue revokes the older
  token, `app/jobs/src/quote_token.rs:1-9`); in later runs the email's token was the live one. Watch it; read the newest /q/ link just
  before use.
- J2 `hold`/`away`/`busy`/`pause` action links: not reached with a passing Confirm yet, so unverified.

## Residual risks

- Narrowing the keyed-web log vector for web journeys is a judgment call under D-6333 M04 (logs are a TD-PRIV-02 surface). Evidence
  says there is nothing to capture; if Fable rules it in-scope privacy evidence, the alternative is an app change that logs one
  request-scoped, non-PII line per chat turn or pick.
- (a), (b), (c) need app changes outside T533; (d) and (e) are spec work. T533 cannot pass until (a), (b) and (c) are fixed.
- Local stripe-mock is the release binary, not Ci's pinned image digest.
