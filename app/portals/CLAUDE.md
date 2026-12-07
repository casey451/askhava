# askhava-portals: portals and the shared web security

## Purpose
The layer-8 crate for the homeowner, business and owner portals (`docs/architecture.md` section 3).

## Never break
- PICK-029: a no-address call only when texts can't go: `tests/integration/tests/pick_code_by_email.rs`. More: `(never 25)` in NOTES.md.
- No cookie without the `__Host-` attributes, and no cookie survives a login: `tests/security/tests/cookies_csrf.rs`. More: `(never 1)` in NOTES.md.
- Every response carries the SEC-012 headers, HSTS has no `preload`: `tests/security/tests/headers.rs`. More: `(never 2)` in NOTES.md.
- Security events carry no phone, name or path: `cookies_csrf.rs`. More: `(never 3)` in NOTES.md.
- Quote numbers never move: `tests/integration/tests/quote_page.rs`. More: `(never 4)` in NOTES.md.
- Only the Terms line beside the final Pick: `src/tests/pick_flow.rs`, `tests/e2e/pick_flow.spec.ts`. More: `(never 5)` in NOTES.md.
- The code step: labels before hints before inputs: `tests/a11y/pick_forms.spec.ts`, `pick_flow::code_tests`. More: `(never 6)` in NOTES.md.
- A sign-in link works once and for 15 minutes: `tests/security/tests/business_signin.rs`. More: `(never 7)` in NOTES.md.
- A notice link opens sign-in for its own person only, Guarded by `tests/integration/tests/notice_signin_link.rs`. More: `(never 8)` in NOTES.md.
- JOB-017: the feedback share box: `feedback::tests`, `tests/e2e/feedback.spec.ts`. More: `(never 26)` in NOTES.md.
- Step-up within 5 minutes: `tests/security/tests/step_up.rs`. More: `(never 27)` in NOTES.md.
- SEC-038: step-up Fresh per session: `app/server/tests/step_up_two_sessions.rs`. More: `(never 28)` in NOTES.md.
- Billing and CSV equal the ledger's business lines with no PDF; Guarded by `business_portal::tests`. More: `(never 11)` in NOTES.md.
- The release page holds no phone: `job_release::tests`. More: `(never 12)` in NOTES.md.
- `refuse_cross_site` is never layered over webhooks (their callers send no `Origin`).
- Owner sign-in needs both factors; Guarded by `tests/security/tests/owner_auth.rs`. More: `(never 14)` in NOTES.md.
- An action link opens only its own action, once: `tests/security/tests/action_links.rs`. More: `(never 15)` in NOTES.md.
- The action links are served by `server::action_links` (T301): `app/server/tests/action_links_route.rs`. More: `(never 16)` in NOTES.md.
- SEC-004: `confirm_link_session` signs in only the emailed person: `app/server/tests/action_links_route.rs`. More: `(never 17)` in NOTES.md.
- SEC-004: `text_started` only under `action-text:`: `app/server/tests/action_links_route.rs`. More: `(never 18)` in NOTES.md.
- Sign-in link limits: `tests/integration/tests/signup_mail_paths.rs`. More: `(never 29)` in NOTES.md.
- `decide_at_confirm` free win rules: `tests/integration/tests/confirm_waiver.rs`. More: `(never 20)` in NOTES.md.
- The Confirm route charges or waives only the stored `pick_fee`: `app/server/tests/confirm_route.rs`. More: `(never 21)` in NOTES.md.
- The quote page's close button (JOB-019) posts to `CLOSE_ROUTE`, never the page's own path: `tests/integration/tests/quote_page_close.rs`. More: `(never 22)` in NOTES.md.
- BIZ-049: capability-step link: `app/server/tests/business_signup_route.rs`. More: `(never 23)` in NOTES.md.
- SEC-014: pick code sends and tries are admitted first: `tests/integration/tests/pick_code_limits.rs`. More: `(never 24)` in NOTES.md.
- BIZ-033: last 4 digits only: `app/server/tests/phone_approval_route.rs`. More: `(never 30)` in NOTES.md.
- JOB-016: no homeowner contact: `app/server/tests/owner_problem_route.rs`. More: `(never 31)` in NOTES.md.
- AI-008: `/owner/ai` needs a fresh factor: `app/server/tests/owner_ai_switch_route.rs`. More: `(never 32)` in NOTES.md.
- PRIV-031: data-request links: `tests/integration/tests/data_request_opted_out.rs`. More: `(never 33)` in NOTES.md.
- BIZ-047: `business_layout.html` pages: `src/tests/get_help_link.rs`. More: `(never 34)` in NOTES.md.
- SEC-027: link codes: `tests/integration/tests/link_code_email.rs`. More: `(never 35)` in NOTES.md.
- SEC-040: owner sign-in holds no connection: `app/server/tests/owner_auth_pool_one.rs`. More: `(never 36)` in NOTES.md.
- SEC-055: Confirm code binding: `app/server/tests/confirm_code_pick_binding.rs`. More: `(never 37)` in NOTES.md.
- BIZ-051: a left business signs in nowhere: `tests/integration/tests/left_business_sign_in.rs`. More: `(never 38)` in NOTES.md.
- PRIV-031: her own download only: `tests/integration/tests/conversation_email_download.rs`. More: `(never 39)` in NOTES.md.
- FEE-015: one authorization row: `app/server/tests/confirm_first_authorization.rs`. More: `(never 40)` in NOTES.md.

## Detail
Everything else about this crate (what it owns, the code behind each requirement ID, change recipes, the tests that guard it, decisions and history) is in `app/portals/NOTES.md`, one entry per line, each starting with its requirement IDs. Grep it by requirement ID, file or word (`grep -n 'FEE-039' app/portals/NOTES.md`); never read it whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).
