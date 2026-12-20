# askhava-site: the public website

## Purpose
The layer-8 crate for the public website (`docs/architecture.md` section 3). It holds the shared page layout `templates/base.html` that every site and portal page extends (T051, D-491, D-492), the site layout `templates/site_layout.html` with the WEB-007 banner, and the compiled-in stylesheet served at `/static/site/<name>` in the daylight-and-evergreen look of `docs/design/DESIGN_SPEC.md` (T101, D-3331).

## Never break
- Every portal page extends `base.html` through `app/portals/askama.toml`; renaming a block breaks every page: `cargo test -p askhava-portals`.
- `base.html`'s `banner` block stays empty and only `site_layout.html` fills it, so no portal struct needs a `banner_shown` field; the banner is hidden by default: `cargo test -p askhava-site` (`td_web_01_banner_hidden_by_default_and_shown_when_on`).
- The site's files are served by one `nest_service("/static/site", ...)` with no `.route(` and no `/`-prefixed `*_PATH`/`*_ROUTE` constant (D-3106): `app/server/tests/route_wiring.rs`.
- No third-party load in any template or static file: `tests/security/tests/no_third_party.rs`.
- WEB-012, D-3144, D-4252: the old paths `/categories` and `/events` answer 200 with the home page; the one catch-all is the router's fallback `not_found`, so any other unknown path stays a 404 (the styled page, `no-store`, banner read at most once a minute) and never shadows a route: `tests/e2e/site_pages.spec.ts`, `tests/e2e/not_found.spec.ts`, `app/server/tests/route_wiring.rs`.
- WEB-028, D-466: the home page's numbers come only from `intake::api::home_numbers` and show nothing below `ASKHAVA_HOME_NUMBERS_MIN_JOBS`; no number is typed: `tests/integration/tests/home_numbers.rs`.
- SEC-014, SEC-040, D-4292: the web chat's new-request limit is keyed only on the `ChatClientIp` extension `server`'s chat layer sets from the edge's client-IP header, never on `ConnectInfo` (behind the edge every peer is the edge): `app/server/tests/web_chat_client_ip.rs` (TD-SEC-74).
- CON-025, CON-005, D-5848, D-5767: the verified web chat answers on the page and queues no homeowner text (no text-sent notice): `app/server/tests/web_chat_after_code.rs` and `tests/e2e/web_chat.spec.ts`.
- INT-044, SEC-042, D-6651, D-6693: `/request/photos` is mounted inside the chat guard; malformed multipart forms get 400, cross-site and parsed wrong-token forms get 403 before storage. Tests: `tests/integration/tests/web_chat_photos.rs`, `app/server/tests/door_matrix.rs`.
- AI-029, D-7308: `ChatKeys::rendered_turn` takes the pool, not a connection, and `try_rendered` holds none while it runs, so the AI reading inside it never waits holding one: `tests/integration/tests/ai_wiring_chat.rs`.

## Detail
`app/site/NOTES.md`: one entry per line, `- [REQUIREMENT-IDS] (section) text`; grep it by ID, file or word (`grep -n 'FEE-039' app/site/NOTES.md`), never read it whole; append yours, one line each (`docs/code-docs.md` section 2).
