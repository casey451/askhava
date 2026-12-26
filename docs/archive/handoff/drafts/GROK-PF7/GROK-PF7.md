# GROK-PF7: pre-claim plan-gap audit of 14 tasks

Snapshot: `repo/` at main 739961b (Dec 6, 2026, 21:10Z; 1:10 PM PST). Every anchor below is a full repo path in this snapshot, and every quote was script-checked against the line it cites (within 3 lines). Fake data only. Cross-task items are in `GROK-PF7-crosscheck.md`.

## Summary

| Task | Verdict | BLOCKER | RED | MINOR |
|---|---|---|---|---|
| T823 | GAPS | 0 | 0 | 2 |
| T906 | GAPS | 0 | **1** | 2 |
| T119 | GAPS | **1** | 0 | 3 |
| T852 | GAPS | 0 | 0 | 2 |
| T853 | GAPS | **1** | 0 | 4 |
| T532 | GAPS | 0 | 0 | 1 |
| T533 | GAPS | 0 | 0 | 3 |
| T498 | GAPS | 0 | 0 | 2 |
| T499 | GAPS | 0 | 0 | 1 |
| T509 | GAPS | 0 | 0 | 5 |
| T510 | GAPS | 0 | **1** | 6 |
| T513 | GAPS | **1** | **1** | 3 |
| T551 | GAPS | 0 | **1** | 2 |
| T514 | GAPS | 0 | 0 | 2 |
| **Total** | **14 GAPS, 0 CLEAR** | **3** | **4** | **38** |

## Read first: the three blockers and four REDs

1. **T119 BLOCKER:** once T119 adds the homeowner number to `keyedEnv`, the keyed `/request` page becomes the *Text ... from your phone to continue* page, so two unowned e2e specs (`tests/e2e/web_chat.spec.ts`, `tests/e2e/web_chat_errors.spec.ts`) go red, and T119's own rule says stop.
2. **T853 BLOCKER:** the goal needs the pick notice by text, but `run_pick_notice` queues email recipients only and no task changes it.
3. **T513 BLOCKER:** the required fix of the brains README line 3 changes a line that `kit/tasks.json` and T513's own prompt cite in backticks, so T499's check fails however the line is fixed.
4. **T906 RED:** a draft case asserts one SMS age reply on a web-only request; the consent guard drops that text (failed 4 of 4 runs on patched main).
5. **T510 RED:** T510 measures 44.9% of the window today against the 45% docs limit; the plan file it must read pushes it over, and plan health then refuses the claim.
6. **T513 and T551 RED:** compacting a brain's pasted checklist forces a prompt regeneration, which rewrites drifted budgets in the locked `kit/tasks.json` that docs tasks can't change.

### Severity changes made in this combined pass
- **T510-1 kept RED, mechanism corrected.** The group said the next `gen_prompts.py` run makes `validate_tasks.py` fail on T510's branch. Not so: plain `--check` only notes drift (`tests/test_gen_prompts.py:352` "assert gp.main([\"--root\", str(root), \"--check\"]) == 0"). The real stop is plan health at claim (T510-1).
- **T514-1 lowered RED to MINOR.** T514 is a harness task with an Opus reviewer, and `docs/governance.md:14` lets such a task change Blueprint files. Whether the change rules let it commit re-derived budgets in unowned `kit/tasks.json` is can't tell (not in the snapshot: `scripts/`).
- **T823 twin item dropped** (was MINOR): `twin/` is absent, so it is a can't tell, not a gap.
- **T906-2 corrected:** `docs/handoff/drafts/IMPL-AV/T906.patch.txt` does exist; the gap is that the acceptance names a superseded draft, not a missing one.
- **T852-2 added** (MINOR): T852's D-6187 sentence goes false if T119 lands first (they are unordered).
- **T513-4 and T551-2** rest on older copies (see below) and stay MINOR, labeled.

## What the snapshot lacks (applies to every "can't tell" below)

Absent: `.github/`, `scripts/`, `stand_ins/`, `runner/`, `twin/`, `Cargo.lock`, root `CLAUDE.md`, `kit/plan.lock`, `kit/runner.json`, `kit/state.json`, `kit/doc_budgets.json`, `kit/prompts/TEMPLATE.md`; under `docs/`: `decisions.md`, `brains/`, `reviews/`, `audit/`, `legal/`, `catalog/`, `ai-operating-manual.md`, every dated `docs/handoff/20*.md`; and the WIP refs (`claude/wip/T119-a2`, T901's WIP). The fixed wording used below is **can't tell (not in the snapshot: X)**.

Where group 5 needed brain contents or `scripts/gen_prompts.py`, it used a Nov 23 git clone (fbf6b9f5d) and the Nov 30 package copies. Findings that rest on them are marked **[older copy]**. Each BLOCKER and RED below stands on snapshot evidence alone.

---

## T823 (refreshed IMPL-BD draft): GAPS, 2 MINOR

Patch check (group 1, in a scratch copy of main 739961b): `docs/handoff/drafts/IMPL-BD/T823.patch.txt` applies with no fuzz and touches only T823's 7 owned files. Every base blob matches main except `app/intake/src/replies.rs`, which the patch took from main plus T901's WIP (D-6744). T901 owns that file, is a dep and is not built yet (its migration `0223_intake_web_chat_age_stop.sql` is absent), so whether the patch applies after T901's final version is can't tell (not in the snapshot: T901's WIP). The patched tree breaks no unowned test that can run here; `intake_second_miss` 14/14 and `name_address_answer` 5/5 pass. Functions stay under 50 lines (largest `timing_answer`, 48). The new `Urgency::NotSure` and `Timing::NotSure` have no exhaustive match outside owned files.

**Gap 1. MINOR, kind 5 (acceptance still names the replaced draft).**
- Evidence: `kit/prompts/T823.md:11` "D-6629: start from `docs/handoff/drafts/IMPL-AS/T823.patch.txt`". IMPL-BD appears only in the shortened D-6744 excerpt: `kit/prompts/T823.md:98` "T823 starts from `docs/handoff/drafts/IMPL-BD/T823.patch.txt`".
- Why it breaks: the acceptance wins over a pasted decision, so a worker may start from IMPL-AS, which D-6744 says no longer applies after T901. IMPL-BD holds only the two patches (no run results).
- Smallest fix: in the acceptance, replace the D-6629 clause with *D-6744: start from `docs/handoff/drafts/IMPL-BD/T823.patch.txt`*, and swap the IMPL-AS run-results entry in `reads`.

**Gap 2. MINOR, kind 5 (stale goal anchors).** Now at:
- service.rs line 583 is `app/intake/src/service.rs:1045` "let wants_choice = urgency != Urgency::ByDay";
- replies.rs line 233 is `app/intake/src/replies.rs:184` "let check_in = !answered_elsewhere && !on_911_list;"; lines 236 to 239 are now 187; `consent_first` 277 is 229; `in_request` 335 is 267; `reads_as_address` 330 is `app/intake/src/replies.rs:372`;
- rules.rs lines 497 to 506 are `app/intake/src/rules.rs:420` "pub fn split_name_address(raw: &str) -> Option<(String, String)> {";
- name_address_answer.rs line 444 is `app/server/tests/name_address_answer.rs:458` "asked again once"; the doc comment 415 to 416 is 429 to 430; T675's walks 373, 423 and 674 are 388, 439 and 687. TD-INT-42's line 442 is now 458.
- Smallest fix: update the anchors, or add *locate by name*, as T906's acceptance does.

Draft note (not a plan gap): the patch's "No sé" rule matches the folded pair anywhere in the reply (`docs/handoff/drafts/IMPL-BD/T823.patch.txt:29` "matches!(pair, (\"not\", \"sure\")"), so *no se puede esperar* would read as Not sure. The trade question avoids that on purpose (`app/intake/src/tests/trade_question.rs:67` "q.read(\"no se puede cerrar la puerta del patio\"),"). No required test covers it.

Can't tell: the twin steps the goal mentions (not in the snapshot: `twin/`); clippy (not run, disk).

---

## T906 (refreshed IMPL-BD draft, on top of T823): GAPS, 1 RED, 2 MINOR

Patch check: `docs/handoff/drafts/IMPL-BD/T906.patch.txt` applies cleanly after T823's. It touches T906's 4 owned files plus the common `app/intake/src/api.rs`, where it only adds its own `pub use` items (`docs/handoff/drafts/IMPL-BD/T906.patch.txt:11` "AGE_STOP_JOB_OPEN, Answer, JobStart, Opened, Recorded, Taken, ask_name_address, begin_job,"). Its raw `sqlx::query*` calls are in `tests/integration/`, outside `app/`. No new crate. `IntakeError::Alert` already exists and `raise_alert_once` matches the goal (`app/ops/src/api.rs:379`).

**Gap 1. RED, kind 4 (a required case asserts an age text the consent guard can't send).** Re-verified; kept.
- The case turns consent web-only (`docs/handoff/drafts/IMPL-BD/T906.patch.txt:1138` "web_only(&mut db, req).await;"), then calls `settled`, which asserts `docs/handoff/drafts/IMPL-BD/T906.patch.txt:563` "assert_eq!(age_replies(db, who).await, 1);", and also zero `sms` consent rows (`docs/handoff/drafts/IMPL-BD/T906.patch.txt:1153`).
- The stop path drops a refused text: `app/intake/src/conversation.rs:595` "Err(IntakeError::NoConsent) => Ok(None),". A request with no `sms` record is refused.
- Result: fails 4 of 4 runs on patched main (line 246 of the patched age-stop test, left 0, right 1). No unbuilt dep of T906 owns the consent guard or the stop's text path.
- Why it breaks: D-6440 lets the worker change only setup, never assertions, and no setup gives one SMS age text with zero `sms` consent.
- Smallest fix: rule that a stop on a web-only request queues no SMS age text; this case asserts `age_replies` 0 and an unchanged outbox, using its own copy of `settled`. Log it toward CON-005.

**Gap 2. MINOR, kind 5 (acceptance names the superseded draft).**
- Evidence: `kit/prompts/T906.md:11` "D-6638: ChatGPT's IMPL-AV refreshes IMPL-W2b". `docs/handoff/drafts/IMPL-AV/T906.patch.txt` is present, but `kit/prompts/T906.md:83` "after T901 (`claude/wip/T901-a1`) the verified drafts IMPL-AS (T823) and IMPL-AV (T906) no longer apply".
- Smallest fix: acceptance gains *D-6744: start from `docs/handoff/drafts/IMPL-BD/T906.patch.txt` on top of T823's*; drop the IMPL-AV pointer.

**Gap 3. MINOR, kind 5 (stale goal anchors and one false sentence).**
- `cancel_job` conversation.rs lines 422 and 429 are now `app/intake/src/conversation.rs:603` "async fn cancel_job(db: &mut PgConnection, job: Uuid, at: Timestamp) -> Result<(), IntakeError> {" and 610.
- The *reverse of the web turn* lock-order sentence no longer holds: the web turn now locks the homeowner first (`app/intake/src/web_chat.rs:377` "models::lock_homeowner(tx, homeowner).await?;").
- Smallest fix: drop the reverse-order sentence; the acceptance already says locate by name.

---

## T119 (J4 vendor outage, attempt 3 from IMPL-BE): GAPS, 1 BLOCKER, 3 MINOR

Checked: all 15 deps have landed work on main; the patch imports no T222 or T851 helper; no Rust, migration, raw query or new crate. T119's owned files have no unordered co-owner (`tests/e2e/j4.ts` and `tests/e2e/webserver.ts` later owners T958, T962 and T967 all follow it).

**Gap 1. BLOCKER, kind 2 (the homeowner number turns the keyed `/request` chat into a "text us" page).** Re-verified line by line.
- T119 adds `ASKHAVA_HOMEOWNER_NUMBER` to `keyedEnv`; both the worker and the keyed web binary start with it (`tests/e2e/webserver.ts:284` "const keyed = keyedEnv(env);", `tests/e2e/webserver.ts:304` "start(\"keyed web\", join(REPO_ROOT, \"target\", \"debug\", \"server\"), [], keyed, \"keyed-web\"),").
- The web binary hands it to the chat: `app/server/src/main.rs:159` "let texting = askhava_server::homeowner_number(settings, &env)?;".
- The chat reads it on wall-clock time: `app/server/src/chat_codes.rs:87` "homeowner_texting_number(db, texting.clone(), Timestamp::now())". The e2e launch date has passed (`tests/e2e/webserver.ts:171` "ASKHAVA_LAUNCH_DATE: \"2026-01-15T07:00:00Z\",").
- With a number and a reached date, only the line's switch decides: `app/businesses/src/texting_switch.rs:42` "if !launch.is_some_and(|launch| launch <= now) || number.is_none() {". With no `mode_state` row, homeowner texting defaults on: `app/messaging/src/mode_state.rs:286` "texting_on: audience == Audience::Homeowner,".
- A fresh page reads it on every render (`app/site/src/chat.rs:1068` "let number = if ask != Ask::Live && chat_web_open(&mut db, &turn.key()).await? {") and is forced Live (`app/site/src/chat.rs:1039` "ask = if number.is_some() || (verified && ask == Ask::Live) {").
- The Live page has no job box and no WEB-014 block: `app/site/templates/request.html:33` "Text {{ live_number }} from your phone to continue.".
- Unowned specs that then fail (main project, keyed binary):
  - `tests/e2e/web_chat.spec.ts:90` "async function toNumber(page: Page): Promise<void> {" expects the job box; 5 of 6 cases fail (three through `toNumber`, the cross-site case reading the form's `csrf`, and the first-screen case at `tests/e2e/web_chat.spec.ts:117` "const english = html.indexOf('data-fixed=\"WEB-014\"');"). Owners T594, T609, T644, T763, T545, T801, all done deps.
  - `tests/e2e/web_chat_errors.spec.ts:57` "const words = page.getByLabel(\"What job do you need done?\");" at 320 and 1280 px (owner T656, a dep).
- Only the suspended case pins the line off today (`tests/e2e/web_chat.spec.ts:208`). No main-project spec writes a texting-off row before these run.
- Why it breaks: `kit/prompts/T119.md:9` "if a spec this task does not own still goes red because texts now go out, report a plan gap and never edit that spec." The draft run notes checked only `tsc` and eslint (`docs/handoff/drafts/TESTS-17/run-results-on-main.txt:1` "Not run here: the journeys need the keyed binary and run in CI (E2e, Ally).").
- Smallest fix (pick one; see Decisions): (a) T119 also owns the two specs, solely to add a `beforeAll`/`afterAll` that stores a texting-off homeowner row and restores the one it read, as `tests/e2e/web_chat.spec.ts:208` does; files budget 5 to 7. (b) Give the number to the worker only: the keyed web binary uses it just for the chat and home-page display (`app/server/src/main.rs:165` ".with_homeowner_texting(texting, settings.launch_date());"), and J4's own web steps run suspended or web-and-email. This changes D-5716's *adds only ... to `keyedEnv`* wording. (c) Seed texting off in `tests/e2e/webserver.ts`, which contradicts D-5716.

**Gap 2. MINOR, kind 5 (the patch's base is the WIP ref, but Start and Acceptance point elsewhere).**
- `kit/prompts/T119.md:92` "attempt 3 continues from `claude/wip/T119-a2` and starts by applying `docs/handoff/drafts/IMPL-BE/T119.patch.txt`" sits only in a cut-off decision summary; `kit/prompts/T119.md:17` "Create `claude/task/T119-e2e-j4-outage` from the latest `main`; work only there." and `kit/prompts/T119.md:11` "Copy each to its owned path".
- The patch edits files not on main (`docs/handoff/drafts/IMPL-BE/T119.patch.txt:2` "index 9e50932..1b33b94 100644"); `git apply --check` fails on main and on the TESTS-17 drafts (blobs match neither).
- Smallest fix: goal sentence *Check out `claude/wip/T119-a2`, apply `docs/handoff/drafts/IMPL-BE/T119.patch.txt` first, and do not copy the TESTS-17 j4 drafts again.* Whether it applies to that ref: can't tell (not in the snapshot: the WIP ref).

**Gap 3. MINOR, kind 5 (the patch drops an assertion the acceptance keeps).**
- `docs/handoff/drafts/IMPL-BE/T119.patch.txt:438` "no text from any number while suspended" is removed; its replacement checks one body only (`docs/handoff/drafts/IMPL-BE/T119.patch.txt:439` "filter((m) => m.body === later.body)").
- Against `kit/prompts/T119.md:11` "Keep all original assertions." and TXT-022 (`docs/test-design.md:107` "no other number is used").
- Smallest fix: keep the all-texts check in owned `tests/e2e/j4.ts`; if Verify texts must be excluded, filter only those and log why.

**Gap 4. MINOR, kind 5 (stale anchors, one stale reason).**
- `keyedEnv` is now `tests/e2e/webserver.ts:150` "function keyedEnv(env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {" to 177 (prompt: 143 to 170).
- `homeowner_number` is now `app/server/src/lib.rs:2609` "pub fn homeowner_number(" (prompt: 2345); the sender build is `app/server/src/lib.rs:1645` "let sender = outbox_sender(" (prompt: 2267 to 2276).
- `kit/prompts/T119.md:9` "the stand-in's only accepted From" is stale: `tests/contract/test_business_from.py:1` "The fake Twilio accepts the fake business sending number as a second From". The number itself stays right.
- Smallest fix: update the anchors and the reason.

Draft-patch notes (fixable in owned files, not counted): the patch seeds no businesses for its homeowners and relies on J1's leftovers; its business-message control can't pass as written, because business texting starts off (`tests/e2e/webserver.ts:162`) and fixture members have no email; the email is still sealed by SQL (`docs/handoff/drafts/IMPL-BE/T119.patch.txt:300` "the production update-email contract needs verification"); its fresh fake numbers 0186 to 0195 overlap `web_chat_errors` and T533's 0194 and run out after three reruns on one database.

Can't tell: whether the postimage passes `tsc`/eslint (base files absent); whether Verify texts reach `sentTexts()` (not in the snapshot: `stand_ins/`).

---

## T852 (J1 variants): GAPS, 2 MINOR

Depends on T222 not yet built (`tests/e2e/j1_full.ts` absent). T480's served Spanish switch is built (`app/portals/src/owner_portal.rs:1389` "pub async fn owner_spanish("), so the goal's conditional plan gap does not fire. The draft spec copies whole to the single owned path; every non-journey import exists today.

**Gap 1. MINOR, kind 5 (stale anchor).** `kit/prompts/T852.md:9` "(`tests/e2e/playwright.config.ts:21`)" now points at a comment; the LATE list is `tests/e2e/playwright.config.ts:23` "const LATE = [" to 30. Fix: `:21` becomes `:23` (GROK-PF2 raised it for T853; never applied).

**Gap 2. MINOR, kind 5 (D-6187 goes false if T119 lands first; added in this pass).** `kit/prompts/T852.md:11` "the harness sets no homeowner number, so a homeowner text is proven by the row the app queued". T119 adds that number and is unordered with T852. The draft doesn't drive `/request`, so nothing goes red. Fix: *once T119 lands, a homeowner text may also be read from the fake carrier by MessageKey*.

---

## T853 (J2 variants): GAPS, 1 BLOCKER, 4 MINOR

Depends on T851 (`tests/e2e/j2_full.ts` absent) and T567 (no `accept_authorization` call in `app/portals/src/confirm_pay.rs`) not yet built. T920's business number is in (`tests/e2e/webserver.ts:162`).

**Gap 1. BLOCKER, kind 1/4 (no producer sends the pick notice by text).** Re-verified.
- Goal: `kit/prompts/T853.md:9` "a business that chose both gets the card and pick by text from the business number too". Spec: `docs/spec/businesses.md:41` "when the business chose text, their linked phone with text consent".
- The pick notice carries email recipients and no `texts` key: `app/picks/src/handlers.rs:98` "let to = notice_addresses(&mut tx, business, NoticePurpose::PicksAndRelease)" and `app/picks/src/handlers.rs:108` "\"template\": template, \"business\": business, \"pick\": pick, \"to\": to,".
- The sender texts only listed phones: `app/messaging/src/business_notices.rs:305` "let texts = p[\"texts\"].as_array().map_or(&[][..], Vec::as_slice);". Only the card notice fills it (`app/quotes/src/card_notices.rs:60` "\"business\": business, \"job\": job, \"to\": to, \"texts\": texts,"). No other non-test producer in `app/`, and no task in `kit/tasks.json` that owns `app/picks/src/handlers.rs` adds one.
- Why it breaks: the draft polls for two texts, one pick/accept (`docs/handoff/drafts/TESTS-16/j2_full_variants.spec.ts.txt:131` "expect(sms.some((m) => /pick|accept/i.test(m.body))).toBe(true);"); T853 owns only the spec, so it must stop.
- Smallest fix: a narrow stage-5 task before T853 that owns `app/picks/src/handlers.rs` plus one integration test, adding the `texts` list as `queue_card_notice` does; existing assertions such as `tests/integration/tests/confirm_window.rs:255` "assert_eq!(notice[\"to\"], json!([owner_box, billing_box]));" keep passing. Or narrow T853 to the card by text and log the pick residual against a named later task.

**Gap 2. MINOR, kind 5 (goal and D-6650 disagree on the handyman reason).** `kit/prompts/T853.md:9` "a handyman quote of $1,000.00 refused with the limit explanation (LIC-019)" against `kit/prompts/T853.md:11` "(do not assert the reason)"; the certification check fires first (`app/licensing/src/handyman.rs:208` "if quote.handyman && !quote.certified {"). Fix: goal uses D-6650's wording.

**Gap 3. MINOR, kind 4/5 (the "two sign-ups" allowance is already spent).** `kit/prompts/T853.md:9` "At most two form sign-ups per run"; the limit is `app/portals/src/limits.rs:50` "Limit::daily(\"portals.signups_per_ip\", 5);" on real time (`app/server/src/business_signup.rs:649` "let now = Timestamp::now();"). Main uses 3, then T533 and T851 one each before T853 runs. The draft seeds its businesses, so it still passes. Fix: *no form sign-ups; every business from the `keyed.ts`/`j2.ts` seeds* (GROK-PF2 C2, not applied).

**Gap 4. MINOR, kind 5 (stale anchor).** Same as T852 Gap 1: `kit/prompts/T853.md:9` cites `playwright.config.ts` line 21; the LATE list starts at 23.

**Gap 5. MINOR, kind 5 (draft change-map anchors drifted).** In `docs/handoff/drafts/T853.md`: `acceptAuthorization` is now `tests/e2e/j2.ts:131` "export async function acceptAuthorization(", `callsTo` 194, `deliverSuccess` 184; `app/payments/src/free_wins.rs:62` "in_free_win_window"; `app/picks/src/confirm_reminders.rs:308` "pub async fn lapse(". The goal wins, so optional.

---

## T532 (keyboard-only full journeys): GAPS, 1 MINOR

Depends on T222 and T851 not yet built. The a11y LATE list is in (`tests/a11y/playwright.config.ts:22` "const LATE = [\"**/j_full_keyboard*.spec.ts\""); `tests/e2e/j3.ts:19` "export interface Driver {" still matches. a11y sign-ups reach 4 of 5.

**Gap 1. MINOR, kind 5 (nobody owns the web-chat start's keyboard run).** `kit/prompts/T532.md:9` "the web-chat start's keyboard run is T533's" against `kit/prompts/T533.md:11` "M12: no additional keyboard-only full run in T533; T532 owns keyboard parity." J1's keyboard rule (`docs/test-design.md:75`) is then unowned for the web-chat start. Fix: one sentence in both prompts naming the owner (crosscheck 7).

---

## T533 (J1/J2 in web-and-email): GAPS, 3 MINOR

Depends on T222, T851 and T863 not yet built (`migrations/0222_picks_code_email.sql` absent). Its draft switches to web-and-email before `/request` (`docs/handoff/drafts/TESTS-17/j1_j2_web_email.spec.ts.txt:50` "await p.getByLabel(web ? \"Web and email only\" : \"By text\").check();"), so T119 Gap 1 does not hit it.

**Gap 1. MINOR, kind 5.** Same as T532 Gap 1, from T533's side.

**Gap 2. MINOR, kind 5 (stale anchor).** `kit/prompts/T533.md:9` "(`tests/e2e/j2.ts:192`, `callsTo`)"; now `tests/e2e/j2.ts:194` "export async function callsTo(". Fix: 192 becomes 194.

**Gap 3. MINOR, kind 5 (stale anchor).** `kit/prompts/T533.md:9` "(`tests/e2e/keyed.ts:85` uses `now()`)"; now `tests/e2e/keyed.ts:87` "export function instantSql(at?: string, fallback = \"now()\"): string {". Fix: cite 87 and say *pass the app clock's instant to the seed's `at`*.

---

## T498 (documentation efficiency plan): GAPS, 2 MINOR

Only owner of the plan file; every reader runs after it.

**Gap 1. MINOR, kind 5 (the plan can pin lines the compaction tasks must change).** `kit/prompts/T498.md:9` "its lines cited elsewhere as `path:N` (those stay fixed)"; T499's check fails on any backticked citation of a map-named file (`kit/prompts/T499.md:9` "citations of files the map does not name are not checked"). A plan row like a backticked notes range would pin those lines for T509 or T510. Fix: *name lines of files T507 to T514, T551 or T552 change in plain text, never as a backticked `path:N`*.

**Gap 2. MINOR, kind 5 (owner range).** `kit/prompts/T498.md:9` "planned change and owner task (T499 to T514)" leaves T551 and T552 out. Fix: *(T499 to T514, T551, T552; digest rows: T720)*.

---

## T499 (compaction check, CI step, writing standard): GAPS, 1 MINOR

Ordering clean: T788 (the other `docs/code-docs.md` owner) runs before; of 16 other CI workflow owners, 15 run before and T514 after.

**Gap 1. MINOR, kind 5 (two rule texts in one goal).** `kit/prompts/T499.md:9` "Across the whole tree, any backticked `path:N` or `path:N-M` cited outside `docs/decisions.md`" and later D-6751's file limit. A worker building the first text recreates the PF4 T514 failure. Fix: replace the first sentence with D-6751's wording; make the changed-cited-line test use a map-named file, plus a passing case for an unnamed one.

Can't tell: where the new CI step lands relative to the line T514 cites (not in the snapshot: `.github/`).

---

## T509 (crate notes: quotes, messaging, server): GAPS, 5 MINOR

Sizes: 1,052 lines, 317,880 bytes of notes against 800 changed lines; guides all under the 7,392-byte trim threshold.

**Gap 1. MINOR, kind 6 (context budget stale; over the limit if the plan is large).** `kit/prompts/T509.md:48` "800 changed lines and 33% of the context window". The formula (`tests/test_gen_prompts.py:338` "expected = -(-(len(prompt.encode()) + 480_000) * 100 // (4 * 200_000))", owned and read files in full) gives 20,276 + 317,880 bytes = 43% today. Plan health refuses a claim over the limit (`docs/architecture/harness-checks.md:13` "checks a task's plan before it is claimed: (a) its measured context against its limit"), which is 45 (`tests/test_validate_tasks.py:669`). T509 stays at 45 or under only while the plan is at most 21,844 bytes; its cap is 48 KB. Fix: split T509 (server alone; quotes plus messaging), or cap the plan at 20 KB.

**Gap 2. MINOR, kind 5 (a changed guide can escape the check).** Nothing makes the map name a guide it changes; `app/messaging/CLAUDE.md:7` "More: `(never 1)` in NOTES.md." is cited at `kit/tasks.json:32333`. Fix: *the map names each crate `CLAUDE.md` this task changes*.

**Gap 3. MINOR, kind 5 (merging can drop `(never N)` tags the guides point to).** `kit/prompts/T509.md:9` "a merged line stays within 600 characters with one leading section tag"; guides point by tag, e.g. `app/server/CLAUDE.md:32` "More: `(never 25)` in NOTES.md." (53 such pointers across the three). Fix: *each `(never N)` entry a guide names keeps its own line and tag*.

**Gap 4. MINOR, kind 5 (acceptance command's default base breaks on a retry).** `kit/prompts/T509.md:11` uses the map's recorded base; only `Ci` uses the merge base (`kit/prompts/T499.md:9` "Lines or cited code changed on `main` since the recorded base are not flagged"). Fix: add `--base $(git merge-base origin/main HEAD)` to the acceptance (same for T510).

**Gap 5. MINOR, kind 3 (condensing while another task writes the crate).** `docs/code-docs.md:24` "made only while no task that writes that crate is in flight", yet `docs/code-docs.md:20` "room for two tasks in flight at `crate_cap` 2". T942 and T944 (`kit/tasks.json:65069`, `kit/tasks.json:65284`) and T949 (`kit/tasks.json:65814`) own these guides and are unordered with T509. Fix: add T942, T944 and T949 to T509's deps (cycle-free, computed), or hold its crates alone.

---

## T510 (crate notes: 11 crates): GAPS, 1 RED, 6 MINOR

Sizes: 11 notes files, 1,189 lines, 337,917 bytes; `app/privacy/CLAUDE.md` is 7,460 bytes.

**Gap 1. RED, kind 6 (context over the docs limit once the plan exists; refused at claim).** Formula checked.
- `kit/prompts/T510.md:56` "800 changed lines and 38% of the context window". Measured with `tests/test_gen_prompts.py:338`: 21,278 + 337,917 = 359,195 bytes = 44.9%, so 45 today, the limit itself (`tests/test_validate_tasks.py:669` "45 for build, docs and audit").
- The formula is right: the snapshot test counts a 400,000-byte read and an 80,000-byte owned file in full (`tests/test_gen_prompts.py:331` "task[\"reads\"] = [\"docs/spec/fake.md\", \"big.md\"]"). T510 reads the plan in full, and the plan is not yet written (T498).
- Why it breaks: any plan over 805 bytes takes T510 to 46% or more, and plan health refuses the claim (`docs/architecture/harness-checks.md:13` "a task with problems stays QUEUED"). Notes growth from unordered tasks adds to it. Correction to the group draft: no branch test fails; non-strict `--check` only notes drift (`tests/test_gen_prompts.py:353` "regenerate to refresh").
- Smallest fix: split T510 in two (licensing, privacy, calls, jobs; then core, adapters, ai, ops, catalog, site, recovery), about 30% and 20%.

**Gap 2. MINOR, kind 5 (cited notes lines pin the top of two files).** `kit/prompts/T510.md:9` protects only guide lines. Two notes lines are cited: `app/jobs/NOTES.md:108` "(T819, D-5399)" (at `kit/tasks.json:57028`) and `app/adapters/NOTES.md:26` "are removed with `create_refund` by T132" (at `kit/tasks.json:36299`). Any net removal above them fails T499's check. Fix: *no line is added or removed above jobs notes line 108 or adapters notes line 26; shorten in place there*.

**Gap 3. MINOR, kind 3 (unordered tasks edit lines T510 compacts).** T132 rewords adapters line 26 (`kit/tasks.json:36299` "reword the \"T132 removes it\" lines"); T403 builds the text `app/calls/NOTES.md:4` "Not here yet: the who's-calling text (TXT-027, D-1687)" lists and edits the calls guide (`kit/tasks.json:10997`). Both unordered. Fix: add T132 and T403 to T510's deps (cycle-free), and hold its crates alone.

**Gap 4. MINOR, kind 5.** As T509 Gap 2 (unnamed guides escape the check). Same fix.

**Gap 5. MINOR, kind 5.** As T509 Gap 3, for `app/core/CLAUDE.md:28` "More: `(never 21)` in NOTES.md." pointing at `app/core/NOTES.md:74`. Same fix.

**Gap 6. MINOR, kind 5.** As T509 Gap 4 (retry base, `kit/prompts/T510.md:11`). Same fix.

**Gap 7. MINOR, kind 5 (privacy guide trim unmentioned).** `docs/code-docs.md:22` says a task writing a crate whose guide is over 7,392 bytes "trims it to at most 5,500 bytes in the same pull request"; `app/privacy/CLAUDE.md` is 7,460 bytes. Fix: *if the privacy guide is over 7,392 bytes at claim, do the D-5080 trim first and name both files in the map*.

---

## T513 (brains compaction, part 1): GAPS, 1 BLOCKER, 1 RED, 3 MINOR

Deps: only T499. No other task owns a brains file. The brains themselves are can't tell (not in the snapshot: `docs/brains/`); group 5's size table (six files, 150,586 bytes, about 31 KB freely cuttable after the last cited line) is **[older copy]**.

**Gap 1. BLOCKER, kind 5 (the required README line-3 fix breaks a backticked citation of that line).** Stands on snapshot evidence.
- `kit/prompts/T513.md:9` "says the brains are locked in `kit/plan.lock`; they are not" and "this task corrects that line and logs a `docs/decisions.md` entry". The same backticked README line-3 citation is in T513's record (`kit/tasks.json:35697`).
- `kit/prompts/T513.md:9` "No backticked `path:N` cited outside `docs/decisions.md` changes its text at line N."; T499's check fails any such citation of a map-named file whose text changed.
- Why it breaks: the map must name the README because line 3 changes, so `check_doc_compaction.py` fails however the line is fixed, and T513 can't edit `kit/tasks.json`. D-6751 doesn't help, since the README is in the map.
- Smallest fix: cite the line without a number in T513's record (*the README sentence saying the brains are locked in `kit/plan.lock`*) and regenerate T513's prompt; or give T499's map an `allow_cited` list.

**Gap 2. RED, kind 1 (regenerating prompts rewrites the locked `kit/tasks.json`).** Stands on snapshot evidence; the 520-of-774 count is **[older copy]**.
- T513's files are pasted into readers' prompts: `kit/prompts/T119.md:101` "From `docs/brains/accessibility-forms.md` (cite its tags in the PR" (also `kit/prompts/T532.md:107`). So changing a checklist line needs `kit/prompts/T513.md:49` "(regenerate via `python3 scripts/gen_prompts.py` when changing pasted text)", and the acceptance needs `gen_prompts.py --check` (`kit/prompts/T513.md:11`).
- A regeneration writes budgets back (`tests/test_gen_prompts.py:327` "def test_context_is_derived_from_bytes_and_written_back") wherever a stored value is more than 3 points off. On this snapshot at least T507 to T510 are (crosscheck 2). `kit/tasks.json` is Blueprint: `docs/governance.md:14` "Never a `build`, `docs`, `cleanup` or `audit` task through the runner, except the single locked file such a task explicitly owns".
- Why it breaks: committing the rewritten budgets fails the change rules; restoring them leaves regenerated prompts stale, and `Ci` runs the prompt check (`docs/governance.md:37` "Every task prompt matches `kit/tasks.json` and the template").
- Smallest fix (one sentence in T513, T551 and T514): *re-render only prompts whose pasted text changed, with their stored `budget.context_pct`; never commit `kit/tasks.json`*. Or a `--keep-budgets` flag in `gen_prompts.py` from a harness task.

**Gap 3. MINOR, kind 5 (two path-less citations the check can't see).** `kit/prompts/T513.md:9` lists three `kit/tasks.json` citations. Two more use bare continuations: `kit/tasks.json:42557` (T379, email-deliverability 58 and 62) and `kit/tasks.json:25445` "records a 400, which `:64` turns into no retry" (T376). T379 is unordered with T513. Fix: add email-deliverability line 62 and ai-intake line 64 to the goal's list.

**Gap 4. MINOR, kind 5 (stale `gen_prompts.py` anchor) [older copy].** `kit/prompts/T513.md:9` "pastes the checklist into every reader's prompt", citing `gen_prompts.py` line 355. The checklist test is at line 410 (Nov 23) or 422 (Nov 30); Dec 6 is can't tell (not in the snapshot: `scripts/`). Fix: name `brain_excerpt` instead of a line.

**Gap 5. MINOR, kind 3 (the `left` fallback goes to T142, which can't edit `docs/brains/`).** `kit/prompts/T513.md:9` "list the rest in the map's `left` field for T142"; T142 owns `app/`, `migrations/` and four docs files (`kit/tasks.json:41248`). Fix: T142 also owns `docs/brains/`, or T513's leftovers go to `docs/for-casey-review.md`.

---

## T551 (brains compaction, part 2): GAPS, 1 RED, 2 MINOR

Deps: only T499. No other owner; disjoint from T513, T509 and T510.

**Gap 1. RED, kind 1.** As T513 Gap 2. T551's files are pasted too: `kit/prompts/T906.md:91` "From `docs/brains/postgres-operations.md` (cite its tags in the PR". Evidence `kit/prompts/T551.md:49` and `kit/prompts/T551.md:11`. Same fix.

**Gap 2. MINOR, kind 5 [older copy].** As T513 Gap 4, for `kit/prompts/T551.md:9`. Fix: name `brain_excerpt`.

**Gap 3. MINOR, kind 3.** As T513 Gap 5, and T142's goal names only T507 to T513 (`kit/tasks.json:41152` "what T507 to T513 left in their maps' `left` fields"). Fix: T142's goal reads *T507 to T514, T551 and T552* and T142 owns `docs/brains/`, or drop the `left` promise.

Worker note [older copy]: `brain_excerpt` skips a checklist heading containing "casey"; rewording sms-compliance's pre-registration heading without that word starts pasting it into every reader's prompt.

---

## T514 (doc budgets, digest gate, archives): GAPS, 2 MINOR

The PF4 blocker is fixed: D-6751 limits the comparison to map-named files, and T514's map names only hand-off moves. Every earlier owner of T514's files is an ancestor; T142 and T171 follow it.

**Gap 1. MINOR, kind 1 (regeneration and `kit/tasks.json`; lowered from RED).** `kit/prompts/T514.md:11` "`gen_prompts.py --check` passes after regeneration"; a template change re-renders every prompt and re-derives every drifted budget. T514 is a harness task with an Opus reviewer, which `docs/governance.md:14` lets change Blueprint files with a lock rewrite and a decision entry, but it doesn't own `kit/tasks.json`; whether the change rules allow that is can't tell (not in the snapshot: `scripts/`). Fix: the T513 Gap 2 sentence, or state that T514 may commit re-derived budgets.

**Gap 2. MINOR, kind 5 (limit wording for files that don't exist yet).** `kit/prompts/T514.md:9` "a byte limit about 10% over its size after T500 to T513"; `docs/README.md` doesn't exist until T141 (`kit/tasks.json:41035`), which depends on T514, and the range leaves out T551 and T552. Fix: *about 10% over its size at claim (after every dep); for `docs/README.md`, the plan table's target*.

Checked: root `Cargo.toml` line 91 sets debug to false; the digest's pending report exists (`tests/test_check_decision_digest.py:126`); unowned workflow and smoke tests (`tests/test_ci_workflow.py:193`, `tests/test_prehandin.py:184`) don't block a new step. The workflow line-32 text and smoke layout: can't tell (not in the snapshot: `.github/`, `scripts/`).
