# TESTS-14 — T823 / T863 / T876

Status: **draft test delivery, not compiled or executed**. All four owned test files are included at their repository-relative paths. The three new files contain 25 named tests. The existing server file contains precisely the authorized assertion and its associated doc-comment change (verified by diff). No production file is included or changed. Fake data only. `cargo`, `rustfmt`, and `psql` are unavailable in this environment; format, compile, migrate and run on the worker before claiming any pass. A failing assertion before the change is expected; a fixture or compiler failure is not evidence of a production defect.

## Test matrix

| Task | Test fn | Requirement or vector | Path driven | Expected | Notes |
|---|---|---|---|---|---|
| T823 | `td_int_46_second_miss_matches_answer_two_and_card` | TD-INT-04/46 timing fallback/card | `receive_raw_reply` → stored answers/card | First miss reasks; second matches answer 2, code `not_sure`, nonemergency card timing line | Uses vault-backed fixture and existing bank/photo walk; verify on dependency-complete main. |
| T823 | `td_int_04_not_sure_is_an_answer` | TD-INT-04 English | raw reply | Accepted immediately, marker only | |
| T823 | `td_int_04_no_se_is_an_answer` | TD-INT-04 Spanish | raw reply | Accepted immediately, same marker | |
| T823 | `td_int_04_uncertainty_is_whole_words` | TD-INT-04 negative | raw reply | Near-match reasks, no answer | |
| T823 | `td_int_04_two_choice_misses_are_regular` | TD-INT-04/46 emergency fallback | raw reply → answers/task | Second miss Regular; no emergency release | HVAC bank fixture from existing timing test. |
| T823 | `td_int_42_second_address_miss_stays_open` | TD-INT-42/11 no third ask | raw reply → vault marker/card | Silence on second and subsequent invalid replies; valid reply yields card | Vault-backed fake contact. |
| T823 | `td_int_04_safe_does_not_consume_timing_misses` | TD-INT-04 safety timing | raw reply → SAFE hold | Hazard, held reply, SAFE do not consume attempts | After 911 fallback goes to choice. |
| T823 | `td_int_04_safe_does_not_consume_choice_misses` | TD-INT-04 safety choice | raw reply → SAFE hold | First real miss reasks, second defaults Regular | |
| T823 | `td_int_42_safe_does_not_consume_address_misses` | TD-INT-42 safety address | raw reply → SAFE hold/address | No miss counted until clear reply; later valid answer stored | |
| T823 | `td_int_20_child_problem_is_stopped_before_check_in` | TD-INT-20 D-6062 check-in bypass | connected job + raw reply | INT-038; no check-in audit or stored problem words | Due job placed on fixed clock; run after age-stop dependencies. |
| T823 | `td_int_20_first_sms_into_web_request_stops_child` | TD-INT-20 first SMS | verified chat → carrier raw reply | Consent queued and age stop returned | **Partial**: verifies both effects, not their exact insert order; `Reply::UnderAge` does not expose the initial consent row. See BLOCKED comment. |
| T823 | `td_int_11_house_number_is_ascii_digits_followed_by_street` | TD-INT-11 split vectors and bounds | public `rules::split_name_address` | Reject phone/time/missing street/digit in name; accept 1–6 ASCII digits, punctuation | Each specified vector checked; real reply covered separately. |
| T823 | `td_int_42_a_street_is_no_hazard_and_no_number_asks_again` | TD-INT-42 authorized existing pin | existing server inbound route | Second `Taken::Again` has no queued texts; existing later stored-address asserts unchanged | Only doc comment and one assertion changed. |
| T823 | BLOCKED page parity | D-6101 | T801 page dispatcher | Second page miss equivalent to SMS | No `web_dispatch.rs` / public page timing/address dispatcher in snapshot; no T801 draft. |
| T863 | `td_pick_13_opted_out_conversation_email` | TD-PICK-13, opt-out email | served `/q/.../pick` and `/code`; actual suppression and conversation reader | Verify Email to conversation address, no call offer or SMS send, pick completes | T862's draft extends existing `read_inbound_for` to capture; no invented new signature. |
| T863 | `td_pick_13_replaced_address_does_not_retarget_check` | send/check destination pin | served pick + replace address + served check | Check goes to original destination | Fake Verify records destination and accepts only that destination. |
| T863 | `td_pick_13_quote_page_address_is_not_a_conversation_address` | TD-PICK-13 D-050 | real update-address store + served pick | No Verify send, email field or call offer when opted out | Quote-page storage API used rather than posting UI choice. |
| T863 | `td_pick_76_opted_out_no_address_still_accepts_yes` | TD-PICK-76 opt-out no address/PICK-030 | served pick + `answer_opted_out_pick` | No code/call/email field; opted-out YES still picks | Existing terms-line fixture; confirm actual served refusal copy when implemented. |
| T863 | `td_pick_76_before_gate_c_sms_pin` | pre-Gate C pin | served pick/check | Verify SMS and successful pick | Existing unconfigured `PickCodeKeys`; no explicit post-Gate C injection on this snapshot. |
| T863 | BLOCKED off/suspended/paused/web-email, mode flip | TD-PICK-13/76 | served routes | email, pinned channel | Post-Gate C settings seam not in existing `PickCodeKeys` and no T863 draft. Use real switch APIs when exposed. |
| T863 | BLOCKED voice tap / cap / quiet hours | TD-PICK-76 | served form and Verify | tap only, call, successful pick; denial/help during cap/quiet hours | No served call button action/field in package; don't assume form contract. |
| T863 | BLOCKED email resend/empty-code and Spanish | TD-PICK-13/76 | served code/resend | email-specific copy | Final localized copy and configured email-mode fixture needed. |
| T876 | `td_txt_40_email_unconfirmed_and_replay` | TD-TXT-40 email and dedupe | real `send_approved` → cards/queue | one update email with job/address subject and confirm link; no new row on replay | Verified web-only request; durable approval fixture, not a fabricated worker outcome. |
| T876 | `td_txt_40_both_confirmed_no_confirm_link` | Both and confirmed | real worker + confirm API | email without confirmation link | |
| T876 | `td_txt_40_no_address_no_email` | missing address | real worker | cards sent; no email | |
| T876 | `td_txt_40_bounced_no_email` | bounced address | real worker + bounce API | cards sent; no email | Keeps Email channel to isolate bounce guard. |
| T876 | `td_txt_40_text_channel_no_email` | stored Text | real worker | cards sent; no email | |
| T876 | `td_txt_40_sms_request_no_cards_out_email` | SMS negative | real worker | no new web email | |
| T876 | `td_txt_40_email_failure_rolls_back_cards_transaction` | D-5997 atomicity | actual worker and fixed SQL fault trigger | email failure rolls back cards/notices; retry succeeds | Per-test isolated database; no sleeps. |
| T876 | `td_txt_40_quote_update_templates_unchanged` | pin routed template list | public constant | three unchanged templates | |
| T876 | BLOCKED earlier Email then SKIP / Both then Text | D-5997 persisted channel | T878 step 11a | both retain prior channel and send | T878 page step module absent; no draft with entry/marker. Existing channel controls cover persisted-channel predicate only. |
| T876 | Partial send/confirmation | TD-TXT-40 address delivery | worker's email outbox | correct template, subject IDs and confirm link presence | Does not run provider send or check exact confirm token/link target; extend using `update_email_sends.rs` recording adapter. |

## Ambiguities and plan gaps

- `kit/prompts/T823.md:9` and acceptance: page parity from D-6101 is required but the page-dispatch entry is not in this snapshot. The other vectors drive the real SMS path. The task's D-6062 wording requires first SMS ordering; `app/intake/src/replies.rs:294–310` shows `with_first` only prepends on Listed/Handled/NameAddress, so the under-age reply requires an outbox insertion-order observation. No exact ordering claim is made here.
- `kit/prompts/T863.md:9`: the new call-button form action/name and how `PickCodeKeys` receives a configured homeowner number and Gate C time are not specified. Existing `app/portals/src/pick_flow.rs:315–362` keys lack those inputs. Current `pick_code.html` has only `send=pick` and `send=new`. No fabricated call action. The difference between an unset launch date and a future launch date also needs an explicit policy or injection from the worker.
- `kit/prompts/T876.md:9`: the text says to edit `app/messaging/templates/en.json` and `es.json` and export the new function through `app/messaging/src/api.rs`; the task's `owns` omits those files (only `cards_out.rs`, `update_emails.rs`, and the new integration test). **PLAN GAP:** reconcile ownership/shared-file rules before implementing. Same line requires replay and earlier channel choices but T878's `web_update_choice.rs` is not present. `kit/prompts/T878.md:9,11` describe behavior but not an existing callable interface. The tests seed channel/address using the existing public APIs and approval marker as an explicit fixture, then drive the actual worker.
- New files have not been rustfmt-checked. Some copied helpers and long test statements may require formatting/refactoring to meet the per-function line limit after rustfmt. The worker must do this before claiming style compliance.

## Worker verification

From dependency-complete repository root, copy only the four test files, then `cargo fmt --all -- --check` (format new files if needed without altering other tests). Prepare the repository's SQLx metadata against PostgreSQL 16 with all migrations. Run `cargo test -p askhava-integration --test intake_second_miss -- --test-threads=2`, `cargo test -p askhava-integration --test pick_code_by_email -- --test-threads=2`, `cargo test -p askhava-integration --test cards_out_email -- --test-threads=2`, and the server target `name_address_answer` using its package name from Cargo.toml. Review fixture failures before treating assertion failures as evidence. Resolve every BLOCKED vector before claiming task acceptance. Re-run existing intake/card/pick/update-email tests unchanged.
