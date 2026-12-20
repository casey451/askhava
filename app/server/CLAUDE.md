# askhava-server: the composition root and both binaries

## Purpose
Builds the two processes from one crate: `server` (the `web` process, Axum) and `worker` (the task runner).

## Never break
- PICK-022, PRIV-005, D-1739: only `release_sink` mints a release proof: `tests/release_recovery.rs`. More: `(never 1)` in NOTES.md.
- `rules_bridge` answers only through each...: `tests/rules_bridge_contract.rs`. More: `(never 2)` in NOTES.md.
- SEC-016: the voice route answers nothing before...: `tests/inbound_voice.rs`. More: `(never 3)` in NOTES.md.
- SEC-016, SEC-017, PRIV-016: the dialed-status route (`call_status`...: `tests/call_status.rs`. More: `(never 26)` in NOTES.md.
- SEC-016, SEC-039: no module sees a Twilio delivery before...: `tests/integration/tests/inbound_text_route.rs`. More: `(never 4)` in NOTES.md.
- OPS-011, PRIV-029: every request hands one request-log line...: `tests/integration/tests/offdb_stream.rs`. More: `(never 5)` in NOTES.md.
- SEC-016, SEC-048, D-3471, D-3473: on the four webhook routers a 403 means a...: `tests/security/tests/security_event_cap.rs`. More: `(never 7)` in NOTES.md.
- `install_crypto_provider()` runs first in both binaries (D-481, D-488). More: `(never 8)` in NOTES.md.
- Both binaries exit 0 on SIGTERM; the web server drains in-flight requests first (D-491).
- Errors at start never echo a setting's value. More: `(never 10)` in NOTES.md.
- Routes are merged before the layers in.... More: `(never 48)` in NOTES.md.
- SEC-012, D-2633: `/static/` is mounted only as a nested...: `tests/static_files_route.rs`. More: `(never 11)` in NOTES.md.
- D-1870, D-2208, SEC-012: the layers, innermost first, are...: `tests/request_timeout.rs`. More: `(never 12)` in NOTES.md.
- Any future `src/status.rs` must start with...: `src/status.rs`. More: `(never 47)` in NOTES.md.
- OPS-004, JOB-006, D-2285: a task kind the app queues is registered in...: `tests/integration/tests/task_registry.rs`. More: `(never 14)` in NOTES.md.
- The worker gives back its leases after the.... More: `(never 22)` in NOTES.md.
- SEC-004, SEC-019, SEC-034, SEC-048, T300: every `business_portal` route reads...: `tests/business_portal_route.rs`. More: `(never 17)` in NOTES.md.
- SEC-019, SEC-042, SEC-048, D-3641: the sign-up form `POST` admits its limit...: `tests/business_signup_route.rs`. More: `(never 18)` in NOTES.md.
- SEC-019, SEC-048, D-3641, D-3779: each sign-up identity step acts only for...: `tests/business_signup_route.rs`. More: `(never 19)` in NOTES.md.
- SEC-014, BIZ-040, D-3806: sign-up email codes go only to the sign-up...: `tests/business_signup_route.rs`. More: `(never 20)` in NOTES.md.
- SEC-026, SEC-025, D-3669, D-3675: an action link's `GET` keeps nothing (its...: `tests/action_links_route.rs`. More: `(never 21)` in NOTES.md.
- CON-010, CON-035, D-6216: the opt-out verdict is taken on the raw...: `tests/integration/tests/text_rules_review.rs`. More: `(never 46)` in NOTES.md.
- OPS-007: `/healthz` shows no secret or setting (`health.rs`).
- TD-SEC-41, D-1868, D-2269: `tests/route_wiring.rs` checks only the...: `tests/route_wiring.rs`. More: `(never 23)` in NOTES.md.
- BIZ-025, FEE-014, D-3790 to D-3792: the portal home's "Your numbers" come only...: `tests/integration/tests/business_numbers.rs`. More: `(never 24)` in NOTES.md.
- SEC-008, SEC-034, SEC-042, SEC-046, CON-035, D-4010: every homeowner portal route...: `tests/homeowner_portal_route.rs`. More: `(never 25)` in NOTES.md.
- BIZ-037, SEC-047, D-4913: only `business_text_phone` reads a phone...: `src/business_text_phone.rs`. More: `(never 29)` in NOTES.md.
- PRIV-024, PRIV-016, D-5412: `server rotate-keys` stops each batch loop...: `tests/rotate_keys_command.rs`. More: `(never 30)` in NOTES.md.
- BIZ-033, SEC-038, SEC-019, D-3081, D-3889: `/b/phones` acts only for the owner after a...: `tests/phone_approval_route.rs`. More: `(never 31)` in NOTES.md.
- JOB-016, SEC-006, D-4423: `/owner/problem-complaint` counts only for...: `tests/owner_problem_route.rs`. More: `(never 42)` in NOTES.md.
- BIZ-037, BIZ-043, D-6345: a queued business email whose template...: `tests/integration/tests/left_business_notice_gates.rs`. More: `(never 44)` in NOTES.md.
- SEC-017, CALL-002, D-6377: a voice turn's pooled connection goes back...: `tests/integration/tests/call_turn_binding.rs::td_call_14_unfinished_turn_connection_is_closed`. More: `(never 43)` in NOTES.md.
- PRIV-031: her own download only: `tests/integration/tests/conversation_email_download.rs`. More: `(never 39)` in app/portals/NOTES.md.
- SEC-042, D-5989, D-6532: only `/request/photos`...: `tests/integration/tests/web_chat_photos.rs`. More: `(never 40)` in NOTES.md.
- AI-029, D-2065: one AI client per web process, built at...: `tests/integration/tests/ai_wiring.rs`. More: `(never 45)` in NOTES.md.
- AI-029, AI-021, D-7308: the verified chat page turn awaits its AI...: `tests/integration/tests/ai_wiring_chat.rs`. More: `(never 41)` in NOTES.md.

## Detail
Everything else about this crate (what it owns, the code behind each requirement ID, change recipes, the tests that guard it, decisions and history) is in `app/server/NOTES.md`, one entry per line, each starting with its requirement IDs. Grep it by requirement ID, file or word (`grep -n 'FEE-039' app/server/NOTES.md`); never read it whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).
