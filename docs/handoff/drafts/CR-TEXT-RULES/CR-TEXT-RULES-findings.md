# CR-TEXT-RULES — three-pass code review

**Verdict: FAIL / do not approve live texting on this evidence.**

Scope: uploaded CR-TEXT-RULES.zip only. Paths below are relative to repo/. Three targeted static passes, not three executed Rust test suites. No Rust toolchain was available (`command -v cargo` and `rustc` failed); no PostgreSQL/Twilio tests were run. The Python reference used the package area-code table and local IANA zoneinfo, not Jiff. Predictions require throwaway Rust/integration confirmation. No repository files were modified. The review is scoped to the brief, not a full repository security audit.

## 1. Findings table

16 findings/candidates: 10 high, 6 medium. Includes explicitly conditional issues and policy questions; severity is potential impact, not runtime confirmation.

| ID | Rule | Severity | Path:line | Vector (exact input) | Function | Expected | Predicted | Smallest fix |
|---|---|---|---|---|---|---|---|---|
| TR-01 | Opt-out | High | app/server/src/inbound_text.rs:591-606,1140-1175; app/privacy/src/scrub.rs:560-594; app/messaging/src/rules.rs:500-521,631-655 | stop[U+200B]texting me (actual U+200B); OptOutType absent; unlisted homeowner | inbound_text::handle / screen; compare detect_opt_out(raw) | OptOut; suppression recorded (CON-010/035) | Raw detector matches en.stop_texting; scrub NFKC drops Cf, producing stoptexting me; route likely Other | Classify raw inbound in trusted non-logging boundary before scrub; pass only Detected/provider result to suppression. |
| TR-02 | Opt-out | High | app/server/src/inbound_text.rs:594-606,652-663; app/intake/src/replies.rs:425-440; app/intake/src/rules.rs:420-427 | Stop texting me <a fake street address>; homeowner has open name/address question; OptOutType absent | inbound_text::handle / address_answer / screen | Suppression; no name/address acceptance | Address heuristic accepts numeric short street and clear prefix; answer_words returns [removed]; detector Other (verify fixture) | Classify raw before address masking; let revocation take priority. |
| TR-03 | Opt-out | High | app/messaging/src/rules.rs:406-420,509-521; docs/spec/consent.md:14-15 | Can you stop sending water into my yard? | rules::detect_opt_out | No opt-out; normal service request (CON-010/011) | Some(Phrase("en.stop_sending")) | Require messaging-related object/context for ambiguous phrases; keep clear revocation matches and review ambiguous intent. |
| TR-04 | Opt-out | Medium | app/messaging/src/rules.rs:631-655; app/privacy/src/scrub.rs:582-594; docs/spec/consent.md:39 | ＳＴＯＰ (full-width uppercase); provider None; direct shared detector | rules::detect_opt_out / classify | OptOut under recommended compatibility normalization; explicit full-width handling not specified | None / Other; SMS scrub NFKC may instead make STOP match | Apply compatibility normalization in shared detector without removing marker ambiguity; test all revocation channels. |
| TR-05 | Opt-out / business | High | app/server/src/inbound_text.rs:1182-1190,982-987; app/messaging/src/optout.rs:351-378; app/messaging/src/outbox_sender.rs:331-356 | Approved business staff line +19285550101, distinct business UUID and line UUID; Body=STOP.; OptOutType absent; business line enabled, not paused | inbound_text::screen / optout::confirm / run_send_due | Suppression and exactly one confirmation to originating phone (CON-009) | Suppression recorded; confirmation recipient is business UUID, not line UUID; line_business misses and expires row | Resolve originating line for business confirmation (separate business UUID used for account event); test actual carrier destination. |
| TR-06 | Consent first | High | app/intake/src/service.rs:422-480; app/intake/src/order_dispatch.rs:276-305; migrations/0042_messaging_outbox.sql:32; app/messaging/src/models.rs:386-391; docs/spec/consent.md:5 | New number +19285550102; Body=I need a plumber; daytime; same transaction queues consent and ZIP question | intake::receive_raw_reply / models::due / run_send_due | Carrier sees full consent before ZIP question | created_at DEFAULT now() ties within transaction; ORDER BY created_at alone does not establish insertion order; ZIP can precede consent | Persist per-conversation sequence/dependency and enforce it on claim, not just SELECT ordering. |
| TR-07 | Consent first | High | app/intake/src/service.rs:435-480; app/messaging/src/models.rs:389-391; app/messaging/src/outbox_sender.rs:383-391,550-559; docs/spec/consent.md:5 | New +19285550103 at 2026-11-30T17:00:00Z; I need a plumber; fake carrier definitely refuses consent once, accepts ZIP question | run_send_due / send_one / refused | No ordinary text until consent accepted | Consent retry held; later ZIP question independently eligible and can send first | Block dependent messages until consent carrier acceptance; preserve dependency across retry/unknown outcome. |
| TR-08 | Consent / quiet hours | High | app/intake/src/rules.rs:111-119; app/intake/src/service.rs:435-480; app/messaging/src/service.rs:152-171; app/messaging/src/outbox_sender.rs:383-386; docs/spec/consent.md:5; docs/spec/quiet-hours.md:8 | New +19285550104; 2026-12-01T05:00:00Z (22:00 AZ); Body=There is a fire in my house; run immediately | receive_raw_reply / run_send_due | 911 text first, full consent immediately after (fresh direct reply exception) | 911 template exempt; consent queued without DirectReply exemption, held until 2026-12-01T15:00:00Z | Use inbound-timestamp exemption for immediate consent; enforce safety-before-consent dependency. |
| TR-09 | Consent first | High | app/intake/src/consent_guard.rs:52-76; app/intake/src/handlers.rs:396-418; tests/integration/tests/guarded_direct_callers.rs:238-254; docs/spec/consent.md:11,25 | Run existing a_web_chat_only_out_of_area_reply_is_still_queued fixture: web_chat-only request, no carrier inbound; answer 86401; enable texting before due sender | consent_guard::request_text / answer_zip / run_send_due | No SMS row or carrier send without first inbound consent | Existing test explicitly expects one out-of-area SMS row despite only web_chat consent; actual send depends on line/pause expiry state | Remove transitional chat exemption (T801); route web-only responses to page/email, not SMS; expire legacy rows. |
| TR-10 | Quiet hours | High | app/messaging/src/models.rs:381-409; app/messaging/src/outbox_sender.rs:262-287,383-430; docs/spec/quiet-hours.md:8,12 | +19285550105; direct reply inbound 2026-12-01T04:00:00Z; due batch snapshot 04:14:59Z, per-row clock 04:15:01Z | run_send_due / models::due / quiet_hours | Hold until 2026-12-01T15:00:00Z (15-minute window expired) | Due.exempt computed true at batch read; later row send uses stale true, Send | Carry expiry timestamp; recompute against fresh send instant; recheck at carrier boundary. |
| TR-11 | Quiet hours | High | app/messaging/src/models.rs:235-255,381-429; app/messaging/src/service.rs:267-273,301-323; app/messaging/src/api.rs:165 | Queued non-urgent text to +19285550106, not_before=2026-12-01T15:00:00Z; call at 2026-12-01T05:00:00Z | messaging::api::send (also send_checked/send_on_line if invoked directly) | No carrier call before not_before; suppression enforced | Public send calls claim ignoring not_before and skips suppression recheck; direct call can send early; no production caller identified outside normal sender | Make low-level send private/test-only; atomic claim checks not_before and all send policy; add bypass regression. |
| TR-12 | Quiet hours | Medium | app/messaging/src/outbox_sender.rs:383-386; app/messaging/src/rules.rs:49-52,234-250,283-294 | +19285550107; 2026-12-01T05:00:00Z; inject transient zone lookup error (QuietHoursError::Zone) | outbox_sender::in_window | Hold and retry on transient zone failure; never send early | Err(_) expires row permanently, same as unknown area code | Distinguish permanent invalid recipient from transient/system errors; hold+alert system errors. |
| TR-13 | Cancel | Medium | app/messaging/src/rules.rs:608-617; app/intake/src/service.rs:1170-1172,1201-1214; app/intake/src/rules.rs:248-264; docs/spec/consent.md:33 | C A N C E L; live job; provider None | detect_opt_out / sole_cancel / on_opt_out | Opt out and pause job without closing, consistently with sole-word normalization | Detector Word(cancel); sole_cancel false because spaces remain; job not paused | Pass canonical detected word to intake; avoid divergent normalization. |
| TR-14 | Spanish | Medium | app/server/src/inbound_text.rs:781-786; app/intake/src/rules.rs:150-155,158-211; docs/spec/consent.md:30 | Hola; Spanish conversations ON; new homeowner | wanted_language("Hola", None) / plan(false, ...) | Spanish consent if Spanish first message; recommended handling for clearly Spanish greeting | En (requires two distinct listed words or ñ/¿/¡; AI None on route); policy threshold explicitly documented in code | Extend high-confidence single-word Spanish cues or clarify language; confirm D-065 before changing policy. |
| TR-15 | Spanish switch | Medium | app/intake/src/job_texts.rs:290-308,685,843-862; app/intake/src/handlers.rs:369-378; docs/spec/messaging.md:43 | Existing request stored language=es, switch subsequently OFF; first_quote update becomes due at 2026-11-30T18:00:00Z | job_texts::queue / job_text_body; handlers::tell | English ordinary template when switch off (TXT-039) | Stored es passed as both language and spanish_on=true; Spanish emitted | Read current switch at rendering; separate wanted language and policy switch. |
| TR-16 | Opt-out / business | Medium | app/server/src/inbound_text.rs:1182-1190,1094-1118; app/messaging/src/keywords.rs:243-273; app/messaging/src/outbox_sender.rs:344-348; docs/spec/messaging.md:41 | Approved business staff line +19285550108; distinct business and line UUIDs; HELP; provider does not send HELP reply; line open | inbound_text::help / reply_to_help / run_send_due | One HELP reply to originating unlisted business phone | Queued recipient is business UUID; sender cannot resolve line, expires | Use line UUID for business HELP reply; distinguish keyword reply eligibility from marketing consent. |

### Confidence and reproduction notes

- **TR-01:** Strong static prediction; verify scrubbed intermediate.
- **TR-02:** Strong static prediction; verify address fixture.
- **TR-03:** Deterministic pure logic.
- **TR-04:** Deterministic pure logic; requirement interpretation.
- **TR-05:** Strong static prediction; DB fixture.
- **TR-06:** Ordering invariant absent; nondeterministic manifestation.
- **TR-07:** Strong static prediction; fake carrier fixture.
- **TR-08:** Strong static prediction; hazard/line fixture.
- **TR-09:** Existing test proves queued behavior; delivery conditional.
- **TR-10:** Deterministic with injected clock progression.
- **TR-11:** Reachable API defect; no production call proven.
- **TR-12:** Fault-injection candidate; transient error not proven in production.
- **TR-13:** Deterministic pure logic; integration pause predicted.
- **TR-14:** Deterministic pure logic; product-policy question.
- **TR-15:** Strong static prediction; switch toggle fixture.
- **TR-16:** Strong static prediction; provider HELP behavior conditional.

## 2. Three passes — results and controls

### Pass 1 — exact opt-out and cancel rules

CON-008 (`docs/spec/consent.md:12`) exactly matches the 13 logical words in `app/messaging/src/rules.rs:382-400`: provider list `stop, stopall, unsubscribe, cancel, end, revoke, optout, quit, parar, alto, cancelar, baja`; app-only `opt out`. The provider stand-in agreement is tested at `app/messaging/src/tests/optout_words.rs:287-310`. CON-010’s 14 phrase IDs are present at `rules.rs:406-421`. Case, whitespace, punctuation, accent folding, emoji around a word and hidden characters are covered by the pure detector (`rules.rs:509-549,608-655`). `opt-out` resolves to `Word(optout)` because the squeezed provider list is searched before app-only `opt out`; both suppress. `STOP.` matches; `Stop please` does not by explicit D-4764 policy (`rules.rs:500-507`). A pure emoji or empty body is not revocation. A single combined body STOP + newline + ALL is stopall; distinct MessageSids are processed separately (`inbound_text.rs:403-415`; `optout.rs:200-235`). No provider multipart reassembly claim is made. The privacy normalization removes formatting characters before SMS classification; see TR-01/02.

Number-wide suppression is shared across homeowner/business and sender lines: `optout.rs:200-235,545-570,622-649` uses normalized phone blind indexes rather than the sending number, and `service.rs:319-323,342-366` rechecks before carrier submission. `21610` records a carrier event and blocks row (`optout.rs:573-588`). Residual race after final read is explicitly accepted at `service.rs:342-348`; do not claim absolute atomicity with carrier. The unchecked public send surface is TR-11. `CANCEL`/`CANCELAR` route ends in screen before intake (`inbound_text.rs:982-997`); `close_reading` yields Mention, not Close (`intake/rules.rs:569-580,604-614`); pause and withdrawal without changing job status are intended CON-029 (`intake/service.rs:1174-1230`; `docs/spec/consent.md:33`). No direct sole-cancel job closure identified. TR-13 is a pause mismatch, not a closure.

### Pass 2 — quiet hours and retry

QH-001/002/003/004/006/007/008 (`docs/spec/quiet-hours.md:5-12`) clarify that only non-urgent messages require both windows; unknown codes never text; named exceptions are permitted; closed-job held texts are dropped except close announcements. `rules.rs:209-309` correctly intersects all listed zones with Phoenix, uses exclusive 20:00, searches next opening, and routes pure retry through decide. `send_window.rs:45-61` refuses unknown/invalid numbers. Normal production outbox path `run_send_due → send_one/send_business → in_window → send_on_line → send_checked → send_at` (`outbox_sender.rs:257-393`, `mode.rs:229-250`, `optout.rs:545-570`, `service.rs:285-324`) enforces windows for ordinary sends and reselected retries. Business path first checks Phoenix (`outbox_sender.rs:341-343`; `business_notices.rs:178-192`), then the full table. TR-10 identifies stale exemption and TR-11 bypassable public API. Quiet-hour hold sets not_before (`models.rs:415-429`); due filters it, but claim does not (`models.rs:235-255,381-391`). A pause, cancellation, invalid number, unknown delivery or exhausted retry is not a quiet-hour hold; do not count intended expiry as defect.

#### Independently computed UTC windows

UTC day fragments are half-open [start,end); 24:00 is next UTC midnight. Each row uses all zones listed in the package (`app/messaging/area_codes.json:2-26`), not an external NPA source. Boundary vectors at 07:59, 08:00, 19:59, 20:00 in each relevant local zone are in CSV. January/July and 2026 US DST transition dates included. Guam/Saipan windows may start on a different local date than Arizona; UTC fragments are intentional.

| Area code | Package zones | UTC date | Allowed UTC times |
|---|---|---|---|
| 212 | America/New_York | 2026-01-15 | 00:00–01:00, 15:00–24:00 |
| 212 | America/New_York | 2026-07-15 | 15:00–24:00 |
| 212 | America/New_York | 2026-03-08 | 00:00–01:00, 15:00–24:00 |
| 212 | America/New_York | 2026-11-01 | 15:00–24:00 |
| 312 | America/Chicago | 2026-01-15 | 00:00–02:00, 15:00–24:00 |
| 312 | America/Chicago | 2026-07-15 | 00:00–01:00, 15:00–24:00 |
| 312 | America/Chicago | 2026-03-08 | 00:00–02:00, 15:00–24:00 |
| 312 | America/Chicago | 2026-11-01 | 00:00–01:00, 15:00–24:00 |
| 303 | America/Denver | 2026-01-15 | 00:00–03:00, 15:00–24:00 |
| 303 | America/Denver | 2026-07-15 | 00:00–02:00, 15:00–24:00 |
| 303 | America/Denver | 2026-03-08 | 00:00–03:00, 15:00–24:00 |
| 303 | America/Denver | 2026-11-01 | 00:00–02:00, 15:00–24:00 |
| 602 | America/Phoenix | 2026-01-15 | 00:00–03:00, 15:00–24:00 |
| 602 | America/Phoenix | 2026-07-15 | 00:00–03:00, 15:00–24:00 |
| 602 | America/Phoenix | 2026-03-08 | 00:00–03:00, 15:00–24:00 |
| 602 | America/Phoenix | 2026-11-01 | 00:00–03:00, 15:00–24:00 |
| 928 | America/Denver, America/Phoenix | 2026-01-15 | 00:00–03:00, 15:00–24:00 |
| 928 | America/Denver, America/Phoenix | 2026-07-15 | 00:00–02:00, 15:00–24:00 |
| 928 | America/Denver, America/Phoenix | 2026-03-08 | 00:00–03:00, 15:00–24:00 |
| 928 | America/Denver, America/Phoenix | 2026-11-01 | 00:00–02:00, 15:00–24:00 |
| 213 | America/Los_Angeles | 2026-01-15 | 00:00–03:00, 16:00–24:00 |
| 213 | America/Los_Angeles | 2026-07-15 | 00:00–03:00, 15:00–24:00 |
| 213 | America/Los_Angeles | 2026-03-08 | 00:00–03:00, 15:00–24:00 |
| 213 | America/Los_Angeles | 2026-11-01 | 00:00–03:00, 16:00–24:00 |
| 907 | America/Anchorage, America/Adak | 2026-01-15 | 00:00–03:00, 18:00–24:00 |
| 907 | America/Anchorage, America/Adak | 2026-07-15 | 00:00–03:00, 17:00–24:00 |
| 907 | America/Anchorage, America/Adak | 2026-03-08 | 00:00–03:00, 17:00–24:00 |
| 907 | America/Anchorage, America/Adak | 2026-11-01 | 00:00–03:00, 18:00–24:00 |
| 808 | Pacific/Honolulu | 2026-01-15 | 00:00–03:00, 18:00–24:00 |
| 808 | Pacific/Honolulu | 2026-07-15 | 00:00–03:00, 18:00–24:00 |
| 808 | Pacific/Honolulu | 2026-03-08 | 00:00–03:00, 18:00–24:00 |
| 808 | Pacific/Honolulu | 2026-11-01 | 00:00–03:00, 18:00–24:00 |
| 787 | America/Puerto_Rico | 2026-01-15 | 15:00–24:00 |
| 787 | America/Puerto_Rico | 2026-07-15 | 15:00–24:00 |
| 787 | America/Puerto_Rico | 2026-03-08 | 15:00–24:00 |
| 787 | America/Puerto_Rico | 2026-11-01 | 15:00–24:00 |
| 340 | America/St_Thomas | 2026-01-15 | 15:00–24:00 |
| 340 | America/St_Thomas | 2026-07-15 | 15:00–24:00 |
| 340 | America/St_Thomas | 2026-03-08 | 15:00–24:00 |
| 340 | America/St_Thomas | 2026-11-01 | 15:00–24:00 |
| 671 | Pacific/Guam | 2026-01-15 | 00:00–03:00, 22:00–24:00 |
| 671 | Pacific/Guam | 2026-07-15 | 00:00–03:00, 22:00–24:00 |
| 671 | Pacific/Guam | 2026-03-08 | 00:00–03:00, 22:00–24:00 |
| 671 | Pacific/Guam | 2026-11-01 | 00:00–03:00, 22:00–24:00 |
| 670 | Pacific/Saipan | 2026-01-15 | 00:00–03:00, 22:00–24:00 |
| 670 | Pacific/Saipan | 2026-07-15 | 00:00–03:00, 22:00–24:00 |
| 670 | Pacific/Saipan | 2026-03-08 | 00:00–03:00, 22:00–24:00 |
| 670 | Pacific/Saipan | 2026-11-01 | 00:00–03:00, 22:00–24:00 |
| 684 | Pacific/Pago_Pago | 2026-01-15 | 00:00–03:00, 19:00–24:00 |
| 684 | Pacific/Pago_Pago | 2026-07-15 | 00:00–03:00, 19:00–24:00 |
| 684 | Pacific/Pago_Pago | 2026-03-08 | 00:00–03:00, 19:00–24:00 |
| 684 | Pacific/Pago_Pago | 2026-11-01 | 00:00–03:00, 19:00–24:00 |
| 709 | America/St_Johns, America/Goose_Bay | 2026-01-15 | 15:00–23:30 |
| 709 | America/St_Johns, America/Goose_Bay | 2026-07-15 | 15:00–22:30 |
| 709 | America/St_Johns, America/Goose_Bay | 2026-03-08 | 15:00–22:30 |
| 709 | America/St_Johns, America/Goose_Bay | 2026-11-01 | 15:00–23:30 |
| 867 | America/Edmonton, America/Iqaluit, America/Rankin_Inlet, America/Whitehorse | 2026-01-15 | 00:00–01:00, 15:00–24:00 |
| 867 | America/Edmonton, America/Iqaluit, America/Rankin_Inlet, America/Whitehorse | 2026-07-15 | 15:00–24:00 |
| 867 | America/Edmonton, America/Iqaluit, America/Rankin_Inlet, America/Whitehorse | 2026-03-08 | 00:00–01:00, 15:00–24:00 |
| 867 | America/Edmonton, America/Iqaluit, America/Rankin_Inlet, America/Whitehorse | 2026-11-01 | 15:00–24:00 |

Unknown 000, malformed +1928555 and non-NANP +525555550100 are NotTextable (`rules.rs:109-118`, `send_window.rs:54-60`). 907 uses Anchorage AND Adak; 928 uses Denver AND Phoenix; 867 spans four Canadian zones. No assertion of completeness of the package area-code inventory against live numbering authorities.

### Pass 3 — consent, Spanish, integration and coverage

CON-001 allows 911 first (consent immediately after), business-intent signup and HELP/INFO/AYUDA replies; STOP/START provider replies have their own rule (`docs/spec/consent.md:5,12-19`). Ordinary plan queues consent (`intake/rules.rs:93-124`); existing web request first carrier reply gets consent (`intake/replies.rs:274-291`, `intake/service.rs:344-370`). The sender has no acceptance dependency or stable within-transaction order (TR-06/07/08). The transitional web-chat guard admits web_chat-only rows contrary to final CON-021; existing test documents it, so distinguish planned unfinished work from an unknown regression (TR-09). Twilio Verify code path is an explicit exception to campaign outbox and web first consent (`docs/spec/messaging.md:42`, `docs/spec/consent.md:29`); web chat checks suppression before requesting Verify (`intake/web_chat.rs:622-648`). Verify calls in `app/picks/src/service.rs:1174-1220`, `app/portals/src/confirm_pay.rs:520-547`, `app/server/src/chat_codes.rs:72-77`, and provider-native replies do not traverse campaign quiet-hours gate. Pick codes are expressly exempt; remaining requested identity/sign-in codes need policy clarification, not automatic classification as a campaign violation. Other Verify upstream suppression checks not fully traced.

Both registry files have 117 unique IDs, identical key sets; registry checks language counterparts and audience (`templates.rs:147-175,200-217`). Spanish is intentionally off at launch, with stay-on exceptions (`docs/spec/messaging.md:43-45`; `templates.rs:249-280`). Stored language plus switch correctly used in `intake/job_language.rs:26-34`; server passes this to production who’s-calling and unreachable handlers (`server/lib.rs:1876-1890,2266-2296`), so English-only convenience helpers are not proof of a live defect. Read failures fall back to English (`calls/whos_calling.rs:65-77`), conditional risk: test a failed language lookup after switch on; prefer retry rather than silent fallback if Spanish known. TR-14 is a single-word classification policy question; TR-15 is an existing Spanish request after switch turned off.

Existing pure tests: `messaging/src/tests/optout_words.rs:41-72,84-149,191-269,273-285`; `messaging/src/tests/quiet_hours.rs:263-277,336-353`; `messaging/src/tests/prop_quiet_hours_props.rs:27-52`; registry switch checks `messaging/src/tests/template_registry.rs:66-98`. Integration tests `tests/integration/tests/outbox_sender.rs:496-581` cover retry and direct reply timing but need batch-clock boundary and consent failure order; `tests/integration/tests/consent_per_request.rs:223,249,314,386,408` cover first reply cases but should assert actual carrier send order and holds, not only queued IDs. `tests/integration/tests/inbound_first_contact.rs:242` covers business STOP account event, add provider-absent confirmation delivery and business HELP destination. `tests/integration/tests/guarded_direct_callers.rs:241-254` currently encodes transitional chat exemption.

## 3. Cannot tell from package / launch gates

- Real Twilio Advanced Opt-Out behavior on both sender services, multilingual configuration, exact confirmation text and delivery time, multipart SMS assembly and actual carrier delivery ordering. Stand-in is not proof of production configuration.
- Whether every deployed area code and TZ version is current; Python local zoneinfo is not Rust Jiff runtime verification.
- Whether T801 or other pending launch work removes transitional chat exception on the deployment commit; review is this snapshot only.
- Whether identity/sign-in Verify messages to listed numbers are blocked by every upstream path or provider and whether policy specifically permits them; inspect all entry points before launch.
- Actual production traffic, clock latency, worker concurrency and SMS acceptance/receipt evidence.
- No legal compliance certification: package specs only; no outside sources consulted. No guarantee that all defects were found.

## 4. Retest order

P0 before launch: TR-01/02/03/05/06/07/08/09/10/11; then TR-13/16 and Spanish switch TR-15. Test TR-04/14 as compatibility and product-policy questions; TR-12 via fault injection. Use synthetic phone numbers, distinct UUIDs, fixed clocks and fake carrier, no real sends. Inspect carrier call log and suppression rows, not only outbox insertion. Run CSV controls through the real Rust functions; compare all boundary predictions. Require consent accepted before dependent claims, preserve suppression across both sender lines, and re-run integration suite after fixes.

CSV contains 548 rows (findings plus positive/negative controls and time-zone reference cases). All predictions are static or independently computed, not executed against the actual Rust code.
