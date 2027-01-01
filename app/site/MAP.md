# `laftly-site` file map

One line per source file: the first sentence of the file's own header. Regenerate a line when a file's first sentence changes.

- `src/api.rs`: Everything other crates may use from `laftly-site`: its routers and their settings.
- `src/assets.rs`: The site's static files, compiled into the program: stylesheet, fonts, photos and marks.
- `src/chat.rs`: The request page at `/request`: the web chat a homeowner starts with.
- `src/chat/caller_notice.rs`: Tests that the current caller notice stays out of chat history.
- `src/chat/field_limits.rs`: Limits on the size and number of messages the request page accepts.
- `src/chat/photos.rs`: Handles photo submissions from the request page.
- `src/chat/replay_boundary.rs`: Verifies the replay length limit before truncation.
- `src/tests/chat.rs`: The route checks. Fake data only.
- `src/chat/turns.rs`: Processes chat turns, verifies codes and renders the next page.
- `src/home_numbers.rs`: Keeps the home page's numbers for a while, so a busy page doesn't read them each time.
- `src/legal_pages.rs`: The terms, privacy and texting-terms pages, and the two "your data" pages.
- `src/lib.rs`: The public website: its pages, its static files and the web chat at `/request`.
- `src/not_found.rs`: The page for an address that doesn't exist.
- `src/pages.rs`: The public pages: home, how it works, services, coverage, help and the business pages.
- `src/pages/routes.rs`: Wires public pages and serves the market and business routes.
- `src/pages/tests.rs`: Tests the pages module.
- `src/routes.rs`: Serves the site's static files, and reads the outage banner every page shows.
- `src/tests/`: tests inside the crate (5 files).
- `static/`: the stylesheet, fonts, photos and marks (13 files).
- `templates/`: the pages' HTML (19 files).
