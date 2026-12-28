# laftly-portals: portals and the shared web security

## Purpose
The pages a homeowner, a business and the owner see after the public site, and the web security all pages share (`docs/architecture.md` section 3). `MAP.md` lists the files; `server` serves the routes.

## Never break
- FEE-047: After opening an intent on Confirm GET, recheck whether the pick ended and leave its cleanup queued before any cancellation. Never confirm or return a client secret on GET. See `confirm_press_code.rs`.
Each rule names the test that guards it. The numbers in brackets are for searching: `grep -n '(never 25)' app/portals/NOTES.md` prints the full rule.

Every page:
- No cookie without the `__Host-` attributes, and no cookie survives a login: `tests/security/tests/cookies_csrf.rs` (never 1).
- Every response carries the SEC-012 security headers, and HSTS has no `preload`: `tests/security/tests/headers.rs` (never 2).
- A security event carries no phone, name or path: `cookies_csrf.rs` (never 3).
- `refuse_cross_site` is never layered over webhooks, because their callers send no `Origin`.
- BIZ-047: every signed-in business page extends `business_layout.html`, and no other page does: `src/tests/get_help_link.rs` (never 34).

Quotes and picks:
- A quote's number never moves: `tests/integration/tests/quote_page.rs` (never 4).
- The Terms line is the only small print beside the final Pick button: `src/tests/pick_flow.rs`, `tests/e2e/pick_flow.spec.ts` (never 5).
- On the code step each label comes before its hint, and the hint before the input: `tests/a11y/pick_forms.spec.ts`, `pick_flow::code_tests` (never 6).
- The quote page's close button (JOB-019) posts to `CLOSE_ROUTE`, never to the page's own path: `tests/integration/tests/quote_page_close.rs` (never 22).
- SEC-014: every pick code sent or tried passes its rate limit first: `tests/integration/tests/pick_code_limits.rs` (never 24).
- PICK-029: a pick code is offered by a call only when texts can't go and there is no email address: `tests/integration/tests/pick_code_by_email.rs` (never 25).
- JOB-017: the feedback page's share box starts unticked and nothing is offered for it: `feedback::tests`, `tests/e2e/feedback.spec.ts` (never 26).

Confirm and pay:
- The Confirm route charges or waives only the fee stored at the pick (`pick_fee`): `app/server/tests/confirm_route.rs` (never 21).
- A business with no sign-up row, or a server with no launch date, gives no free first win (`decide_at_confirm`): `tests/integration/tests/confirm_waiver.rs` (never 20).
- FEE-015: a first Confirm stores exactly one card authorization: `app/server/tests/confirm_first_authorization.rs` (never 40).
- SEC-055: a Confirm code works only for its own pick and person: `app/server/tests/confirm_code_pick_binding.rs` (never 37).
- SEC-027: a link code is never emailed to a shared inbox and never goes by a call: `tests/integration/tests/link_code_email.rs` (never 35).
- The released job's page never holds the homeowner's phone number: `job_release::tests` (never 12).

Business sign-in and changes:
- A sign-in link works once and for 15 minutes: `tests/security/tests/business_signin.rs` (never 7).
- A release notice's link opens sign-in for its own person only: `tests/integration/tests/notice_signin_link.rs` (never 8).
- A sign-in link goes only to a current member and never past the limit: `tests/integration/tests/signup_mail_paths.rs` (never 29).
- BIZ-051: a business that left signs in nowhere: `tests/integration/tests/left_business_sign_in.rs` (never 38).
- BIZ-049: only the owner of a business with no saved job types sees the link to that step after sign-in: `app/server/tests/business_signup_route.rs` (never 23).
- A sensitive change needs a code from the last 5 minutes: `tests/security/tests/step_up.rs` (never 27). SEC-038: that code counts only in the session that passed it: `app/server/tests/step_up_two_sessions.rs` (never 28).
- An action link opens only its own action, once: `tests/security/tests/action_links.rs` (never 15). `server::action_links` serves them: `app/server/tests/action_links_route.rs` (never 16).
- SEC-004: `confirm_link_session` signs in only the person the link was sent to (never 17), and only a link stored as sent by text starts the shorter `text_started` session (never 18): `app/server/tests/action_links_route.rs`.
- The billing page and its CSV equal the ledger's lines for that business, and there is no PDF: `business_portal::tests` (never 11).
- BIZ-033: a waiting phone shows its last 4 digits only: `app/server/tests/phone_approval_route.rs` (never 30).

Owner and homeowner portals:
- Owner sign-in needs both factors: `tests/security/tests/owner_auth.rs` (never 14).
- SEC-040: owner sign-in holds no database connection while it counts a try: `app/server/tests/owner_auth_pool_one.rs` (never 36).
- AI-008: every change on `/owner/ai` needs a fresh second factor: `app/server/tests/owner_ai_switch_route.rs` (never 32).
- JOB-016: the problem reports show no homeowner contact: `app/server/tests/owner_problem_route.rs` (never 31).
- PRIV-031: a data-request link changes nothing until its button is pressed, then acts once: `tests/integration/tests/data_request_opted_out.rs` (never 33). A download holds only that homeowner's own address: `tests/integration/tests/conversation_email_download.rs` (never 39).

## Detail
Everything else (what the crate owns, the code behind each requirement ID, how to make common changes, history) is in `app/portals/NOTES.md`, one entry per line, each starting with its requirement IDs. Grep it by requirement ID, file or word (`grep -n 'FEE-039' app/portals/NOTES.md`); it is too long to read whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).
