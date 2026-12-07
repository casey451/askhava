# GROK-PF9: pre-claim plan-gap audit of 16 tasks

Snapshot: `repo/` at branch `claude/plan-grok-pf8`, commit b98e144 (Dec 6, 2026: `main` ca78aeb plus plan PR 1889 and the GROK-PF8 change), plus `wip/T222-a6.diff`. Every anchor below is a full repo path in this snapshot, and every quote was script-checked against the line it cites (within 3 lines). Ordering was computed transitively over all 959 records in `kit/tasks.json`. Read-only analysis; one scratch build (T548's draft, deleted afterwards) and no e2e run (no Node, `package.json` or `stand_ins/`). Fake data only. Cross-task items and the decisions list are in `GROK-PF9-crosscheck.md`.

## Summary

| Task | Verdict | BLOCKER | RED | MINOR |
|---|---|---|---|---|
| T630 | GAPS | 0 | 0 | 5 |
| T568 | GAPS | 0 | 0 | 2 |
| T222 | GAPS | 0 | **1** | 4 |
| T851 | GAPS | 0 | 0 | 5 |
| T971 | GAPS | 0 | 0 | 2 |
| T972 | GAPS | 0 | 0 | 1 |
| T548 | GAPS | 0 | 0 | 5 |
| T120 | GAPS | **1** | 0 | 1 |
| T967 | GAPS | 0 | 0 | 3 |
| T968 | GAPS | 0 | **1** | 0 |
| T969 | CLEAR | 0 | 0 | 0 |
| T632 | GAPS | **1** | 0 | 2 |
| T631 | GAPS | 0 | **1** | 1 |
| T549 | CLEAR | 0 | 0 | 0 |
| T550 | CLEAR | 0 | 0 | 0 |
| T125 | CLEAR | 0 | 0 | 0 |
| **Total** | **12 GAPS, 4 CLEAR** | **2** | **3** | **31** |

## Read first: the two blockers and three REDs

1. **T120 BLOCKER:** TD-PRIV-02 must pass in full and T120 may not close with any residual, but T968 and T969 are told to hand it exactly one residual (the journey Sentry envelope and AI-stub input), which belongs to T958, and T958 runs after T120. The worker must stop.
2. **T632 BLOCKER (lands on T578):** T632 adds a conversation-address `EmailTo` arm, but the queued-email drain sends every homeowner row through the contact-email arm, and neither T632 nor T578 owns the drain. GROK-PF8's T578 blocker is only half closed.
3. **T222 RED:** J1 full sorts before `j1_homeowner` in the `late` project and moves the app clock at least 72 hours, so `j1_homeowner`'s real-time licence checks go stale and that unowned spec fails at its cards step.
4. **T968 RED:** once T533's spec is on main, T968's real sign-up is the 6th from 127.0.0.1 that day and the daily limit of 5 refuses it. An owned-file fix exists (a per-spec `x-real-ip`, as an existing spec does).
5. **T631 RED (lands on T942):** the fixture T631 is asked for (one Active `roc` check row) can be written with no ROC class, and T942's full Confirm check then refuses the plumbing job, so the TD-FEE-30 charge assertions fail.

### Severity changes made in this combined pass
- **T548 budget: BLOCKER lowered to MINOR (T548-1).** Group 4 marked it an estimate. Re-checked: lines copied unchanged from the draft are free (`kit/prompts/T548.md:78`), so only the new routes, actors and scan count, and no file in the snapshot measures them. Whether they exceed 600 lines can't be told; the certain part is the contradiction between the goal's hand-in-partial exit and D-6326's stop. It stays first in the T548 section and is decision 3, because if it does overflow the attempt is lost. (Correction to group 4: `app/server/tests/door_matrix.rs` is 2,040 lines, not 2,261.)
- **Stale context budgets dropped (group 6: T632-4, T631-3, T549-1, T550-1, T125-1).** The formula they used (prompt plus owned and read files over 800,000) disagrees with the stored value for every one of the 16 tasks, by up to 100 times (T222: 111 against a stored 13; T971: over 1,500 against 10), so it is not the formula that wrote them. Without `scripts/gen_prompts.py` this is can't tell, not a gap. T549, T550 and T125 become CLEAR.
- **T538 outside the audit barrier merged into T971-1** (group 6's C2 and group 4's D-6334 item are the same frontier wording). Counted once under T971.
- **Kept as rated, each chain re-read line by line:** T120-1 BLOCKER, T632-1 BLOCKER, T222-1 RED, T968-1 RED, T631-1 RED.
- **Merged across groups (counted once):** the sign-up limit (T968-1 RED; T851-4 is the separate local re-run point), the fake phone reuse (T851-5 counted; the 0176/0178 and canary items are crosscheck can't-tells), the TD-PRIV-02 residual chain (T120-1 only; T968 and T969 carry no gap for it).

## What the snapshot lacks (applies to every "can't tell" below)

Absent: `.github/`, `scripts/`, `runner/`, `stand_ins/`, `twin/`, `Cargo.lock`, `clippy.toml`, `kit/layers.json`, `kit/plan.lock`, `docs/decisions.md`, `docs/threat-model.md`, `docs/brains/`, `kit/prompts/T126.md`, and `migrations/0222_picks_code_email.sql` (T863, not yet built). The wording below is **can't tell (not in the snapshot: X)**.

---

## T630 (web-chat emergency while the homeowner line is paused): GAPS, 5 MINOR

Checked and clean: deps T279, T407, T858, T546; every other owner of `app/intake/src/service.rs` is an ancestor or descendant; no migration. Every call needed is public (`app/messaging/src/api.rs:102`; `ops::api` exports `show_banner`, `is_paused`), and the three callers named are right (`app/intake/src/web_dispatch.rs:1042`, `app/intake/src/web_dispatch.rs:1391`, `app/intake/src/replies.rs:499`). No existing test drives a verified web-chat turn with the line paused (`tests/integration/tests/web_chat.rs:393` and `tests/e2e/web_chat.spec.ts:213` are pre-code), so no unowned test goes red.

**T630-1. MINOR, kind 5: the *covers its callers* claim misses a message sent before the phone code (decision 1).**
- Evidence: `kit/prompts/T630.md:9` “covers its three callers in”. A pre-code message never reaches it: `app/intake/src/web_chat.rs:334` “let (Some(contact), Some(request)) = (s.contact, s.conversation) else {” then `app/intake/src/web_chat.rs:336` “return screen(msg.words, settings).map_err(ChatError::from);”; the served route likewise, `app/site/src/chat.rs:781` “None => web_chat_screen(&words, self.intake)?,”. The existing paused e2e types its gas message in the first field: `tests/e2e/web_chat.spec.ts:213` “getByLabel("What job do you need done?").fill("I smell gas in the kitchen near the stove.");”.
- After a correct code the first message is replayed (`app/intake/src/web_chat.rs:849` “let ids = (*id, s.first.unwrap_or(s.id));”) into `screen_for_page`, so a pre-code gas message alerts only if she finishes the code step.
- Why it matters: TXT-024 says `docs/spec/messaging.md:28` “any message with an emergency keyword raises a critical alert to Casey”, and J4 step 2 (`docs/test-design.md:107` “a "smell gas" web-chat message gets the safety text there and a critical alert (TXT-024)”) is why T119 depends on T630. T630's own tests pass post-code; T119's J4 step 2 fails if it stops before the code.
- Smallest plan fix: one sentence in T630 and T119: *a pre-code emergency message raises the TXT-024 alert at the code-step replay, never earlier; J4 step 2 completes the code step before asserting the alert*. Or give T630 `app/intake/src/web_chat.rs` for a pre-code alert keyed on the message ID.

**T630-2. MINOR, kind 5: *open line* cannot come from `emergency_plan` on the page path.**
- Evidence: `app/messaging/src/mode.rs:321` “if line.sender().is_some() || !facts.matched {” and a sender needs a number, `app/messaging/src/mode.rs:186` “self.number.as_ref().filter(|_| open)”. The text path passes the number she texted (`app/server/src/inbound_text.rs:685` “let mut line = load_lines(db, (SendingNumber::parse(to).ok(), None))”); intake never has one, and dev and CI have none (`app/server/src/lib.rs:2602` “None` when unset in dev and CI,”).
- Why it matters: copying `paused_emergency` with `load_lines(db, (None, None))` plans an alert for every web emergency, failing T630's own *open line gives none* case. The fix is in the owned file (judge closed as `app/messaging/src/optout.rs:435` “Ok(!line.texting_on || line.state.paused())”), but the prompt points at the wrong pattern.
- Smallest plan fix: add *the page path has no line number: decide paused from the stored line (`!texting_on || state.paused()`) or the owner pause, then call `emergency_plan`*.

**T630-3. MINOR, kind 4/5: opted-out is not knowable inside `screen_for_page`.**
- Evidence: the text path gets it from the opt-out step (`app/server/src/inbound_text.rs:622` “paused_emergency(h, db, &msg, (to, now), false).await?;”). On the page path the check needs the vault (`app/messaging/src/send_window.rs:81` “let phone = phone_of(db, vault, contact).await?;”), `app/intake/src/service.rs:783` “pub async fn screen_for_page(” gets none, and a vault read in the transaction is refused (`app/messaging/src/mode_state.rs:15` “because the vault refuses a read inside the inbound delivery's”).
- Why it matters: read as *set `opted_out` in the facts*, the required opted-out case needs a vault parameter, which means editing the three unowned callers: a `PLAN GAP:`. It can hold at dial time (`app/calls/src/voice.rs:366` “30 minutes and the calling number, then the suppression list (”).
- Smallest plan fix: *on the page path `opted_out` is false; the opted-out case asserts that the calls handler places no call (its suppression check), not that no task is queued*.

**T630-4. MINOR, kind 5: the served web chat never asks for the safety call (decision 1).**
- Evidence: `app/messaging/src/mode.rs:330` “voice_call: during && facts.safety_switch_on && facts.call_trigger && !facts.opted_out,”. The text path reads the stored switch per message (`app/server/src/inbound_text.rs:638` “let on = safety_switch(db).await.map_err(|_| Halt::Database)?.is_on();”); the served chat gets the startup default (`app/server/src/lib.rs:656` “let intake = webhooks.map_or_else(IntakeSettings::default, |h| h.intake);”).
- Why it matters: T630's tests pass with the switch set, but live, a web-chat emergency never asks for CALL-019's call. Fixing it needs `server`/`site` files.
- Smallest plan fix: log in T630 *the served web chat's switch is the startup default; reading the stored switch per web turn is a follow-up for the server/site owner*, or add it to T119.

**T630-5. MINOR, kind 1: the alert names a web message as an inbound text (decision 1).**
- Evidence: `app/messaging/src/mode.rs:374` “subject: Some(("messaging.inbox", message)),”; the owner portal offers the call press for it (`app/portals/src/owner_portal.rs:1104` “severity == "critical" && subject_kind == Some("messaging.inbox")”), and the bridge looks the sender up by inbox row (`app/messaging/src/alert_contact.rs:26` “"SELECT contact_id FROM messaging.inbox_contact WHERE inbox_id = $1",”), so for a web message it fails (`app/server/src/lib.rs:2372` “let ids = (alert, press, contact.ok_or(OWNER_CALL_FAILED)?);”).
- Why it matters: no test fails, but the *call her* press on a web-chat emergency alert fails (OPS-028). Fixing needs `app/messaging/src/mode.rs`.
- Smallest plan fix: accept and log it in T630's decision entry (smaller), or T630 also owns `app/messaging/src/mode.rs` solely to pass the subject kind (then also its callers `app/server/src/inbound_text.rs:702` and `tests/integration/tests/web_email_mode.rs:84`).

---

## T568 (PICK-045 Done text after a quote-page pick): GAPS, 2 MINOR

Depends on T863 not yet built (`migrations/0222_picks_code_email.sql` absent; T863 owns `app/portals/src/pick_flow.rs` and `app/picks/src/service.rs`, so anchors below may move). GROK-PF5's RED no longer fires (`app/server/tests/confirm_route.rs:576` “let made = page_pick(&mut tx, (job, false), 1, Actor::System, now()).await;” picks directly). Checked and clean: every served `/q/{token}/code` test counts other kinds and never runs the worker; the registry render lists have `business` (`app/messaging/src/tests/template_registry.rs:16` “("business", "Test Plumbing"),”); `Shape::Capped` runs no quote-detail check (`app/quotes/src/update_texts.rs:60` “[`LIMIT`] words a sentence only, no link required and no quote-detail check (D-1291, D-1293,”); `app/messaging/templates/en.json:337` and `app/messaging/src/update_emails.rs:56` are right; `en.json`/`es.json` co-owners T749 and T994 add only their own keys.

**T568-1. MINOR, kind 6: the call pushes `store` to the 50-line limit.**
- Evidence: `app/portals/src/pick_flow.rs:1436` “async fn store<V>(” runs to `app/portals/src/pick_flow.rs:1490`, 50 lines with braces; `./Cargo.toml:80` “# Thresholds live in clippy.toml (too-many-lines 50, excessive-nesting 4; D-585).” The call goes at `app/portals/src/pick_flow.rs:1487` “if new {”, and the prompt narrows the file: `kit/prompts/T568.md:9` “changes only to make that call.”
- Why it matters: any added line fails clippy; moving part of `store` into a helper is owned, but the wording may make a worker stop.
- Smallest plan fix: *`pick_flow.rs` changes only to make that call, including moving part of `store` into a helper so it stays under 50 lines*.

**T568-2. MINOR, kind 5: the email fallback skips a paused line (decision 2).**
- Evidence: `docs/spec/quotes-pick.md:49` “one text (or an email and the portal note when texts can't go)”; the prompt falls back only on `kit/prompts/T568.md:9` “only a hard refusal (opted out, not textable, no consent) falls back to the email”. The sender leaves a paused row queued: `app/messaging/src/outbox_sender.rs:413` “Ok(_) | Err(LineSendError::Paused) => Ok(()),”.
- Why it matters: no required test covers it, but a text-request homeowner who picks while texting is off gets a Done text that waits and no email.
- Smallest plan fix: either *a paused line is accepted: the text waits, as every job text does*, or *a closed homeowner line also falls back to the email* (doable in `app/intake/src/job_texts.rs` with public `load_lines` and `is_paused`).

---

## T222 (J1 full core, continuing from WIP `claude/wip/T222-a6`): GAPS, 1 RED, 4 MINOR

Checked and clean: `git apply --check` passes for the three owned files (the `docs/decisions.md` hunk can't be checked: not in the snapshot); the WIP touches only owned files plus that common path; the ROC fixture only appends (line 2, ROC100001, unchanged). FEE-015 is unblocked: `app/portals/src/confirm_pay.rs:1888` “let accepted = accept_authorization(tx, business, terms, AUTHORIZATION_TEXT, now).await;”. The WIP posts no sign-up form, so the daily sign-up limit doesn't affect it. Every WIP import exists; the T994 pick email is built (`app/server/src/lib.rs:2709` “pub async fn pick_email(”). No Rust, migration, raw query or new crate. Depends on T568 not yet built.

**T222-1. RED, kind 2/3: J1 full runs before `j1_homeowner` and pushes the app clock past that spec's real-time licence checks.**
- Evidence: `tests/e2e/playwright.config.ts:24` “"**/j1_full*.spec.ts",” sorts first in LATE, with `tests/e2e/playwright.config.ts:37` “workers: 1,” and `fullyParallel: false`. The ordering note predates J1 full: `tests/e2e/playwright.config.ts:21` “D-5955: j1_homeowner advances the clock, which since D-5836 also times the web binary's links”. The app clock only moves forward (`tests/e2e/fixtures.ts:119` “advanceClock takes a whole, non-negative number of seconds”), and J1 full advances to day 3: `docs/spec/lifecycle.md:19` “at day 3 (counted from the later of the release and the picked quote's earliest visit date)”.
- `j1_homeowner` stamps its businesses' ROC checks with database time: `tests/e2e/j1_homeowner.spec.ts:154` “li.list_date, 'active', now() FROM b, li”. Cards are sent on the app clock with a 72-hour window: `app/quotes/src/card_pool.rs:142` “fn fresh_at(now: Timestamp) -> Freshness {” and `app/quotes/src/card_pool.rs:146` “checked_since: since + SignedDuration::from_micros(1),”.
- Why it breaks: after T222 merges, `j1_homeowner`'s two businesses fail freshness, no cards go out, and the spec fails at `tests/e2e/j1_homeowner.spec.ts:166` “throw new Error("the job's cards were not recorded");”. T222's command runs only its own spec, so the full e2e run goes red after merge. Every owner of `j1_homeowner.spec.ts` runs before T222. T852's `j1_full_variants` has the same effect. Found by reading; not run (no `stand_ins/`).
- Smallest plan fix: T222 also owns `tests/e2e/j1_homeowner.spec.ts`, solely so `seedHvacBusinesses` takes `checked_at` and `created_at` from `control.now()`; no assertion changes; files 3 to 4.

**T222-2. MINOR, kind 5: the goal says the card is shown *by link*; INT-041 and the WIP show it by text.**
- Evidence: `kit/prompts/T222.md:9` “(4) the card shown by link and SEND (INT-041)” and `docs/test-design.md:81` “The card is shown by link; SEND sends it (INT-041)”, against `docs/spec/intake.md:45` “by text when it fits in 2 segments”.
- Smallest plan fix: step (4) reads *the card shown as INT-041 says (by text when it fits in 2 segments, else by link)*.

**T222-3. MINOR, kind 5: the prompt's WIP anchors describe `a5`, not `a6`.**
- Evidence: `kit/prompts/T222.md:11` “and correct the D-5641 citation near lines 203-204 (no such entry exists)”. In `a6` the citation is fixed. The two `// BLOCKED:` comments left (WIP lines 433 and 480) are not real blocks: T955's log proof exists (`tests/e2e/journey_proof.ts:199` “export function logBoundary(source: LogSource): { path: string; end: number; run: string } {”), and the cited lines are now a `Drop` impl (`app/server/src/inbound_voice.rs:241` “fn drop(&mut self) {”) while routing connects a single own line with no PIN (`app/calls/src/routing.rs:188` “if let ([only], false) = (mine.as_slice(), required) {”).
- Smallest plan fix: swap the D-6713 note's anchors for *the BLOCKED comments near WIP lines 433 and 480: prove logs with T955's logBoundary, captureLog and proveJourney; the masked call connects without a PIN*, and renumber the WIP's decisions entry away from D-5641.

**T222-4. MINOR, kind 3: T119 is unordered with T222, and the WIP's D-6333 M03 narrowing assumes T119 has not landed.**
- Evidence: WIP lines 91 and 92 say no homeowner number is set, so delivery order is unobservable. T119 changes that: `kit/tasks.json:31904` “the homeowner number goes only into the worker's env, never into”. Neither lists the other. The prompt narrows only `kit/prompts/T222.md:11` “If ordering is unobservable, narrow only the ordering vector, log residual in docs/decisions.md and name T961”.
- Smallest plan fix: *if T119 has merged, prove M03's order from the fake carrier's sent texts; otherwise narrow it to T961*, or add T119 to T222's deps.

**T222-5. MINOR, kind 6: the line budget is nearly spent with required work left.**
- Evidence: `kit/prompts/T222.md:57` “600 changed lines and 13% of the context window”. The WIP is already 512 changed lines (481 + 26 + 5); still missing: M07 locale-neutral vectors (T852's Spanish variant), the exported keyboard `Driver` T532 must reuse, M04's T955 log proof, and T222-1's fix. Whether 600 is enforced at hand-in: can't tell (not in the snapshot: `scripts/`).
- Smallest plan fix: raise T222's `budget.lines` to 800 (as T567's).

---

## T851 (J2 full core in Playwright): GAPS, 5 MINOR

Checked and clean: the paid Confirm is unblocked (`app/portals/src/confirm_pay.rs:1848` “match authorized(&mut tx, mine, now).await {”; signed-out email path `app/server/src/action_links.rs:884` “Ok((jar, Redirect::to(&confirm_path(pick))).into_response())”); the pick email's Confirm link exists (`app/server/src/lib.rs:2738` “let link = mint_action_link(conn, target, None, (ask.now, ask.ends)).await;”); review links open offline in CI (`app/server/src/business_signup.rs:290` “Self::Fixture => TEST_CONTROL_COMPILED && fixture_opens(site, url),”); the statement month is on real time (`app/server/src/business_portal.rs:187` “let clock: Arc<dyn Clock> = Arc::new(SystemClock);”); every TESTS-13 draft import exists. PICK-045's Done text depends on T568 not yet built. TypeScript only; no rule trap.

**T851-1. MINOR, kind 5: the prompt still continues a WIP, but T851 starts fresh.**
- Evidence: `kit/prompts/T851.md:11` “D-6713 (attempt 3, Opus worker, continuing from” and “never re-run passing steps until one final full run”. No `tests/e2e/j2_full.ts` exists and this job hands T851 no WIP. Whether `claude/wip/T851-a2` exists: can't tell (no .git).
- Why it matters: the worker budgets only step 3 onward and must redo sign-up to the SMS request (attempt 2 spent 13.3M tokens getting there).
- Smallest plan fix: replace the continuation sentence with *start from the TESTS-13 drafts; every step remains* (or name the WIP ref that exists).

**T851-2. MINOR, kind 5: HOLD, Away and BUSY have no served link before T577, which runs after T851.**
- Evidence: `kit/prompts/T851.md:9` “HOLD, Away and BUSY on the served links (T456, T463)”. Production mints only Quote and Confirm links (`app/server/src/lib.rs:2048` “DigestLink::Quote(job) => (ActionKind::Quote, job),”); T577 adds the rest (`kit/tasks.json:40029` “production mints only Quote, Confirm and Approve links”), and T577 depends on T851 through T853, so it can't join T851's deps. The acceptance narrows it (`kit/prompts/T851.md:11` “Missing reminder link or HOLD/Away/BUSY control: narrow only that vector”), but the goal's missing-path rule reads as a stop.
- Smallest plan fix: in the goal, *HOLD, Away and BUSY: no producer before T577; log the residual and name T960, per M02*.

**T851-3. MINOR, kind 5: the card email does not open the quote form; the 5 p.m. open-cards email does.**
- Evidence: `kit/prompts/T851.md:9` “(3) a card by email (CARD-020) opens the quote form”. The card email links the job page (`app/messaging/templates/en.json:555` “See it at {domain}/business.”), whose quote link is itself (`app/server/src/job_page_route.rs:383` “page itself until a signed-in quote form is served”). The draft follows the card email: `docs/handoff/drafts/TESTS-13/j2_full.ts.txt:341` “Send a quote”. T222's WIP chose the open-cards email.
- Smallest plan fix: *the quote form opens from the open-cards email's Quote link after advancing to the default 5 p.m. Arizona slot (CARD-022), as T222 does*.

**T851-4. MINOR, kind 4: local re-runs use up the daily sign-up limit; the prompt clears only hourly buckets.**
- Evidence: `app/portals/src/limits.rs:50` “pub const SIGNUPS_PER_IP: Limit = Limit::daily("portals.signups_per_ip", 5);” on real time (`app/server/src/business_signup.rs:649` “let now = Timestamp::now();”). Main spends 3; one T851 run makes 4. The prompt clears only `kit/prompts/T851.md:11` “clearing the loopback IP hourly buckets per the J1 precedent (D-5998)”.
- Why it matters: each `--no-deps` re-run signs up again, so the second local re-run after a main run is refused.
- Smallest plan fix: add `portals.signups_per_ip:ip:127.0.0.1` to the D-5998 local clear list (or recreate the database before re-running step 1). The CI run needs none. The CI count is T968-1.

**T851-5. MINOR, kind 3: the record phone is also J1's homeowner phone, and T119 is unordered.**
- Evidence: `tests/e2e/j2.ts:22` “export const RECORD_PHONE = "+19285550142";” equals `tests/e2e/j1_homeowner.spec.ts:36` “const HOMEOWNER = "+19285550142";”. T119 makes homeowner texts real (`kit/tasks.json:31818` “Homeowner texts in every e2e spec now really go out”), and the draft counts every text to that number: `docs/handoff/drafts/TESTS-13/j2_full.ts.txt:352` “expect((await j.control.sentTexts({ to: b.phone })).length).toBe(0);”.
- Why it breaks: whichever of T119 and T851 lands second counts J1's homeowner texts as texts to the business.
- Smallest plan fix: *TXT-037 and the call checks count from a baseline taken before sign-up*, as T533's draft does with `before`.

Draft corrections in owned files (not gaps): the save box adds a second authorization row (`app/payments/src/service.rs:156` “INSERT INTO payments.card_authorization (business_id, version, text, accepted_at)”), so assert the press row by version and text; the draft's log BLOCKED note is stale (`tests/e2e/journey_proof.ts:212` “export function captureLog(”).

---

## T971 (stage-5 scan cleanup, all crates but server): GAPS, 2 MINOR

Checked and clean: the night-count anchor (`app/businesses/src/tests/account_status.rs:283` “async fn night_count_counts_active_after_hours_businesses(mut db: Db) {”); `plan_release` exists with no production caller (`app/messaging/src/rules.rs:341` “pub fn plan_release(held: &[Held], job_closed: impl Fn(u64) -> bool) -> Vec<Release> {”); the help-request claim to correct (`app/ops/src/help_requests.rs:4` “This module is the only writer and reader of `ops.help_request`”) is owned. Every `app/` owner is ordered with T971; no migration. The older scanners print 0 problems except `check_duplicates.py` (21 findings, indicative; see crosscheck section 6).

**T971-1. MINOR, kind 3/5: D-6334's frontier wording versus T971's deps (T120, T967 to T969, and T538).**
- Evidence: `kit/prompts/T971.md:9` “D-6334: this is the single final-code frontier holder; add any later phase 1 pre-audit task here.” T120 is in the audits' deps (`kit/tasks.json:33204` “"T120",”) and depends on T967, T968 and T969; none of the four is in T971's deps or after it, and T126 says `kit/tasks.json:34204` “T120 and its sentinel shards run beside the build”. T538 (phase 1, harness, owns `runner/state.py`) is the only phase 1 task outside the T549/T550 barrier.
- Why it matters: no file clash, so T971 does not stop, but an app defect found by the sentinels (T968-1) or a runner change would land after the frontier.
- Smallest plan fix: reword to *add any later phase 1 pre-audit task that owns `app/` or `migrations/` files here; the `tests/e2e/` sentinel tasks and runner-only tasks (T538) run beside it (T126)*, or add those five to T971's deps.

**T971-2. MINOR, kind 5: the Cargo.lock reason is false.**
- Evidence: `kit/prompts/T971.md:11` “Removing an unused dependency is reported, not done (neither task owns `Cargo.lock`).” against `kit/prompts/T971.md:49` “workspace `Cargo.toml`, `Cargo.lock`” (common paths). T126 needs `kit/tasks.json:34601` “`check_rust_rules.py`, `check_code_docs.py`, `check_crates.py` and the commented-out-code grep print zero findings in `app/`”.
- Why it matters: no effect today, but a reported unused dependency leaves T126 unable to reach zero.
- Smallest plan fix: in T971 and T972, *an unused dependency is removed here (`Cargo.lock` is a common path)*, or let T126 accept a reported crate finding.

---

## T972 (stage-5 scan cleanup, server): GAPS, 1 MINOR

Checked: deps T971 and T966; every `app/server/` owner is ordered with T972; no `#[path]`-included server file is in a measured duplicate group; no migration. Budget can't tell: the older scanner gives 9 server groups over 14 files (budget 14), and the KEEP list is absent.

**T972-1. MINOR, kind 5: same Cargo.lock wording as T971-2.** `kit/prompts/T972.md:11` “Removing an unused dependency is reported, not done (neither task owns `Cargo.lock`).” against `kit/prompts/T972.md:49` “workspace `Cargo.toml`, `Cargo.lock`”. Fix: as T971-2.

---

## T548 (browser-tamper test, TD-SEC-14): GAPS, 5 MINOR

Checked and clean: T548 alone owns `tests/integration/tests/browser_tamper.rs`; the `#[path]` pattern is established (`tests/integration/tests/conversation_email.rs:31` “#[path = r"../../../app/server/src/lib.rs"]”); in a deleted scratch build the IMPL-AC draft compiled, passed 44 of 44 and was clippy-clean, and `--test architecture` passed with it. The D-6341 cells have code to land on (`app/payments/src/charge.rs:214` “let repeated = press_status(&mut conn, press).await?;”), and so does `over_largest` (`app/server/src/action_links.rs:1557` “let confirmed = posted.over_largest.trim().parse::<u64>().ok();”). Deps include T119 and T666 (waits, not gaps).

**T548-1. MINOR (lowered from BLOCKER), kind 5: two exits when over budget, and the size can't be told (decision 3).**
- Evidence: `kit/prompts/T548.md:50` “600 changed lines and 11% of the context window”; copied draft lines are free but `kit/prompts/T548.md:78` “your corrections or additions to that file, and every other line, do count.” The draft covers one route: `docs/handoff/drafts/IMPL-AC/browser_tamper.rs.txt:4` “BLOCKED: this is a partial route inventory, not a complete TD-SEC-14 pass.” Still to add: 15 URL patterns, the pick-form, press, card and `over_largest` cells, the sentinel page scan, and new actors (homeowner session, link tokens, a complaint, a second team). The door matrix's comparable fixtures run 37 to 53 lines each (`app/server/tests/door_matrix.rs:1054` “async fn side(pool: &PgPool, side: usize, now: Timestamp) -> Side {”).
- The two exits: `kit/prompts/T548.md:9` “it covers every money and pick route first and lists the rest in the task report for a plan change” versus `kit/prompts/T548.md:75` “an unpassable press or payment-method pin or a route matrix over 600 lines is a `PLAN GAP:`”.
- Why lowered: no file measures the remaining lines, so an overflow is an estimate (about 600, either side). If it overflows, the worker either stops or hands in a partial pass that fails TD-SEC-14 review; either way the attempt is lost.
- Smallest plan fix: delete the goal's hand-in-partial sentence so D-6326 is the only rule, and either raise `budget.lines` to 1,500 or split the link-token, homeowner and complaint routes plus the page scan into a new harness task after T548.

**T548-2. MINOR, kind 4: a closed-list route and field that don't exist before phase 2.**
- Evidence: `docs/architecture.md:527` “| POST | /b/quote/{job}/auto-confirm | portals | T731 |” and `app/server/src/action_links.rs:501` “The auto-confirm tick, posted beside the quote; unread here.” T731 serves it and runs after T548.
- Smallest plan fix: *`/b/quote/{job}/auto-confirm` and `auto_confirm` are not served before T731; name them as left out*, and add the tamper cell to T731's acceptance.

**T548-3. MINOR, kind 5: stale anchors.** `PressForm` is now `app/portals/src/confirm_pay.rs:1591` “struct PressForm {”; `largest_job_warning` is `app/portals/src/business_actions.rs:1072` “pub fn largest_job_warning(”; `set_auto_confirm` is `app/portals/src/business_actions.rs:1291` “pub async fn set_auto_confirm(”; the Confirm press input is `app/portals/templates/confirm_pay.html:48` and `over_largest` is `app/portals/templates/business_actions.html:184`. Fix: refresh the five numbers (D-6650 says locate by symbol).

**T548-4. MINOR, kind 5: the goal still describes the old server placement.** `kit/prompts/T548.md:9` “so the test lives in `server`'s own test folder (D-3892)”, but the owned path is the integration crate, which has its own log capture (`tests/integration/src/log_capture.rs:1` “One process-global log capture for the integration tests”). Fix: *the test lives at `tests/integration/tests/browser_tamper.rs` (D-6575); use `askhava_integration::log_capture`*.

**T548-5. MINOR, kind 5: door cases name doors, not actors or events.** `kit/prompts/T548.md:9` “another actor's ID (from `tests/security/door_cases.txt`'s actors)”, but `tests/security/door_cases.txt:4` “One case a line: the door, the path, and `site` when the site module serves it.” Fix: *actors are the door matrix's sides; assert the security event its judges expect for that door (Confirm: `authz_denied`), none for a 422 (D-5670)*.

---

## T120 (final privacy sentinel, J1 and aggregate): GAPS, 1 BLOCKER, 1 MINOR

Checked and clean: the only owned file has no co-owner; the draft J1 spec imports only existing exports; T966 has landed (`app/server/tests/sentinel.rs` exists); no Rust, migration or raw query.

**T120-1. BLOCKER, kind 5 (and 3): TD-PRIV-02 must pass in full, but its journey Sentry and AI-input clauses are T958's, which runs after T120.**
- Evidence: under *Tests that must pass*, `kit/prompts/T120.md:66` “afterwards no non-vault table, log line, Sentry stub event, job card, AI stand-in input or pre-release business message contains them”. The goal: `kit/prompts/T120.md:9` “never claim full TD-PRIV-02 from a partial pass” and “No full closure if any residual or unavailable capture.”
- T968 and T969 are told to hand over exactly that residual: `kit/prompts/T968.md:11` “and T958 runs after this task; name it as the residual and add no Sentry stub.” The capture isn't on the claim base: `tests/e2e/journey_proof.ts:5` “Sentry envelopes and AI input are expressly deferred to T958.” T958 closes it (`kit/tasks.json:39905` “prove TD-PRIV-02 for every reached surface or keep Gate C blocked”) and T120 is among T958's ancestors (computed). T120 owns only `tests/e2e/sentinel.spec.ts` and does not list D-6693.
- Why it breaks: T120's goal accepts T966's in-process evidence, but its shards will report a named residual and its own rule forbids closing with one. No owned change resolves it: the worker must stop.
- Smallest plan fix: add D-6693 to T120 and one sentence: *the journey Sentry envelope and AI-stub input clauses of TD-PRIV-02 are T958's; T120 records them as the one allowed residual and closes the rest; T958 closes TD-PRIV-02*. Or move TD-PRIV-02 from T120's tests to T958's (decision 4).

**T120-2. MINOR, kind 5: stale anchors.** `kit/prompts/T120.md:11` cites “tests/e2e/keyed.ts:99–105; tests/e2e/webserver.ts:237–262”; the homeowner fixture is now `tests/e2e/keyed.ts:112` “const HOMEOWNER = { name: "Robin Fakename", phone: "+19285550163", address: "12 Sample Street" };” and log capture is T955's tee (`tests/e2e/webserver.ts:244` “T955: tee fake-process output into a bounded scratch file”). The cited handoff says the opposite of the code (`docs/handoff/drafts/TESTS-15/TESTS-15-HANDOFF.md:31` “inherits log output”). Fix: cite symbols, not lines.

---

## T967 (common sentinel fixture and capture): GAPS, 3 MINOR

Checked and clean: T222 and T851 are now in T967's deps (GROK-PF7's note fixed); every owned file's co-owners are ordered; `j1_full.ts`, `j2_full.ts`, `j4.ts` depend on T222, T851 and T119, not yet built; the draft's SQL matches current tables (`migrations/0166_picks_contact_choice.sql:11` “choice text NOT NULL CHECK (choice IN ('call', 'email')),”); no draft function exceeds 30 lines. T852, T853, T532 and T533 stay unordered, guarded by `kit/prompts/T967.md:11` “D-6771: T967's acceptance runs the e2e and a11y `late` projects (including `tests/a11y/j_full_keyboard.spec.ts`) green for every journey spec present at claim.” Can't tell whether 600 lines fit all seven integrations.

**T967-1. MINOR, kind 5: the TESTS-23 capture note describes a webserver that no longer exists.**
- Evidence: `docs/handoff/drafts/TESTS-23/TESTS-23-HANDOFF.md:32` asks to “pipe stdout/stderr and immediately attach each child's PID”; T955 already does (`tests/e2e/webserver.ts:291` “stdio: source === undefined ? "inherit" : ["inherit", "pipe", "pipe"] });”) under one cap (`tests/e2e/journey_proof.ts:194` “export const LOG_LIMIT = 16 * 1024 * 1024;”).
- Why it matters: a second capture layer doubles every log byte, and the sentinel specs run last, where an overflow marks them incomplete.
- Smallest plan fix: *T967 reuses T955's tee and `logBoundary`/`captureLog`, adding only role/PID identity; the `attachCapture` note is superseded*.

**T967-2. MINOR, kind 4: the draft's canary phone numbers are already used.**
- Evidence: `docs/handoff/drafts/TESTS-23/TESTS-23-HANDOFF.md:42` “the proposed unique 0181–0185 and 0188–0191 values were not in the present E2E files”. But `docs/handoff/drafts/TESTS-23/sentinel_helpers.ts.txt:31` uses 181 and 182, the T222 WIP gives its five staff lines +19285550180 to 0184 (WIP line 191), and `tests/e2e/web_chat_errors.spec.ts:19` “928-555-0190 to 0194 at 320 px, 0195 to 0199 else” covers J4's 0190, 0191 and J1's 0199.
- Smallest plan fix: *T967 picks canary numbers no e2e spec, a11y spec or journey helper uses (rg at claim, including T222's staff lines)*. See crosscheck section 3.

**T967-3. MINOR, kind 5: J3 seeds four picks, not three.** `docs/handoff/drafts/TESTS-23/TESTS-23-HANDOFF.md:36` “Optional contact overrides at each of the three `seedPick` calls”; there are four (`tests/e2e/j3.ts:216`, `tests/e2e/j3.ts:313`, `tests/e2e/j3.ts:321`, `tests/e2e/j3.ts:405` “const refused = seedPick({ at: await j.control.now() });”), and the draft fails any pending job without a canary (`docs/handoff/drafts/TESTS-23/sentinel_helpers.ts.txt:369` “pending job has no sentinel readback”). Fix: *four J3 seeds; give each a canary, or say which keeps the default and why it is never pending*.

---

## T968 (full J2 sentinel): GAPS, 1 RED

Checked and clean: the owned spec has no co-owner; deps T853 and T967 bring in T851; D-6693's pointer is right. The TD-PRIV-02 residual T968 records is handled under T120-1.

**T968-1. RED, kind 2/4: once T533's spec is on main, T968's real sign-up is the 6th from 127.0.0.1 that day and is refused.**
- Evidence: `app/portals/src/limits.rs:50` “pub const SIGNUPS_PER_IP: Limit = Limit::daily("portals.signups_per_ip", 5);”, on real time (`app/server/src/business_signup.rs:649` “let now = Timestamp::now();”), refused at `app/server/src/business_signup.rs:653` “return failure("sign-up limit");”. Main spends 3 (`tests/e2e/business_signup_served.spec.ts:128` “await signUpToEmailStep(page);”, `tests/e2e/j2_business.spec.ts:44`, `tests/e2e/j2_business.spec.ts:66` “const business = await signUp(page);”). Late, before `sentinel_j2`: T533 (`docs/handoff/drafts/TESTS-17/j1_j2_web_email.spec.ts.txt:271` “await signup(j);”) and T851 (`docs/handoff/drafts/TESTS-13/j2_full.spec.ts.txt:8` “signup(j));”). T853 makes none (`kit/tasks.json:59321` “No form sign-ups; every business from the `keyed.”).
- T968 must sign up for real and may not touch the counter (`kit/prompts/T968.md:9` “Real business sign-up, owner/member steps, quote, Confirm, payment/Connected and statement” and “rate-limit mutation, fake provider calls”). T533 and T968 are unordered; whichever lands second goes red, and ordering can't help because file order is fixed.
- Owned-file route with a precedent: the client IP comes from `app/core/src/rate_limit.rs:44` “pub const DEFAULT_CLIENT_IP_HEADER: &str = "x-real-ip";”, and `tests/e2e/portal_form_errors.spec.ts:98` “await page.context().setExtraHTTPHeaders({ "x-real-ip": OWNER_TEST_IP });” already gives a spec its own bucket. It holds only if T967's J2 adapter signs up on the passed `page`, not a new context.
- Smallest plan fix: one sentence in T968: *before the J2 helper runs, set `x-real-ip` to the spec's own documentation address on the page's context (D-5872); that is not a rate-limit change*, and one in T967: *the J2 sentinel adapter signs up on the passed page*.

---

## T969 (full J3 and J4 sentinels): CLEAR

Checked: owned specs have no co-owner; deps T118, T119, T967 (J4 depends on T119, not yet built); drafts import only T967's future exports; a second J3 run still adds exactly one opt-out (`tests/e2e/j3.ts:368` “expect(optOuts() - optOutsBefore).toBe(1);”, `app/messaging/src/optout.rs:234` “let (event, added) = record(”); owner sign-in limits run on the app clock (`app/server/src/owner_signin.rs:317` “let now = owner.clock.now();”). The residual it records is T120-1; the J3 seed count is T967-3.

---

## T632 (conversation-address send reader): GAPS, 1 BLOCKER, 2 MINOR

Checked and clean: every earlier owner of T632's files is an ancestor; T947 and T578 list T632. Every D-6778 anchor holds (`app/privacy/src/conversation_email.rs:273` “pub async fn read_own_conversation_email(”); a new `EmailTo` variant breaks no match outside `email.rs`; `email_address` and `send_email` stay under 50 lines with one more arm.

**T632-1. BLOCKER (lands on T578), kinds 1 and 3: the email drain sends every homeowner row through the contact-email arm, and neither T632 nor T578 owns it.**
- Evidence: the drain leases every queued row not self-sending, and self-sending ones once held: `app/messaging/src/models.rs:984` “AND template_id <> ALL($3) AND (template_id <> ALL($4) OR waiting_for IS NOT NULL) \” and `app/messaging/src/email_due.rs:9` “and one of [`SELF_SENDING`] only once `send_email` held it (`waiting_for` set).” Each homeowner row then goes `app/messaging/src/email_due.rs:270` “send_email(db, keys, row.id, EmailTo::Homeowner(&drain.vault), now).await”, which reads the contact email: `app/messaging/src/email.rs:785` “EmailTo::Homeowner(vault) => homeowner_email(db, vault, claim.recipient)”. The stored kind can only be `migrations/0089_messaging_retries_email.sql:40` “recipient_kind text NOT NULL CHECK (recipient_kind IN ('homeowner', 'business')),”. `app/messaging/src/email_due.rs` is owned by T470 (done) and T793 (stage 6, unordered).
- Why it breaks: T632's own tests pass (they can call `send_email` with the new arm), but T578's queued emails, or any held after a 429 or unsure answer, are drained to the page-pick address, which D-050 and D-6778 forbid. Fixing needs `email_due.rs`, so T578 stops with `PLAN GAP:` again.
- Smallest plan fix (no new file): T632 names T578's two template IDs now and routes them inside `email_address` as a guarded `EmailTo::Homeowner` branch, the existing pattern at `app/messaging/src/email.rs:777` “EmailTo::Homeowner(vault) if is_update_email(&claim.template_id) => {”; `kit/prompts/T632.md:9` “The existing `EmailTo` arms and every existing reader keep their behaviour and signatures.” gains *for every existing template*; T578 uses exactly those IDs. Alternative: T632 also owns `app/messaging/src/email_due.rs`, and T793 gets a deps order (decision 5).

**T632-2. MINOR, kind 5: the *new* `(Messaging, Send)` grant already exists.**
- Evidence: `app/privacy/src/models.rs:236` “"vault_read.messaging.send",” and `grant_for` takes the first match (`app/privacy/src/models.rs:320` “.find(|g| g.reader == reader && g.purpose == purpose)”). A second entry is never reached, so the required check *audited under the new grant* can't tell it from a contact-email read.
- Smallest plan fix: *a new `Purpose` variant (for example `ConversationSend`) and grant over `[Email]`, action `vault_read.messaging.conversation_send`*; or reuse the existing grant and drop the word new.

**T632-3. MINOR, kinds 1 and 6: the privacy recipe asks for a reader-scan row in an unowned file.**
- Evidence: `app/privacy/NOTES.md:72` “Add a reader or purpose: a `Reader`/`Purpose` variant, a `GRANTS` entry”; the scan lists named functions (`tests/security/tests/vault_readers.rs:22` “const READERS: [(&str, &[&str]); 8] = [”), owned by T022, T246, T253, T880. No test fails, but a reviewer following the recipe can return the work.
- Smallest plan fix: T632 also owns `tests/security/tests/vault_readers.rs` solely to add one `READERS` row with `&["messaging"]`, or the goal leaves it to a named later task.

---

## T631 (auto-confirm fixture): GAPS, 1 RED, 1 MINOR

Checked and clean: T942 lists T631; the anchor holds (`tests/integration/tests/auto_confirm.rs:171` “let business = create(db, false, at(0)).await.expect("business");”); making the business Active changes no other assertion (counts are filtered by kind, `tests/integration/tests/auto_confirm.rs:311`).

**T631-1. RED (lands on T942), kinds 4 and 5: the check row can be written with no ROC class covering the job, and T942's full Confirm check refuses that.**
- Evidence: `kit/prompts/T631.md:11` “the `signed_in` business has an Active account and one fresh Active `roc` `licensing.license_check` row”. The job is plumbing (`tests/integration/tests/auto_confirm.rs:254` “record_job_facts(db, job, "plumbing_repair", &types)”) and a charge is expected (`tests/integration/tests/auto_confirm.rs:387` “assert_eq!(done, AutoConfirmed::Tried(paid.clone()));”). T942 refuses a fresh check whose class is gone (`docs/handoff/drafts/TESTS-GATEC2/qjcl_q02_current_eligibility.rs.txt:684` “/// PICK-020: fresh Active check for a different class is not enough to Confirm HVAC.”) and runs it in auto-confirm (`kit/tasks.json:65906` “Auto-confirm runs the full Confirm check before `charge_off_session`”). Classes come only from the latest ROC list: `app/licensing/src/holder.rs:245` “/// D-2743: the classes the latest ROC list shows Active for the normalised `number`, sorted; an”.
- Why it breaks: a check row by fixture SQL (allowed by the goal) with no list, or a list whose class doesn't cover the job, passes T631's acceptance but leaves the business no class; after T942 no charge is tried and the TD-FEE-30 assertions fail. T942 edits no fixture.
- Smallest plan fix: T631's goal says the check comes from `import_roc_list` dated today in Arizona with the fake number Active in `CR-37` (`app/licensing/src/tests/class_map.rs:36` “assert!(yes("CR-37", "plumbing_repair", "leak repair"));”), then `check_license`, as `app/server/tests/door_matrix.rs:1029` does; the acceptance adds *the latest ROC list holds a class covering the job*.

**T631-2. MINOR, kind 5: `checked_at` at the test clock can't come from the public call.** `kit/prompts/T631.md:9` “`checked_at` at the test clock”, but `app/licensing/src/service.rs:311` “INSERT INTO licensing.license_check (business_id, source, license_number, list_date, status)” leaves the default (`migrations/0050_licensing_imports.sql:55` “checked_at timestamptz NOT NULL DEFAULT clock_timestamp()”). Still fresh, so nothing fails. Fix: *the database clock when written by `check_license`*.

---

## T549 (audit part 1): CLEAR

Checked: all six crates have `CLAUDE.md` and `NOTES.md`; `docs/build-readiness.md:42` holds the stage-5 row; `docs/handoff/drafts/T549.md` exists; `docs/audits/` is T549's to create. T971, T972, T120, T548 and T769 are ancestors; T550 is not (parts stay parallel). T538's place in the barrier is T971-1. Can't tell: `docs/threat-model.md` and the five audit scanners (not in the snapshot).

## T550 (audit part 2): CLEAR

Checked: all five crates have `CLAUDE.md` and `NOTES.md`; `docs/handoff/drafts/T550.md` exists; the draft's barrier finding (37 prerequisites outside) is fixed, only T538 remains (T971-1). Same can't-tells as T549.

## T125 (audit part 3 and merge): CLEAR

Checked: all eight crates have `CLAUDE.md` and `NOTES.md`; parts 1 to 3 cover all 19 crates; the part files come from T549 and T550 (both deps); the CR-WEBCHAT (W01 to W08) and CR-OWNER (O01 to O07) findings exist; T982 to T989, T991, T992 and T140 exist. Can't tell: whether the runner counts the D-5567 copy exemption (not in the snapshot: `runner/`); the acceptance already says to block then.
