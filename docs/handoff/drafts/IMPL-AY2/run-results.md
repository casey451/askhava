# IMPL-AY2 (T901 round 2) run results (overseer, December 5, 2026, about 22:00Z)

Base: main 886cb9c + `IMPL-AU4/T545-au5.patch.txt` + `IMPL-AX/T535.patch.txt`; `T901.patch.txt` applies cleanly on top. PostgreSQL 16, every migration (`0223` adds `age_stopped`), live SQLx, `--no-fail-fast`, sources touched first. **Not green; wired as a draft (D-6683).**

Green (round 1 broke the first four): `web_chat_photos` 68/68, `home_request_box` 9/9, `web_chat` 16/16, `web_chat_route` 4/4, `consent_per_request` 11/11, `consent_records` 9/9, `web_last_question` 23/23, `web_update_choice` 34/34.

Red, T901's (all on the under-13 stop after the code):
- `web_age_bar` 46/49: `td_int_64_under_13_web_deletes_other_sessions` and `td_int_64_emergency_first_after_code` (marker `RowNotFound`, line 277); `td_int_64_sms_under_13_deletes_web_sessions` (2 web sessions remain, line 448).
- `web_card_address_list` `raw_under_13_forgets_session` 10/11, `web_chat_order_steps` `page_under_13_stop_forgets_the_session_in_the_turn` 14/15, `web_chat_stops` TD-CON-36 6/7: marker count 0, want 1.
- `web_dispatch_zip` `a_forged_age_line_opens_no_request` 16/17 (line 601: the k=12 row now kept; 17/17 on the base). The assertion changes by D-6683.

Causes:
- Marker reds: the draft's new `DELETE ... WHERE contact_id` in `age_purge::purge_sender` runs inside the stop, before the callers' `forget_session` (`web_dispatch.rs` about lines 1089 and 1136; `replies.rs` about line 508), so the current row is gone before it can be detached and marked. Detach and mark first, then purge, in the same transaction.
- SMS red: the fixture's two sessions are verified on the web only, so the carrier text has no SMS consent yet; `service::handle` routes it to `first_text_in` and the age stop (`conversation::finish_stop`) is never reached (checked with a debug print). Establish SMS consent first through the production carrier path, then send "I'm 11".

On the base too, not T901's: `web_chat_after_code` 1/4 (`NoConsent` at line 269 in `ask`, three tests).
