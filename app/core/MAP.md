# `laftly-core` file map

Generated on 2026-12-15 from each file's first `//!` sentence at `main` 77b0d43. Files added since may be missing: `ls src/` is the truth.

- `src/api.rs`: The public face of `laftly-core`: everything other crates may call.
- `src/brand.rs`: The brand as data.
- `src/clock.rs`: The injectable clock, Arizona time and the business clock.
- `src/db.rs`: The database: the pool, the embedded migrations and the guarded-update outcome.
- `src/db_metrics.rs`: Database measurements, numbers only: statements run and pool-acquire waits.
- `src/homeowner_terms.rs`: The published homeowner Terms, compiled in once: a page or text pick accepts them, stored with their version and SHA256.
- `src/ids.rs`: Derived IDs and link tokens.
- `src/lib.rs`: The shared kernel.
- `src/logging.rs`: Logging that cannot show personal data.
- `src/money.rs`: Parse typed dollar amounts for quote prices and job limits.
- `src/queue_health.rs`: The worker's health as the task queue shows it, for `/healthz`.
- `src/rate_limit.rs`: Rate-limit counters and the client IP they are keyed on.
- `src/settings.rs`: Validated settings, parsed once at startup from `LAFTLY_*` pairs.
- `src/settings/keys.rs`: The name of every `LAFTLY_*` setting, and the defaults of most optional ones.
- `src/settings/parse.rs`: Reads and checks each value; an error names the key and never echoes the value.
- `src/task_queries.rs`: Checks unfinished tasks by key prefix and verifies an exact key for a task ID.
- `src/tasks.rs`: The database task queue: every timer and event a worker runs.
- `src/test_control.rs`: The test-control router: clock advance and delivered-message reads, for e2e runs only.
- `src/text_fold.rs`: One normalization for every text screen, so a screen reads what a reader sees.
- `src/webhooks.rs`: The one webhook dedupe helper every module uses.
- `src/tests/`: in-crate tests (9 files).
- `data/`: 1 file.
