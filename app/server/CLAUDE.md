# laftly-server: the composition root and both binaries

## Purpose
Builds the two processes from one crate: `server` (the `web` process, Axum) and `worker` (the task runner). It joins the other crates, which may not call each other freely, so rules live in them and wiring lives here.

## Never break
Each line names the test that guards it. For more on one, search its tag, such as `(never 1)`, in `NOTES.md`.

- Only `release_sink` makes the proof that releases a homeowner's contact, and only for a pick `payments` cleared (PICK-022, PRIV-005; never 1): `tests/release_recovery.rs`.
- `rules_bridge` answers only through each crate's public `api`, and reads nothing but standard input and the compiled-in files (never 2): `tests/rules_bridge_contract.rs`.
- The voice route answers nothing before `verify_webhook` passed (SEC-016; never 3): `tests/inbound_voice.rs`.
- The dialed-status route (`call_status`) writes nothing before `verify_webhook` passed, and stores or logs no phone (SEC-016, SEC-017, PRIV-016; never 26): `tests/call_status.rs`.
- No module sees a Twilio delivery before `verify_webhook` passed over `LAFTLY_PUBLIC_BASE_URL` plus path and query (SEC-016, SEC-039; never 4): `tests/integration/tests/inbound_text_route.rs`.
- Every request hands over one request-log line with its request ID, route template, status and time, never the path (OPS-011, PRIV-029; never 5): `tests/integration/tests/offdb_stream.rs`.
- On the four webhook routers a 403 means a source or signature refusal and nothing else (SEC-016, SEC-048; never 7): `tests/security/tests/security_event_cap.rs`.
- `install_crypto_provider()` runs first in both binaries, so the database and web clients share one TLS provider (never 8).
- Both binaries exit 0 on SIGTERM; the web server first finishes the requests in flight.
- Errors at start never echo a setting's value, and a bad setting stops the process before it serves or claims anything (SEC-002; never 10).
- Routes are merged before the layers in `build_router`, so every route gets the request ID and the route-template log span (PRIV-016, PRIV-028; never 48).
- `/static/` is mounted only as a nested service, never as a one-line route or a `*_PATH` or `*_ROUTE` constant (SEC-012; never 11): `tests/static_files_route.rs`.
- The layers, innermost first, are `catch_panic`, `limit_request`, the request log, `TraceLayer`, the two request-ID layers, and `security_headers` last (SEC-012; never 12): `tests/request_timeout.rs`.
- A future `src/status.rs` in this crate must start with the same `#![deny(...)]` line as the other crates' `status.rs` files, so no status can be forgotten in a `match` (SEC-031; never 47).
- A task kind the app queues is registered in `worker_registry`, or listed in `tests/task_kinds_deferred.json` (OPS-004, JOB-006; never 14): `tests/integration/tests/task_registry.rs`.
- The worker gives back its task leases after the drain on every signal, so a deploy never strands a task (never 22).
- Every `business_portal` route reads `business_principal` first (SEC-004, SEC-019, SEC-034, SEC-048; never 17): `tests/business_portal_route.rs`.
- The sign-up form's `POST` counts its limit first, then refuses a cross-site or wrong-CSRF post (SEC-019, SEC-042, SEC-048; never 18): `tests/business_signup_route.rs`.
- Each sign-up identity step acts only for the sign-up its verified `__Host-laftly-signup` cookie names, while the business is `Pending` or `NeedsReview` (SEC-019, SEC-048; never 19): `tests/business_signup_route.rs`.
- Sign-up email codes go only to the sign-up mailbox, each send counted first per IP and per business (SEC-014, BIZ-040; never 20): `tests/business_signup_route.rs`.
- An action link's `GET` keeps nothing: its `use_action_link` rolls back (SEC-025, SEC-026; never 21): `tests/action_links_route.rs`.
- The opt-out verdict is taken on the raw text before contact details are removed, and only the verdict goes on, never the words (CON-010, CON-035; never 46): `tests/integration/tests/text_rules_review.rs`.
- `/healthz` shows no secret or setting (`src/healthz.rs`; OPS-007).
- A new route adds its row to the table in `docs/architecture.md` section 13 in the same change. `tests/route_wiring.rs` checks only the listed rows, so a route without one is not caught (TD-SEC-41; never 23).
- The portal home's "Your numbers" come only from `quote_numbers`, `pick_numbers`, `finished_counts` and the statement (BIZ-025, FEE-014; never 24): `tests/integration/tests/business_numbers.rs`.
- Every homeowner portal route is `no-store`, and a `POST` passes the cross-site check, then CSRF, then the session (SEC-008, SEC-034, SEC-042, SEC-046, CON-035; never 25): `tests/homeowner_portal_route.rs`.
- Only `business_text_phone` reads a phone for `BusinessPurpose::BusinessText` (BIZ-037, SEC-047; never 29): the tests in `src/business_text_phone.rs`.
- `server rotate-keys` stops each batch loop at its cap, and refuses before any batch while a photo would be stranded (PRIV-024, PRIV-016; never 30): `tests/rotate_keys_command.rs`.
- `/b/phones` acts only for the owner after a fresh step-up, and only on the `number_set_at` shown (BIZ-033, SEC-038, SEC-019; never 31): `tests/phone_approval_route.rs`.
- `/owner/problem-complaint` counts only for the owner's session, after the cross-site and CSRF checks, and at most once per job (JOB-016, SEC-006; never 42): `tests/owner_problem_route.rs`.
- A queued business email whose template `email_due::purpose_of` maps goes only to a mailbox that fits that purpose now (BIZ-037, BIZ-043; never 44): `tests/integration/tests/left_business_notice_gates.rs`.
- A voice turn's pooled connection goes back to the pool only through `TurnConn::finish`; dropped otherwise, it is closed (SEC-017, CALL-002; never 43): `tests/integration/tests/call_turn_binding.rs::td_call_14_unfinished_turn_connection_is_closed`.
- A homeowner's data download carries only their own conversation address (PRIV-031; never 39 in `app/portals/NOTES.md`): `tests/integration/tests/conversation_email_download.rs`.
- Only `/request/photos` reads a multipart body; every other chat `POST` keeps `FORM_LIMIT` and its URL-encoded token (SEC-042; never 40): `tests/integration/tests/web_chat_photos.rs`.
- One AI client per web process, built at start-up; an inbound text's AI turn runs only after its commit (AI-029; never 45): `tests/integration/tests/ai_wiring.rs`.
- The chat page's AI reading is awaited with no connection or transaction held (AI-029, AI-021; never 41): `tests/integration/tests/ai_wiring_chat.rs`.

## Detail
Everything else about this crate (what it owns, the code behind each requirement ID, change recipes, decisions and history) is in `app/server/NOTES.md`, one entry per line, each starting with its requirement IDs. Search it by requirement ID, file or word (`grep -n 'FEE-039' app/server/NOTES.md`); it is too long to read whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).
