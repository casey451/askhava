# `laftly-core` file map

One line per source file: the first sentence of its header. If a file is missing here, the crate itself is the truth.

- `src/api.rs`: The public face of `laftly-core`: everything other crates may call.
- `src/brand.rs`: The brand name, phone, email and web address as data, so no other code spells them out.
- `src/clock.rs`: The clock, Arizona time, the business day and the texting hours.
- `src/db.rs`: Connects to the database, runs the migrations and reads the result of a guarded update.
- `src/db_metrics.rs`: Counts database statements and measures waits for a connection, in numbers only.
- `src/homeowner_terms.rs`: The published homeowner Terms, compiled in once with their version and fingerprint.
- `src/ids.rs`: Makes IDs and link tokens that can't be guessed but can be made again.
- `src/lib.rs`: What every other crate needs and none of them owns (`laftly-core`, layer 0).
- `src/logging.rs`: Logging that can't show personal data.
- `src/money.rs`: Writes an amount of money as text, and reads one that a person typed.
- `src/queue_health.rs`: Says whether the background worker is doing its work, for the `/healthz` page.
- `src/rate_limit.rs`: Counts requests against a limit, and works out which address a request came from.
- `src/settings.rs`: Reads and checks every setting once, when a program starts.
- `src/settings/keys.rs`: The name of every `LAFTLY_*` setting, and the defaults of most optional ones.
- `src/settings/parse.rs`: Reads and checks each setting's value; an error names the setting and never shows the value.
- `src/spoken_numbers.rs`: The number words a phone number can be spelled in, English and Spanish, for every text screen.
- `src/task_queries.rs`: Questions other modules ask the task queue before they decide something. Read only.
- `src/tasks.rs`: The task queue in the database: every timer and event the worker runs.
- `src/test_control.rs`: Lets browser tests move the clock and read the messages that were delivered.
- `src/text_fold.rs`: One normalization for every text screen, so a screen reads what a reader sees.
- `src/web_host.rs`: Reads the host of a web address exactly as the HTTP client will.
- `src/webhooks.rs`: Makes sure a vendor's repeated webhook changes nothing the second time.
- `build.rs`: Rebuilds `laftly-core` when a file in `migrations/` changes, so `MIGRATOR` embeds it.
- `src/tests/`: unit tests (9 files).
- `data/`: 1 file.
