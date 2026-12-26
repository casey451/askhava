# GROK-PF8: pre-claim plan-gap audit of 8 tasks

Snapshot: `repo/` at branch `claude/plan-grok-pf7b`, commit 8dfdc2d (Dec 6, 2026: `main` ca78aeb plus plan PR 1889). Every anchor below is a full repo path in this snapshot, and every quote was script-checked against the line it cites (within 3 lines). Read-only analysis; nothing was built for this package. Fake data only. Cross-task items are in `GROK-PF8-crosscheck.md`.

## Summary

| Task | Verdict | BLOCKER | RED | MINOR |
|---|---|---|---|---|
| T579 | GAPS | 0 | 0 | 1 |
| T578 | GAPS | **1** | **1** | 2 |
| T574 | GAPS | 0 | 0 | 3 |
| T942 | GAPS | **1** | **1** | 1 |
| T943 | GAPS | 0 | **1** | 3 |
| T575 | GAPS | **2** | 0 | 4 |
| T576 | GAPS | 0 | **1** | 3 |
| T577 | GAPS | 0 | 0 | 4 |
| **Total** | **8 GAPS, 0 CLEAR** | **4** | **4** | **21** |

## Read first: the four blockers and four REDs

1. **T942 BLOCKER:** the narrowed gate refuses an account row that is *not Active*, and `businesses::api::create` makes every new business Pending. About 25 unowned suites create a business that way, never activate it, and then quote or pick for it. D-6753 says T942 edits no fixture, so the worker can't get Ci green.
2. **T578 BLOCKER:** the emails must go to her *conversation address* (`privacy.conversation_email`), but the prompt points at the contact-email read, and messaging has no reader or send route for the conversation address. The files that would add one are not T578's.
3. **T575 BLOCKER 1:** the acceptance says *no lookup runs inside a transaction*, but every inbound text already runs inside the server's delivery transaction, in `app/server/src/inbound_text.rs`, which T575 doesn't own.
4. **T575 BLOCKER 2:** the two served text-pick suites pick ROC trades with no Active check, so under the plan's rule for no composed source they go red. T575's prompt itself calls that a `PLAN GAP:` before claim.
5. **T942 RED:** auto-confirm's full Confirm check refuses the Pending, unchecked business in `tests/integration/tests/auto_confirm.rs`, so the TD-FEE-30 charge assertions fail.
6. **T943 RED:** T574 (the fixture task) is not in T943's deps, so T943 can claim first and turn six unowned page-pick suites red.
7. **T578 RED:** `app/server/tests/opted_out_pick_route.rs` asserts the wrote-again follow-up on exactly the two branches T578 replaces, and the acceptance keeps that file unchanged.
8. **T576 RED:** promotion commits the pick fee row and the pick-notice task before the live check runs, but the required Inactive vector says neither exists.

### Severity changes made in this combined pass
- **T942 Pending accounts: RED raised to BLOCKER** (group 3 said RED, group 2 said BLOCKER). The conflict sits inside T942's own goal: its gate wording refuses Pending rows, its D-6753 sentence forbids fixture edits, and a TD row in `app/server/tests/confirm_press_moves.rs` requires a page pick on a Pending account. No owned change can make all three true, so the worker must stop. Re-read line by line for 12 files (listed in T942-1); the coarse scan flags 29.
- **T574 not in T943's deps: two findings merged into one**, counted once as T943-1 RED. T574's section points to it.
- **No-source / Unknown-without-fresh-Active rule:** T574 gap 5, T943 MINOR 4, T575-5 and T576-2 are one decision (crosscheck section 1). Counted once under T943 (T943-3) and once under T575 (T575-5, the refuses/waits wording).
- **T575-3 lowered RED to MINOR** (intake can't name `LicenseSource`). An owned route exists (a type-erased closure, or a picks-level wrapper), and the test that would go red reads `kit/layers.json`, which is not in the snapshot.
- **T576-2 lowered RED to MINOR.** On the goal's literal words only Inactive ends a promoted pick, so `confirm_window_lapse` and `pick_moved_text` stay green. They go red only if the crosscheck section 1 rule is set to *wait*, and that ruling must then cover these two files.
- **T577-1 lowered RED to MINOR.** A compliant shape exists in owned files (one `{brand_short}:` key per link using only `{link}`). The red follows only if the worker adds a placeholder. Whether the copy panel accepts the repeated prefix can't be read from the snapshot.
- **Text-pick fixtures reconciled:** group 4's missing Active checks (T575-2) and group 1's wrote-again assertion (T578-2) are two separate gaps in the same unowned file, `app/server/tests/opted_out_pick_route.rs`. See crosscheck section 3 for one order that fixes both.
- **Kept as rated:** T578-1 BLOCKER, T575-1 and T575-2 BLOCKER, T942-2 RED, T576-1 RED. Each chain was re-read line by line below.

## What the snapshot lacks (applies to every "can't tell" below)

Absent: `.github/`, `scripts/`, `runner/`, `stand_ins/`, `twin/`, `Cargo.lock`, `clippy.toml`, `kit/layers.json`, `kit/state.json`, `docs/decisions.md`, `docs/for-casey-review.md`, `docs/catalog/categories.yaml`, and `migrations/0222_picks_code_email.sql` (T863, not yet built). The fixed wording below is **can't tell (not in the snapshot: X)**.

---

## T579 (pick notice gains `texts`): GAPS, 1 MINOR

Checked and clean:
- Every helper the goal names is reachable from `app/picks/src/handlers.rs` with no new crate dependency: `app/businesses/src/api.rs:56` “ChannelError, NoticeChannel, NoticeRecipient, notice_channel, notice_recipients,” and `load_lines` from `messaging::api`.
- Unowned tests that read the pick notice payload assert single fields, so a new `texts` key breaks none: `tests/integration/tests/confirm_window.rs:255` “assert_eq!(notice["to"], json!([owner_box, billing_box]));”.
- No test that runs `run_pick_notice` (directly or through `worker_registry`) also sets a text channel, approves a phone and turns the switch on, so every existing pick notice gets an empty `texts` and no outbox count changes.
- The sender already texts once the list is present, and drops texts while the line has no number: `app/messaging/src/business_notices.rs:583` “let open = lines.line(Audience::Business).sender().is_some();”.
- Ordering: every other owner of `handlers.rs` is an ancestor (through T682). T853 depends on T579. No migration.
- **GROK-PF7's T853 blocker is closed by this task.** T920 already sets the e2e business number: `tests/e2e/webserver.ts:162` “ASKHAVA_BUSINESS_NUMBER: "+12025550199", // T920, D-6317: fake; texting off until the owner's switch”.
- Rule trap watch: `run_pick_notice` is 36 lines today; the recipient read plus the list build brings it near 50, so an in-file helper is the safe route.

**T579-1. MINOR, kind 5 (the switch read can't be copied literally from this function).**
- Evidence: the goal says to read the switch `kit/prompts/T579.md:9` “read as `notices` in `app/intake/src/cards_out.rs` reads it”, and that read includes the number: `app/intake/src/cards_out.rs:609` “let texting_on = line.texting_on && line.number.is_some();”. But `run_pick_notice` gets only `app/picks/src/handlers.rs:85` “settings: ConfirmSettings,”, and its one registration passes nothing else: `app/server/src/lib.rs:1326` “askhava_picks::api::run_pick_notice(pool, confirm, task)”.
- Why it matters: a literal copy calls `load_lines` with no number, so `texts` is always empty and the required *switch on* case fails. Adding the number to the signature means editing unowned callers in `tests/integration/tests/confirm_window.rs`.
- Smallest plan fix: in `kit/prompts/T579.md:9`, say *read the stored switch only (`load_lines(&mut tx, (None, None))`, then `.business.texting_on`); the configured number is the sender's check at `app/messaging/src/business_notices.rs:583`*.

Not counted: Confirm reminders and money notices also carry no `texts` (`app/picks/src/reminder_run.rs:189`), but T853 polls only the card and pick texts. Leftover for a later task.

---

## T578 (opted-out *n YES* gets the Terms-line or pick-confirmation email): GAPS, 1 BLOCKER, 1 RED, 2 MINOR

Anchors hold: `app/picks/src/email_code.rs:207` “pub async fn opted_out_yes(”, `app/intake/src/text_pick_reply.rs:82` “pub async fn answer_opted_out_pick(” and `app/server/src/inbound_text.rs:1024` “async fn wrote_again(”. The prompt's docs/for-casey-review.md line 3795: can't tell (not in the snapshot: `docs/for-casey-review.md`). The `pick_code_by_email` test is T863's (depends on T863 not yet built).

**T578-1. BLOCKER, kinds 1 and 5 (the conversation address can't be read or delivered by messaging's email path). Verified.**
- Evidence: the goal says `kit/prompts/T578.md:9` “her conversation address read through the vault as `optout_email.rs` does”. But that file reads the contact's email field: `app/messaging/src/optout_email.rs:96` “match read_contact(db, vault, grant, contact, &[Field::Email]).await {”.
- That field is not the conversation address: the privacy module says the contact email holds only the page-pick address, `app/privacy/src/conversation_email.rs:6` “at the page pick, which never gets a code (D-050)”.
- The conversation address has only two readers, neither for messaging: `app/privacy/src/conversation_email.rs:262` “let gate = (Reader::Picks, Purpose::PickCode, &[][..]);” and `app/privacy/src/conversation_email.rs:273` “pub async fn read_own_conversation_email(” (homeowner own-record).
- The email outbox sends a homeowner email only to the contact email: `app/messaging/src/email.rs:785` “EmailTo::Homeowner(vault) => homeowner_email(db, vault, claim.recipient)”, which reads `Field::Email` under `(Messaging, Send)` at `app/messaging/src/email.rs:800`.
- T863 (a dependency) does not close this: it sends the pick code through Verify's email channel, not through the messaging outbox, so no outbox route to the conversation address exists after it either.
- Why it breaks: PICK-030 says `docs/spec/quotes-pick.md:34` “by email to an address from her own conversation”. Followed literally, T578 emails the page-pick address, which D-050 rules out. Done right, it needs a messaging read of `privacy.conversation_email` and a routing arm in `email.rs`, in `app/privacy/src/conversation_email.rs` (T862, T947), `app/privacy/src/models.rs` (grants) and `app/messaging/src/email.rs` (T094 and nine more). T578 owns none. Reusing the `(Picks, PickCode)` grant writes a false purpose into the audit trail.
- Smallest plan fix, one of:
  - (a) T578 also owns `app/privacy/src/conversation_email.rs` (a send-time reader under a messaging grant), `app/privacy/src/models.rs` (that grant) and `app/messaging/src/email.rs` (route its two template IDs to that reader; drop the email when there's no address). Files 7 to 10, and add T947 to T578's deps (T947 also owns `conversation_email.rs` and is unordered against T578).
  - (b) a small privacy-plus-messaging prep task owning those three files, before T578.
  - Either way the goal says *her conversation address (`privacy.conversation_email`, T862), never `privacy.contact.email`*.

**T578-2. RED, kinds 2 and 5 (an unowned route test asserts the follow-up on the two branches T578 replaces).**
- Evidence: the goal replaces the follow-up and says `kit/prompts/T578.md:9` “With no conversation address nothing is sent”, while the acceptance keeps `opted_out_pick_route` unchanged (`kit/prompts/T578.md:11`).
- That file (T741) checks every opted-out text: `app/server/tests/opted_out_pick_route.rs:311` “assert!(wrote_again(pool, &sid).await, "{words}: CON-016 follow-up");”, on the Picked branch (`app/server/tests/opted_out_pick_route.rs:319` “opted_out_then(&pool, her, ("STOP", "1 YES")).await;”) and the Terms-first branch (`app/server/tests/opted_out_pick_route.rs:328`).
- Its contact has a phone only, so no address: `app/server/tests/opted_out_pick_route.rs:140` “phone: Some(SecretString::from(HER)),”.
- Why it breaks: on both branches T578 stops queuing the wrote-again task, and *nothing is sent* with no address, so `app/server/tests/opted_out_pick_route.rs:311` fails twice. The vault also refuses an address read inside the delivery transaction (`app/privacy/src/vault.rs:619` “Refused on a connection already in a transaction”), which pushes the address check after commit.
- Smallest plan fix, one of:
  - (a) T578 also owns `app/server/tests/opted_out_pick_route.rs`, solely to change the `app/server/tests/opted_out_pick_route.rs:311` expectation for those two cases, and the file leaves the *unchanged* list; or
  - (b) the goal adds: *with no conversation address the wrote-again follow-up is still queued; the check runs after commit*. (Preferred: it keeps the file unowned for T575's fixture, see crosscheck section 3.)

**T578-3. MINOR, kinds 4 and 5 (the preferred single-use store corrupts the pick-code limits).**
- Evidence: the goal prefers `kit/prompts/T578.md:9` “an existing table, such as T863's email code attempts”. Those rows feed the PICK-013 and PICK-055 caps: `app/picks/src/models.rs:192` “count(*) FILTER (WHERE job_id = $1) AS \"for_job!\", count(*) AS \"global!\" \”, and the latest-code lookup at `app/picks/src/models.rs:164`.
- Why it matters: a button token stored as a code attempt uses up her code sends and becomes her latest code. The other tables need a CHECK change (`migrations/0079_picks_code.sql:43` “channel text NOT NULL CHECK (channel IN ('sms', 'call')),”), so a migration, which the prompt calls a `PLAN GAP:`. What 0222 adds: can't tell (not in the snapshot: `migrations/0222_picks_code_email.sql`).
- Smallest plan fix: the scout names a table-free route (a token signed over job, quote number and issue time that expires with the quote; single use enforced by refusing a POST once that job has a pick at or after the issue time), or excludes `picks.code_attempt` by name.

**T578-4. MINOR, kind 5 (the button route must fit `auth_matrix`'s doors).**
- Evidence: every route gets a door or the run panics: `tests/security/tests/auth_matrix.rs:189` “panic!("{path} has no door in auth_matrix.rs: add its matrix rule (SEC-019)")”. The link probe accepts only a 200 naming her job or a 303 to her quote: `tests/security/tests/auth_matrix.rs:528` “_ => panic!("{case}: {status}"),”.
- Smallest plan fix: name the path under her quote token (for example `/q/{token}/pick-button/{button}`) and say a missing, used or expired button answers 200 on her own job or 303 to her quote page; add its row to `docs/architecture.md` section 13 (common path).

Note (not counted): new keys must render with only `app/messaging/src/tests/template_registry.rs:10` “const VALUES: &[(&str, &str)] = &[” and begin `{brand_short}:`. One prompt sentence avoids the T994 failure.

---

## T574 (served page-pick fixtures on ROC trades): GAPS, 3 MINOR

**The owns list was rebuilt from scratch, because it came from grep.** T943's lookup sits only on the page path (`kit/prompts/T943.md:9` “the one lookup runs in the caller before the transaction”), and the only page path that stores a pick is the keyed code step: `app/portals/src/pick_flow.rs:1340` “let Some(keys) = flow.keys.clone() else {”, then `app/portals/src/pick_flow.rs:1406` “match store(flow, keys, (job, bound, tier.as_ref()), (owner, &asked)).await {”. So a suite is touched by T943 only if it builds the flow **with keys**, passes a code and expects `store` to succeed. `PickCodeKeys::new` appears in 7 test files; `server::pick_code_keys` in 2 more.

| List | Files | In owns? | Needs the fixture? |
|---|---|---|---|
| A. Keyed, pick expected | `tests/integration/tests/page_pick.rs`, `pick_bound_forms.rs`, `pick_code_limits.rs`, `pick_contact_choice.rs`, `tier_pick_pages.rs`, `tests/security/tests/page_pick_privacy.rs` | yes | **yes (6)** |
| B. Keyed, refusal expected at `store` | `tests/integration/tests/share_and_cant_take.rs` | yes | see T574-2 |
| C. Built with `None` keys | `tests/integration/tests/backup_choice.rs`, `pick_review_language.rs` | yes | no |
| C. Built with `None` keys | `tests/security/tests/auth_matrix.rs`, e2e and a11y on the unkeyed binary | no (correct) | no |
| D. Full router with keys, no code passes | `app/server/tests/route_wiring.rs`, `app/server/tests/door_matrix.rs` | no (correct) | no |
| E. Keyed e2e, already seeded Active plus fresh check | `tests/e2e/j1_homeowner.spec.ts` | no (correct) | no (step 6 under T943 needs a Twin run to confirm) |
| F. Business Confirm `/code`, not the homeowner page pick | `app/server/tests/confirm_code_pick_binding.rs`, `tests/integration/tests/confirm_press_code.rs` | yes | no |
| G. Direct `picks` callers, no `pick_flow` (42 files) | e.g. `pending_pick_ends`, `pressed_notice`, `cant_take_route` | no | not for T943; but see T942-1 |

Evidence for list A, one line each: `tests/integration/tests/page_pick.rs:93` “let app = pick_flow_routes(pool.clone(), clock.clone(), Some(keys))” then `tests/integration/tests/page_pick.rs:286` “assert!(body.contains(DONE), "{body}");”; `tests/integration/tests/pick_bound_forms.rs:327` “assert!(body.contains("Done. The business has your pick."), "{body}");”; `tests/integration/tests/pick_code_limits.rs:291` “assert!(other.contains(DONE), "another IP is unaffected: {other}");”; `tests/integration/tests/pick_contact_choice.rs:272` “assert!(body.contains(DONE), "{body}");”; `tests/integration/tests/tier_pick_pages.rs:348` “assert!(body.contains(DONE), "{body}");”; `tests/security/tests/page_pick_privacy.rs:251` “assert!(done.contains("Done. The business has your pick."), "{done}");”. List C: `tests/integration/tests/backup_choice.rs:273` “let app = pick_flow_routes::<askhava_adapters::api::TwilioVerify>(pool.clone(), clock, None);”. List D: `app/server/tests/door_matrix.rs:1464` “const QUOTE_FIELD_FORMS: [&str; 3] = ["/q/{token}", "/q/{token}/pick", "/q/{token}/code"];” (CSRF probes only). List F: `app/server/tests/confirm_code_pick_binding.rs:700` “let path = format!("{}/code", a.path());”.

**Result: no served page-pick suite that needs the fixture is missing from T574's owns.** 4 of the 11 owned files (C and F) need no change. The ROC class of `plumbing_repair` (the trade every list-A suite records): can't tell (not in the snapshot: `docs/catalog/categories.yaml`); earlier packages showed R-37.

**Ordering: T943 does not depend on T574.** This is counted once, as **T943-1 RED**. T574's own deps are only `kit/tasks.json:40896` “"T126",” and `kit/tasks.json:40897` “"T942"”, and its only dependent is T237.

**Budget is reachable:** six suites, one helper each (account row with two NOT NULL timestamps per `migrations/0055_businesses_records.sql:16` “CREATE TABLE businesses.business (”, plus one check row per `migrations/0050_licensing_imports.sql:48` “CREATE TABLE licensing.license_check (”), about 150 to 200 of the 400 lines. Fixture SQL, not `businesses::api::create`, because the suites assert fixed IDs and `create` mints its own Pending ID (`app/businesses/src/service.rs:116` “AccountStatus::Pending”). The check is bounded from below only (`app/licensing/src/service.rs:380` “checked_at >= $3 AND list_date >= $4”), so a row at the test clock passes. No `app/*/src` file changes; only `tests/` files use fixture SQL, so the raw-query rule isn't triggered. No later task owns any of the 11 files.

**T574-1. MINOR, kind 5 (owns list from grep): 4 owned files need no change.**
- Evidence: lists C and F above; `tests/integration/tests/confirm_press_code.rs:331` “call(&w.app, (&Method::POST, "/code"), p, "").await” is the business Confirm code step.
- Why it matters: it doesn't stop the worker (`kit/prompts/T574.md:9` “a listed file that needs no change stays untouched”), but it costs reads and context, and it leaves no room under the 12-file split rule for the text-pick files (crosscheck section 3).
- Smallest plan fix: drop `backup_choice.rs`, `pick_review_language.rs`, `confirm_code_pick_binding.rs` and `confirm_press_code.rs` from owns (11 to 7 files), or add one line saying they are expected to stay untouched.

**T574-2. MINOR, kind 5 (a keyed code step that reaches `store` and expects a refusal there).**
- Evidence: `td_pick_34_a_code_without_a_tick_stores_no_pick` passes a right code and expects no pick: `tests/integration/tests/share_and_cant_take.rs:348` “assert_eq!(stored(&mut db).await[3], 0, "no pick without a tick");”, with the TAKEN line from `app/portals/src/pick_flow.rs:1143` “"This quote can't be picked right now, so your pick didn't go through. Go back to your quotes to see where things stand.",”.
- Why it matters: T943's lookup now answers first. The test stays green only if T943's refusal shows the same line. T574 covers only a business `kit/prompts/T574.md:9` “whose page pick is expected to go through”, so this business gets no fixture. Red or not: can't tell, because T943 doesn't define its refusal page.
- Smallest plan fix: T943's goal says *a licence refusal on the page shows the existing TAKEN line* (also closes T943's copy question), or T574 also seeds that business.

**T574-3. MINOR, kind 5 (the draft check to stub in doesn't exist).**
- Evidence: `kit/prompts/T574.md:9` “before claim the worker runs those suites on main with T943's draft check stubbed in, or reads each”. No page-path check draft exists: `docs/handoff/drafts/TESTS-QJCL/qjcl_q01_live_lookup.rs.txt:84` “// BLOCKED: no production constructor or argument accepts a LicenseSource on the final pick”.
- Smallest plan fix: *before claim the worker reads each listed suite (the PF8 table above is that reading), or runs them with a throwaway fail-closed check before `store`, never committed.*

The no-source rule T574 rests on is crosscheck section 1.

---

## T942 (current quote eligibility, narrowed gate): GAPS, 1 BLOCKER, 1 RED, 1 MINOR

GROK-PF5 re-check: auto-confirm is now owned (fixed, but it creates T942-2); bare-ID fixtures are fixed for **missing** rows (`kit/prompts/T942.md:9` “A missing row is not refused there”) but not for **Pending** rows (T942-1); the stale run result is now in reads (fixed); the q02 source is partly fixed (T942-3).

**T942-1. BLOCKER, kinds 2 and 5 (Pending account rows are *not Active*, and about 25 unowned suites quote or pick for one). Raised from group 3's RED; see the severity changes.**
- The gate: `kit/prompts/T942.md:9` “refuse only on stored contrary evidence (account row not Active, paused attestation, removed class or holder, latest stored check not Active)”, and in the same paragraph `kit/prompts/T942.md:9` “T942 edits no fixture.” Today selection refuses only on pause or status: `app/picks/src/service.rs:914` “if paused || !status.takes_pick() {”.
- Every new business is Pending: `app/businesses/src/service.rs:102` “Records a new business account: pending, or waitlist when it chose only coming-later”, and `app/picks/src/status.rs:175` lists `AccountStatus::Pending` among statuses that don't confirm.
- Confirmed by reading (create, no `Event::Checked`, then submit or pick):
  - `app/server/tests/confirm_press_moves.rs:568` “if seed != Seed::PendingAccount {” skips activation, yet the case still requires the pick: `app/server/tests/confirm_press_moves.rs:609` “let PagePick::Picked(pick) = made.expect("pick") else {”, for `app/server/tests/confirm_press_moves.rs:732` “(Seed::PendingAccount, NONE, false),” and the Inactive seed at `app/server/tests/confirm_press_moves.rs:734` (latest check not Active). This TD-JOB-19 row needs a pick on exactly the evidence the gate refuses (owner T664).
  - `tests/integration/tests/pending_pick_ends.rs:64` “let business = askhava_businesses::api::create(&mut db, false, at(0)).await;” then `tests/integration/tests/pending_pick_ends.rs:93` “page_pick(&mut db, (job, false), 1, Actor::System, at(3)).await”.
  - `tests/integration/tests/pressed_notice.rs:36` “let business = askhava_businesses::api::create(db, false, at(0)).await;” then `tests/integration/tests/pressed_notice.rs:69` “page_pick(db, (job, false), 1, Actor::System, at(minute)).await”.
  - `tests/integration/tests/accepted_quote_email.rs:185` “let business = askhava_businesses::api::create(&mut db, false, now())” then `tests/integration/tests/accepted_quote_email.rs:209` “submit_quote(&mut db, (job, business), &quote, now())”.
  - `tests/integration/tests/quote_card.rs:50` “let id = create_business(db, false, at("02T09:00:00"))” then `tests/integration/tests/quote_card.rs:85` “assert_eq!(saved, Ok(Submitted::Saved));”.
  - `tests/integration/tests/pick_bound_business.rs:133` “let id = create_business(db, false, at("01T09:00:00"))” then `tests/integration/tests/pick_bound_business.rs:148` “assert_eq!(saved, Ok(Submitted::Saved));”.
  - `app/server/tests/cant_take_route.rs:178` “let business = create(&mut db, false, now).await.expect("business");” then `app/server/tests/cant_take_route.rs:285` “let made = page_pick(&mut db, (job, false), 1, AuditActor::System, now).await;”.
  - `app/server/tests/business_account_route.rs:231` (create), `app/server/tests/business_account_route.rs:270` (submit), `app/server/tests/business_account_route.rs:369` (pick); `app/server/tests/address_rerelease.rs:166`, `app/server/tests/address_rerelease.rs:247`, `app/server/tests/address_rerelease.rs:258`; `app/server/tests/clock_composition.rs:455`, `app/server/tests/clock_composition.rs:465`; `tests/integration/tests/share_and_cant_take.rs:103` then `tests/integration/tests/share_and_cant_take.rs:456`; `tests/integration/tests/auto_confirm.rs:171`.
  - Same pattern by scan (picked business not traced in each): under `app/server/tests/`: business_portal_route, call_status, data_download_contents, job_answers_shown, job_page_route, owner_problem_route, quote_withdraw_route, release_contact_choice, release_recovery, released_job_page, safe_mode_address_in, safe_mode_release, safe_mode_release_once; under `tests/integration/tests/`: business_links, check_in_texts, clock_composition_portal, connect_moves, quote_shown_changes. Exact red count: can't tell without a run.
- Ordering: every owner of these files is a T942 ancestor except `share_and_cant_take.rs` (T574, which runs after T942). So T942 can't edit them and no task fixes them first.
- Why it stops the worker: a literal gate refuses every Pending business at submit and selection; the `Submitted::Saved` and `PagePick::Picked` assertions fail across about 25 files T942 may not touch, and the TD-JOB-19 row contradicts the gate outright.
- Smallest plan fix (Decision 1 for Casey), one of:
  - (a) reword D-6753's account clause to *account row Paused, Removed, Needs review or Waitlist*, so Pending is treated like a missing row at submit and selection (Confirm keeps `account_confirms`, which already refuses Pending, `app/picks/src/status.rs:172`). For the Inactive seed, either drop the *latest stored check not Active* clause at selection (ROC freshness is already Confirm's and T943's), or T942 also owns `app/server/tests/confirm_press_moves.rs` solely to apply those two seeds after the pick at `app/server/tests/confirm_press_moves.rs:607`. **Fewest files; no reorder.**
  - (b) a fixture task before T942 that activates these businesses: over 12 files, so it must be split in two, and it must also own `tests/integration/tests/share_and_cant_take.rs` before T574.
  - (c) keep the gate and let T942 own the fixture edits: reverses D-6753's *edits no fixture*, about 25 files, so it must be split.

**T942-2. RED, kind 2 (auto-confirm's full Confirm check stops the TD-FEE-30 charges). Verified.**
- Evidence: the goal `kit/prompts/T942.md:9` “Auto-confirm runs the full Confirm check before `charge_off_session`”. The full check refuses a Pending account (`app/picks/src/status.rs:172` “pub const fn account_confirms(status: AccountStatus) -> bool {”) and an ROC category with no stored check (`app/portals/src/confirm_moves.rs:9` “or an ROC category with no stored check is a license refusal”).
- The suite's business is Pending with no check: `tests/integration/tests/auto_confirm.rs:171` “let business = create(db, false, at(0)).await.expect("business");”, on `tests/integration/tests/auto_confirm.rs:254` “record_job_facts(db, job, "plumbing_repair", &types)”, and expects a charge: `tests/integration/tests/auto_confirm.rs:387` “assert_eq!(done, AutoConfirmed::Tried(paid.clone()));”.
- Why it breaks: no charge is tried, so the TD-FEE-30 charge, decline and rerun assertions fail. Owners T343, T209, T352, T813; not T942. Fix (a) of T942-1 doesn't help, because Confirm keeps Active and D-4897.
- Smallest plan fix: T942 also owns `tests/integration/tests/auto_confirm.rs` (files 10 to 11), solely to make the `signed_in` business Active with one fresh Active ROC check, with no assertion change.

**T942-3. MINOR, kind 5 (the acceptance still names the retired q02 copy and a fixture step).**
- Evidence: `kit/prompts/T942.md:11` “ChatGPT wrote this task's test files (`docs/handoff/drafts/TESTS-QJCL/qjcl_q02_current_eligibility.rs.txt`”, and the goal `kit/prompts/T942.md:9` “Fix the removed-ROC fixtures on unchanged main and observe the intended red assertions before changing product code.” Both conflict with *T942 edits no fixture* in the same paragraph.
- Smallest plan fix: name only the TESTS-GATEC2 q02 copy (plus TESTS-QJCL q03) and drop the removed-ROC fixture sentence.

Checked and fine: owners of all 10 files are ordered (T943, T576, T944 after); the gate fits in owned `app/picks/src/service.rs` (common to page, tier and text) and can reuse `PagePick::Taken`; no new crate, no migration, no raw `sqlx::query` in the drafts; every `askhava_*::api` name the drafts import is exported.

---

## T943 (page-path live lookup): GAPS, 1 RED, 3 MINOR

Depends on T942, T978, T689, T568 and others not yet built. The PF5 blockers moved out cleanly: the text pick to T575, backup promotion to T576.

**T943-1. RED, kind 3 (T574 is not in T943's deps). Merged from groups 2 and 3.**
- Evidence: T943 hands the fixtures off, `kit/prompts/T943.md:9` “served page-pick fixtures on ROC trades are T574's.” The ruling orders it first: `docs/handoff/drafts/GROK-PF5/FABLE-RULINGS.md:27` “(a harness task on the T767 pattern, before T943)”, and T574 says why: `kit/prompts/T574.md:9` “so after T943 their picks would be refused.” But T943's deps (from `kit/tasks.json:65904`) hold `kit/tasks.json:65943` “"T942",” and end at `kit/tasks.json:65945` “"T568"”, and T574 is not in their transitive closure.
- Why it breaks: T574 and T943 both become claimable when T942 is done. If T943 goes first, full Ci goes red in the six list-A suites, which T943 doesn't own.
- Smallest plan fix: add T574 to T943's deps. No cycle (T574's deps T126 and T942 are already T943's). T575, T576 and T577 then inherit it.

**T943-2. MINOR, kind 5 (old three-path wording beside the D-6753 narrowing).**
- Evidence: the goal's file list still names `kit/prompts/T943.md:9` “`app/intake/src/text_pick_reply.rs`, `app/server/src/lib.rs`”, and the acceptance asks for `kit/prompts/T943.md:11` “The page, text and backup production vectors are BLOCKED on main: add an injectable live-source seam”.
- Smallest plan fix: drop `text_pick_reply.rs` from the goal's list; name only the page and tier-page vectors in the acceptance; say the text and backup vectors are T575's and T576's.

**T943-3. MINOR, kind 5 (T943 never states what an uncomposed source does, which T574 and T575 assume).**
- Evidence: `kit/prompts/T574.md:9` “with no source composed or an Unknown answer it admits only on a fresh daily Active check.” T943 says only `kit/prompts/T943.md:9` “the composed source is optional, so existing app builders still compile”. List-A builders compose no source: `tests/integration/tests/page_pick.rs:93`.
- Smallest plan fix: one sentence in all four prompts (crosscheck section 1, Decision 4).

**T943-4. MINOR, kind 1 (keep the composition signatures unowned callers fix).**
- Evidence: `LicenseSource` returns `impl Future`, so it can't be a `dyn` object: `app/adapters/src/license_sources.rs:28` “) -> impl Future<Output = Result<Vec<u8>, AdapterError>> + Send;”. A second type parameter breaks `tests/security/tests/auth_matrix.rs:422` “.merge(pick_flow_routes::<TwilioVerify>(” and `app/server/tests/route_wiring.rs:262` “let parts = askhava_server::RouterParts::from((webhooks, voice, pick_keys, stripe))”.
- Smallest plan fix: *`pick_flow_routes<V>`, `PickCodeKeys<V>`, `server::pick_code_keys` and the `RouterParts` 4-tuple keep their signatures; the source is held type-erased inside `PickCodeKeys` and set by a builder method.*

Checked and fine: the ROC number is readable through `licensing::api::bound_roc_number` (`app/licensing/src/own_record.rs:299`), the row T574 seeds; dev, Ci and e2e compose no pick keys, so e2e is unaffected; owners ordered; no migration or new crate; a refusal can reuse `TAKEN` (`app/portals/src/pick_flow.rs:1141`). Can't tell (not in the snapshot: `scripts/`) how the length checker counts `finish` and `store`, which already pass 50 lines.

---

## T575 (text-pick live lookup): GAPS, 2 BLOCKER, 4 MINOR

Deps T126, T943, T825, T578; every earlier owner of its five files is an ancestor. Anchors hold: `app/intake/src/replies.rs:180`, `app/intake/src/replies.rs:292` and `app/picks/src/email_code.rs:229`.

**T575-1. BLOCKER, kinds 1 and 5 (the lookup point is still inside the delivery transaction, in a file T575 doesn't own). Verified.**
- Evidence: `app/server/src/inbound_text.rs:347` “Runs one delivery in one transaction: committed unless the database failed (TXT-012).”, `app/server/src/inbound_text.rs:350` “let mut tx = conn.begin().await.map_err(|_| Halt::Database)?;”. The inbox row is written first (`app/server/src/inbound_text.rs:404` “let inbox_id = receive_inbound(db, hook, now)”), then a savepoint (`app/server/src/inbound_text.rs:759` “let mut savepoint = db.begin().await.map_err(|_| Halt::Database)?;”), then intake (`app/server/src/inbound_text.rs:841` “let replied = receive_raw_reply(db, h.id_secret, (reply, raw), (h.intake, names))”). So `app/intake/src/replies.rs:180` “let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;” is only a nested savepoint. The opted-out path runs in the same transaction: `app/server/src/inbound_text.rs:1040` “answer_opted_out_pick(db, msg.contact, msg.text, now)”.
- No seam: `app/server/src/inbound_text.rs:152` “pub struct Webhooks {” has no source field, intake settings are `Copy` (`app/intake/src/rules.rs:45` “#[derive(Debug, Clone, Copy, Default)]”), and `Webhooks` is built by struct literal in about 35 unowned test files (for example `app/server/tests/text_pick_route.rs:66`), so a new field breaks them all.
- Why it stops: the acceptance says `kit/prompts/T575.md:11` “no lookup runs inside a transaction”. Anywhere in `replies.rs` or `service.rs` is inside the delivery transaction. `inbound_text.rs` is T578's and earlier tasks', all ancestors, not T575's.
- Smallest plan fix (Decision 5), one of: (a) T575 also owns `app/server/src/inbound_text.rs`; the lookup runs in `inbound` before `in_transaction` on its own connection, and the source reaches the route without a new `Webhooks` field (for example a process-wide cell set in `lib.rs`); or (b) the acceptance becomes *no lookup while any row lock beyond the delivery's own inbox row is held* (still needs `inbound_text.rs` for the seam).

**T575-2. BLOCKER, kinds 2 and 4 (served text-pick suites on ROC trades have no Active check, and the prompt makes that a stop). Verified; conditional on crosscheck section 1.**
- Evidence: T575 revalidates `kit/prompts/T575.md:9` “as T943's page path does”, and T574 states that rule (no source composed: admit only on a fresh daily Active check).
- `app/server/tests/text_pick_route.rs:224` “license: LicenseKind::Roc,” (hvac_repair; no `licensing.license_check` row in the file; no source in its `Webhooks`), then `app/server/tests/text_pick_route.rs:313` “assert_eq!(picked, [format!("{} 2 text", Uuid::from_u128(0xb002))]);” and `app/server/tests/text_pick_route.rs:368` “assert_eq!(picks(&pool, jobs[0]).await.len(), 1);”.
- `app/server/tests/opted_out_pick_route.rs:221` “license: LicenseKind::Roc,” (no check row), then `app/server/tests/opted_out_pick_route.rs:321` “assert_eq!(picked, [format!("{} 1 page", Uuid::from_u128(0xb001))]);”.
- The prompt: `kit/prompts/T575.md:9` “A text-pick suite that newly needs an Active check fixture is a `PLAN GAP:` before claim.”
- Why it stops: the TD-PICK-71 and TD-PICK-75 picks are refused, and both files are outside owns (T728, T741). T574 covers page picks only.
- Smallest plan fix: T575 also owns both files, fixtures only (Active row plus one fresh Active check; files 5 to 7). This keeps them after T578 automatically. See crosscheck section 3 for the T574 alternative and why it needs an extra order.

**T575-3. MINOR, kind 6 (intake can't name `LicenseSource` under section 3). Lowered from RED.**
- Evidence: `app/adapters/src/license_sources.rs:17` “pub trait LicenseSource {”; intake's deps have no adapters (`app/intake/Cargo.toml:17` “askhava-picks = { workspace = true }”); `docs/architecture.md:202` says calls are “exactly the path dependencies in its `Cargo.toml`”, and intake's row at `docs/architecture.md:219` lists no `adapters` or `licensing`.
- Why lowered: a type-erased closure or a picks-level wrapper avoids the dependency with owned files, and the test that would go red reads `kit/layers.json`: can't tell (not in the snapshot: `kit/layers.json`).
- Smallest plan fix: *intake takes the source only through a `picks::api` item (T943 re-exports a wrapper from `app/picks/src/api.rs`, which it owns).*

**T575-4. MINOR, kind 5 (the draft's text vector drives `answer_text_pick` directly, not the route).**
- Evidence: `docs/handoff/drafts/TESTS-QJCL/qjcl_q01_live_lookup.rs.txt:89` “q01_text_pick_live_gate: reuse text_pick.rs::jobs_ready/yes, send first YES for Terms then repeat;” against the goal's *through the assembled SMS route*.
- Smallest plan fix: *use the draft's vectors and fixture shape, but send each text through the route; the goal wins.*

**T575-5. MINOR, kind 5 (Unknown without a fresh Active: *refuses* against *waits*).**
- Evidence: `kit/prompts/T575.md:9` “Unknown uses the fresh daily Active fallback or refuses”; the draft `docs/handoff/drafts/TESTS-QJCL/qjcl_q01_live_lookup.rs.txt:97` “Unknown without fresh: wait per PICK-020, no committed eligible pick”; the code `app/picks/src/confirm.rs:120` “The lookup failed and no Active daily result under 24 hours old exists: the pick waits.”
- Smallest plan fix: one word for T943, T575 and T576 (crosscheck section 1).

**T575-6. MINOR, kind 5 (what she's told on a refused text pick is undefined).**
- Evidence: `app/intake/src/text_pick_reply.rs:38` “`None` otherwise, and when `answer_text_pick` gives `None` (a pick the job moved away from).” and `kit/prompts/T575.md:111` “Customer copy: none changed (this task owns no customer copy).”
- Smallest plan fix: name the existing reply a refused pick gets (or none). A new template would mean `en.json` keys and the copy panel.

Can't tell: direct `answer_text_pick` and `opted_out_yes` callers (`tests/integration/tests/text_pick.rs:128`, `tests/integration/tests/email_pick_code.rs:257`) change only if T575 alters those signatures, which the plan doesn't say.

---

## T576 (backup promotion with a worker step): GAPS, 1 RED, 3 MINOR

Deps T126, T943. Earlier owners of `backup_choice.rs` (T157, T942, T943) are ancestors. Anchors hold (`app/picks/src/backup_choice.rs:265` and the listed callers). The step can register from `settings.license_base_url()` as `register_record_resume` does (`app/server/src/lib.rs:1492`), and `tests/integration/tests/task_registry.rs` will find its kind.

**T576-1. RED, kind 5 (commit-first promotion writes the fee and the pick-notice task; the required Inactive vector says neither). Verified.**
- Evidence: promotion goes through `page_pick` in the caller's transaction, which `app/picks/src/service.rs:578` “Stores the pick with the fee fixed from its chosen quote (FEE-005, D-1871)” and `app/picks/src/service.rs:579` “its audit row and the pick-notice event”. The draft vector T576 must use: `docs/handoff/drafts/TESTS-QJCL/qjcl_q01_live_lookup.rs.txt:95` “Inactive: no candidate waiting pick, pick fee, or pick-made notice.”
- `app/picks/src/handlers.rs:74` “queues the pick notice to the owner”, and `run_pick_notice` never reads the pick's status, so if it runs before the check step the business gets a pick email for a pick later ended.
- Why it breaks: a faithful Inactive test fails on the fee row and the `pick_made` task; avoiding them needs `app/picks/src/handlers.rs` (T579's) or `app/picks/src/service.rs` (T943's).
- Smallest plan fix: restate the vector as *the promoted pick ends ineligible, no charge, no pick email delivered after the end; the committed fee row and `pick_made` task are expected* (goal wins over draft); or T576 also owns `app/picks/src/handlers.rs` solely to skip a pick whose live check is pending or failed (T579 is an ancestor, so ordered).

**T576-2. MINOR, kinds 2 and 5 (the other Unknown case is unstated). Lowered from RED.**
- Evidence: `kit/prompts/T576.md:9` “Active and Unknown with a fresh daily Active keep it”, silent on the rest. Two worker suites promote backups with no source and no check: `tests/integration/tests/confirm_window_lapse.rs:326` “assert_eq!(waiting(&mut db, job).await, vec![(business(2), due)]);” and `tests/integration/tests/pick_moved_text.rs:352` “assert_eq!(waiting(&mut db, job).await, vec![business(2)], "{end:?}");”.
- Why lowered: on the literal goal only Inactive ends the pick, so both stay green. If crosscheck section 1 is ruled *wait*, they go red (owners T491, T471, T940).
- Smallest plan fix: *Unknown without a fresh daily Active, no source composed, or no bound ROC number keeps the promoted pick (it still can't Confirm under the stored-only check).*

**T576-3. MINOR, kind 5 (caller list).**
- Evidence: the direct caller `app/picks/src/confirm.rs:250` “backup_choice(tx, pick, paused, by).await” (`refused_at_confirm`) is missing; `app/picks/src/handlers.rs:529` reaches it only through `lapse` (`app/picks/src/confirm_reminders.rs:318`).
- Smallest plan fix: list `app/picks/src/confirm.rs:250` and add the confirm-refused suite to the *pass unchanged* list.

**T576-4. MINOR, kind 5 (the handyman rule is missing).**
- Evidence: T575's and T943's goals keep a lawful handyman pick off the ROC path; T576's doesn't, and `app/licensing/src/own_record.rs:299` “pub async fn bound_roc_number(” returns an `Option`.
- Smallest plan fix: *no lookup, and the pick is kept, when the quote's mode needs no ROC licence or the business has no bound ROC number.*

Can't tell (not in the snapshot: `docs/decisions.md`) whether the pre-claim scout was recorded.

---

## T577 (Hold/Away/Busy/Pause email producers): GAPS, 4 MINOR

Every earlier owner of its files is an ancestor except T578 (crosscheck section 4). Anchors hold: `app/server/src/action_links.rs:585`, `app/server/src/lib.rs:2647`, `app/adapters/src/payments.rs:418`, `app/messaging/src/business_notices.rs:139`. Every unowned `SendChecks` implementation keeps compiling if the new hooks have default bodies.

**T577-1. MINOR, kind 1 (template registry trap). Lowered from RED.**
- Evidence: `app/messaging/src/tests/template_registry.rs:10` “const VALUES: &[(&str, &str)] = &[” has only job, count, trade, link, quoted, business, number, time, reply_time, cant_take, job_type, town and fee; every key renders and `app/messaging/src/tests/template_registry.rs:44` “assert!(!text.body.contains('{'), "{id}");”. Every entry must begin with the brand: `app/messaging/src/templates.rs:186` “if !entry.text.starts_with(prefix) {”. The pick email is one template: `app/messaging/templates/en.json:402` “"pick_notice_email": {”.
- Why it matters: a new `{hold}` placeholder turns this unowned file (T026, T421, T386, T994) red, the T994 failure again. One `{brand_short}:` key per link using only `{link}` stays green.
- Smallest plan fix: pin *each link's words are their own `{brand_short}:` key using only `{link}`*, or T577 also owns `template_registry.rs` solely to add its placeholder names to `VALUES`.

**T577-2. MINOR, kind 1 (a new `PickEmail` field breaks unowned literals).**
- Evidence: `app/messaging/src/business_notices.rs:104` “pub struct PickEmail {” is built as a full literal at `tests/integration/tests/business_notices.rs:124` “PickEmail {” and `tests/integration/tests/confirm_reminders_sent.rs:147` “Some(PickEmail {”.
- Smallest plan fix: *pass the links through new default-bodied `SendChecks` methods; add no `PickEmail` field and keep `server::pick_email`'s signature.*

**T577-3. MINOR, kind 5 (Away, Busy and Pause have no existing expiry).**
- Evidence: `app/portals/src/action_links.rs:91` “The link alone acts: Quote (until the card's window ends) and Hold (until Confirm's).”; the mint takes the caller's span (`app/portals/src/action_links.rs:326`).
- Smallest plan fix: *Away, Busy and Pause links end with the card's quote window; Hold with the Accept-by time.*

**T577-4. MINOR, kind 5 (anchor wording).**
- Evidence: `app/server/src/lib.rs:2732` “kind: ActionKind::Confirm,” is the Confirm mint only; Quote is at `app/server/src/lib.rs:2057` “mint_action_link(db, target, None, now_ends)” and Approve at `app/server/src/lib.rs:3164`.
- Smallest plan fix: *production mints only Quote, Confirm and Approve links (lib.rs lines 2057, 2738 and 3164).*
