# IMPL-AY (T901, T539) run results (overseer, December 5, 2026, about 21:12Z)

Base: the IMPL-AX stack (main 35b753b + `claude/wip/T878-a1` + `IMPL-AU4/T545-au5.patch.txt` + `IMPL-AX/T535.patch.txt`). Both patches apply cleanly. **Neither is usable as-is; not wired.**

- **T539:** `askhava-site` does not compile. In `app/site/src/chat.rs`, the name `post` is defined twice (E0255, line 534) and a function gets 1 argument where it takes 4 (E0061, line 414), plus a type mismatch. ChatGPT also reports `PLAN GAP: app/server/src/lib.rs`: `build_router` composes the routes in `lib.rs`, which T539 does not own. Check that before T539 claims.
- **T901 alone** (with T539 dropped): live SQLx, every migration (`0223` adds `intake.web_chat_session.age_stopped`):
  - Its own suite `web_age_bar` is 40/49.
  - It breaks the neighbouring suites: `web_card_address_list` 0/11, `web_chat_order_steps` 1/15, `web_chat_photos` 45/68, `home_request_box` 5/9, `web_chat_after_code` 0/4, `web_chat_stops` 1/7. `web_chat_route` 4/4 and `auth_matrix` 6/6 stay green.
  - Common cause: `send_code` returns `Err(Intake(Outbox))` in every fixture that sends a code (`web_card_address_list.rs:112`, "send: Intake(Outbox)"), so the draft's send-path change refuses normal sends.
- ChatGPT's NOTES raise real questions for T901 (Fable if they stand after a fix):
  - (1) the verified stop path runs through `web_dispatch.rs` (`chat_codes.rs::page_turn` calls `web_dispatch_with_secret` and bypasses `chat_turn`), which T901 does not own;
  - (2) whether an under-13 stop from a not-yet-verified phone may purge that phone's other sessions (an attacker could delete another homeowner's data);
  - (3) a Verify send already started cannot be rolled back after a stop.
- Next step: either one more ChatGPT round on T901 with these results (fix `send_code`; keep every neighbouring suite green), or leave T901 to its worker with this file named in its prompt. T539 is small enough for its worker.
