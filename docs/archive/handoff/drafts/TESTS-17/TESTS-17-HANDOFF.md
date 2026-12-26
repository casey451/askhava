# TESTS-17 — T533 / T119 pre-claim test drafts

**Disposition: partial implementation; not CI-certified.** All five owned paths are supplied as complete files. Use the package as a starting point for the claim workers, not as passing or complete acceptance evidence. No application, migration, or other non-test file was changed. All data is synthetic. Tests intentionally retain real assertions at known missing seams rather than ignore or fake success.

## Coverage / execution matrix

| Task | Test fn / step | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T533 | D-4258 exact closed scan list | Forbidden intake/pick wording | Existing pick_forms.spec.ts list | Exact four literals | Pins existing source list |
| T533 | D-4258 planted wording: What time… | Negative control | Browser main | Detected | Synthetic content, scanner only |
| T533 | D-4258 planted wording: Your call window | Negative control | Browser main | Detected | Scanner only |
| T533 | D-4258 planted wording: Who will let… | Negative control | Browser main | Detected | Scanner only |
| T533 | D-4258 planted wording: Is there a lockbox? | Negative control | Browser main | Detected | Scanner only |
| T533 | D-4258 planted wording: Call window… | Case-insensitive negative control | Browser main | Detected | Scanner only |
| T533 | D-4258 planted wording: They never see your number. | Positive control | Browser main | No violation | Scanner only |
| T533 | TD-TXT-15 J1 web chat… / webStart, webIntake | Safety, Verify, consent, fixed bank, email, SEND | Owner controls, served web chat, database | 911, web_chat consent, email channel, dispatch only after SEND | T875/T860/T801 prerequisites; photo upload not covered; bank/card ordering requires execution |
| T533 | J1 / quoteByPortal | Eligible HVAC businesses, note rejection | Email card and real business quote forms | Two quotes; contact leak rejected | Coverage of ineligible candidates incomplete |
| T533 | J1 / emailPick | PICK-029; explicit share; wrong/correct code | Real quote page and Verify | No early pick; correct email code produces one pick | BLOCKED: email Verify destination and attempt-history seam |
| T533 | J1 / closingChecks, zeroTexts, scanDocuments | Confirm, fee, release, audit, no carrier text/business call, wording and vault | Portal/payment, provider log, DB, HTML | One charge/release, matching transition audit, zero new carrier text, no forbidden wording or DB plaintext | BLOCKED: no process log seam; day-three check-in and actual masked-call path not covered; intermediate non-navigation HTML not scanned |
| T533 | TD-TXT-15 J2 Verify identity… / signup, activate, webIntake | Business onboarding and plumber request | TESTS-13 shared journey draft, served pages | Email identity, active business, email channel | Dependent on unlanded T851 draft and T916; identity-letter alternative not covered |
| T533 | J2 / quoteByPortal, emailPick, hold, pay, statement, availability | Quote, email pick, HOLD, Confirm, statement, Away, Busy, Pause | Emitted secure email links and portal | No pick until valid code; persistent control state and one release | BLOCKED: email Verify and missing emitted action links; masked calls/check-ins not completed |
| T533 | J2 / closingChecks, zeroTexts, scanDocuments | TD-TXT-15, TD-PRIV-02, D-4258 | Actual outbox, stand-in, status audit and served HTML | Zero new carrier sends, one charge/release, no DB sentinels | No Verify attempt log; no process log seam; no full run |
| T119 | J4 vendor outage… / step1Retries | TXT-014/015; 21606, 10/20/30 minute retries, email and callback | Signed inbound, fixture outbox, real worker and clock, portal | Four failures, one fallback per branch, portal quote link | BLOCKED: portal notice rendering missing; fixture enqueues directly, not production quote enqueue/idempotency-key path |
| T119 | J4 / step2Suspension | TXT-022/023/024, WEB-007/009 | Owner action, public banner, safety, digest, channel switch | Suspended line, live safety, callback count, texting off | BLOCKED: banner role absent; ordinary intake checked later, not at this exact stage |
| T119 | J4 / step3Stripe | FEE-016/018/021; outage, 4h expiry, late webhook replay | Real Confirm and clock, provider confirm, signed webhook | No release, terminal timer, one refund and alert | PLAN GAP candidate: sticky 503 also blocks intent creation; fixture lacks established provider intent; next-quote offer not implemented in draft |
| T119 | J4 / step4Ai | INT-021/003; AI 529 and safety | AI fault control, served web chat and Verify | Fixed question bank and urgent safety | BLOCKED until T299: actual AI call count and 30-minute dispatch behavior not proven |
| T119 | J4 / step5Recover | Recovery, FEE-029, D-5657 | Owner restoration, real clock/reconcile, outbox | Working line, reconcile checkpoint, no new text rows in web mode | Existing pre-switch messages may drain on restore; recovery proof incomplete until CI |
| T119 | J4 / closingChecks | TD-PRIV-02, no duplicate sends/charge and refund | DB, provider charge list, dump excluding vault | Zero net fee, no duplicate outbox key, no plaintext phone in dump | Audit count is not full transition equivalence; no process log coverage or exact provider refund proof |
| T119 | A11Y-005/021 J4 keyboard journey… | Same outage journey, keyboard navigation, focus and axe | Shared J4 driver, existing J3 keyboard pattern | Tab-driven controls, axe at 320/768/1280 | Owner authentication / fixture setup may use shared non-keyboard helpers; final pages not exhaustively scanned; same functional blockers |
| T119 | webserver.ts / keyedEnv | Keyed worker homeowner sender | Existing server configuration | +15005550006 configured | Full existing file retained; only setting/comment added |

## Dependencies and ambiguities

- `kit/prompts/T533.md:9` and `kit/prompts/T119.md:9` describe the compound journeys, rather than independent unit tests. The draft uses journey steps to retain state across phases. Earlier failures will prevent later assertions from running.
- `docs/spec/intake.md:54,73` (INT-050/D-5997) specifies update choice in the same reply as the card, nonblocking; apply that current rule instead of inferring an older T863 interaction. Confirm the exact web UI sequence when T875/T860/T801 land.
- `kit/prompts/T533.md:59,62` (TXT-034/PICK-029) requires conversation-supplied email and no text for a pick. `stand_ins/twilio.py:367–375` only accepts E.164 destinations and stores code, not channel/attempt history. The draft explicitly requests the email code; it does not replace it with a phone code. Provider-level negative Verify assertion needs a new seam. Initial phone verification and ordinary text delivery are distinct; no claim of zero Verify SMS during intake.
- `app/picks/src/handlers.rs:109`: confirmation notice/link availability needs checking when the delivery path lands. Do not manufacture authorization tokens to bypass the missing email links.
- `app/portals/templates/homeowner_home.html:65`: current homeowner page lacks the required fallback quote-link rendering. `app/site/templates/site_layout.html:15`: site banner has no status role. Tests assert the expected UI rather than accepting the gap.
- `stand_ins/server.py:326–335,480`: sticky Stripe unavailability affects the provider endpoint family, including creation. Need to establish the intent before activating the fault, if the real public flow supports it, then prove next-quote offer and actual provider refund. Whether this is a genuine plan gap cannot be established without execution.
- `docs/handoff/drafts/TESTS-13/`: the shared J1/J2 helper files are drafts and not landed at the imported paths in the supplied repo. Resolve those dependencies before running. No new copies of unowned helper files are shipped.

## Validation and next actions

- Syntax parse with the available TypeScript compiler: zero parse diagnostics across the five files. This is **not** `tsc --noEmit`, ESLint, a Playwright execution, or a database/provider validation. Project node_modules and psql are not installed in this environment. No test pass counts are claimed.
- Run the project TypeScript check and ESLint after the TESTS-13 dependencies land, then run the two E2E specs and keyboard spec in the repository's existing keyed configurations. Check helper signatures, route selectors, constraint values, time alignment and actual provider logs. Shared helpers and SQL interpolation follow the supplied TS/psql harness rather than Rust SQLx.
- Complete uncovered vectors above before calling either task accepted. In particular add real photo / masked call / day-three paths, email Verify channel history, full eligibility and privacy log scans, real Stripe intent/next-quote/refund recovery, AI provider evidence, and the missing UI surfaces. Do not relax assertions or mark tests ignored to get green CI.
- T533 restores the prescribed SMS/on baseline only when it attempted to change mode. J4 snapshots original channel and on/off flag and attempts UI restoration in afterAll. Failure during restoration or provider fault clearance needs CI review; no claim of isolated cleanup is made.
