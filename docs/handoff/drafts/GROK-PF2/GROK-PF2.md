# GROK-PF2: pre-claim plan-gap audit of the next 30 tasks

Snapshot: `repo/` at main `bdec02a` (December 6, 2026). Every `path:line` below is in this snapshot and was checked by script: the file exists, the line is in range, and each quoted text is on that line (25 words or fewer). A file that isn't in the snapshot is named as "not in snapshot" and never used as a live anchor. All data is fake.

Severity: **BLOCKER** means the worker must stop. **RED** means a required test fails without an unowned change. **MINOR** means a stale anchor or wording. Kinds: 1 unowned code, 2 unowned test asserting old behaviour, 3 ordering, 4 fixture that can't exist, 5 contradiction or stale anchor, 6 rule trap.

Method: for each task we read the prompt and its `kit/tasks.json` record, searched `app/` and `tests/` for every caller and assertion the change touches, and checked ownership and migrations over all 941 tasks with a script. The combiner then reopened every BLOCKER and RED line in the repo. Patch dry-runs were done on scratch copies for T906, T296, T298 and T796, and T934's pure logic was compiled and run. No full cargo build or Playwright run was possible, because the snapshot has no `Cargo.lock`, `.sqlx/`, `stand_ins/` or `package.json`.

## Summary (start order)

| # | Task | Verdict | BLOCKER | RED | MINOR |
|---|---|---|---|---|---|
| 1 | T222 | GAPS | 1 | 0 | 1 |
| 2 | T546 | GAPS | 0 | 0 | 1 |
| 3 | T823 | GAPS | 0 | 0 | 2 |
| 4 | T851 | CLEAR | 0 | 0 | 0 |
| 5 | T532 | CLEAR (inherits T222's BLOCKER) | 0 | 0 | 0 |
| 6 | T852 | GAPS (inherits T222's BLOCKER) | 0 | 0 | 1 |
| 7 | T853 | GAPS | 0 | 1 | 1 |
| 8 | T906 | GAPS | 0 | 0 | 1 |
| 9 | T119 | GAPS | 0 | 2 | 1 |
| 10 | T539 | GAPS | 0 | 1 | 0 |
| 11 | T533 | GAPS | 0 | 0 | 1 |
| 12 | T548 | GAPS | 0 | 0 | 1 |
| 13 | T967 | GAPS | 0 | 0 | 3 |
| 14 | T968 | GAPS | 0 | 1 | 1 |
| 15 | T969 | GAPS | 0 | 1 | 2 |
| 16 | T120 | GAPS | 0 | 0 | 2 |
| 17 | T296 | GAPS | 0 | 0 | 2 |
| 18 | T298 | GAPS | 0 | 0 | 1 |
| 19 | T934 | CLEAR | 0 | 0 | 0 |
| 20 | T975 | GAPS | 1 | 0 | 0 |
| 21 | T982 | GAPS | 0 | 0 | 3 |
| 22 | T987 | CLEAR | 0 | 0 | 0 |
| 23 | T976 | GAPS | 0 | 0 | 1 |
| 24 | T382 | GAPS | 0 | 1 | 3 |
| 25 | T687 | GAPS | 1 | 0 | 2 |
| 26 | T713 | GAPS | 0 | 0 | 3 |
| 27 | T784 | GAPS | 0 | 0 | 4 |
| 28 | T795 | GAPS | 0 | 0 | 1 |
| 29 | T796 | GAPS | 0 | 0 | 1 |
| 30 | T403 | GAPS | 0 | 0 | 3 |

**Totals: 3 BLOCKER, 7 RED, 42 MINOR. 26 tasks with gaps, 4 CLEAR.**

The combiner changed three severities after reopening the evidence: T120's Sentry row went from RED to MINOR, T976's row from RED to MINOR, and T713's privacy-scan row from RED to MINOR. It also added one RED to T119 (`tests/e2e/web_chat.spec.ts:159`). The reasons are given in each section.

All 30 tasks are gated by at least one predecessor that isn't on main yet: T994, T545 or T901 (see the cross-check file).

### BLOCKERs and REDs at a glance

| Task | Sev | One-line fix |
|---|---|---|
| T222 | BLOCKER | T222 also owns `tests/fixtures/license_source/roc` to append fake R-39 and full R-39R rows, or the plan allows labelled seeded licence rows |
| T975 | BLOCKER | Replace the "verify configured provider TTL and provider challenge identity" sentence: the local ten-minute life is the only life here, and SID identity is T939's |
| T687 | BLOCKER | Add `app/quotes/src/formats.rs` to T687's owns, for a `PriceProblem::OverProjectLimit` variant |
| T853 | RED | A harness owner gives the Twilio stand-in a second accepted From (`+12025550199`) before T853 starts |
| T119 | RED | T119 also owns `tests/e2e/intake_order_paths.spec.ts` to read sent bodies through the stand-in |
| T119 | RED | T119 also owns `tests/e2e/web_chat.spec.ts` for the same change at its consent-body read |
| T539 | RED | T539 also owns `app/server/tests/door_matrix.rs`: a multipart wrong-token probe for `/request/photos`, and `refuse` names the posted route |
| T968 | RED | Replace "relevant logs/Sentry" with "relevant logs (Sentry and AI input are T958's residual)" |
| T969 | RED | The same wording change as T968 |
| T382 | RED | The identity flow tests the 60202 mapping with a counting fake `VerifyAdapter`, not the six-attempt stand-in sequence |

---

## T222: J1 full core — GAPS (1 BLOCKER, 1 MINOR)

### T222-1 — BLOCKER — kind 4 (a fixture that can't exist)
- `kit/prompts/T222.md:11` — "replace that obsolete guard and seed with the real importer path (D-6333 M01: full R-39R class, 128-character bound, no truncation)"
- `tests/fixtures/license_source/roc:1` — "license_number,class,status,issued_on"
- `tests/fixtures/license_source/roc:2` — "ROC100001,R-37,Active,2015-06-01" (the whole ROC list; there is no R-39 or R-39R row)
- `tests/e2e/webserver.ts:136` — "ASKHAVA_LICENSE_BASE_URL: `file://${join(REPO_ROOT, "tests", "fixtures", "license_source")}`,"
- `app/licensing/src/daily_lists.rs:316` — "DailyList::Roc => import_roc_list(conn, day, &text).await,"
- `app/quotes/src/card_pool.rs:405` — "let checked = latest_check_allows_card(conn, id, fresh).await;"
- `app/core/src/test_control.rs:227-231` — "/__test/clock" (the only test-control routes are clock, messages and perf; no list-import route)
- **Why it breaks:** step 4 needs two hvac businesses (R-39, and a full-class `R-39R` that ticked AC repair) to come from the real importer, not from directly seeded licence rows (D-6575). In e2e, the importer's only input is T385's fixture list, which holds a single R-37 plumber, and the spec can't feed the importer any other text. `kit/tasks.json` lists `tests/fixtures/license_source/roc` under T385 only. T222 owns just `tests/e2e/j1_full.spec.ts` and `tests/e2e/j1_full.ts`. The R-39 and R-39R holdings can't be produced without an unowned edit or the direct seeding D-6575 forbids. The 128-character class column has landed (`migrations/0225_licensing_full_class.sql`), so the fixture is the only obstacle.
- **Smallest plan fix (pick one):** (a) T222 also owns `tests/fixtures/license_source/roc`, solely to append fake rows (an R-39 number, a full-class `R-39R Air Conditioning and Refrigeration` number, and the other seeded classes), keeping `ROC100001` unchanged, with the ownership exception logged in `docs/decisions.md`. (b) The plan lets T222 seed `licensing.agency_record` and `license_check` rows as labelled fixtures, as `tests/e2e/intake_order_paths.spec.ts:56` already does for R-39, and leaves the importer proof to T957's integration test. T532, T852 and T533 reuse T222's J1 seeding and inherit whichever fix is chosen.

### T222-2 — MINOR — kind 5 (TD row vs an existing fixture number)
- `docs/test-design.md:78` — "A fake homeowner texts "AC blowing warm air" from `+1 928 555 0142`"
- `tests/e2e/j1_homeowner.spec.ts:36` — "const HOMEOWNER = "+19285550142";"
- `tests/e2e/j2.ts:22` — "export const RECORD_PHONE = "+19285550142";"
- `tests/e2e/playwright.config.ts:24` — ""**/j1_full*.spec.ts","
- `tests/e2e/playwright.config.ts:25` — ""**/j1_homeowner.spec.ts","
- **Why:** taken literally, J1 full runs in `late` just before T098's "the first text is the consent" test (`tests/e2e/j1_homeowner.spec.ts:240`) on the same homeowner number. Whether T098 still passes can't be told without a run. The goal itself says only "from a fake number".
- **Fix:** T222's goal names an unused fake 555-01xx number (not 0142 to 0146, 0151, 0152 or 0180 to 0184) and logs it as a deviation from the TD row's literal number.

Re-checked on bdec02a and no longer gaps: the picture-text photo now has a served path (`app/adapters/src/sms.rs:93` `fetch_stand_in_media`, behind `app/adapters/src/base.rs:287`; the harness sets `tests/e2e/webserver.ts:127` `ASKHAVA_APP_ENV: "ci"`). The web binary serves the test clock (`app/server/src/main.rs:75`). The stored job type is `ac_not_cooling` (`app/intake/src/order_dispatch.rs:2211`). The `Driver` anchor `tests/e2e/j3.ts:19` is current. Can't tell: whether hvac asks two or three photos (`docs/catalog/` not in snapshot; the cap is `app/intake/src/photos.rs:53`).

---

## T546 — GAPS (1 MINOR)

### T546-1 — MINOR — kind 5 (acceptance grep vs an unowned line)
- `kit/prompts/T546.md:11` — "Acceptance: `grep -rn receive_chat app tests` finds nothing"
- `app/intake/NOTES.md:418` — "`web_chat` calls `service::receive_chat` and `replies::receive_chat_reply` (enum `Entry`)"
- **Why:** the acceptance grep matches this notes line, and no task in the chain is told to change it. T546 may rewrite it only once NOTES.md is a common path (T437; `runner/` is not in snapshot, so can't tell).
- **Fix:** T546's goal names `app/intake/NOTES.md:418` as a line it rewrites in place, or the grep excludes `NOTES.md`.
- Can't tell: `app/intake/src/web_chat.rs:17` also names `crate::service::receive_chat` in a doc comment. If T545's draft (`docs/handoff/drafts/IMPL-AU3/`, not in snapshot) leaves it, the grep fails on a file T546 doesn't own. Guard: add "`grep -n receive_chat app/intake/src/web_chat.rs` finds nothing" to T545's acceptance.

---

## T823 — GAPS (2 MINOR)

### T823-1 — MINOR — kind 5 (stale anchor)
- `kit/prompts/T823.md:9` cites service.rs line 583 for the emergency choice; that line is now inside `shown()`:
- `app/intake/src/service.rs:581` — "fn shown(said: Vec<Said>) -> Vec<PageReply> {"
- `app/intake/src/service.rs:1086` — "let wants_choice = urgency != Urgency::ByDay && (urgency == Urgency::Today || had_911);"
- **Fix:** the prompt's service.rs line 583 becomes `app/intake/src/service.rs:1086`.

### T823-2 — MINOR — kind 5 (moved anchors; each is findable by name)
- `app/intake/src/rules.rs:420` — "pub fn split_name_address(raw: &str) -> Option<(String, String)> {" (prompt: rules.rs lines 497 to 506)
- `app/intake/src/replies.rs:425` — "pub fn reads_as_address(raw: &str) -> bool {" (prompt: replies.rs line 330)
- `app/intake/src/replies.rs:319` — "async fn in_request(" (prompt: replies.rs line 335)
- `app/intake/src/replies.rs:365` — "async fn stop_after(" (prompt: replies.rs line 374)
- `app/server/tests/name_address_answer.rs:458` — "assert_eq!(asked, vec![NAME_ADDRESS_TEMPLATE], "asked again once");" (prompt: line 444)
- `app/picks/src/release.rs:137` — "match (facts.emergency, facts.address_in) {" (prompt: release.rs lines 134 to 138)
- `app/picks/src/tests/prop_release_only_paid.rs:165` — "plan_release(facts(true, Some(false)))," (the prompt gives a bare file name and lines 169 to 173)
- **Fix:** regenerate the prompt with these lines.
- Checked with no gap: `Timing` and `Urgency` have no exhaustive matches outside owned files. `reply_in` (`app/intake/src/replies.rs:222`) stays under 50 lines with the 3-line gate (the threshold is set in clippy.toml, not in snapshot; `Cargo.toml:80` names it). The IMPL-AS draft touches only the 7 owned files. Can't tell: `twin/app.py` is not in snapshot.

---

## T851 — CLEAR
Checked: T916's served review links (`app/server/src/business_signup.rs:290`); the fixture ROC record (`tests/fixtures/license_source/roc:2`); the statement route (`app/portals/src/business_portal.rs:515`); the `Driver` anchor and TD rows `docs/test-design.md:88-93`; ownership of `tests/e2e/j2_full.ts` (T851, then T967, ordered). It waits on T994 for the pick email's Confirm link. Its one form sign-up is in the cross-check's cap allocation.

## T532 — CLEAR (inherits T222-1)
Checked: `tests/a11y/playwright.config.ts:22` puts `j_full_keyboard*` in `late`; the a11y suite uses the e2e `globalSetup` (`tests/a11y/playwright.config.ts:27`); "j2_keyboard already uses three" holds (one sign-up per width, `tests/a11y/j2_keyboard.spec.ts:151`, three widths at `tests/a11y/fixtures.ts:27`); the TESTS-16 draft imports only from the e2e helpers. Its J1 keyboard rerun uses T222's hvac seeding, so T222-1 applies.

---

## T852 — GAPS (1 MINOR; inherits T222-1)

### T852-1 — MINOR — kind 5 (stale anchor)
- `kit/prompts/T852.md:9` — "the `late` project's `j1_full*`/`j2_full*` globs (`tests/e2e/playwright.config.ts:21`)"
- `tests/e2e/playwright.config.ts:21` — "// D-5955: j1_homeowner advances the clock, which since D-5836 also times the web binary's links"
- `tests/e2e/playwright.config.ts:24` — ""**/j1_full*.spec.ts","
- **Fix:** line 21 becomes `tests/e2e/playwright.config.ts:24` (and `tests/e2e/playwright.config.ts:26` for `j2_full*`).
- Checked: the Spanish switch is read live (`app/server/src/inbound_text.rs:639`); `app/messaging/templates/es.json` has every key of `en.json`. Trap, not a gap: "AC died, 92 inside" reaches the urgent choice only while some active business ticks `hvac_repair` (`app/businesses/src/active_count.rs:20`). If T222's cleanup retires its hvac fixtures, T852 must seed its own.

---

## T853 — GAPS (1 RED, 1 MINOR)

### T853-1 — RED — kind 1/4 (the stand-in refuses the business sending number)
- `tests/e2e/webserver.ts:162` — "ASKHAVA_BUSINESS_NUMBER: "+12025550199", // T920, D-6317: fake; texting off until the owner's switch"
- `docs/handoff/drafts/TESTS-16/j2_full_variants.spec.ts.txt:132` — "expect(sms.every((m) => m.from === BUSINESS_FROM)).toBe(true);"
- `docs/handoff/drafts/TESTS-16/j2_full_variants.spec.ts.txt:128` — "toBeGreaterThanOrEqual(2);"
- `tests/contract/test_twilio_contract.py:50` — "assert fake.create_message(HOMEOWNER, "+19285550100", "x")[1]["code"] == 21606"
- `tests/contract/test_stand_in_server.py:74` — "assert tw(base, "POST", MSGS, {"To": HOMEOWNER, "From": "+19285550199", "Body": "x"})[1]["code"] == 21606"
- `kit/prompts/T119.md:9` — "the stand-in's only accepted From (`VALID_FROM` in `stand_ins/twilio.py`)"
- **Why it breaks:** the variants need at least two business texts recorded by the stand-in from `+12025550199`. Both contract tests show the stand-in answers 21606 to any From other than its one `VALID_FROM`, and T119's prompt calls that the only accepted From. A refused send is never recorded, so the poll times out. T853 owns only `tests/e2e/j2_full_variants.spec.ts`. T920 changed only `tests/e2e/webserver.ts`. `stand_ins/twilio.py` is a protected harness path (not in snapshot; its owners in `kit/tasks.json` are harness tasks such as T915 and T956, none of them among the 30). The accept rule itself couldn't be read, so this rests on the two contract assertions and T119's statement.
- **Fix:** a one-file harness task before T853 (or T853 as a harness task) owns `stand_ins/twilio.py` and its contract tests, adding `+12025550199` as a second accepted From for business texts. Add it to T853's deps.

### T853-2 — MINOR — kind 5 (anchor points at a comment)
- `kit/prompts/T853.md:9` — "the `late` project's `j1_full*`/`j2_full*` globs (`tests/e2e/playwright.config.ts:21`)"
- `tests/e2e/playwright.config.ts:23` — "const LATE = ["
- **Fix:** cite `tests/e2e/playwright.config.ts:23-30`. Also make "At most two form sign-ups per run" say "no form sign-ups" (see the cross-check's cap allocation; the draft has none).

---

## T906 — GAPS (1 MINOR)

### T906-1 — MINOR — kind 5 (T899 has landed; the anchors moved)
- `app/intake/src/conversation.rs:603` — "async fn cancel_job(db: &mut PgConnection, job: Uuid, at: Timestamp) -> Result<(), IntakeError> {"
- `app/intake/src/conversation.rs:610` — "if let Guarded::MovedOn = moved {"
- `app/intake/src/routing.rs:549` — "begin_job(db, second).await"
- **Why:** `kit/prompts/T906.md:9` cites conversation.rs lines 422, 429 and 141, and routing.rs line 537. The behaviour is unchanged; the homeowner lock is now the line after `let mut tx = db.begin()` at `app/intake/src/conversation.rs:141`.
- **Fix:** re-anchor to `app/intake/src/conversation.rs:603`, `app/intake/src/conversation.rs:610`, `app/intake/src/conversation.rs:142` and `app/intake/src/routing.rs:549`.
- Checked: a dry run of `docs/handoff/drafts/IMPL-AV/T906.patch.txt` applies to every file except one `replies.rs` hunk, which was cut on top of T823's patch; T906 depends on T823, so that is the deps order working. `PUSH_AT_ONCE` (`app/ops/src/alerts.rs:382`) is the only list of alert kinds, so a new kind needs no exhaustive-match change.

---

## T119: J4 end to end and the homeowner number — GAPS (2 RED, 1 MINOR)

### T119-1 — RED — kind 2 (`intake_order_paths.spec.ts` reads outbox bodies the sender clears)
- `tests/e2e/intake_order_paths.spec.ts:7` — "no homeowner line is set there, so nothing reaches the stand-in carrier (D-5717)."
- `tests/e2e/intake_order_paths.spec.ts:70` — "const json = rows(`SELECT coalesce(json_agg(json_build_object('id', id, 'template', template_id, 'body', body) ORDER BY created_at), '[]')"
- `tests/e2e/intake_order_paths.spec.ts:113` — "expect(zip.find((t) => t.template === "coverage_count_many")?.body).toMatch("
- `tests/e2e/intake_order_paths.spec.ts:152` — "expect(first.find((t) => t.template === "emergency_911")?.body).toMatch("
- `app/messaging/src/models.rs:315` — "UPDATE messaging.outbox SET status = 'sent', provider_sid = $2, sent_at = now(), body = NULL"
- `tests/e2e/webserver.ts:302` — "start("worker", join(REPO_ROOT, "target", "debug", "worker"), [], keyed, "worker"),"
- `kit/prompts/T119.md:9` — "if a spec this task does not own still goes red because texts now go out, report a plan gap and never edit that spec."
- **Why it breaks:** T119 adds `ASKHAVA_HOMEOWNER_NUMBER` to `keyedEnv`, which the worker starts with, so the worker now sends homeowner rows and `mark_sent` sets `body = NULL`. This spec reads each reply's body straight from the outbox right after the inbound, with no stand-in fallback, so whenever the worker sends first, `toMatch` gets null. It runs in `main`. Its owner is T676, not one of the 30. T119's own rule makes the worker stop.
- **Fix:** T119 also owns `tests/e2e/intake_order_paths.spec.ts`, solely to make `queuedFor` read a NULL body from the stand-in by the row's `idempotency_key`, as `queuedFor` at `tests/e2e/j1_homeowner.spec.ts:96` does.

### T119-2 — RED — kind 2 (added by the combiner: `web_chat.spec.ts` reads the consent body the same way)
- `tests/e2e/web_chat.spec.ts:8` — "The keyed binary runs no worker, so no text reaches the stand-in's sent log"
- `tests/e2e/web_chat.spec.ts:159` — "const body = psql(`SELECT body FROM messaging.outbox WHERE recipient_id = '${contact}' AND created_at >= '${from}'`);"
- `tests/e2e/web_chat.spec.ts:161` — "expect(body.trim()).toBe(shown);"
- `app/server/src/lib.rs:2110` — "homeowner: Line::at_launch(LaunchChannel::Sms, number),"
- **Why it breaks:** the header's premise is already false (the worker runs with `keyedEnv`, `tests/e2e/webserver.ts:302`). Once T119 sets the homeowner number, the homeowner line is on by default (SMS launch with a number), so the worker can send the web chat's consent text before this read and leave `body` NULL. Only the TD-CON-10 case suspends the number (`tests/e2e/web_chat.spec.ts:206`); this case doesn't. The spec's owners (T594, T609, T644, T763, T545, T801) are not among the 30. This is a race, as in T119-1: whether it fails every run or only sometimes can't be told without a run. Group 2 had marked this file "texting off"; that holds only for the suspended case.
- **Fix:** T119 also owns `tests/e2e/web_chat.spec.ts`, solely to read the consent body through the stand-in when the row's body is NULL, and to correct the header at `tests/e2e/web_chat.spec.ts:8`.

### T119-3 — MINOR — kind 5 (code anchors moved)
- `app/server/src/lib.rs:2608` — "pub fn homeowner_number(" (prompt: lib.rs line 2345)
- `app/messaging/src/service.rs:379` — "fn refused(error: &AdapterError) -> bool {" (prompt: service.rs lines 335 to 342)
- **Fix:** re-anchor by function name.

The knock-on to later journeys was checked and adds no rows: T222's and T851's drafts (`docs/handoff/drafts/TESTS-13/j1_full.ts.txt:38-45`, `docs/handoff/drafts/TESTS-13/j2_full.ts.txt:37-44`) and the J1 sentinel draft for T120 (`docs/handoff/drafts/TESTS-15/sentinel.spec.ts.txt:82-91`) already read a NULL body from the carrier by message key. The T969 J3/J4 sentinel drafts read no outbox bodies.

---

## T539: mount `POST /request/photos` — GAPS (1 RED)

### T539-1 — RED — kind 2/5 (`door_matrix.rs` probes the new `yes` row for a 403; the guard answers 400)
- `docs/architecture.md:515` — "| POST | /request/photos | site | T539 |" (T539 turns this Wired cell to `yes`)
- `app/server/tests/door_matrix.rs:304` — "if cells.len() != 6 || cells[4] != "yes" {"
- `app/server/tests/door_matrix.rs:1572` — "probe_csrf(w, events, template, who).await.map_err(case)?;"
- `app/server/tests/door_matrix.rs:1441` — "for site in [Site::Cross, Site::WrongToken, Site::NullWrongToken] {"
- `app/server/tests/door_matrix.rs:512` — "let mut reply = answer(app, request((method, path, ""), jar, site, id))"
- `app/server/tests/door_matrix.rs:648` — "if reply.status == 403 && events == want {"
- `app/server/src/chat_codes.rs:507` — "return StatusCode::BAD_REQUEST.into_response();"
- `app/server/src/chat_codes.rs:668` — "route: REQUEST_PATH,"
- `kit/prompts/T539.md:9` — "a same-origin POST without a valid form gets the guard's 400, never 404"
- **Why it breaks:** every `yes` site row is probed, and a `POST` row also goes through `probe_csrf`. Its probes send a non-multipart body, so `check_photo_token` fails `photo_fields` and answers 400, not 403. Even the 403 path records route `/request`, not `/request/photos`. So `td_sec_61_every_served_door_row_over_http` fails once the row reads `yes`. T539's goal demands that 400, so the goal and the matrix contradict each other. None of the 30 owns `door_matrix.rs`.
- **Fix:** T539 also owns `app/server/tests/door_matrix.rs`, solely so the `/request/photos` CSRF probes send a multipart body with a wrong `csrf` field (as `QUOTE_FIELD_FORMS` at `app/server/tests/door_matrix.rs:1450` gives the quote forms a body), and `refuse` in owned `chat_codes.rs` records the posted route.

---

## T533 — GAPS (1 MINOR)

### T533-1 — MINOR — kind 5 (two anchors are off)
- `tests/e2e/j2.ts:194` — "export async function callsTo(request: APIRequestContext, phones: readonly string[]): Promise<string[]> {" (prompt: j2.ts line 192)
- `tests/e2e/keyed.ts:87` — "export function instantSql(at?: string, fallback = "now()"): string {" (prompt: keyed.ts line 85)
- **Fix:** cite `tests/e2e/j2.ts:194` and `tests/e2e/keyed.ts:87`.
- Checked: the spec is in `late` (`tests/e2e/playwright.config.ts:27`); `set_launch_channel` switches homeowner texting off (`app/messaging/src/mode_state.rs:222`); the draft's one form sign-up (`docs/handoff/drafts/TESTS-17/j1_j2_web_email.spec.ts.txt:271`) is in the cap allocation; it inherits T222-1 for J1.

---

## T548 — GAPS (1 MINOR)

### T548-1 — MINOR — kind 5 (template and handler anchors moved)
- `app/portals/src/confirm_pay.rs:1595` — "struct PressForm {" (prompt: line 1189)
- `app/portals/templates/confirm_pay.html:48` — "<input type="hidden" name="press" value="{{ press }}">" (prompt: lines 45 and 46)
- `app/portals/src/business_actions.rs:1291` — "pub async fn set_auto_confirm(" (prompt: line 1271)
- `app/portals/src/business_actions.rs:1072` — "pub fn largest_job_warning(" (prompt: line 1052)
- **Fix:** re-anchor by name. The fields themselves exist. The goal's `app/server/tests/browser_tamper.rs` path is overridden in the same prompt by D-6575, D-6581 and D-6650, which put the test in `tests/integration`.

---

## T967 — GAPS (3 MINOR)

### T967-1 — MINOR — kind 5 (handoff predates T955's capture)
- `docs/handoff/drafts/TESTS-23/TESTS-23-HANDOFF.md:14` — "currently inherits stdio; requires actual setup integration"
- `tests/e2e/webserver.ts:291` — "stdio: source === undefined ? "inherit" : ["inherit", "pipe", "pipe"] });"
- `tests/e2e/webserver.ts:297` — "if (source !== undefined) tee(child, scratch, source);"
- **Why:** the handoff tells the worker to attach the draft's `attachCapture` to the server children, but T955 already pipes and tees them. That would give two capture contracts for one output.
- **Fix:** add "reuse T955's tee files; `attachCapture` is only for a child the spec spawns itself (`docs/handoff/drafts/TESTS-23/sentinel_helpers.ts.txt:411`)".

### T967-2 — MINOR — kind 5 (reads list misses the handoff)
- `kit/prompts/T967.md:11` names `docs/handoff/drafts/TESTS-23/TESTS-23-HANDOFF.md`; the Reads list at `kit/prompts/T967.md:53` holds only the TESTS-15 handoff. The same holds for `kit/prompts/T968.md:46` and `kit/prompts/T969.md:47`.
- **Fix:** add the TESTS-23 handoff and `sentinel_helpers.ts.txt` to the Reads of T967, T968 and T969.

### T967-3 — MINOR — kind 5 (stale budget note)
- `docs/handoff/drafts/TESTS-23/TESTS-23-HANDOFF.md:54` — "helper is 432 lines, leaving 168 before all seven owned integrations"
- **Why:** copied draft lines don't count toward the 600 (D-6433, `kit/prompts/T967.md:74`).
- **Fix:** one sentence: "the 432 copied helper lines do not count (D-6433)". Also add "and the a11y `late` project" to T967's "full main/late E2E unchanged" (see the cross-check).

---

## T968 — GAPS (1 RED, 1 MINOR)

### T968-1 — RED — kind 3/4 (journey Sentry capture lands later, in T958)
- `kit/prompts/T968.md:9` — "then all non-vault tables, relevant logs/Sentry, rendered pre-release cards"
- `tests/e2e/journey_proof.ts:5` — "// Sentry envelopes and AI input are expressly deferred to T958."
- `docs/handoff/drafts/TESTS-23/TESTS-23-HANDOFF.md:52` — "no configured Sentry stub for actual processes"
- `docs/handoff/drafts/TESTS-23/TESTS-23-HANDOFF.md:45` — "T968/969 request relevant Sentry. Obtain scope ruling"
- **Why it breaks:** T958 owns the Sentry stub (`stand_ins/server.py`, not in snapshot) and the journey capture, and it is a descendant of T968 (T958 → T299 → T975 → T126 → T120 → T968). No owned file can add a Sentry scan to the J2 journey, and the handoff itself tells the worker to get a scope ruling.
- **Fix:** replace "relevant logs/Sentry" with "relevant logs (Sentry envelopes and AI input are T958's; record them as the residual)", as T222's acceptance already says for J1.

### T968-2 — MINOR — kind 5
The same reads-list gap as T967-2 (`kit/prompts/T968.md:46`).

---

## T969 — GAPS (1 RED, 2 MINOR)

### T969-1 — RED — kind 3/4 (same as T968-1)
- `kit/prompts/T969.md:9` — "then all non-vault tables, relevant logs/Sentry, rendered pre-release cards"
- `tests/e2e/journey_proof.ts:5` — "// Sentry envelopes and AI input are expressly deferred to T958."
- **Fix:** the same wording change as T968-1.

### T969-2 — MINOR — kind 4/5 (a card the J3 seeds can't produce)
- `tests/e2e/keyed.ts:156` — "export function seedPick({ business, feeCents = 2500, at, licenseAt, feeAt, factsAt, numberAt }"
- `docs/handoff/drafts/TESTS-23/sentinel_helpers.ts.txt:378` — "if (name === "J2" && cp.phase === "pre-release")"
- **Why:** `seedPick` seeds pick and fee rows only, with no card page. The draft requires a card only for J2.
- **Fix:** "J3 and J4 pre-release surfaces are the served Confirm page and the homeowner portal; a card is required for J2 only".

### T969-3 — MINOR — kind 5
The same reads-list gap as T967-2 (`kit/prompts/T969.md:47`).

---

## T120 — GAPS (2 MINOR)

### T120-1 — MINOR — kind 5 (downgraded from RED by the combiner)
- `kit/prompts/T120.md:9` — "then all non-vault tables, relevant logs/Sentry, rendered pre-release cards"
- `kit/prompts/T120.md:75` — "Sentry stub envelopes and AI input in-process as `tests/security/tests/sentinel_db_logs.rs` does"
- `tests/security/tests/sentinel_db_logs.rs:10` — "every envelope the Sentry stub received are searched"
- **Why it is only MINOR:** unlike T968 and T969, T120's own decision D-3891 names a landed in-process route for the Sentry check, and its aggregate clause names T966's in-process log and Sentry proof. So there is an owned path; only the journey wording ("logs/Sentry") still suggests a journey scan.
- **Fix:** the same wording change as T968-1, keeping the D-3891 and T966 clauses.

### T120-2 — MINOR — kind 5 (stale anchors)
- `kit/prompts/T120.md:75` — "the shared e2e server's output is inherited, `tests/e2e/webserver.ts:227`"
- `tests/e2e/keyed.ts:112` — "const HOMEOWNER = { name: "Robin Fakename", phone: "+19285550163", address: "12 Sample Street" };"
- `tests/e2e/webserver.ts:291` — "stdio: source === undefined ? "inherit" : ["inherit", "pipe", "pipe"] });"
- **Fix:** replace the anchors with `tests/e2e/keyed.ts:112-115` and `tests/e2e/webserver.ts:244-299`, and say "output is teed by T955".

---

## T296 — GAPS (2 MINOR)

### T296-1 — MINOR — kind 5/6 (two drafts named; the older one has a raw query)
- `docs/handoff/drafts/IMPL-F/T296.patch.txt:238` — "let outcomes: Vec<String> = sqlx::query_scalar("SELECT outcome FROM ai.call_stat")"
- `docs/handoff/drafts/STAGE6-A/T296.patch.txt:292` — "sqlx::query_scalar!("SELECT outcome FROM ai.call_stat ORDER BY at, outcome")"
- **Why:** `kit/prompts/T296.md:11` names both drafts. Following the first one hits the no-raw-`sqlx::query*` rule.
- **Fix:** say STAGE6-A is the one to apply and IMPL-F is history.

### T296-2 — MINOR — kind 5 (pointer to a missing file)
- `kit/prompts/T296.md:11` — "notes `NOTES-T296.md.txt`" (no such file in `docs/handoff/drafts/STAGE6-A/`)
- **Fix:** drop the pointer, or point to the NOTES text inside the patch (`docs/handoff/drafts/STAGE6-A/T296.patch.txt:306`).

## T298 — GAPS (1 MINOR)

### T298-1 — MINOR — kind 5 (stale anchor)
- `app/core/src/settings.rs:159` — ""ASKHAVA_AI_MODEL","
- `app/core/src/settings.rs:161` — ""ASKHAVA_AI_DAILY_CAP","
- **Fix:** `kit/prompts/T298.md:9` cites settings.rs lines 156 to 158; they become `app/core/src/settings.rs:159-161`. The STAGE6-A patch otherwise applies cleanly, and its one Cargo change (`tracing-subscriber`) is an existing workspace crate.

## T934 — CLEAR
Checked: applied the code and test hunks of `docs/handoff/drafts/STAGE6-A/T934.patch.txt` to a scratch copy, compiled the age rules as a mini workspace, and ran every age-stop test file, including the two unowned ones (846 pass patched; a 12-input probe matches base). `rules.rs` re-exports `age_stop`, so no caller changes. No function passes 50 lines, no raw `sqlx::query*`, no migration, and no unordered owner.

---

## T975 — GAPS (1 BLOCKER)

### T975-1 — BLOCKER — kind 5 (with kind 1)
- `kit/prompts/T975.md:9` — "verify configured provider TTL and provider challenge identity match, otherwise PLAN GAP"
- `app/intake/src/web_chat.rs:97` — "/// Whether `code` is the one sent to `number`."
- `app/adapters/src/verify.rs:86` — "async fn check_code(&self, to: &str, code: &str) -> Result<bool, AdapterError> {"
- `docs/handoff/drafts/TESTS-WEBCHAT/webchat_w03_challenge_lifecycle.rs.txt:27` — "async fn check(&self, _: &SecretString, code: &str) -> Result<bool, ChatError> {"
- `kit/tasks.json:63471` — "with the verification SID stored"
- **Why it breaks:** there is no provider TTL setting anywhere in `intake`, `server`, `adapters` or the settings (a search for `ttl` finds none), so there is nothing to compare with the ten-minute life. Challenge identity needs the verification SID, but `check_code` checks by destination and code alone, and the W01–W03 fakes fix signatures with no SID. Storing and checking the SID is T939's work (`kit/tasks.json:63471` is T939's record), and T975 is an ancestor of T939, so it runs after. The worker can't pass its own "otherwise PLAN GAP".
- **Fix:** replace that sentence in `kit/prompts/T975.md:9` with: "the local ten-minute life (D-2348) and the injected clock are the only life this task enforces; provider TTL and challenge identity are T939's (SID)".

---

## T982 — GAPS (3 MINOR)

### T982-1 — MINOR — kind 5 (the acceptance names the wrong draft copy)
- `kit/prompts/T982.md:11` — "Copy `docs/handoff/drafts/TESTS-OWNER/owner_o01_csv_export.rs.txt` verbatim to `tests/integration/tests/owner_o01_csv_export.rs`"
- `docs/handoff/drafts/TESTS-OWNER/owner_o01_csv_export.rs.txt:7` — "use askhava_server::{RouterParts, build_router};"
- `tests/integration/Cargo.toml:31` — "askhava-recovery = { workspace = true }" (the last `askhava-*` entry; there is no `askhava-server`)
- **Fix:** the acceptance sentence's source path becomes `docs/handoff/drafts/IMPL-AB/owner_o01_csv_export.rs.txt`, as the prompt says later.

### T982-2 — MINOR — kind 5 (the patch adds a banned test path)
- `docs/handoff/drafts/STAGE6-A/T982.patch.txt:98` — "+++ b/app/server/tests/owner_o01_csv_export.rs"
- `kit/prompts/T982.md:11` — "never `app/server/tests/owner_o01_csv_export.rs`"
- **Fix:** "apply only the `owner_reports.rs` and NOTES hunks; skip the `app/server/tests/` hunk".

### T982-3 — MINOR — kind 5 (pointer to a missing file)
- `kit/prompts/T982.md:11` — "(notes `NOTES-T982.md.txt`)" (not in `docs/handoff/drafts/STAGE6-A/`)
- **Fix:** delete the parenthesis, or point it at `docs/handoff/drafts/IMPL-E/NOTES.md.txt`.

## T987 — CLEAR
Checked: `docs/handoff/drafts/IMPL-E/T987.patch.txt` against `app/portals/src/owner_digest_page.rs:113` (`show`) and `app/ops/src/digest_rows.rs:216` (`digest_opened`, which already keeps the first `opened_at`); the existing `app/server/tests/owner_digest_route.rs` assertions stay true; no raw SQL in `app/`, no function over 50 lines, no migration, no unordered owner.

---

## T976 — GAPS (1 MINOR)

### T976-1 — MINOR — kind 5 (downgraded from RED by the combiner: the refusal page is unnamed)
- `kit/prompts/T976.md:9` — "Use durable separate trusted-IP 10 new sessions per clock hour"
- `app/server/tests/web_chat_client_ip.rs:193` — "assert!(eleventh.contains(REFUSED), "the eleventh was not refused");"
- `app/server/tests/web_chat_client_ip.rs:36` — "const REFUSED: &str = "take new requests right now";"
- `kit/prompts/T976.md:9` — "first message may create a new independently bound session, but number/check must not create one"
- **Why it is only MINOR:** TD-SEC-74's test (owned by T646) runs ten chats from one client, then an eleventh, and checks that the eleventh's last page contains `REFUSED`. Under T976 the eleventh is refused at its first POST, and its number and code POSTs then hit a key with no session. The test still passes if the worker shows the existing new-request refusal page on every POST of the refused chat; it fails only if the worker picks another page. The prompt doesn't say which, so this is wording, not a forced failure.
- **Fix:** one sentence in T976: "the new-session cap's refusal shows the existing `REFUSED` page ('take new requests right now') on every POST of the refused chat, so TD-SEC-74 (`app/server/tests/web_chat_client_ip.rs:185`) stays unchanged". If the plan prefers a new page, T976 must also own that test file.
- Checked: migration `0227` is above T975's `0226`, and T975 is in T976's deps; no other `web_chat*` test loops past 10 chats per client.

---

## T382 — GAPS (1 RED, 3 MINOR)

### T382-1 — RED — kind 4 (the identity code can't reach a sixth attempt on one verification)
- `kit/prompts/T382.md:9` — "the third check after the resend (Twilio's sixth attempt on that verification, 60202) answers the cooldown, not an error (fails before the fix)"
- `app/businesses/src/identity.rs:120` — ".find(|(s, ok)| *ok && after.is_none_or(|a| *s > a))"
- `app/businesses/src/identity.rs:236` — "code_tries = CASE WHEN COALESCE(CASE $2 WHEN 'text' THEN sent_text_key WHEN 'email' \\"
- `app/businesses/src/identity.rs:302` — "WHERE business_id = $1 AND code_tries < $2 RETURNING identity_attempt"
- `app/businesses/src/identity.rs:41` — "pub const IDENTITY_CODE_TRIES: i32 = 5;"
- **Why it breaks:** a resend (`send_code_seen`) always moves to a strictly later step (text, then email, then letter), so it is a new destination and a new Verify verification, and it resets `code_tries` to 0. Without a new destination, the cap of 5 answers the sixth check as `Ok(false)` without calling Verify. Either way the identity flow never sends Verify a sixth attempt on one verification, so the identity case passes before the fix, and the required "(fails before the fix)" can't hold.
- **Fix:** the goal and TD-PICK-61 keep the stand-in sequence for the pick code and the business sign-in code. For identity, `tests/integration/tests/verify_max_tries.rs` uses a counting fake `VerifyAdapter` whose `check_code` answers `AdapterError::Vendor { status: 429, code: Some(60202) }`, and expects `Ok(false)` with `code_tries` at the cap, not `SignupError::Verify` (which fails before the fix).

### T382-2 — MINOR — kind 5 (stale anchors)
- `app/portals/src/business_auth.rs:120` — "pub const CODE_TRIES: i64 = 5;" (prompt: line 88)
- `app/picks/src/service.rs:1305` — ".map_err(|_| PicksError::Verify)?;" (prompt: service.rs line 790)
- `app/portals/src/business_auth.rs:645` — "async fn notice_post<M: SignInMail>(" (prompt: line 633)
- `app/portals/src/business_auth.rs:108` — "pub const LINKS_PER_LIFE: i64 = 5;" (prompt: line 779)
- **Fix:** update the four anchors, or search by name; T931 and T812 edit these files first.

### T382-3 — MINOR — kind 5 (wrong count)
- `tests/security/tests/signin_admission.rs:124` — "impl SignInMail for FakeMail {"
- `app/server/tests/door_matrix.rs:1097` — "impl SignInMail for OneMail {"
- **Why:** the prompt says "the ten test implementors"; there are 35. A provided method still needs no edit to any of them.
- **Fix:** say "the test implementors".

### T382-4 — MINOR — kind 6 (rule trap)
- `kit/prompts/T382.md:9` — "while no new row reaches `messaging.email_outbox` (nothing is sent)"
- `app/messaging/src/api.rs:362` — "pub async fn unsent_business_mailboxes("
- **Why:** the new `app/server/tests/notice_signin_limit.rs` must count outbox rows, and raw `sqlx::query*` is banned in every `app/` file, tests included.
- **Fix:** add "count with `askhava_messaging::api::unsent_business_mailboxes` or a `query_scalar!` macro; no raw `sqlx::query*`".

---

## T687 — GAPS (1 BLOCKER, 2 MINOR)

### T687-1 — BLOCKER — kind 1/5 (the explanation needs a variant in unowned `formats.rs`)
- `kit/prompts/T687.md:9` — "shows the form again with an explanation of the limit on the price field, as the handyman bounce is shown"
- `docs/test-design.md:924` — "through the assembled router an over-limit quote stores nothing and shows the explanation on the price field"
- `app/server/src/action_links.rs:1568` — "_ => (Some(PriceProblem::Amount), None),"
- `app/quotes/src/formats.rs:128` — "pub enum PriceProblem {"
- `app/quotes/src/formats.rs:204` — "Self::Amount => "Enter your price in dollars, like 250 or 250.00.","
- `app/portals/src/business_actions.rs:945` — "pub problem: Option<PriceProblem>,"
- **Why it breaks:** the price field shows only `PriceProblem::message()`, a fixed `&'static str` per variant; `app/portals/templates/business_actions.html:39` prints `pp.message()` and nothing else. Every non-note bounce, including the handyman one, becomes `Amount`, whose line explains no limit. TD-LIC-35's "shows the explanation on the price field" needs a new variant in `app/quotes/src/formats.rs`, which T687 doesn't own (owners T164 and T657). The largest-job warning box is a different control and is hidden when field problems exist.
- **Fix:** add `app/quotes/src/formats.rs` to T687's owns (T657 and T164 are already ancestors) for `PriceProblem::OverProjectLimit` with field `amount` and a message that states the limit, mapped in owned `action_links.rs`.

### T687-2 — MINOR — kind 1 (`top_amount` is private)
- `app/quotes/src/intake.rs:573` — "fn top_amount(quote: &Quote) -> Result<Option<u64>, Bounce> {"
- **Fix:** "compute the top in `project_limit.rs` from `Quote.price` and `Quote::range()`; do not edit `intake.rs`".

### T687-3 — MINOR — kind 5 (stale anchors)
- `app/server/src/action_links.rs:1542` — "Ok(match parse_quote(quote, &form.rules) {" (prompt: line 709)
- `app/server/src/action_links.rs:1465` — "let stored = submit_quote_with_facts(&mut tx, (job, business), &quote, &facts, now);" (prompt: line 650)
- `app/quotes/src/formats.rs:315` — "pub(crate) async fn store_schedule(" (prompt: line 269)
- `app/picks/src/service.rs:768` — "const fn fee_period(period: Period, schedule: Option<VisitSchedule>) -> Option<FeePeriod> {" (prompt: line 779)
- **Fix:** replace the numbers. Watch, not a gap: `checked` is 36 lines (`app/server/src/action_links.rs:1511-1546`), so the limit call belongs in a helper.

---

## T713 — GAPS (3 MINOR)

### T713-1 — MINOR — kind 6/5 (downgraded from RED by the combiner: TD-PRIV-28 scan trap)
- `kit/prompts/T713.md:9` — "the phone is read in `job_text_step` on the bare connection before `queue` opens its transaction"
- `tests/security/tests/business_contact_readers.rs:13` — "const READS: [&str; 2] = ["read_business_mailbox", "read_staff_phone"];"
- `tests/security/tests/business_contact_readers.rs:14` — "const ALLOWED: [&str; 2] = ["privacy", "server"];"
- `app/privacy/src/business_contacts.rs:408` — "pub async fn read_staff_phone("
- **Why it is only MINOR:** TD-PRIV-28 fails if any crate other than `privacy` or `server` names `read_staff_phone`. A worker who calls it from `app/intake/src/job_texts.rs` breaks that unowned test. But T713 owns `app/privacy/src/business_contacts.rs`, and `src/api.rs` is a path any task may edit, so an owned route exists. The prompt doesn't name it, which makes this a trap rather than a forced failure.
- **Fix:** state the route: "add a privacy function for `BusinessPurpose::ComplaintReply` (for example `read_main_line_phone`) in `business_contacts.rs`, export it through `app/privacy/src/api.rs`, and have `intake` call only that; `intake` never names `read_staff_phone`". If the plan reads PRIV-004 as composition-only, route the read through `server` instead and add that file to T713.

### T713-2 — MINOR — kind 5 (wording and label)
- `app/privacy/src/business_contacts.rs:130` — "matches!(self, Self::SignInCode | Self::BusinessText)"
- `app/privacy/src/business_contacts.rs:113` — "The audit action and read-count label, `vault_read.server.<purpose>` (SEC-047)."
- **Fix:** say "third purpose that opens a phone", and note that the doc line about `vault_read.server.<purpose>` must be edited for `vault_read.intake.complaint_reply`.

### T713-3 — MINOR — kind 5 (stale anchors)
- `app/privacy/src/business_contacts.rs:414` — "ensure_bare(db).await?;" (prompt: line 393)
- `app/intake/src/job_texts.rs:704` — "async fn queue(" (prompt: lines 528 to 532)
- `app/picks/src/pick_ended.rs:241` — "let mut task = NewTask::new(TEXT_KIND, payload, plan.send_at);" (prompt: line 228)
- **Fix:** replace the numbers.

---

## T784 — GAPS (4 MINOR)

### T784-1 — MINOR — kind 5 ("answers false" vs a person kept with `email` false)
- `kit/prompts/T784.md:9` — "that person's `email` is false while their approved phones still get texts"
- `app/quotes/src/card_notices.rs:89` — "if people.is_empty() {"
- **Fix:** "a person with `email` false and no approved phone is left out of the list" (owned `channel_preference.rs`).

### T784-2 — MINOR — kind 5 (a returned mailbox can still get the email fallback)
- `app/messaging/src/business_notices.rs:434` — "fallback.push(person);"
- `app/messaging/src/business_notices.rs:526` — "people.extend(fallback.into_iter().filter(|p| !n.to.contains(p)));"
- **Fix:** the decision entry the prompt already asks for names this limit. No acceptance case fails.

### T784-3 — MINOR — kind 5 (stale anchor; no order moves)
- `app/server/src/business_portal.rs:698` — "async fn notice_list(portal: &Portal, vault: &Vault, business: Uuid) -> Option<Vec<NoticeAddress>> {"
- **Fix:** cite `app/server/src/business_portal.rs:698`. Returned mailboxes are already appended last (`app/server/src/business_portal.rs:703`), so drop "moves to the end".

### T784-4 — MINOR — kind 5 (stale NOTES anchor)
- `app/businesses/NOTES.md:225` — "Not wired yet: the email sender's handlers for the two tasks"
- **Fix:** the prompt's "line 222" becomes `app/businesses/NOTES.md:225`.

## T795 — GAPS (1 MINOR)

### T795-1 — MINOR — kind 5 (stale anchors)
- `app/payments/src/release_proof.rs:498` — "async fn refunded_or_disputed(pool: &PgPool, pick: Uuid) -> Result<bool, ReleaseError> {" (prompt: line 442)
- `app/payments/src/release_proof.rs:277` — "if refunded_or_disputed(pool, pick).await? {" (prompt: line 268)
- `app/payments/src/release_proof.rs:310` — "NOT EXISTS (SELECT 1 FROM payments.pick_intent i WHERE i.pick_id = $3" (prompt: line 298)
- `app/payments/src/free_wins.rs:224` — "async fn decided(" (prompt: line 170)
- **Fix:** replace the numbers; the behaviour matches the code.

## T796 — GAPS (1 MINOR)

### T796-1 — MINOR — kind 5 (stale anchor)
- `app/adapters/src/payments.rs:423` — "std::future::ready(Err(AdapterError::NotSent))" (prompt: lines 397 to 403, which is `send_refund`)
- **Fix:** cite `app/adapters/src/payments.rs:415-424`. Checked: the verified draft applies (`git apply --check`, `.sqlx` excluded); migration `0234` is above its ancestor T785's `0232`; `one_charge` is 46 lines with the draft, so the advisory lock needs its own helper.

## T403 — GAPS (3 MINOR)

### T403-1 — MINOR — kind 5 (half the goal is already built)
- `kit/prompts/T403.md:9` — "Two producers queue such texts with plain `enqueue`: the who's-calling text TXT-027"
- `app/calls/src/whos_calling.rs:240` — "enqueue_exempt(db, secret, &text, Exemption::EmergencyJob).await"
- `tests/integration/tests/whos_calling.rs:257` — "assert!(exempt);"
- **Fix:** "the who's-calling half is built (T318); this task covers the missed-call text and the TD-QH-08 test for both".

### T403-2 — MINOR — kind 1 (how the missed-call text learns it's an emergency)
- `app/picks/src/unreachable_refund.rs:241` — "pub async fn missed_call_text("
- `app/picks/src/unreachable_refund.rs:28` — "use askhava_jobs::api::{JobStatus, TEXT_KIND, current, move_to};"
- `app/picks/src/unreachable_steps.rs:201` — "ReleasedPick {"
- `tests/integration/tests/unreachable_refund.rs:435` — "let none = missed_call_text(&mut db, &secret, opted, (released, &missed)).await;"
- **Why:** adding a field to `ReleasedPick` or an argument to `missed_call_text` breaks unowned callers.
- **Fix:** "read the emergency flag in `missed_call_text` with `jobs::api::current(conn, case.job)`; do not change `ReleasedPick` or the signature".

### T403-3 — MINOR — kind 5 (stale anchors)
- `app/picks/src/unreachable_refund.rs:224` — "enqueue(conn, secret, &text)" (prompt: line 214)
- `app/messaging/src/rules.rs:170` — "PickStep," (prompt: line 168)
- **Fix:** replace the numbers.

---

## Can't tell (all tasks)
- `stand_ins/`, `twin/`, `runner/`, `scripts/`, `sources/`, `docs/catalog/`, `docs/brains/`, `docs/decisions.md`, `.github/`, `.sqlx/`, `Cargo.lock`, `clippy.toml`, `package.json` and `docs/handoff/drafts/IMPL-AU3/` are not in snapshot. So the stand-in's accept rule (T853), the hvac photo-ask count (T222), whether NOTES.md is common yet (T437), the CI image's `pg_dump`, and T545's final `web_chat.rs` couldn't be read.
- T119-2 and T119-1 are timing races: a run is needed to say whether they fail every time.
- Whether the e2e and a11y suites count sign-ups against one database on one day (see the cross-check).
- No full cargo or Playwright run was possible: every BLOCKER and RED rests on reading the code and drafts (only T934's logic was compiled and run).
