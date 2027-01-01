# laftly-site: the public website

## Purpose
The public website (`docs/architecture.md` section 3): its pages, the web chat at `/request` and the static files. It also holds two layouts, `templates/base.html`, which every site and portal page extends, and `templates/site_layout.html`, which adds the outage banner (WEB-007) and the footer. The stylesheet, compiled in and served at `/static/site/<name>`, follows `docs/design/DESIGN_SPEC.md`. `MAP.md` lists the files.

## Never break
- Every portal page extends `base.html` through `app/portals/askama.toml`, so renaming a block breaks every page: `cargo test -p laftly-portals`.
- `base.html`'s `banner` block stays empty and only `site_layout.html` fills it, so no portal page needs a `banner_shown` field. The banner is hidden by default: `cargo test -p laftly-site` (`td_web_01_banner_hidden_by_default_and_shown_when_on`).
- The site's files are served by one `nest_service("/static/site", ...)`, with no `.route(` and no `*_PATH` or `*_ROUTE` constant that starts with `/`, because the route test reads each of those as a page: `app/server/tests/route_wiring.rs`.
- No template or static file loads anything from another host: `tests/security/tests/no_third_party.rs`.
- WEB-012: the old paths `/categories` and `/events` answer 200 with the home page. The one catch-all is the router's fallback `not_found`, so any other unknown path is the styled 404 page (`no-store`, banner read at most once a minute) and never covers a real route: `tests/e2e/site_pages.spec.ts`, `tests/e2e/not_found.spec.ts`, `app/server/tests/route_wiring.rs`.
- WEB-028: the home page's numbers come only from `intake::api::home_numbers` and show nothing below `LAFTLY_HOME_NUMBERS_MIN_JOBS`; no number is typed: `tests/integration/tests/home_numbers.rs`.
- SEC-014, SEC-040: the web chat's new-request limit is keyed only on the `ChatClientIp` that `server` sets from the edge's client-IP header, never on `ConnectInfo`, because behind the edge every caller has the edge's own address: `app/server/tests/web_chat_client_ip.rs` (TD-SEC-74).
- CON-025, CON-005: once the number is proven, the web chat answers on the page and queues no text to the homeowner: `app/server/tests/web_chat_after_code.rs`, `tests/e2e/web_chat.spec.ts`.
- INT-044, SEC-042: `/request/photos` is mounted inside the server's chat guard. A malformed upload form gets 400, and a cross-site post or a wrong token gets 403, before anything is stored: `tests/integration/tests/web_chat_photos.rs`, `app/server/tests/door_matrix.rs`.
- AI-029: `ChatKeys::rendered_turn` takes the pool, not a connection, and `try_rendered` holds none while it runs, so no connection is held while the AI reads: `tests/integration/tests/ai_wiring_chat.rs`.

## Detail
Everything else is in `app/site/NOTES.md`, one entry per line: `- [REQUIREMENT-IDS] (section) text`. Grep it by ID, file or word (`grep -n 'WEB-028' app/site/NOTES.md`); it is too long to read whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).
