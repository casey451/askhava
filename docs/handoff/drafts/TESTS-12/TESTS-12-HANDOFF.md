# TESTS-12 — pre-claim test drafts

**Status: PARTIAL / NOT RUN.** These are complete file copies, not a green test suite. Source basis: the enclosed repository and BRIEF only. No production files changed.

## Important integration blockers

1. BRIEF.md requires every existing test to remain unchanged; T801 prompt line 9 explicitly requires replacing the named legacy transport assertions. These requirements conflict. I preserved the original test functions (including obsolete transport expectations) and appended new tests. **Do not run or hand in expecting green until the T801 worker updates those explicitly authorized assertions.** Keep all nontransport pins. The old/new tests intentionally disagree.
2. T878 has no draft and the snapshot has no web_dispatch.rs, web_update_store.rs, page card timer implementation or conversation_email migration. T862 draft lines 70–77 describe the future table. T860/T892 prompts describe behavior but not final exported page reply and page timer types. The new T878 tests use the existing public chat_raw_message and check the returned Debug representation without logging it; the worker must replace this with typed template/body assertions after dependencies merge. This is a provisional seam, not evidence of a correct render. The timer kind pattern is provisional and must be narrowed to the actual page timer kind.
3. T880: privacy/src/api.rs does not yet export the two new readers; names are grounded in T862 draft lines 27, 45, 279, 295. The scanner list is extended in its owned file and all old scanner tests are retained. Verify names against the merged API before claim.
4. No Rust toolchain/rustfmt, PostgreSQL test harness execution, Playwright run, or cargo/clippy result available in this environment. No test claimed passing. New code is manually reviewed only; formatting and compile verification remain mandatory. Existing source includes older dynamic SQL helpers; these are unchanged per BRIEF. New queries use fixed literals and binds.

## Test inventory

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T801 | `t801_spanish_off_notice_on_code_post_once` | spanish off notice on code post once | `HTTP /request; app/server/tests/web_chat_after_code.rs` | Expected spanish off notice on code post once. | Appended; legacy assertions remain (blocker 1). |
| T801 | `t801_age_stop_is_page_only` | age stop is page only | `HTTP /request; app/server/tests/web_chat_stops.rs` | Expected age stop is page only. | Appended; legacy assertions remain (blocker 1). |
| T801 | `t801_normal_message_has_a_page_reply_not_stop` | normal message has a page reply not stop | `HTTP /request; app/server/tests/web_chat_stops.rs` | Expected normal message has a page reply not stop. | Appended; legacy assertions remain (blocker 1). |
| T801 | `t801_web_only_request_text_is_refused` | web only request text is refused | `intake API → PostgreSQL; tests/integration/tests/consent_per_request.rs` | Expected web only request text is refused. | Appended; legacy assertions remain (blocker 1). |
| T801 | `t801_carrier_safety_after_web_consent` | carrier safety after web consent | `intake API → PostgreSQL; tests/integration/tests/consent_per_request.rs` | Expected carrier safety after web consent. | Appended; legacy assertions remain (blocker 1). |
| T801 | `t801_carrier_consent_remains_a_real_text` | carrier consent remains a real text | `intake API → PostgreSQL; tests/integration/tests/consent_records.rs` | Expected carrier consent remains a real text. | Appended; legacy assertions remain (blocker 1). |
| T801 | `t801_web_only_routing_text_refused` | web only routing text refused | `intake API → PostgreSQL; tests/integration/tests/guarded_direct_callers.rs` | Expected web only routing text refused. | Appended; legacy assertions remain (blocker 1). |
| T801 | `t801_legacy_zip_and_age_do_not_queue_web_text` | legacy zip and age do not queue web text | `intake API → PostgreSQL; tests/integration/tests/guarded_enqueue.rs` | Expected legacy zip and age do not queue web text. | Appended; legacy assertions remain (blocker 1). |
| T801 | `t801_web_code_records_consent_without_text` | web code records consent without text | `intake API → PostgreSQL; tests/integration/tests/web_chat.rs` | Expected web code records consent without text. | Appended; legacy assertions remain (blocker 1). |
| T801 | `t801_web_sessions_each_record_consent_once` | web sessions each record consent once | `intake API → PostgreSQL; tests/integration/tests/web_chat.rs` | Expected web sessions each record consent once. | Appended; legacy assertions remain (blocker 1). |
| T801 | `t801_existing_sms_request_rejects_web_attachment` | existing sms request rejects web attachment | `intake API → PostgreSQL; tests/integration/tests/web_chat.rs` | Expected existing sms request rejects web attachment. | Appended; legacy assertions remain (blocker 1). |
| T878 | `regular_card_then_choice_once` | regular card then choice once | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Card before choice, timer unchanged; no homeowner texts | Uses current public entry / future dependencies; see blocker 2. Actual page timer runner not available. |
| T878 | `email_stores_both_sealed_addresses` | email stores both sealed addresses | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Both channel, two sealed rows; no homeowner texts | Uses current public entry / future dependencies; see blocker 2. Email-only quote routing needs independent test. |
| T878 | `bare_email_at_choice_is_saved` | bare email at choice is saved | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Email channel, one row in each vault table, zero homeowner texts | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `bare_email_outside_choice_is_not_saved` | bare email outside choice is not saved | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Email channel, one row in each vault table, zero homeowner texts | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `bad_email_once_then_drop` | bad email once then drop | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | No saved channel/address on negative branch; zero homeowner texts | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `both_when_texting_unavailable` | both when texting unavailable | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Both channel, two sealed rows; no homeowner texts | Uses current public entry / future dependencies; see blocker 2. Email-only quote routing needs independent test. |
| T878 | `text_unavailable_then_email` | text unavailable then email | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Email channel, one row in each vault table, zero homeowner texts | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `text_unavailable_then_skip` | text unavailable then skip | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | No saved channel/address on negative branch; zero homeowner texts | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `text_unavailable_second_nonanswer_closes` | text unavailable second nonanswer closes | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | No saved channel/address on negative branch; zero homeowner texts | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `skip_at_email_prompt` | skip at email prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | No saved channel/address on negative branch; zero homeowner texts | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `exact_retry_choice_and_email` | exact retry choice and email | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Same address ID; one row per address; no text | Uses current public entry / future dependencies; see blocker 2. Marker identities and conversation row identity still need checking. |
| T878 | `leaving_choice_keeps_timer` | leaving choice keeps timer | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Card before choice, timer unchanged; no homeowner texts | Uses current public entry / future dependencies; see blocker 2. Actual page timer runner not available. |
| T878 | `edit_at_choice_closes_choice` | edit at choice closes choice | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | No saved channel/address on negative branch; zero homeowner texts | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `edit_at_email_closes_choice` | edit at email closes choice | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | No saved channel/address on negative branch; zero homeowner texts | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `first_carrier_text_after_both` | first carrier text after both | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Web-only until first carrier text; consent first; one sms record | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `opted_out_number_stays_opted_out` | opted out number stays opted out | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Suppression remains, no channel/address or homeowner text | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `stop_at_choice_prompt` | stop at choice prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Suppression remains, no channel/address or homeowner text | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `cancel_at_choice_prompt` | cancel at choice prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Suppression remains, no channel/address or homeowner text | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `parar_at_choice_prompt` | parar at choice prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Suppression remains, no channel/address or homeowner text | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `gas_at_choice_prompt` | gas at choice prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | INT-004 shown, no store or text | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `under_13_at_choice_prompt` | under 13 at choice prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | INT-038, no store or text | Uses current public entry / future dependencies; see blocker 2. Pin age-stopped session and purge when T874/T892 merge. |
| T878 | `stop_at_email_prompt` | stop at email prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Suppression remains, no channel/address or homeowner text | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `cancel_at_email_prompt` | cancel at email prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Suppression remains, no channel/address or homeowner text | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `parar_at_email_prompt` | parar at email prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | Suppression remains, no channel/address or homeowner text | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `gas_at_email_prompt` | gas at email prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | INT-004 shown, no store or text | Uses current public entry / future dependencies; see blocker 2. |
| T878 | `under_13_at_email_prompt` | under 13 at email prompt | `chat_raw_message → DB; tests/integration/tests/web_update_choice.rs` | INT-038, no store or text | Uses current public entry / future dependencies; see blocker 2. Pin age-stopped session and purge when T874/T892 merge. |
| T878 | `all_choice_templates_are_classified_and_spanish_is_draft` | all choice templates are classified and spanish is draft | `embedded JSON and quotes::api::NOT_UPDATE_TEXTS` | 10 homeowner keys, ES draft, non-update classification | D-6037 / TD-TXT-25. |
| T880 | `conversation_pick_reader_is_restricted_to_picks` | conversation pick reader is restricted to picks | `check_file → READERS; tests/security/tests/vault_readers.rs` | Expected conversation pick reader is restricted to picks. | Planted source; reader names from T862 draft. |
| T880 | `own_conversation_reader_is_restricted_to_homeowner_portals` | own conversation reader is restricted to homeowner portals | `check_file → READERS; tests/security/tests/vault_readers.rs` | Expected own conversation reader is restricted to homeowner portals. | Planted source; reader names from T862 draft. |
| T880 | `conversation_reader_scan_ignores_hidden_mentions` | conversation reader scan ignores hidden mentions | `check_file → READERS; tests/security/tests/vault_readers.rs` | Expected conversation reader scan ignores hidden mentions. | Planted source; reader names from T862 draft. |
| T801 | `T801 D-5848: verified web-only request has no homeowner outbox rows` | T801 D-5848: verified web-only request has no homeowner outbox rows | `HTTP /request; tests/e2e/web_chat.spec.ts` | Expected T801 D-5848: verified web-only request has no homeowner outbox rows. | Appended; legacy assertions remain (blocker 1). |

## Missing / blocked vectors (do not count as tests)

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T878 | emergency_order | Emergency step 11/11a | T860 emergency page dispatch | Cards out before 11a; early accept address first | BLOCKED: merged fixture absent. |
| T878 | live_text_and_both | Live number mid-chat; Text and Both | T866 configured homeowner line → T801 dispatch | Actual number + CON-025 disclosures; no opt-in, no number field | BLOCKED: merged live-mode fixture absent. |
| T878 | working_email_preserved | Text/SKIP preserve Email and Both; bounced negative | T877 + T892 update store | Nonbounced email-now line; no overwrite or erase | BLOCKED: not implemented in test draft; existing update-address source signature may change. |
| T878 | late_choice_and_timer | Leave at choice/email prompt, late response, SEND | T860 page timer worker and page notice | Timer fires, cards-out unchanged, late email stored; SEND acts immediately | BLOCKED: page timer contract missing; explicit SEND vector not implemented. |
| T878 | both_email_only | Quote update after Both/no sms | job_text_step → update router | Email only; confirm link until confirmation; no SMS | BLOCKED: complete routing fixture not established. |
| T878 | exact_id_state_markers | Replay at both prompts | T892 state | No new marker or address identity | PARTIAL: address ID checked; state-marker names unknown. |
| T878 | hold_and_list | INT-004 lead on each branch during hold; LIST first | T858/T875/T801 dispatch | Safety first, LIST unaffected | BLOCKED: no merged path. |
| T801 | live_switch_and_handoff | Live opening, verified mid-chat then SMS, browser UnknownRequest | T866/T801 live route | No request if live at start; web-only until carrier; handoff with no mutation | BLOCKED: new interface not in package. |
| T801 | spanish_on_code_and_retry | Real code POST Spanish on/off, exact-ID repeat | Keyed router with intake switches | Correct conversation language, notice once only | PARTIAL: Spanish-off draft present; exact replay and Spanish-on fixture not established. |
| T801 | existing_text_request_page_copy | Ruling 5 existing sms request fixed line | Real page after correct code | Help link; no attach or record | PARTIAL: DB state tested; page outcome type unknown. |
| T801 | full_after_code_transport | Migrate old assertions and ask fixture | T649/T645 HTTP, T103, T594, guard tests | Real page instead of queued text | BLOCKED by BRIEF append-only versus prompt explicit changes; see checklist. |

## T801 worker checklist (prompt line 9; original source locations)

- `app/server/tests/web_chat_stops.rs:391,502–506,572–578,592–607`: positive page replies; zero texts; Spanish on/off real code POST; preserve stop/age/list and language checks. TD-CON-36 also expects under-13 session retained without contact and flagged age-stopped (D-6047/T901); old test deletes row. Do not change unrelated age semantics without checking T901.
- `app/server/tests/web_chat_after_code.rs:216–235`: replace SMS setup with actual chat/page flow; `:46,319,325–330,368`: remove TEXTED expectations, assert actual page content and unchanged vault/description checks. Old setup uses dynamic SQL; do not expand that pattern.
- `tests/integration/tests/web_chat.rs:360–373,501–505,552,631`: zero queued rows; hash page consent text instead of outbox body; keep version and record pins, use actual page reply. Leave real carrier business-intent case alone.
- `tests/e2e/web_chat.spec.ts:8–10,154–161`: page and zero text, retain wrong-code, CSRF, record and Verify controls.
- `tests/integration/tests/consent_per_request.rs:249–313`: web-only legacy guard refusal; chat turn page output; carrier positive and fail-closed controls remain.
- `tests/integration/tests/guarded_enqueue.rs:368–393` and `guarded_direct_callers.rs:241–255`: change only legacy exemption to no consent/zero outbox and rollback where required. New appended vectors show target assertions.
- `tests/integration/tests/consent_records.rs`: no direct web-chat consent assertion was found in snapshot; carrier control added, no existing test altered. `app/site/src/chat.rs` unit tests and shared a11y entries are production/shared files, excluded under BRIEF no non-test-file edits; worker handles them in claim.

## Ambiguities and scope decisions

- BRIEF hard rule fake email `@example.invalid` conflicts with TD-INT-59 (`docs/test-design.md:941`) specifying `@example.com`; used the BRIEF domain. Confirm the test environment allows that reserved domain.
- T878 prompt line 9 says card before 11a; T892 prompt line 68 still quotes the superseded before-card D-5995 language. Follow T878 and D-5997 (card then choice).
- T801 prompt line 9 specifies audit event “shown” but not exact string. New audit test assumes `intake.consent_shown` parallel to `intake.consent_sent`; verify naming before claim.
- T801 existing-session test uses Checked::Verified as documented existing variant. The new existing-text outcome is not specified as an enum; assert DB invariant rather than inventing one.
- T878 uses existing door fixture and a public raw turn, with scrubber in the loop; final T860 page fixture must validate exact order and actual rendering. No manual insertion of consent or choice state. Distinct ID retry uses same minute and ID.
- Existing tests may exceed 50 lines or omit doc comments; unchanged by instruction. New code manually formatted, not rustfmt verified.

## Commands for worker verification

```sh
cargo fmt --check
cargo test -p askhava-integration --test web_update_choice
cargo test -p askhava-integration --test web_chat --test consent_records --test consent_per_request --test guarded_enqueue --test guarded_direct_callers
cargo test -p askhava-server --test web_chat_stops --test web_chat_after_code
cargo test -p askhava-security --test vault_readers
```

Run the existing E2E spec using the repository keyed Playwright harness; use task prompt Run your tests and normal prehandin after dependencies and contradictions are resolved.

## File integrity

Original test functions preserved, except scanner configuration list extended as required by T880. All delivered files are complete copies with appended tests (new T878 file). No non-test source changes.
