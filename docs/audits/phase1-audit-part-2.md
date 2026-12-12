## Part 2

Fresh Opus audit, part 2 of 3 (T550, D-3891, D-4762): the crates `intake`, `businesses`, `messaging`, `privacy` and `calls` (people, contact details and messages), read against `docs/spec/`, `docs/threat-model.md` and `docs/code-docs.md`. T549 wrote part 1 beside this file; T125 merges both into `docs/audits/phase1-audit.md` with part 3 and the summary. Attempt 2 (D-7156): the WIP ref `claude/wip/T550-a1` (b112e7dbbe) could not be reached (`git fetch origin claude/wip/T550-a1`: "couldn't find remote ref"; `git cat-file -t b112e7dbbe`: not a valid object), so its findings P2-01 to P2-14 are not copied here. This part was redone from the claim base, auditing first the areas that attempt listed as not reviewed: message-log retention, the inbox dedupe query, the remaining intake, businesses and calls paths, and the `job_texts` consent race. Its findings are numbered afresh from P2-01.

### Critical and High

None. This part has no Critical or High finding, so it does not hold the stage-5 proof (`docs/build-readiness.md:42`). One Medium finding needs a plan change, because no task owns the work: P2-01, BIZ-023's add-member path and owner email are not built.

### Base audited

All checks and reads below ran on one fixed base (D-6334). The app, migrations, tests and spec trees are the same as part 1's base `9b81b47`. Between `9b81b47` and this claim, `git diff --name-only 9b81b47 2301188c` lists only `docs/audits/phase1-audit-part-1.md`, `docs/decisions.md`, `kit/plan.lock`, `kit/prompts/T125.md`, `kit/prompts/T550.md` and `kit/tasks.json`, so only reports and the plan changed.

| Item | Identity |
|---|---|
| Claim commit (`main`) | `2301188c619b5bf26fefe23503a756c6a61b0c91` (T549 merged; after T971, T972, T120) |
| Commit tree | `16f2816e68daa8ee969b5c3941e554231caba408` |
| `app/` tree | `552f66aed82aab9c491b67dbabf676bdf142d901` (same as part 1) |
| `migrations/` tree | `ad278daa0792d99264cb134cee74802e718656e3` (same) |
| `tests/` tree | `810b74d3ba5d28289bab1bf6bb241055cee473f4` (same) |
| `docs/spec/` tree | `da745a91096c54b6b50baf0743f5a69dd42e4520` (same) |
| `docs/owner-guide.md` blob | `b8f4e13b26ab8ea17185aaaecb0641182b5e708d` |
| `docs/threat-model.md` blob | `c623563b1095486d985da10dcc0fe2d5351dff91` |
| `docs/code-docs.md` blob | `f2472885f5b22e222cdad0a4f4490361f8741706` |
| Crate trees | `intake` `9ea6cd64`, `businesses` `d599180a`, `messaging` `5e6a0dee`, `privacy` `b626c122`, `calls` `46547e63` |

### Checks run (on the claim base)

| Check | Exit | Result for this group's paths |
|---|---|---|
| `python3 scripts/check_rust_rules.py` | 0 | `rust rules: 0 problem(s)` |
| `python3 scripts/check_code_docs.py` | 0 | `check_code_docs: 0 problem(s)` |
| `python3 scripts/check_crates.py` | 0 | `crates: 0 problem(s)` |
| `python3 scripts/check_duplicates.py --strict` | 0 | 15 groups, 15 kept, 0 findings. Four kept groups touch this part: `app/businesses/src/backup_address.rs:59` / `email_verification.rs:82` `code_of` (each keyed by its own `CODE_ACTION`); `app/businesses/src/channel_preference.rs:31` / `app/portals/src/business_signup.rs:479`; `app/businesses/src/status.rs:65` / `:77` (two rules that today agree); `app/messaging/src/mailbox_code_mail.rs:48` / `signin_mail.rs:45`; `app/privacy/src/conversation_email.rs:339` / `update_email.rs:336` (each audits under its own subject). All reasons hold on reading. |
| `python3 scripts/trace_spec.py` | 0 | 747 requirements, 2,729 citations, 0 errors; citations per spec file: `businesses.md` 58, `calls.md` 25, `consent.md` 36, `intake.md` 50, `messaging.md` 46, `privacy.md` 31 |
| `cargo test --locked -p askhava-intake -p askhava-businesses -p askhava-messaging -p askhava-privacy -p askhava-calls --lib` | 0 | 1,249 unit tests passed, 0 failed, 0 ignored (`businesses` 37, `calls` 22, `intake` 1,037, `messaging` 66, `privacy` 87); `Ci` runs the integration and security suites |

These are static checks and unit tests. They do not prove runtime behaviour.

Suite evidence (D-7034): this code tree is the one part 1 cites. `ci` run 48905193225 and `a11y` run 48905193203 both concluded `success` (`gh run view`) on head `4a161daac52ffa69808ec039b86d2d7bb9ea1018`. That head has the same commit tree as `9b81b47`, whose `app/`, `migrations/` and `tests/` trees match this claim's (table above). No journey was run locally (D-7034). No `ci` run exists on `main`'s push of `2301188c` (`gh run list --commit` lists only `backup-runner` runs).

### Method and coverage, per crate

Each crate's `CLAUDE.md` was read whole. `NOTES.md` was grepped by requirement ID, by `(never N)` and by "known gap". Code was read only by line range, on the privacy, consent, opt-out, retention and authorization paths below (D-3891). Each guide was also checked by script:

- Every `(never N)` pointer in it resolves in its `NOTES.md`: none missing.
- Every test file it names exists: none missing.
- Every test-name prefix it names exists: all found; the `td_int_66_*` tests are macro-made in `app/intake/src/tests/age_stop_school.rs:47`.

| Crate | Guide (whole) | Ranges read | Requirements checked | Threat rows |
|---|---|---|---|---|
| `intake` | `app/intake/CLAUDE.md` (55 lines, 5,990 bytes) | `src/job_texts.rs:1-40`, `:268-395`, `:686-782` (`job_text_step`, `way`, `text_gate`, `paused_under_lock`, `hold`, `queue`); `src/rules.rs:420-437` (`split_name_address`); `src/conversation.rs:830-873` (`take_name_address`); `src/service.rs:1495-1500` (`may_text_request`) | CON-021, CON-028, QH-001, QH-006, QH-007, TXT-042, PICK-046, INT-027 | I3, I14, D4 |
| `businesses` | `app/businesses/CLAUDE.md` (36 lines, 6,982 bytes) | `src/team.rs:400-475` (`add_member`, `set_roles`), `:532-560` (`link_phone`); `remove_member`'s contract `:466-475` | BIZ-023, BIZ-033, CALL-012 | E6, S6 |
| `messaging` | `app/messaging/CLAUDE.md` (47 lines, 6,187 bytes) | `src/retention.rs:1-142` (`cut_bodies`, `message_log`); `src/handlers.rs:1-120` (`receive_inbound`, `receive_status`); `src/models.rs:80-115` (`first_event`, `insert_inbox`), `:1018-1030` (`drop_email`); `src/email_due.rs:240-315`; `src/purge.rs:1-115`; `src/rules.rs:386-404`, `:505-520`, `:600-670` (`detect_opt_out`, `sole_word`, `fold`); `src/keywords.rs:168-180`; `src/mode.rs:220-250` (`send_on_line`); `src/outbox_sender.rs:20-30`; `src/receipt_email.rs:190-230` | TXT-012, TXT-019, TXT-020, CON-008, CON-018, CON-035, PRIV-027, FEE-031 | S1, I21, D4, A5 |
| `privacy` | `app/privacy/CLAUDE.md` (40 lines, 7,460 bytes) | `src/api.rs:253-370` (`read_contact`, `read_for_release`, `read_for_pick_code`, `read_own_contact`, `read_for_owner`); `src/models.rs:220-322` (`GRANTS`, `grant_for`); `src/message_body.rs:1-31` | PRIV-003, PRIV-004, PRIV-005, PICK-023, CALL-005, SEC-046, SEC-047, TXT-020 | I3, I13, E2 |
| `calls` | `app/calls/CLAUDE.md` (30 lines, 5,202 bytes) | `src/link_reply.rs:40-140` (`link_pin`, `link_reply`, `lock_phone`, `refusals_today`) | CALL-011, CALL-012, CALL-025 | S7, S15 |

Cross-crate callers read to judge the areas above: `app/server/src/inbound_text.rs:10-40` and `:380-430` (inbound order, `receive_inbound` in the delivery's transaction, failure alert and retry); `app/server/src/lib.rs:2878-2900` (`register_notice_senders`); the `migrations/0042`, `0043`, `0089`, `0182` and `0207` outbox, inbox and email-outbox constraints; `app/portals/templates/business_team.html` and `app/portals/src/guarded_changes.rs:23-25`, `team_page.rs:22` (team routes).

What each read showed, in short:

- **Message-log retention (TXT-019, TXT-020, PRIV-027): holds.** A sent text keeps no body from the send on (`migrations/0042_messaging_outbox.sql:34`). Only `queued` and `sending` rows may hold a body (`0182:26`), and `cut_bodies` ends those as `failed` once they are 30 days old (`retention.rs:125-136`). Rows are never deleted, and the template ID stays. Unsent emails are dropped with their bodies at 72 hours, or 23 hours after a first unsure send (`email_due.rs:54-56`, `:248-260`). `privacy.message_body` loses rows after 30 days (`message_body.rs:30`). Twilio bodies are redacted on day 31 (`purge.rs:27`); see P2-05 for how the scan scales.
- **Inbox dedupe (TXT-012, SEC-039): holds.** `receive_inbound` writes the `webhook_event` row (`ON CONFLICT DO NOTHING RETURNING`) and the `inbox` row in one savepoint (`handlers.rs:58-66`). `server` calls it inside the delivery's transaction (`inbound_text.rs:404`), and a failed step records its alert and retry task in that same transaction (`:417-423`). So no repeat is processed twice, and no first delivery is marked seen without its effect. `messaging.inbox.message_sid` is also `UNIQUE` (`0043:22-25`).
- **`job_texts` consent race (CON-021, CON-028): not a defect.** `way` and `text_gate` read the `sms` consent record and `send_window` outside a transaction (`job_texts.rs:343-391`), so an opt-out can commit between that gate and `queue`'s insert (`:737-780`). A row queued that way is caught later: every homeowner row is checked again at send by `mode::send_on_line` through `optout::send_checked` (`mode.rs:228-249`; guide "A homeowner is re-checked at send" and `optout_flow.rs`). The consent record itself only grows (CON-022); only an opt-out ends it, and the send-time check catches that. One effect remains, and D-492 already accepts it: a `pick_lapsed` text that lists quotes records its PICK-016 Terms line when it is queued (`record_lapse_terms`, `:782`), even if the send-time check later blocks the row.
- **Vault grants (PRIV-003 to PRIV-005, PICK-023, CALL-005): hold.** `GRANTS` (`privacy/src/models.rs:227-299`) gives `(Picks, Release)` and `(Picks, ReleasedView)` only name, email and address, never the phone or `OnsiteContact`. It gives `(Calls, CallReadback)` only name and address, and gives the phone only to `Messaging`, `Calls` (bridge), `Picks` (pick code), the homeowner's own record and Casey's two owner purposes. `grant_for` refuses a request if any field it asks for is outside the grant (`:317-322`). `read_contact` also refuses any reader other than `Messaging` or `Calls` (`api.rs:268-273`).
- **Business team (BIZ-023, BIZ-033, CALL-012).** `add_member` and `set_roles` check `acting_owner` under a transaction, and `set_roles` keeps the owner's roles both set (`team.rs:405-466`). `link_phone` approves only the owner's own phone at once (`:540-545`). P2-01 covers what is missing.
- **LINK reply (CALL-011, CALL-025): holds.** `link_pin` accepts exactly "LINK" plus 4 ASCII digits (`link_reply.rs:60-65`). Each phone takes a transaction advisory lock before its refusal count is read, so parallel replies are counted one at a time, with at most 3 refusals a day (`:85-121`).
- **Opt-out detection (CON-008, CON-035).** The word lists match CON-008 (`rules.rs:386-404`). `fold` handles case, accents, apostrophes and hidden formatting characters, but not compatibility forms such as fullwidth letters (P2-02).

### The two journey findings (D-6835)

**J-3. The stored homeowner name keeps a trailing comma (`split_name_address`).** Confirmed by reading; filed as P2-03. `split_name_address` (`app/intake/src/rules.rs:424-436`) splits on whitespace and returns `words[..at].join(" ")` unchanged. Only the house-number word has its punctuation trimmed (`number`, `:425`). So "Zelda Fake, 123 Test St" stores the name "Zelda Fake,", and `take_name_address` seals that name in the vault (`conversation.rs:849-866`). The released view and the release email show it.

**J-4. `charge_receipt`'s queued time follows the real clock, not the app clock.** Confirmed by reading; filed as P2-04. `run_receipt_email` stamps every receipt row with `Timestamp::now()` (`app/messaging/src/receipt_email.rs:225`) and has no `_at(now)` form. `register_notice_senders` registers it without the worker clock (`app/server/src/lib.rs:2882-2900`). The business-notice handler beside it does get the worker clock. In production both clocks are the system clock, so there is no effect there. Under the manual clock (twin, journeys) they differ.

### Findings

Each finding has a severity, a requirement ID, a file and line, what was seen and the smallest fix. They are ordered by severity. ASVS references are to the mapped section and its `docs/threat-model.md` row, not rechecked against the tag; T140.

| # | Severity | Requirement | File:line | Observed | Smallest fix |
|---|---|---|---|---|---|
| P2-01 | Medium | BIZ-023 (threat row E6, ASVS V8.2, V8.3, not rechecked against the tag; T140) | `app/businesses/src/team.rs:405` (`add_member`), `:474` (`remove_member`); `app/businesses/CLAUDE.md:19` | BIZ-023 says "The owner can add team members ... and adding or removing one is logged and emailed to the owner". Adding and removing are logged (audit rows), but: (a) `add_member` has no caller outside tests (`grep -rn 'add_member\b' app`). The team page has forms only for role change and removal (`app/portals/templates/business_team.html:17`, `:30`), and the only team routes are `/b/team`, `/b/team/role` and `/b/team/remove` (`app/portals/src/team_page.rs:22`, `guarded_changes.rs:23-25`). So an owner cannot add a member. (b) Nothing emails the owner on an add or a removal. The guide records this as "no task sends BIZ-023's owner email yet" (D-963), and TD-BIZ-06 (`docs/test-design.md:630`) names the email, but `tests/integration/tests/team_members.rs` has no email assertion. A search of `kit/tasks.json` found no task that builds either part. | Plan change: one build task (portals, businesses, messaging) adds a step-up-guarded `/b/team/add` form beside role and remove (SEC-038, as `guarded_changes.rs` does) that calls `businesses::api::add_member`. In the same transaction as each add and removal, it queues one owner email through the account-email sender. It extends TD-BIZ-06 to assert one email per change. |
| P2-02 | Low | CON-008, CON-035 (threat rows I21, D4; ASVS V8.1, V2.3, not rechecked against the tag; T140) | `app/messaging/src/rules.rs:642` (`fold`); `app/messaging/src/keywords.rs:171` (`keyword`) | `fold` lower-cases, folds accents and marks hidden formatting characters, but applies no compatibility normalization. A fullwidth "ＳＴＯＰ" (U+FF33 ...) folds to "ｓｔｏｐ", which is alphanumeric and so kept, and it equals no listed word. The detector runs on the raw `Body` (`app/server/src/inbound_text.rs:18-19`), so a text that is only an opt-out word does not opt out. The scrubber's copy of the same text is normalized with NFKC (`app/privacy/src/scrub.rs:4`, `:22`) and reads "stop", so the two disagree. CON-035 says "an error falls on the opt-out side" (`rules.rs:510`). `keyword` (HELP, INFO, AYUDA) has the same gap. | In `fold` and `keyword`, apply NFKC before lower-casing (`unicode_normalization::UnicodeNormalization::nfkc`, already a workspace dependency through `privacy`; adding it to `messaging/Cargo.toml` needs a `docs/decisions.md` line). Add fullwidth and mathematical-bold "STOP" and "HELP" vectors to `tests::optout_words::td_con_04_*`. |
| P2-03 | Low | INT-027 (threat row I3, ASVS V14.2, not rechecked against the tag; T140) | `app/intake/src/rules.rs:436` | Judged under D-6835 (J-3): the name part keeps all trailing punctuation ("Zelda Fake," and "Zelda Fake -" both stay as typed). The address part keeps it too ("123 Test St!!"). The sealed name and address are what the business sees on release. | Trim non-alphanumeric characters from the end of both parts: `words[..at].join(" ").trim_end_matches(\|c: char\| !c.is_alphanumeric())`, and the same for the address. Add the comma, dash and "!!" cases to the INT-027 split tests. |
| P2-04 | Low | FEE-031, D-1030 (A) | `app/messaging/src/receipt_email.rs:225`; `app/server/src/lib.rs:2882` | Judged under D-6835 (J-4): the receipt row's `queued_at` and `not_before` follow the real clock while the email drain reads the worker clock (`EmailDrain::new(..., clock)`, `app/server/src/lib.rs:3026`). On a manual clock moved more than 72 hours ahead (twin, the late journeys), the next drain finds the new receipt older than `EXPIRE_AFTER` (`email_due.rs:56`, `:254`). It drops the receipt and raises the High `EXPIRED_ALERT`, so the FEE-031 receipt never goes. Production is unaffected, because both clocks are the system clock. | Add `run_receipt_email_at(pool, sender, task, now)` taking the worker's `now`, like `run_job_text_at`, and register it in `register_notice_senders` with the clock that `run_business_notice` already gets. Add a unit test with a fixed clock ahead of real time. |
| P2-05 | Low | PRIV-027, TXT-020 (threat row I9, ASVS V14.2, not rechecked against the tag; T140) | `app/messaging/src/purge.rs:55-63`, `:96-114` | The daily `queue_body_deletes` scan selects every inbox and outbox SID older than 31 days, all history included. It then attempts one `enqueue` per SID and relies on the dedupe key to make repeats no-ops. Inbox and outbox rows are kept for the consent-log period (CON-022), so each day's scan grows with every text ever sent, one statement per SID. The doc comment "that has none yet" (`:47`) describes a filter the query does not have. | Add `AND NOT EXISTS (SELECT 1 FROM core.task t WHERE t.dedupe_key = 'messaging.body_delete:' \|\| sid)` to both arms of the select (no code deletes `core.task` rows: `grep -rn 'DELETE FROM core.task'` finds none). Keep the dedupe key as the guard against races. |
| P2-06 | Low | D-473 (BIZ-051, TXT-035) | `app/businesses/CLAUDE.md:28` | The guide says "business text sends do not yet check `may_text`". That is false: since T573 the business outbox sender checks `may_text` before reading the number (`app/messaging/src/outbox_sender.rs:23-28`; `app/messaging/CLAUDE.md` "A business row is sent only from the business number after `may_text`", `tests/integration/tests/outbox_business_rows.rs`). The same guide's `:34` says so too. | Delete the clause "business text sends do not yet check `may_text`," from `:28`. |
| P2-07 | Low | D-473 (TXT-012) | `app/messaging/src/handlers.rs:12-13` | The `//!` says "The contract for the routing task that wires these to Twilio's webhooks (none exists yet, D-861)". That route exists: `app/server/src/inbound_text.rs:404` calls `receive_inbound` inside the delivery's transaction. | Replace "(none exists yet, D-861)" with "(`server::inbound_text`)". |
| P2-08 | Low | D-473, D-3347 | `app/intake/Cargo.toml:3`, `app/businesses/Cargo.toml:3`, `app/messaging/Cargo.toml:3`, `app/privacy/Cargo.toml:3`, `app/calls/Cargo.toml:3` | All five `description` lines begin "Ask Hava ...", a superseded brand (`CLAUDE.md`: brand Laftly, D-3347). Customers do not see these lines, but they are the first words a session reads about each crate. | Change "Ask Hava" to "Laftly" in the five descriptions. Package names (`askhava-*`) stay. |

Eight findings: 0 Critical, 0 High, 1 Medium, 7 Low. By kind: one unbuilt requirement, three behaviour defects, one scaling defect, and three code-docs defects. One `## Never break` change recipe was sampled: messaging `(never 21)`, `NOTES.md:302`. It names `message_log_retention.rs` with `td_txt_07_*` and `td_con_25_*`, and the file exists.

### Open Gate C blockers, listed and not certified (D-6342, D-6390)

- CR-WEBCHAT W01 to W08 stay open, uncertified stage-6 Gate C blockers: T975 (W01 to W03), T976 (W04, W05), T977, T978, T979 and T980. The historical run of 19 red and 17 green is not a fix and certifies nothing. This part declares no web-chat path secure.
- CR-OWNER O01 to O07 are confirmed red, open and uncertified Gate C blockers, planned as T982 to T989. This part does not declare the owner portal secure or waive any existing evidence.
- T991 (`shared-signin-needed-layout`) and T992 (`quote-card-presentation`) are open, uncertified stage-6 Gate C UI blockers. The stage-5 checkpoint does not move.

### Known residuals, logged elsewhere and not re-filed

- `app/businesses/CLAUDE.md:19` (D-963): a member who loses "Confirm and billing" keeps the phones it linked, and audit rows name the business, not the acting member (threat row E6; ASVS V16, not rechecked against the tag; T140). Both are logged gaps, so not re-filed. The missing owner email in the same line is filed as P2-01 because no task owns it.
- `app/businesses/CLAUDE.md:26` (D-1846): the sign-up route must call `start_signup_check` first. `app/server/src/business_signup.rs:925` and `:2146` do.
- `app/messaging/src/outbox_sender.rs:20`: the Twilio sent-log lookup that would settle an `unknown` row (OPS-017) is not built (logged).

### Not inspected (residual)

This review was bounded (D-3891). Non-test Rust in these five crates is about 83,000 lines (`intake` 35,499, `messaging` 17,042, `businesses` 14,854, `privacy` 10,620, `calls` 5,377), so the following were not read line by line. They rest on their guides' guarding tests and the checks above:

- `intake`: the web-chat and page steps (`web_*`, `page_*`), `age*.rs` and `age_school.rs`, the emergency flow, `consent_records`, the under-13 purge and `request_no_reply`.
- `privacy`: `scrub.rs` and `scrub_context.rs` (guarded by the 99% recall corpus), `vault.rs`'s seal and open, `photos.rs`, `media_fetch.rs`, `purge.rs`, `rotation_backlog.rs`, `business_contacts.rs`, `conversation_email.rs`, `update_email.rs`, `suppression_phone.rs` and `consent_phone.rs`.
- `messaging`: `optout.rs` beyond `send_checked`'s contract, `outbox_sender.rs` beyond its header, `retries.rs`, `email.rs`, the notice and digest senders, `consent_purge.rs`, `suppression_*.rs`, quiet hours (`send_window.rs`, guarded by `prop_quiet_hours_props`) and the templates.
- `businesses`: `status.rs`, `consent.rs` beyond `may_text`'s place, `backup_address.rs`, `email_verification.rs`, `own_quiet_times`, the sign-up checks and `join_facts`.
- `calls`: `voice.rs`, `lifecycle.rs`, `pins.rs`, the safety switch and its key retry, line close and turn binding.
- Not checked: whether the email drain is registered when no email-provider key is set. If it is not, unsent email bodies would outlive TXT-020's 30 days until it is.
