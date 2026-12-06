# GROK-PF4: pre-claim plan-gap audit of 13 stage-6 tasks

Snapshot: `repo/` at `main` 739961b. Every anchor below is a full repo path that exists in this snapshot. A quote follows its anchor in curly quotes, 25 words or fewer, sometimes with the cited line's text cut down. All data named here is fake.

**Not in the snapshot:** `.github/`, `scripts/`, `docs/decisions.md`, `kit/plan.lock`, `kit/layers.json` and `docs/reviews/`. Anything that depends only on those files is marked "can't tell", and the same rule is used for every task.

## Summary

| Task | Verdict | BLOCKER | RED | MINOR |
|---|---|---|---|---|
| T499 | GAPS | 0 | 0 | 2 |
| T514 | GAPS | 1 | 0 | 0 |
| T402 | GAPS | 0 | 0 | 2 |
| T680 | GAPS | 0 | 1 | 3 |
| T683 | GAPS | 1 | 0 | 2 |
| T959 | GAPS | 1 | 0 | 1 |
| T742 | GAPS | 0 | 0 | 2 |
| T740 | GAPS | 1 | 1 | 3 |
| T761 | GAPS | 0 | 0 | 2 |
| T785 | GAPS | 0 | 0 | 2 |
| T981 | GAPS | 0 | 0 | 1 |
| T983 | CLEAR | 0 | 0 | 0 |
| T986 | CLEAR | 0 | 0 | 0 |
| **Total** | 11 GAPS, 2 CLEAR | **4** | **2** | **20** |

## Fix first (BLOCKER and RED, in start order)

1. **T514-1 BLOCKER, fixed in T499's goal.** T499's whole-tree cited-line check fails T514's required edit of the `ci.yml` line-32 comment, because `kit/tasks.json` cites that line. Limit the check to the files the map names.
2. **T680-1 RED.** T899's `tests/integration/tests/under_13_purge_sender.rs` asserts three jobs stay `payment_pending` or `connected` after an under-13 stop. T680 makes all three `cancelled`. Give T680 that file.
3. **T683-1 BLOCKER, a decision for Casey.** `businesses.staff_phone.linked_by` records who linked the phone, not whose phone it is. So a staff phone the owner linked would get an owner-level Confirm-and-pay link. Four options are in the T683 section.
4. **T959-1 BLOCKER.** No owned file, and no task in the plan, can give a handyman's text quote "a link to that form" (LIC-036). Cut the clause, or give T959 `app/server/src/job_page_route.rs`.
5. **T740-1 BLOCKER.** The required `tests/security` file cannot get an owner session proof, so no vault-email case can send. Grant the D-2853 in-place exception in T740's goal.
6. **T740-4 RED.** T305's e2e spec expects "This reply has to go by email for now." for a no-ID email request, and T740 replaces that line. Give T740 the spec. That makes 10 owned files against a budget of 9.

---

## T499: doc compaction check, Ci step, writing standard

GAPS: 0 BLOCKER, 0 RED, 2 MINOR. Ownership is ordered: every other owner of the CI workflow and `docs/code-docs.md` is a dep, and T514 and T507 to T513 all depend on T499.

**T499-1. MINOR, kind 6 (a rule trap in a test T499 doesn't own).**
- Evidence: `tests/test_ci_workflow.py:192` “fetches = [i for i, s in enumerate(steps) if FETCH_MAIN in str(s.get("run", ""))]”, then `tests/test_ci_workflow.py:193` “assert len(fetches) == 1”. `FETCH_MAIN` is `tests/test_ci_workflow.py:185` “FETCH_MAIN = "main:refs/remotes/origin/main"”.
- Evidence: `tests/test_ci_workflow.py:223` “assert not any("ref_name" in str(s.get("if", "")) or "head_ref" in str(s.get("if", ""))”.
- Why it breaks: D-5676 says to deepen the fetch `kit/prompts/T499.md:9` “using the same `GH_TOKEN` URL as the "Fetch main" step”. A literal second fetch step in the `checks` job, or a step `if:` on `ref_name` that detects a run on main, fails T724's tests (T724 is a dep). T499 can avoid both inside its own files, but a literal reading of the goal still hits them.
- Smallest plan fix: add one sentence to T499's goal. The deepen fetch runs inside `check_doc_compaction.py` (or outside the `checks` job), and the run-on-main test is made in the script, never in a step `if:`, because of `tests/test_ci_workflow.py:193` and `tests/test_ci_workflow.py:223`.

**T499-2. MINOR, kind 5 (stale wording).**
- Evidence: `kit/prompts/T499.md:9` “a 29-line file”. `app/jobs/CLAUDE.md` now has 30 lines (`wc -l`).
- Why: wording only. Line 44 is still past the end of the file, so the example still holds.
- Smallest plan fix: "a 30-line file", or drop the count.

Can't tell: the workflow anchors at lines 66 and 143, and the `scripts/*.py` glob in `kit/plan.lock`. Those files aren't in the snapshot.

## T514: doc budgets, digest gate, archives

GAPS: 1 BLOCKER. Ownership is ordered: the other owners of the workflow, `scripts/smoke.sh`, `docs/ai-operating-manual.md` and `docs/archive/` are all deps. Later owners T142 and T171 depend on T514.

**T514-1. BLOCKER, kind 5 (T514's goal contradicts the check T499 adds).**
- Evidence: `kit/prompts/T499.md:9` “any backticked” ... “cited outside” ... “whose text at those lines differs from the base fails”.
- Evidence: `kit/prompts/T514.md:9` “Also change the” (then the workflow file at line 32) “comment to say”. The same line is cited, in backticks, in T514's own record in `kit/tasks.json` and in T909's goal (`kit/tasks.json:62733` “still names it and its owner fixes it later”).
- Evidence: `kit/prompts/T514.md:45` “docs/reviews/doc-maps/T514.json”. T514 adds a map, so T499's `Ci` step runs on T514's pull request.
- Why it breaks: the goal requires the text at workflow line 32 to change. That line is cited, in backticks, in `kit/tasks.json`, which T514 can't edit. So `check_doc_compaction.py` fails however the work is done. Inserting T514's new steps or smoke lines above other cited lines fails the same way: workflow lines 42, 76, 80, 143 and others, and smoke lines 67 and 122, are all cited in `kit/tasks.json`.
- Smallest plan fix, in T499's goal before T499 starts: "the cited-line comparison covers only the files the map names (and its `moves` paths)". The alternatives are an `allow_cited` list in the map, with T514 listing line 32, or moving the line-32 comment edit to a harness task that carries no map.

Checked and fine: `pending` reporting already exists (`tests/test_check_decision_digest.py:126`). The smoke tests constrain only cargo lines and secret names (`tests/test_smoke_timeout.py:143`). The `[profile.dev]` facts the new comment must state are true (`Cargo.toml:91`). T514 moves only dated `20*.md` hand-offs, so the `docs/handoff/drafts/` files that T740 and T742 read stay where they are.

Can't tell: the text now at workflow line 32, which T514 may move, and T514's budget table. `.github/` and `docs/reviews/` aren't in the snapshot. A Nov 30 copy on the box shows the comment at lines 31 to 32, which fits.

## T402: pick-step texts and the server's direct replies queued with their QH-004 fact

GAPS: 0 BLOCKER, 0 RED, 2 MINOR. Depends on T704, not yet built (`tests/integration/tests/quiet_exempt_producers.rs` is its file).

Checked and fine:
- The producers are in owned files: `Out::queue` (`app/picks/src/service.rs:228` “let (id, created) = enqueue(tx, self.secret, &new)”) and `auto_reply`.
- `enqueue_exempt` and `Exemption` exist (`app/messaging/src/service.rs:175`).
- No unowned test asserts that a `text_pick_*` or `business_auto_reply` row is held at night.
- The new imports are already a dev-dependency (`tests/integration/Cargo.toml:28`).
- No function has to grow past 50 lines.

**T402-1. MINOR, kind 5 (stale anchors in the pasted D-3106).**
- Evidence: `kit/prompts/T402.md:71` cites the picks service at line 195 and `inbound_text.rs` at line 541. The plain `enqueue` calls are now at `app/picks/src/service.rs:228` and `app/server/src/inbound_text.rs:1241` “enqueue(db, h.id_secret, &text).await.map_err(outbox_halt)?;”.
- Smallest plan fix: add a goal note giving the two current lines.

**T402-2. MINOR, kind 5 (wording).**
- Evidence: `kit/prompts/T402.md:65` “a reply the server queues within 15 minutes of her own inbound text goes at once”.
- Why: the only text `inbound_text.rs` queues itself is the business auto-reply, to a business line (`app/server/src/inbound_text.rs:1214` “async fn auto_reply(”). It is queued at the moment of delivery, so the "queued later" case can only be shown by running the sender more than 15 minutes later.
- Smallest plan fix: add to the goal: "the server's reply is `business_auto_reply`; its late case runs the worker more than 15 minutes after the inbound".

## T680: a homeowner cancel after Confirm refunds a business that never talked to her

GAPS: 0 BLOCKER, 1 RED, 3 MINOR. Ownership is ordered: every other owner of `closing.rs`, `conversation.rs` and `under_13_purge.rs` is a dep. T761 depends on T680.

**T680-1. RED, kind 2 (an unowned test asserts the old under-13 behaviour).**
- Evidence: `tests/integration/tests/under_13_purge_sender.rs:376` “current(&mut db, ja).await.expect("other").status.code(),” then `tests/integration/tests/under_13_purge_sender.rs:377` “"payment_pending"”. This is `td_int_62_under13_paymentpending_own_vs_other`.
- Evidence: `tests/integration/tests/under_13_purge_sender.rs:393` “current(&mut db, ja).await.expect("other").status.code(),” then `tests/integration/tests/under_13_purge_sender.rs:394` “"connected"”. This is `td_int_62_under13_connected_own_vs_other`.
- Evidence: `tests/integration/tests/under_13_purge_sender.rs:744` “current(&mut db, exempt).await.expect("x").status.code(),” then `tests/integration/tests/under_13_purge_sender.rs:745` “"connected"”. This is the page-stop test, which runs under Under13.
- Evidence: `kit/prompts/T680.md:9` “this task cancels EVERY Payment pending and Connected job of hers, on any request”. The skip it removes is at `app/intake/src/conversation.rs:462` “if own.contains(&job) || paid_stage(tx, job).await? {”.
- Why it breaks: all three assertions become `cancelled`. The file belongs to T899 (a dep), and `kit/prompts/T680.md:11` says “every other closing, refund and late-success test passes unchanged”. The 13-to-17 twins at `tests/integration/tests/under_13_purge_sender.rs:410` and `tests/integration/tests/under_13_purge_sender.rs:427` stay true.
- Smallest plan fix: T680 also owns `tests/integration/tests/under_13_purge_sender.rs`, only to change lines 377, 394 and 745 to `"cancelled"` and the doc comment at `tests/integration/tests/under_13_purge_sender.rs:704`, citing D-6062. That makes 7 owned files against a budget of 6, so raise `budget.files` to 7. No task among the 13 owns the file, so this adds no ordering clash.

**T680-2. MINOR, kind 5.** The goal cites `cancel` at `closing.rs` lines 145 to 155. It is now at `app/intake/src/closing.rs:248` “async fn cancel(”. Fix: update the anchor.

**T680-3. MINOR, kind 5.** The goal cites the late-success call at `release_sink.rs` lines 118 to 139, which are now `settle_and_release`. The call is at `app/server/src/release_sink.rs:236` “match late_success(conn, pick, PickNow::MovedOn, at).await {”. Fix: update the anchor to lines 231 to 236.

**T680-4. MINOR, kind 5.** The goal cites `cancel_job` at line 422 (`kit/prompts/T680.md:9`). It is now at `app/intake/src/conversation.rs:603` “async fn cancel_job(db: &mut PgConnection, job: Uuid, at: Timestamp) -> Result<(), IntakeError> {”, and the loop T680 changes is `cancel_sender_jobs` (`app/intake/src/conversation.rs:452`). Fix: update the anchor and name `cancel_sender_jobs`.

## T683: a business's "YES 1042" or "CONFIRM 1042" text gets the fee and the Confirm link

GAPS: 1 BLOCKER, 0 RED, 2 MINOR. Ownership is ordered: T683 depends on T402, and both own `inbound_text.rs`. T396, the other owner of `phone_approval.rs`, is a dep.

**T683-1. BLOCKER, kind 5 (the goal names a column that doesn't hold what it says), with kind 4.**
- Evidence: `kit/prompts/T683.md:9` “for the member that texting line belongs to, read through a new”, with `businesses.staff_phone.linked_by` named as the source.
- Evidence: `migrations/0056_businesses_team_members.sql:9` “linked_by the member who linked it (CALL-012)”. It is NOT NULL with a foreign key to a team member (`migrations/0056_businesses_team_members.sql:35` “linked_by uuid NOT NULL,”).
- Evidence: `app/businesses/src/team.rs:347` “(m.owner || m.roles.confirm_and_billing) && (m.owner || !main)”. Only the owner or a role holder can link a phone, and `linked_by` is set to the acting member (`app/businesses/src/team.rs:548` “VALUES ($1, $2, $3, $4, $5, $4, $2, $6) RETURNING id”, where $2 is `m.id`).
- Evidence: `app/businesses/src/reply_link.rs:66` “SELECT business_id, id, false, $2, $2, $2, id FROM businesses.team_member”. A phone linked by a LINK reply always records the owner.
- Evidence: `kit/prompts/T683.md:74` “a linked member without "Confirm and billing" and the business's memberless line get the no-link reply”.
- Why it breaks: no column records whose phone it is. A role-less staff member can't link their own phone, so the owner links it, and `phone_member` maps that phone to the owner. It would then get an owner-level Confirm-and-pay link, which is the opposite of TD-PICK-69. The only way a test can build the role-less case is to link with the role and then remove it (`app/businesses/src/team.rs:429` “pub async fn set_roles(”). A careful worker stops on this contradiction. A literal build passes its own test but hands out links the security review would refuse.
- Smallest plan fix: Casey picks one of these, then one goal sentence and a TD-PICK-69 rewording follow:
  - **A. Main phone only.** Only the main phone (`is_main`, always linked by the owner) gets the Confirm link. Every other line gets the no-link reply. No schema change, but a staff member with "Confirm and billing" can't confirm by text and uses email or the portal instead.
  - **B. Main phone plus phones a role holder linked.** The main phone gets the link, and so does a non-main phone whose `linked_by` is a non-owner member who still has "Confirm and billing". Owner-linked non-main phones, including LINK-reply phones, get the no-link reply. No schema change, but this assumes a staff member links only their own phone.
  - **C. Record whose phone it is.** A new task with a migration adds a phone-member column, ordered before T683, and T683 waits for it. This is the exact meaning, at the cost of one more task.
  - **D. Keep "linker" as the meaning.** Accept that owner-linked staff phones get the owner's link, and reword TD-PICK-69's role-less case as "a phone linked by a member who has since lost 'Confirm and billing'".

**T683-2. MINOR, kind 5 (stale anchors).** `kit/prompts/T683.md:9` cites `confirm.rs` lines 315 and 347, `consent.rs` line 542 and `inbound_text.rs` lines 1050 to 1057. They are now `app/picks/src/confirm.rs:322` “pub fn read_business_word(”, `app/picks/src/confirm.rs:354` “pub const fn business_reply(”, `app/businesses/src/consent.rs:543` “pub fn auto_reply_due(” and `app/server/src/inbound_text.rs:1214` “async fn auto_reply(”. The business branch to insert before is `app/server/src/inbound_text.rs:612` “if relation == Relation::Business {”. Fix: update the anchors.

**T683-3. MINOR, kind 5 (wording a literal test would get wrong).** TD-PICK-69 says a phone waiting for approval gets nothing. But `app/server/src/inbound_text.rs:1186` “whose staff phone row waits for the owner's approval takes an unknown number's path”. So the text goes down the homeowner path in `intake`, which may queue its own reply, and a zero-outbox assertion could fail. Fix: in the goal, "'nothing' means no fee, link, no-link or expired reply".

Checked and fine: `mint_text_confirm_link` exists (`app/portals/src/action_links.rs:341`). The no-link template's `{job}` is in the registry's `VALUES` (`app/messaging/src/tests/template_registry.rs:11`).

Can't tell: whether the outbox sender sends to a memberless directory line. TD-PICK-69 asks only for the row's recipient and time.

## T959: required handyman certification box (LIC-036, D-6333)

GAPS: 1 BLOCKER, 0 RED, 1 MINOR. Depends on T853, T678, T687, T731, T532 and T533, none built yet. T746 owns its files before it and T960 after it, so that order is right.

**T959-1. BLOCKER, kind 4 with kind 1 (no task builds the text-to-form link).**
- Evidence: `kit/prompts/T959.md:11` “unchecked refusal, exact cap pair and legitimate text-to-form link”.
- Evidence: `docs/spec/licensing.md:40` “a handyman's text quote gets a link to that form (D-081, D-186)”.
- Evidence: `app/server/src/inbound_text.rs:1242` “Err(Halt::Ends("business_auto_reply"))”. A business's text is never read as a quote, and every `parse_quote` caller is a form path or a test.
- Evidence: `app/messaging/templates/en.json:505` “We couldn't read that as a quote or a reply word. To quote, confirm or change settings, use your portal”. This goes to the portal home, not the form.
- Evidence: `app/server/src/job_page_route.rs:383` “page itself until a signed-in quote form is served”. The job page's change link is the page itself.
- Why it breaks: the only route to the boxed form is the card email's Quote action link. Adding a text-to-form link means editing `inbound_text.rs`, `job_page_route.rs` or `en.json` keys, and T959 owns none of them. No task in the plan adds that link.
- Smallest plan fix: cut the clause to "the card email's Quote action link opens the boxed form", and log LIC-036's text link as a residual for whichever task will read text quotes. Or give T959 `app/server/src/job_page_route.rs` (all its owners are built and ordered before T959) so the job page's quote link opens a Quote action link.

**T959-2. MINOR, kind 6 (wording).**
- Evidence: `app/server/src/action_links.rs:1568` “_ => (Some(PriceProblem::Amount), None),”. Every handyman bounce shows the dollars line. `app/portals/src/business_actions.rs:937` “pub struct PriceForm<'a> {” is built by struct literal in unowned `tests/integration/tests/quote_formats.rs:118`.
- Why: the obvious fixes leave T959's files. A new `PriceProblem` variant edits `formats.rs` (T687's), and a new `PriceForm` field breaks the unowned literals. An owned route exists: the private `ActionsView` (`app/portals/src/business_actions.rs:919`) plus the bounce's own line (`app/quotes/src/intake.rs:311`).
- Smallest plan fix: add to the prompt: "show the handyman bounce through `Bounce`'s own line via `ActionsView`; add no `PriceProblem` variant or `PriceForm` field".

Checked and fine: the POST already reads the box (`app/server/src/action_links.rs:1457` “posted.certified == "yes"”). Handyman card fixtures come from `send_cards` (`app/quotes/src/service.rs:46`). A caution, not counted: `tests/docs/test_wording_scan.py:84` bans calling a business "certified", so the label should say "I certify".

## T742: the help email's sender is sealed in the vault (OPS-036, D-6342)

GAPS: 0 BLOCKER, 0 RED, 2 MINOR. Depends on T133, T704 and T977, not yet built. T986 comes after it on `app/ops/src/help_requests.rs`.

**T742-1. MINOR, kind 5 (stale anchors).** `kit/prompts/T742.md:9` cites `handlers.rs` line 820, `purge.rs` line 376 and `purge.rs` lines 63 to 69. They are now `app/intake/src/handlers.rs:1016` “pub async fn receive_help_email(”, `app/privacy/src/purge.rs:398` and `lock_retention_for_purge` at `app/privacy/src/purge.rs:76`. Fix: update the anchors.

**T742-2. MINOR, kind 5 (the draft names a taken migration number).**
- Evidence: `docs/handoff/drafts/T742.md:12` “New owned” ... “(D-5848)”, naming migration 0225, but `migrations/0225_licensing_full_class.sql` already exists. The prompt (`kit/prompts/T742.md:11`) and the owns list use 0231.
- Why: the prompt wins over the draft, but a worker who copies the draft creates an unowned file with a clashing number.
- Smallest plan fix: change the draft line to 0231.

Checked and fine: the CHECK to replace is `migrations/0194_help_requests.sql:13` “asker_id uuid CHECK ((asker = 'email') = (asker_id IS NULL)),”. The only exhaustive `Asker` match outside `help_requests.rs` is in owned `app/intake/src/handlers.rs:898`. `NewContact` derives `Default` (`app/privacy/src/models.rs:325`). The 0231 file has unordered peers (T685's 0230, T785's 0232), which `tests/integration/tests/architecture_migrations.rs:384` allows.

Can't tell: whether the inbound email route lands in a file T742 may touch. That depends on T133, not yet built, and the prompt already says to raise a plan gap if it doesn't.

## T740: the owner's help reply by email and by text to a business (OPS-036, D-4726)

GAPS: 1 BLOCKER, 1 RED, 3 MINOR. Depends on T537 and T742, not yet built. It owns 9 files against a budget of 9.

**T740-1. BLOCKER, kind 6 with kind 4 (the vault-email cases can't be tested from `tests/security`).**
- Evidence: `kit/prompts/T740.md:9` “her vault email, read under a purpose that allows it on a bare connection”. The cases must be in `tests/security/tests/owner_help_email_reply.rs`.
- Evidence: the owner read needs a proof (`app/privacy/src/api.rs:348` “pub async fn read_for_owner(”), and proofs come only from `SessionMint` (`tests/integration/tests/architecture.rs:31` “("SessionMint", &["privacy", "payments", "server", "portals"]),”).
- Evidence: `app/portals/src/owner_help.rs:343` “without which (a test crate may not name it) no kept words are read or shown”. The existing security test passes no mint: `tests/security/tests/owner_help_reply.rs:111` “owner_help_routes(pool.clone(), clock, None, texting.then_some(secret))”.
- Evidence: the only established way to get a proof in a test is to compile `app/server/src/lib.rs` in place under a logged D-2853 exception (`tests/integration/tests/digest_flags.rs:7` “as `problem_complaint.rs` does (D-2853's exception, logged for this file in D-5705)”). Plans grant it by name (`kit/tasks.json:24724` “log the D-2853 exception for this file in”). T891's grant came only after a stopped attempt (`kit/tasks.json:61480` “D-6357 (Fable's ruling on attempt 1's plan gap)”). T740's prompt doesn't grant it.
- Why it breaks: with no mint, the homeowner-by-email case and the help-email-asker case (including the purged-address check) can't read the vault. So "each OPS-036 email case ... is sent once" can't be shown, and T740's own refusal-to-send edits in `owner_help_reply.rs` can't pass either.
- Smallest plan fix: add to T740's goal: "log the D-2853 exception for `tests/security/tests/owner_help_email_reply.rs` (and `owner_help_reply.rs`) and compile `app/server/src/lib.rs` in place for `session_minter`, as `tests/integration/tests/digest_flags.rs` does". Crate `Cargo.toml` edits are a common path.

**T740-4. RED, kind 2 (an unowned e2e test asserts the old line).**
- Evidence: `tests/e2e/owner_reports_served.spec.ts:52` “INSERT INTO ops.help_request (asker, opened_at, due_at)” plants an email request with no `asker_id`. Then `tests/e2e/owner_reports_served.spec.ts:59` “toContainText("This reply has to go by email for now.");”.
- Why it breaks: after T740, a request with no ID "gets no email and the page says so" (`kit/prompts/T740.md:9`). The old line becomes false. The spec is T305's (built, ordered before T740).
- Smallest plan fix: T740 also owns `tests/e2e/owner_reports_served.spec.ts`, only to change line 59 to the new no-address line, citing D-4726. Raise `budget.files` to 10.

**T740-2. MINOR, kind 1 (downgraded from RED; the plan should name the wrapper).**
- Evidence: `tests/integration/tests/consent_per_request.rs:362` “let sent = send_owner_reply(&mut db, (None, Some(&secret)), reply, at(7)).await;” and `tests/integration/tests/consent_per_request.rs:363` “assert_eq!(sent, Err(ReplyRefusal::EmailOnly));”.
- Why: the email path needs a vault and the postal settings (`app/messaging/src/email.rs:521` “(secret, postal): (&SecretString, &PostalAddress),”), so a changed `send_owner_reply` signature breaks this unowned file. That isn't forced, though. The cited draft keeps the old signature as a compatibility wrapper (`docs/handoff/drafts/T740.md:46` “Preserve signatures, security semantics and old regression calls with compatibility functions”). With no proof, the wrapper can still refuse `EmailOnly`, and T986's goal expects that assertion to stay unchanged. The draft's line 346 for the call is now line 362.
- Smallest plan fix: one goal sentence: "keep `send_owner_reply`'s signature as a wrapper; with no owner proof it still refuses `EmailOnly` (`tests/integration/tests/consent_per_request.rs:363`)". Or give T740 the file.

**T740-3. MINOR, kind 1 (downgraded from RED, same reason).**
- Evidence: `tests/integration/tests/data_request_opted_out.rs:554` “let listed = send_help_form(&mut db, &vault(), (message, Some(HER.0)), now).await;” (T804's file). The draft flags this call (`docs/handoff/drafts/T740.md:46`).
- Why: making the email required by adding a parameter breaks this call, unless the old `send_help_form` stays as a wrapper. The test asserts only that the listed and unlisted answers match and that no links appear, so a wrapper keeps it green.
- Smallest plan fix: one goal sentence: "the served route uses the new email-required path; `send_help_form` keeps its signature for existing callers". Or give T740 the file.

**T740-5. MINOR, kind 5.** The goal says the email field is at lines 33 to 34. It is at `app/site/templates/help.html:35` “<p><input id="help-email" name="email" type="email" autocomplete="email"></p>”, with its label at line 34. Fix: update the anchor.

**Budget:** with the fixes above, T740 owns 10 files against a budget of 9, so set `budget.files` to 10. If Casey instead gives T740 the two files from T740-2 and T740-3, as group 2 first proposed with three REDs, it owns 12 files against 9.

Can't tell: which line a business-on-text reply goes to (`app/ops/src/help_requests.rs:327` keeps only the business ID), and `Notice::OwnerReply`, which depends on T537, not yet built.

## T761: coverage-floor refresh (D-4788)

GAPS: 0 BLOCKER, 0 RED, 2 MINOR. Depends on T663 and T664 (built) and on T680 (not yet built, which creates `cancel_refund.rs`). The anchors at `tests/test_coverage_floor.py:183` and `tests/test_coverage_floor.py:125` are right. `settle.rs` is already floored (`tests/coverage_floor.json:30`).

**T761-1. MINOR, kind 5.** `kit/prompts/T761.md:9` “else the measurement less 2 and listed for Casey”, but `tests/test_coverage_floor.py:195` truncates to a whole number first (`int(measured[path]) - 2`). A worker who writes 89.3 for a measurement of 91.3 fails. Fix: "rounded down, less 2 (D-1759)".

**T761-2. MINOR, kind 5.** Line 195 checks every floor against `files_measured`, and line 188 wants one commit. Re-measuring every file at a new commit can force an older floor down, and the goal says no floor is lowered. Fix: "only the new paths are measured and added; existing `files_measured` values stay".

Can't tell: whether D-4788's entry names the full paths that `tests/test_coverage_floor.py:190` requires. `docs/decisions.md` isn't in the snapshot, and the excerpt uses short names. Also whether the files measure 95 or more: `scripts/` and `cargo-llvm-cov` aren't available.

## T785: payments disputes without a due date

GAPS: 0 BLOCKER, 0 RED, 2 MINOR. Depends on T977 (migration 0228), not yet built. That matters only for the migration order.

**T785-1. MINOR, kind 5 (stale anchors in `kit/prompts/T785.md:9`).** The current lines are:
- `mark_auto_submit` at `app/payments/src/disputes.rs:228` “pub async fn mark_auto_submit(”;
- the `list_disputes` filter at `app/payments/src/disputes.rs:438` “WHERE opened_at >= $1 OR (submitted_at IS NULL AND due_at >= $1)”;
- `run_dispute_submit` at `app/payments/src/disputes.rs:385`;
- the `Dispatch::Dispute` arm at `app/payments/src/routes.rs:331`;
- `money` at `app/payments/src/routes.rs:469`;
- the `NoEvidence` path at `app/payments/src/routes.rs:511` “Found::NoEvidence(pick) => {”.

The acceptance already cites lines 511 to 514 correctly. Fix: rewrite the line-9 anchors.

**T785-2. MINOR, kind 5 (GROK-PF2's note re-verified).** `kit/prompts/T785.md:9` names migration 0219, but `kit/prompts/T785.md:40` owns 0232 and `kit/prompts/T785.md:11` “authoritative migration filename is” 0232. Also, 0219 is taken: `migrations/0219_intake_emergency_warned_by.sql:1`. The acceptance settles it, so the worker won't stop. Fix: change 0219 to 0232 in the goal and in the `kit/tasks.json` goal.

Checked and fine: every reader of `due_at` is in an owned file (`app/portals/src/owner_portal.rs:934` “due: arizona(d.due_at),”). `MoneyEventError` has no exhaustive match. Existing dispute tests submit before the due date. A caution, not counted: `record_dispute` is close to the 50-line limit (`Cargo.toml:82`), so the evidence check belongs in a helper.

## T981: owner source-code settings and sign-up registry check

GAPS: 0 BLOCKER, 0 RED, 1 MINOR. Depends on T977, not yet built: the registry and its read API are T977's.

**T981-1. MINOR, kind 5 ("finish BIZ-053" doesn't reach the served form).**
- Evidence: `kit/prompts/T981.md:9` “finish BIZ-053 using T977 businesses registry”. But the served sign-up passes neither value: `app/server/src/business_signup.rs:1492` “heard_from: None,” and `app/server/src/business_signup.rs:1493` “g_code: None,”.
- Why: the acceptance can be met through `sign_up` directly (`app/businesses/src/signup.rs:232`), so nothing stops and nothing goes red. But a business arriving from a `?g=` link still records nothing on the served path. T981 doesn't own `business_signup.rs`, and none of that file's owners carries `g`.
- Smallest plan fix: reword the goal to "BIZ-053's registry check inside `sign_up` and the owner source-code page", or add a task that owns `app/server/src/business_signup.rs` to carry `g` and the heard-from answer.

Checked and fine: the registry check fits in owned `app/businesses/src/signup.rs:181`. The fixtures with valid codes are in owned files. The audit checks can use `app/ops/src/api.rs:60` instead of raw SQL, as TD-SEC-10 requires in `app/server/tests/`.

Can't tell: whether the app role may write T977's registry. That depends on T977, not yet built. Its goal says "privileged provisioning only", while T981's owner page creates codes, and per-table grants are the pattern (`migrations/0163_businesses_service_area.sql:16`). See the crosscheck file.

## CLEAR tasks

- **T983 (owner refund pool): CLEAR.** The draft patch's context matches `app/portals/src/owner_portal.rs:847` “pub async fn owner_refund(” (its hunk offsets will move after T785 and T981). The test draft has no SQL and imports only exported names. No connection is held across I/O. Ownership of `owner_portal.rs` is ordered T785, T981, T983, T984. The spec anchors `docs/spec/fees.md:30` and `docs/spec/security.md:47` are right.
- **T986 (owner help audit, atomic close and reopen): CLEAR.** Depends on T740 and T742, not yet built. The draft's API calls, tables and columns exist (`migrations/0194_help_requests.sql:29`, `migrations/0021_ops_audit.sql:19`). The push-fault test is red on main as expected, because `set_help_closed` uses no transaction (`app/ops/src/help_requests.rs:290`). `totp-rs` is in the workspace (`Cargo.toml:59`). The one unowned-looking caller of `send_owner_reply` is in T986's owned `consent_per_request.rs`. The help routes get the mint (`app/server/src/lib.rs:528`). Can't tell whether T740's new tests call `send_owner_reply` directly; see the crosscheck file.
