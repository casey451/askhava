# Laftly architecture

New here? Look at the [four pictures](architecture/pictures.md) first. They take five minutes. This page is the full design. What works and what is not built yet is on the [status page](status.md).

## 1. Shape at a glance

[Local planning proposal](gap-amendment.md) covers recovery across provider acceptance, eligibility at delivery and account retention. Existing module boundaries remain in force.

One web program, one worker program and one PostgreSQL database do all the work. Both programs are built from the same code: 18 modules, and `server`, which joins them. Every outside service sits behind an adapter, which can be the real service or a fake one (`BUILD_BRIEF.md:146`).

How a request flows:

1. A text, a page or a vendor's webhook reaches the web program. `server` checks the signature or the session and calls the module that owns the page or event.
2. For a homeowner's words, `privacy` takes out the contact details and puts them in the encrypted vault. Other modules and the AI see only the cleaned text.
3. The module changes its own tables in one database transaction. Anything to do later, such as sending a text, is written in that same transaction as an outbox row or a task.
4. The worker takes due tasks from the database, checks that each is still wanted, and does it: sends the text or email, runs the timer, retries the charge check.
5. A module may call only modules in lower layers (section 4). When a lower module must tell a higher one something, it queues a task.

```
 Homeowner (text, web chat,      Business (email, portal  Owner (owner portal,
 quote page, homeowner portal)   links; no calls; text    alert emails, HELP
                                 only if chosen)          notifications, calls)
            \                         |                        /
             +------------ web process (Rust: Axum + Askama) -+
                                      |
          worker process (Rust: scheduler + task runner, same crates)
                                      |
                PostgreSQL 16: one schema per module, contact vault encrypted
                                      |
                         adapters (real | sandbox | stand-in)
   Twilio texts (homeowner number; a business number only if approved, TXT-035)
   Twilio calls | Twilio Verify | Stripe | Claude API (zero retention)
   Resend email | Lob letters | license sources | object storage
   Kept outside the database: Twilio and Stripe records, web request log,
   audit stream, AI structured readings (OPS-011)
```

**Where the rest is.** Sections 1 to 6 and 13 are on this page. The table list and sections 7 to 12 have pages of their own:

| Section | Page | What it says |
|---|---|---|
| 3 | [03-tables.md](architecture/03-tables.md) | Every database table, by module |
| 7 | [07-adapters.md](architecture/07-adapters.md) | Each outside service: what the app asks of it, and its fake |
| 8 | [08-contact-vault.md](architecture/08-contact-vault.md) | How names, phones, emails and addresses are encrypted, and who may read them |
| 9 | [09-environments.md](architecture/09-environments.md) | Build, CI, test and live, and how they are kept apart |
| 10 | [10-off-database-records.md](architecture/10-off-database-records.md) | What is recorded outside the database, and restore and replay |
| 11 | [11-pinned-versions.md](architecture/11-pinned-versions.md) | Every pinned version and approved library |
| 12 | [12-keeping-this-file-true.md](architecture/12-keeping-this-file-true.md) | What a change must update |
| Feature notes, one page per module | `architecture/02-<module>.md` | Dense notes written during the build. Read the module's `CLAUDE.md` first |
| The build robot and CI checks | [harness-runner.md](architecture/harness-runner.md), [harness-checks.md](architecture/harness-checks.md) | How the code was built and checked. Not part of the product |

**How to read it.** `path:LINE` is a citation. Codes such as `PRIV-005` are requirements in `docs/spec/`; `D-481` is an entry in `docs/decisions.md`; `T233` is a build task in `kit/tasks.json`. If this page and a source it cites disagree, the source is right and this page is wrong. A pull request that changes a boundary, a table's owner, a status, a timeout or a pinned version changes this page too (`BUILD_BRIEF.md:489`). The dated change notes that used to stand in sections 2 and 12 are in [the archive](archive/architecture-changes.md).

## 2. Processes and code layout

| Process | Runs | Notes |
|---|---|---|
| `web` | The `server` binary (Axum on Tokio): pages, portals, web chat, webhooks, `/healthz` | Stateless replicas serve Askama pages. Stripe card entry requires JavaScript (`BUILD_BRIEF.md:106`) |
| `worker` | The `worker` binary: the scheduler and the task runner, polling `core.task` with `SELECT … FOR UPDATE SKIP LOCKED` | Timers, outbox sends, retries, nightly jobs (`BUILD_BRIEF.md:108`; JOB-006). Same image, started with a different command |

Both binaries are built from one Cargo workspace into one Docker image (`BUILD_BRIEF.md:119`), pinned by digest (SEC-021).

```
Cargo.toml           the workspace: members "app/*" and the Rust test crates, the exact version of every approved
                     crate, and the lints (unsafe code forbidden; long functions, deep nesting and missing docs denied)
Dockerfile           builds the browser scripts, then both binaries; the final image is Debian slim, runs as user 10001,
                     and adds PostgreSQL 16's client tools for the nightly export; no compiler, Node or source code
.sqlx/               generated query data, so a build needs no database; `Ci` fails when it is stale
rust-toolchain.toml  the pinned Rust release (section 11)
clippy.toml          50 lines per function, 4 levels of nesting. scripts/check_file_size.py limits modules to 800 lines (D-7726). A floored file and its total with production submodules must both meet the threshold (D-7727).
deny.toml            library policy: allowed licenses, crates.io only, known advisories (SEC-021, SEC-045)
app/
  server/            the web layer: joins every module; the only crate that may depend on all of them
    src/router.rs    `build_router()`: every HTTP route
    src/registry.rs  which module's handler runs for each kind of task
    src/main.rs      the `server` binary; `server migrate` is the release step (section 9)
    src/bin/worker.rs        the `worker` binary
    src/bin/rules_bridge.rs  lets the twin ask the real Rust code for five rules
  core/              the shared kernel (section 5), not a business module
  <module>/          one crate per module in section 3, package name `laftly-<module>`
    Cargo.toml       depends only on the lower crates section 4 allows; the compiler refuses anything else
    CLAUDE.md, MAP.md, NOTES.md   the short guide, the list of files, and the fact notes
    src/api.rs       the module's public functions and types; everything else in the crate is private.
                     `api::rules` re-exports the pure decision functions (no I/O, no tables)
    src/models.rs    row types and SQL queries, in the module's own schema only
    src/rules.rs     pure decision logic, the main target of unit and property tests
    src/status.rs    the status enums and every `match` on them, so a new status does not build until every place
                     handles it. No other file compares a status with `==` (SEC-031, `scripts/check_rust_rules.py`)
    src/service.rs   transactions, calls to lower modules and audit rows; one error enum per crate, mapped to a
                     response once, in `server`, and never showing a private value
    src/handlers.rs  the tasks the worker runs for this module
    src/<feature>.rs one file per feature (most of `src/`); most HTTP routes live in `server`
    src/tests/       the crate's unit and property tests, which may see its private items; each file has a `mod` line
                     in `src/tests/mod.rs`
    templates/       Askama templates, checked when the crate compiles. Check templates, message files and Rust
                     strings for wording (e.g. intake/src/zip_step.rs). A scan bans `|safe`, `escape = "none"` and a user's value
                     in an href, src, style or script. The shared page layout is in `app/site/templates/` (D-481)
    static/          fonts, images and `.ts` sources. `npm run build` writes the `.js`, which is not committed.
                     `server` serves them at `/static/<crate>/` (`app/server/src/static_files.rs`)
migrations/          SQL files `0NNN_<slug>.sql`, applied in number order, forward only. Numbers only rise, gaps are
                     allowed, and an applied file never changes. Each names its schema and task (`-- <module> (T###)`)
                     or its schema and a reason without a task number (`-- <module>: record a visit`). Use line 2
                     when `-- no-transaction` must be line 1.
                     `tests/integration/tests/architecture_migrations.rs` checks the names, the order and that line, and
                     refuses dynamic SQL, which could hide a schema name (TD-SEC-36)
stand_ins/           one Python server that fakes Twilio, Stripe, Resend, Lob and the AI at the vendors' own URL
                     shapes, so the Rust adapters run the same client code everywhere (SEC-032)
tests/               the tests outside the crates; they reach a module only through its `api`, and each database test
                     gets a fresh database (`tests/README.md`)
twin/                a Python simulation of the whole business; five of its rules come from the Rust code
dev/, perf/          running the product on one computer; route benchmarks
schemas/             JSON schemas for what the AI reads and writes
docs/catalog/, docs/legal/   data and legal pages the app compiles in; do not move them
wargames/            not built yet: scripted trials against a hosted test site (T234, T235, D-1154)
```

## 3. Modules, what each owns, and its tables

Each module owns its files and its tables, and no module reaches into another's tables (`BUILD_BRIEF.md:126`). Its tables live in a PostgreSQL schema named after it (D-091). [The table list](architecture/03-tables.md) names every one and says what each holds; a test keeps it equal to `migrations/`. "Calls" lists the lower modules whose `api` it may use at most, from `kit/layers.json`; `core` is always allowed and is not repeated. A module's `Cargo.toml` says which of them it uses today. `server` is not in the table: it owns no tables and may use every module. "Not connected yet" means the code is written but nothing running calls it; the [status page](status.md) has the list.

| Module | Owns | Calls |
|---|---|---|
| `ops` | Running the service: alerts and which of them push to the owner's phone, the daytime push at 9 a.m. and 3 p.m. and the weekly digest (OPS-032); pause switches; safe mode, which only a pushed alert starts; the status banner; the audit log; help requests and their limits (CON-034, OPS-036); the owner's away date. It never sends or reads messages itself. It stores rows that hold IDs only and queues tasks, `messaging` sends, and the pages that show `ops` figures belong to `portals` | — |
| `adapters` | One interface per vendor, with real, sandbox and stand-in versions chosen by a setting | — |
| `catalog` | Categories and job types, license and fee rules per category, the switch that turns a category on or off, and markets with their towns and ZIP centers (INT-048) | `ops` |
| `privacy` | The plain-code scrubber; the contact vault, encrypted field by field; the inbound reader, the only code that sees a homeowner's raw words (section 8), except that the inbound text route also checks them for an opt-out and passes on only that answer (CON-035, D-6216); photos; retention and deletion | `adapters`, `ops` |
| `ai` | Every AI call: reading a request, strict answer schemas, call budgets, and the records that must exist before a real AI may be called. It accepts only `ScrubbedText`, for homeowner and business words alike (AI-002). AI quote summaries (PICK-003) are not built: the function always returns nothing | `adapters`, `privacy` (the `ScrubbedText` type only), `catalog` (the open trades for AI-005 and the restricted-word list for CARD-010), `ops` |
| `messaging` | Text and email delivery, retries and duplicate checks (restored email requires manual review); the English and Spanish templates; quiet hours; opt-out words and the one suppression list, fed by every channel and checked before every text and automated call (CON-035); which phones belong to businesses; delivery tracking; business notices by email, or also by text only while business texting is on (BIZ-019, QH-005); the email footer and the daily email limit, which delays sends (SEC-028, OPS-038). A business text never holds homeowner details (TXT-036). Notices arrive with their recipients already chosen, as opaque IDs, so `messaging` never calls `businesses` | `adapters`, `privacy`, `catalog`, `ops` |
| `payments` | All money: Stripe customers and saved cards; the charge a business makes by pressing Confirm (FEE-014, FEE-036); the fee fixed at each pick (FEE-005); free first wins; refunds; disputes and the evidence kept for each charge (FEE-042); the ledger; the nightly comparison with Stripe; the owner's expense list, which is never in the ledger (FEE-046). The one charge without the business present, auto-confirm (PICK-048), is not connected yet | `adapters`, `privacy`, `catalog`, `ops` |
| `licensing` | The daily state and city license lists, which license covers which job type, and the handyman rules. The live lookup at the moment of a pick is not connected yet | `adapters`, `catalog`, `ops` |
| `businesses` | Business accounts: sign-up and identity checks, job types, towns and service area, team members and their roles, staff phones, notice addresses and channels, the E-SIGN consent and terms records, pausing and leaving, the emergency email switch, and complaints. No business is ever called by an automated voice, so no consent for that is stored (BIZ-037, BIZ-039, CON-019) | `licensing`, `payments`, `messaging`, `catalog`, `adapters`, `ops` |
| `jobs` | The job's status and its history (section 6), job numbers, quote-page links (stored as hashes), and private feedback (JOB-017) | `messaging`, `catalog`, `ops` |
| `calls` | Masked phone numbers from a pool, the PIN that routes a call, call logs and the homeowner safety call. Calls are never recorded. Built on standard programmable voice, never Twilio Proxy (CALL-021) | `businesses`, `privacy`, `messaging`, `adapters`, `ops` |
| `quotes` | Who receives each job card and what the card says; reading and storing quotes, with the required quote facts (PICK-040); eligibility rules; arrival order; the business's own wording | `jobs`, `businesses`, `licensing`, `catalog`, `ai`, `privacy`, `messaging`, `ops` |
| `picks` | The homeowner's pick and everything after it: the pick code, call or email choice, the confirm window of 4 business hours with its reminders (PICK-019, PICK-037), Hold, a backup pick, the hand-off to payment, the release of contact details (shown only in the signed-in portal; the email that announces it holds none, PICK-024), and telling the businesses that were not picked. Only people with "Emergency emails at any hour" on get a pick email at night (PICK-037) | `quotes`, `jobs`, `payments`, `calls`, `businesses`, `licensing`, `privacy`, `messaging`, `adapters`, `ops` |
| `intake` | The conversation with a homeowner by text or web chat, always from flags and `ScrubbedText`; the order of questions (INT-043); consent and terms records; homeowners and their properties; photo requests (INT-044 to INT-046), checked for format and size on Laftly's own server and never by an outside AI until zero retention (D-432); and the one 911 text with its word list for gas, a CO alarm going off, smoke or fire, sparking or burning electrical, a downed power line, and a person or pet hurt or trapped (INT-002, INT-004, D-7690) | `picks`, `quotes`, `jobs`, `businesses`, `ai`, `privacy`, `catalog`, `messaging`, `ops` |
| `recovery` | The nightly encrypted export and its checks, the restore drill, and [replay after a restore](architecture/10-off-database-records.md). Replay rebuilds Stripe charge records by pick and matches texts against Twilio’s sent log. Check email manually before restarting either program | the `api` of every module in layers 0–7 |
| `portals` | The homeowner page and portal, the business portal and the owner portal: sign-in, sessions and second factors; the signed one-purpose links in business emails (BIZ-038, SEC-025), which act only when the button on the page is pressed, never on opening (SEC-026); and the per-job notice log a business sees (BIZ-045). No page registers a service worker (BIZ-041) | the `api` of every module in layers 0–7 |
| `site` | The public website and the web chat page (look: `docs/design/DESIGN_SPEC.md`) | `intake`, `catalog`, `ops`, `payments`, `businesses` |

## 4. Dependency rules

1. **Layers.** A module may use only the `api` of a module in a lower layer, never its `models` or `service`; the pure decision functions a lower crate re-exports as `api::rules` are part of its `api` and may be called (D-091, D-481, D-484). In Rust this is a compile error, not a convention: a crate lists only its allowed lower crates in `Cargo.toml`, Cargo refuses a dependency cycle, and only `api` is `pub` (D-453):

   | Layer | Modules |
   |---|---|
   | 0 | `core` |
   | 1 | `ops`, `adapters` |
   | 2 | `catalog`, `privacy` |
   | 3 | `ai`, `messaging`, `payments`, `licensing` |
   | 4 | `businesses`, `jobs` |
   | 5 | `calls`, `quotes` |
   | 6 | `picks` |
   | 7 | `intake` |
   | 8 | `recovery`, `portals`, `site` |

   `adapters` uses only `core` and the HTTP and crypto crates. Same-layer imports are allowed only where section 3's "Calls" column lists them (none today). The layer table is kept in machine-readable form in `kit/layers.json` (protected), which the architecture test reads (D-479). There is no `testing` feature: unit and property tests live inside each crate, and the test-layer crates see only `api` (D-481).
2. **Events go up, calls go down.** When a lower module must tell a higher one something (Stripe says a charge succeeded; an inbound text arrives; a license lapses; an alert is raised), it enqueues a `core.task` with an event kind and IDs only, never personal details. In `app/server/src/registry.rs`, `worker_registry()` builds the production registry. It calls `register_handlers()` for the subset that needs no vendor, then adds the remaining handlers (D-481). No module imports a higher one.
3. **Tables.** Every query and migration names its own module's schema. The architecture test (T175, SEC-029) reads every crate's `Cargo.toml` and every migration and fails on a dependency not allowed by the layer table, any cross-schema foreign key, and any query that names another module's schema (the exceptions: `core` may name `public`, to lock it down and hold `_sqlx_migrations`; and a `core` migration may name other modules' schemas only when every statement in it is `ALTER DEFAULT PRIVILEGES IN SCHEMA <schema>, … REVOKE <privileges> ON TABLES FROM laftly_app`, which can only take a default away, T250, D-1632), on a migration whose first line (or second, after `-- no-transaction`) does not name its module and task, whose number does not rise, whose owner is missing from `kit/tasks.json`, or whose number order disagrees with its tasks' dependency order; and on any SQL outside the query macros (the function forms, `AssertSqlSafe`, `QueryBuilder`, `Executor`, `query_unchecked!`), found by a lexer scan with comments and strings removed (D-491); and on dynamic SQL, which a scan of names cannot see through (in a migration a `DO` statement, an `EXECUTE` that runs a string or a `format` or `quote_*` call; in a query macro's SQL `DO` or `EXECUTE`), outside a short allow list in the test that gives each file's reason (T252, D-1677); SQLx checks each query against the schema when it compiles.
4. **Money** moves only through `payments` (FEE-032). **Vault plaintext** comes only from `privacy::api` and only to the readers in section 8. **Release needs proof:** the function that reads contact fields for a release takes a `ReleaseProof`. Because `privacy` (layer 2) cannot name a `payments` (layer 3) type, the design is a capability (D-481): `privacy::api` defines `ReleaseProof` and a non-`Clone` `ReleaseMint`, both with private fields; `privacy::api::release_mint()` can be called once per process and panics on a second call; `server/src/lib.rs` (`release_minter`) calls it once for `register_handlers()` and hands the mint to `payments` (which therefore calls `privacy`, D-488), and `payments` alone turns a signature-checked Stripe event for a succeeded charge, or a fee decision of no fee due, into a proof. What this proves and what it does not (the skeleton trial, D-488): the compile-fail cases in a crate with no feature on prove that no other crate can construct a proof or a mint (struct literal, `Default`, `Clone`); they cannot stop a crate that depends on `privacy` from calling `release_mint()` itself, so the once-guard and the architecture test's source scan for `ReleaseMint`, `release_mint`, `SessionMint` and `session_mint` outside `privacy`, `payments`, `server` (and `portals` for the session mint) are what stop a second minter (SEC-030). Because the mint is taken once per process, tests that build the composition share one fixture per test binary. The types are T022's; the minter and the server hookup are T189's. The homeowner and owner realm reads take the capability types of SEC-046 the same way.
5. **Statuses are enums.** Job, pick, quote, charge and consent statuses are Rust enums; every `match` on them names every status: the modules that act on statuses deny clippy `wildcard_enum_match_arm` (not the whole workspace, since `Option` and foreign non-exhaustive enums need a wildcard arm), and a source scan fails on `_ =>`, `matches!` or `if let` on a status enum outside its own helpers, so a new status does not build until every place handles it (SEC-031).
6. **Invariants** (`BUILD_BRIEF.md:148`–`BUILD_BRIEF.md:152`): every outside action carries an idempotency key derived from what it identifies (SEC-018); every state change writes an audit row through `ops.api.audit()` in the same transaction (JOB-005); no homeowner contact detail leaves the vault except on a confirmed pick that is paid or has a recorded $0 fee decision (PRIV-005, D-477); the ledger always reconciles to Stripe (FEE-029, FEE-030).

## 5. Shared kernel (`core`)

`core` holds what every module needs and owns no business data (D-090):

- **Settings:** one settings struct built by `Settings::from_pairs(impl IntoIterator<Item = (String, String)>)` (a hand-written parser over the `LAFTLY_` prefix: unknown `LAFTLY_*` keys are refused, other variables ignored, and no error message ever echoes a value; `from_iter` would trip clippy's `should_implement_trait`, D-491), which the binaries feed from `std::env::vars()` and tests from a map (edition 2024 makes `set_var` unsafe, and `unsafe` is forbidden, D-481); it refuses to start on a missing value, a live key in a non-live environment, a test key in live, or a vendor account identifier from the other environment's allow-list (SEC-002, SEC-036; `BUILD_BRIEF.md:521`).
- **Database:** the SQLx connection pool and a transaction helper; the `Guarded<T>` outcome type (`Applied` or `MovedOn`) for "only if still in the expected status" updates, each module writing its own guarded `UPDATE … WHERE id = $1 AND status = $2 RETURNING …` as a literal macro, since one shared statement cannot name another module's table (JOB-004, D-491; `sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:689`). Two database roles: a migration role that owns the schemas, and an app role with no `UPDATE` or `DELETE` on append-only tables (D-092). Roles are created outside migrations, by the host or a bootstrap script with passwords from host variables; migrations hold only idempotent `GRANT`s and `ALTER DEFAULT PRIVILEGES` per schema; `server migrate` (`sqlx::migrate!`) is the release step; the append-only tests run `SET ROLE laftly_app` so the rule is exercised, not assumed (D-481). The pool's `max_connections` per process is set so that web replicas times pool plus the worker stays under the host's connection limit.
- **Clock:** UTC storage; Arizona time (no daylight saving) and the business clock of 8:00 a.m.–8:00 p.m. every day (JOB-007, D-004); the local time in a recipient's zone, which `messaging` uses for quiet hours (D-003, D-025); tests inject the clock. `Clock::real_now()` (D-5836) is the instant for signature freshness, rate limits, security events and sessions; it equals `now()` everywhere but the test-control clock, where `now()` carries the advanced offset and `real_now()` stays at system time, so the e2e web binary can serve business time from the test-control clock (T849) while those reads stay real (T848); the worker's session sweep and rate-limit prune take `real_now()` as their cutoff and `now()` for their next run; the business portal stays on `SystemClock` because its statement compares with the ledger's database time; the named test-only exceptions are a code-send admission that carries a per-number cap, which shares the code's instant, and the voice daily caps on the webhook clock (production identical, D-5836).
- **Webhook dedupe:** one helper that records a vendor event ID in the calling module's own `webhook_event` table and reports whether it was new, so every module dedupes the same way (SEC-017).
- **Derived IDs:** HMAC-SHA-256 under a server secret over what an ID identifies, for job cards, quotes, picks, quote-page links and Stripe idempotency keys (CARD-017, PICK-028, OPS-016).
- **Task queue:** `core.task` (kind, IDs-only payload, `run_at`, attempts, lease, unique dedupe key). Workers claim with `FOR UPDATE SKIP LOCKED` (`attempts < max_attempts`, lease expired or null, ordered by `run_at`, the lease end computed in Rust from an injected clock), finish or fail with the lease owner in the `WHERE` (fencing: a stale owner's finish returns false), hold a lease that is renewed at half-life, and a crashed worker's lease expires so another picks the task up; `tests/integration/tests/task_registry.rs` checks the production registry from `worker_registry()`; the trial of D-491 measured 100 tasks of 20 ms across two workers in 1.0 s and about 350 to 400 instant tasks per second, each exactly once. Every handler first re-checks the current status and does nothing if things moved on (JOB-006). The worker is one Tokio runtime running a claim loop of fixed concurrency (a `JoinSet` behind a semaphore), a poll interval with backoff, lease renewal for long handlers, a per-handler timeout, and nightly jobs inserted under date-derived dedupe keys so several replicas never double-run; on SIGTERM it stops claiming, drains within the host's grace period and releases its leases; `web` uses `axum::serve(...).with_graceful_shutdown` (D-481). Timestamps are `timestamptz` read and written through `jiff-sqlx` (D-481).
- **Rate limits:** `core.rate_limit` counters per phone, IP and business (SEC-014, SEC-015).
- **Brand:** the one brand file `app/core/data/brand.json`, compiled in: display, business, short, legal and spoken legal names, domain, email sender, card-statement prefix, the words never used alone and the Spanish forms; `brand()` serves it (installed and checked at start-up, a fake one installable in a test) and `Brand::fill` fills the `{brand}`, `{brand_business}`, `{brand_short}`, `{brand_legal}` and `{domain}` tokens of text templates; the build's Python checks read it through `scripts/brand.py`. No customer-visible line names the brand outside it, except the versioned legal records (T291 to T295, D-1932, D-1933).
- **Logging:** `tracing` with a request ID on every line; contact values are wrapped in a `Redacted` type whose `Debug` and `Display` print only a marker, so they cannot reach a log by accident; no phone numbers, names or tokens in logs (PRIV-016); Sentry with default PII off plus a scrubber (PRIV-017). Secrets are `secrecy::SecretString`, zeroed on drop.

## 6. Job lifecycle state machine

Statuses are JOB-001's twelve. A move not listed here is refused and logged as a bug (JOB-002). Every move takes the row lock, checks the expected status, writes `jobs.status_history` and an audit row, and enqueues the next timer (JOB-004 to JOB-006).

```
Intake ──> Open ──> Quotes ready ──> Awaiting confirm ──> Payment pending ──> Connected ──> Done
  │          │  \        ▲  ▲  │            │                    │                │
  │          │   └> No quotes yet           └────────────────────┴────────────────┘
  │          │          │     │               back to Quotes ready (no confirm, card fails,
  │          │          └─────┘ (a quote)     ineligible at Confirm, no call in 72 h, fraud warning before release)
  │          └─> Not covered
  ├─> Not covered (no open category or no active business, INT-017, D-482)
  └─> Closed early
Quotes ready, No quotes yet, Connected ──> Closed     Any non-final status ──> Cancelled
```

(`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:155`–`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:177`, as changed by D-011, D-030, D-043, D-045, D-046.)

**Every waiting status has a timeout** (JOB-003; `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:111`). "Business hours" count only 8 a.m.–8 p.m. Arizona time (D-004).

| Status | Waiting for | Timeout | Then | Requirement |
|---|---|---|---|---|
| Intake | Answers, the "I'm safe" reply after an emergency (consent is recorded with the first text, so nothing waits for it, D-419) | Reminder at 24 h, close at 72 h; a returning web-chat visitor sees the request closed | Closed early, reason "no reply", with the INT-019 closing text (D-095, D-419) | INT-019, INT-005, CON-025, CON-027 |
| Intake → Not covered | Nothing: the move happens at once when no open category or no active business in the town covers the request (INT-017, INT-022, D-482) | — | Not covered, with the INT-017 "We don't cover" text and the OPS-041 owner email | INT-016, INT-017, OPS-041 |
| Open | The first quote | 6 p.m. Arizona time the next day | No quotes yet, with the "no quotes yet" text | JOB-009, JOB-010 |
| No quotes yet | A quote | 5 days | Closed | JOB-011 |
| Quotes ready | A pick | 3 days, restarted on every entry; at once if no choosable quote is left and every job card's 24-hour quote window has ended (D-140) | Closed | JOB-012, JOB-025 |
| Awaiting confirm | The business's Confirm (the portal review step, one tap from the pick email; CONFIRM by text only for a business that chose text, PICK-033) | 4 business hours from when the pick notice (email and any chosen text together) is sent (D-148, D-310, D-345), or from the end of the business's BIZ-034 away time, plus 2 business hours once on a HOLD (PICK-043), plus 1 business hour once when all its emails bounced or failed (D-332, D-345); 60 clock minutes on an emergency job (PICK-044, D-482); a second "<n> YES" replaces the pick (PICK-032) | Quotes ready | JOB-013, PICK-019, PICK-043 |
| Payment pending | A working card and Stripe's answer | 1 business hour after a decline or "needs card" (FEE-020, FEE-036), 60 clock minutes on an emergency job (JOB-014, PICK-044, D-482); Stripe asked directly at 30 min (FEE-019); pick released if Stripe is unreachable for 4 h (FEE-018); these timers stop while charges are paused (FEE-038); a Stripe early fraud warning on a charge whose details were not yet released refunds it at once, the pick ending as fraud-refunded and the job returning to Quotes ready with her backup, whether the pick still awaited Confirm or was settled but not released (FEE-052, D-491, D-5888) | Quotes ready | JOB-014, FEE-052 |
| Connected | First call; DONE, NO or PROBLEM at day 3 or day 14 | Call contact: no call in 72 h → Quotes ready; email contact: a day-3 NO → Quotes ready (D-143); unreachable refund decided at 96 h → Closed (FEE-022, JOB-027); no reply 7 days after the day-14 check-in → Closed; an early fraud warning before release → Quotes ready, the pick fraud-refunded (FEE-052, D-5888) | Quotes ready, Done or Closed | JOB-015, JOB-026, JOB-027 |
| Done, Closed, Closed early, Not covered, Cancelled | Nothing (final) | — | — | JOB-001; `sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:160` |

Timers that are not job statuses but still bound every wait: each job card's 24-hour quote window (PICK-001); quote-count updates at most every 3 hours (TXT-017); pick code 10 minutes, 5 tries, 15-minute cooldown (PICK-013); sign-in links 15 minutes (SEC-004); masked line closes at 30 days or earlier (CALL-009); text retries 3 times over 30 minutes then email (TXT-014); quote-page tokens die 30 days after close (PICK-011); a failed refund retries hourly (FEE-026); the "we have your message" AI retry every 30 minutes (INT-021); safe mode 24 hours after an unacknowledged High alert, pausing charges and releases only (OPS-001, D-133), with self-cleared delivery alerts acknowledged automatically (OPS-023); a job paused by a sole-word CANCEL keeps its status and timers (CON-029).

**Pick status** (owned by `picks`, kept beside the job status from the pick onward, including while the job is Connected, where paid, free and no-show still apply): awaiting confirm, needs card, charging, auth needed, payment failed, paid, free, expired, cancelled, no-show, fraud-refunded (FEE-052, D-491) (`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:93`). Release happens only on paid or free (PICK-022).

**Who makes the payment moves** (T663, D-4349, D-4783): Awaiting confirm → Payment pending is the Confirm press's `picks::api::confirm_move` (as the business, under the pick's row lock; T664 calls it); Payment pending → Connected is `picks::api::settle`, in the settle's transaction before the release's claim (D-2930), which makes both moves for a job still in Awaiting confirm (PICK-048 auto-confirm) and, for a job in any other status, ends the pick as `payment_failed` (`Settled::Left`, refunded by the sink); Payment pending → Quotes ready is `picks::api::end_pending` (the pick and its PaymentIntent ended through `payments`' own pick end) or `pick_ended` on `payments.pick_ended`. `jobs`' Payment pending timer moves nothing: it queues one `picks.payment_returned` task (`jobs::payment_wait`), whose handler restarts the wait while `payments::api::payment_held` holds the pick (a pay timer running or stopped, an attempt in flight, charges paused, or a held success (a succeeded attempt not refunded, D-5888), which also queues `picks.held_success` to T408's held release), raises one High `picks.payment_held_long` alert per pick held over 24 hours, and otherwise ends the pick through `end_pending`; the wait's value is unchanged.

## 7. Adapters and stand-ins

Each outside service has one Rust interface in `app/adapters/`. A setting picks the version behind it: the real service, its sandbox, or the fake in `stand_ins/`. The live setting refuses a fake. The full page is [07-adapters.md](architecture/07-adapters.md). The notes below were added during the build and are not yet worked into that page.

- AI-001, AI-009, SEC-001, SEC-002, SEC-032 (T298, D-2065): `ai` (Claude API) adapter defaults to loopback stand-in in dev/ci/test, exact Claude HTTPS API in live; API mode is allowed in test/live only, with a missing live key producing an explicit AI-off endpoint. Both use `AiAdapter`; T299 wires the selection.

- Stand-in picture texts (D-6232, T915; INT-044, SEC-041): `/_stand_in/twilio/inbound` with `picture_fixture: true` and `media` a nonempty list of `image/png` stores a deterministic synthetic 640x480 RGB PNG (`stand_ins.twilio.fixture_png`, standard library only) per picture, sends `https://api.twilio.com` plus the media path as `MediaUrl{n}` and signs those final fields over the request's `url`; any other flag or media value is a 400 that changes nothing, and an absent or false flag is the legacy local URL and placeholder bytes. `TwilioPictureMedia::fetch_media` first asks `TwilioSms::fetch_stand_in_media`: `None` outside stand-in mode (sandbox and live keep `privacy`'s `fetch_twilio_media`); in stand-in mode the read runs only with `core::test_control` compiled, a Dev or Ci environment (`TwilioConfig::environment`) and the API base exactly `http://127.0.0.1[:port]/twilio`, and only for this account's exact canonical media URL with hex `MM`/`SM` and `ME` SIDs; it GETs the configured root (never the URL's host) with Basic auth through the no-redirect, no-proxy vendor client, read by `read_capped` under `FetchPolicy::twilio_media` (10 MiB, 20 s); anything else is a typed `FetchError` with nothing sent.
- Outbox sender quiet-hours seam (D-6241, D-6245, T923; QH-001, QH-003): `messaging::api::WindowCheck` is the function type `fn(&AreaCodes, &Outgoing, Timestamp) -> Result<Decision, QuietHoursError>` the outbox sender judges each row's number with at its send instant; `OutboxSender` holds `rules::retry` by default and `OutboxSender::with_window` swaps it for a test's fault-injecting function (the composition in `server` never calls it). A `QuietHoursError::Zone` holds the row `RETRY_LAST` and is retried; only an unknown area code or a non-North-American number expires it.

- Pick email Confirm link (PICK-037, PICK-050, BIZ-043; D-6494, D-6678 to D-6682, T994): `messaging::api::SendChecks::pick_email` (default `None`) is the seam; the server composition binds the mailbox to its member through `businesses::api::notice_mailboxes`, mints the Confirm link with `portals::api::mint_action_link` (that pick, business and member, from the send to the "Accept by"), and names the fee Confirm would charge now (the stored `payments::api::pick_fee`, or 0 for a fee-free job type, a free first win or a repeat customer, from `portals::api::decide_at_confirm` run in an always rolled-back transaction, as the Confirm page's own check) and the town and job type from the sent card (`quotes::api::sent_card`, `catalog::api::category`). No link: no email to that mailbox. The text keeps its template.

## 8. Contact vault data flow

Homeowners' names, phones, emails and addresses live only in `privacy`, each value encrypted under a key kept outside the database. Other tables hold IDs. A short, tested list of readers may open a value, each for one purpose, and every read is counted. The full page is [08-contact-vault.md](architecture/08-contact-vault.md). The notes below were added during the build and are not yet worked into that page.

- D-6216 (T922): besides `privacy`'s reader, the inbound route runs `messaging::api::detect_opt_out` on the raw `Body` before the scrub and passes on only its verdict (`messaging::api::on_received_read`), never the raw words, so a hidden character the scrub drops or an address answer cannot hide a revocation; this narrows D-868, and section 3 says so.

**As built (T862, D-5848, D-5956, D-5957, D-5972, D-5995 to D-5997, D-6292):** her conversation address lives in `privacy.conversation_email` (`migrations/0218_privacy_conversation_email.sql`, `app/privacy/src/conversation_email.rs`): one row per contact, sealed under `VAULT_KEY` with the row ID in its associated data (the `stated_name` sealing, as `update_email`), `ON DELETE CASCADE` from the contact. Two writers only: `read_inbound_for` keeps an address only when her whole message is D-6292's closed allowlist, an optional greeting, INT-012's cue ("my email is", "mi correo es", their "address"/"electrónico" forms), one address and an optional thanks, with exactly one `@` and no other character (D-5957); and `privacy::api::keep_conversation_address(tx, vault, contact, typed)` keeps the bare address typed at the web chat's update choice (T892's store, inside T878's transaction). A new address replaces the row with a new ID and one `conversation_email_stored` audit row (field name only). Two readers: `read_conversation_for_pick_code` (`picks`, `(Picks, PickCode)`, whose field list stays `[Phone]`) and `read_own_conversation_email` (her `HomeownerSessionProof`, `(PortalsHomeowner, OwnRecord)`, used only in `portals::api::own_conversation_item` for both T870 download routes: one unmasked item in `requests`, none when absent); each audits and counts before the address leaves, on a bare connection. `purge_contact` deletes the row; `rotate_batch` does not re-seal it yet (as `update_email`).

- D-6399 (T877, D-5995, D-5997): `privacy.update_email.source` is `quote_page` or `web_chat` (`migrations/0220_privacy_update_email_web_chat.sql`, check `update_email_source_check`). `privacy::api::store_web_chat_address` stores the address typed at the web chat's update choice (INT-050) beside `store_update_address`, through one shared seal, replace and audit store; either replaces the contact's one row and takes its own source (`source = EXCLUDED.source`). The update readers, confirm and bounce paths are unchanged.
- D-6441 (T873, D-5989, D-5997, D-6101): `intake.emergency_event.text_queued_at` stays the one SAFE hold field ("INT-004 warning issued"); `warned_by` (`migrations/0219_intake_emergency_warned_by.sql`, check `emergency_event_warned_by_check`: 'text', 'page' or 'none', NULL exactly when `text_queued_at` is) says how. `intake::api` page variants `screen_for_page`, `ask_how_soon_for_page`, `answer_how_soon_for_page`, `offer_emergency_choice_for_page` and `hold_911_for_page` share the text transitions and return `PageReply` through `handlers::page_reply` (no outbox or email row); `page_warned` is T858's reader. A guard-refused INT-004 text records the hold 'none' and raises `messaging::api::CALL_BACK_ALERT` (High, `privacy.contact`) with `ops::api::raise_alert_once` in a savepoint; on failure the `core.task` kind `intake.safety_call_back` (dedupe `intake.safety_call_back.<inbox ID>`, payload `{"inbox"}`) retries it, registered in `register_intake_asks`.
- D-6511, D-6512 (T874, D-5989, D-5997, D-6464): the page name-and-address step and age stop share the text steps over `routing::Sink`: `intake::api::ask_last_question_for_page` asks once per request, `ask_name_address_for_page` writes `NAME_ADDRESS_ASKED` on every ask, `stop_if_under_18_for_page` shares the close, cancels, under-13 purge and audit after checking the verified page session and contact; each returns a `PageReply`, no outbox row; the address answer stays vault-only (`take_name_address`).

- T875 (D-5997, D-6458): page card preparation commits the revision without starting the shown timer (T860). The page raw-address API shares vault capture and re-ask, returns the stored outcome and delegates age to T874. LIST dispatch precedes question parsing; a one-job private quote link uses T859's secret-bearing page entry; without the ID secret the turn refuses and rolls back.

- D-6632 (T860, D-5848, D-5989, D-5997, D-6037, D-6101): a web request's card (INT-041) is shown on the chat page through `intake::api::web_dispatch_rendered`, whose renderer callback reports the render time; only after a successful render of the current revision does `summary_step::mark_page_rendered` write the shown state and queue one `core.task` of kind `intake.page_card_timer` (`PAGE_CARD_TIMER_KIND`, `PageCardTimer`, deduped per render identity, due 30 minutes after render; `CardTimer` is unchanged), registered in `app/server/src/registry.rs` beside the SMS timer. A replay of the address turn and `reshow_page_card` re-show the shown revision and never start or reset a timer. Page SEND and EDIT act on the shown revision with no outbox row. The cards-out worker writes `intake.page_notice` (`migrations/0221_intake_page_notice.sql`: job, kind `cards_out_web`, count, held_until, mail_on_file, created_at, shown_at; primary key (job, kind), `ON CONFLICT DO NOTHING`) in the recipients' transaction when the request has no `sms` consent record and a `web_chat` one; `mail_on_file` is the stored update channel Email or Both with `privacy::api::update_status` not bounced. Her next authorised page turn shows it as `cards_out_web` or `cards_out_web_page_email` and stamps `shown_at`; it is never read from the client transcript.

- D-6652 (T892, D-5995, D-5997, D-6037, D-6039, D-6311, D-6322; INT-050, TXT-018, PICK-029): `intake::web_update_store` is step 11a's storage, called by T878 inside its own page transaction; it opens and commits none. `mark_web_update` / `has_web_update_mark` keep the once-per-request state as plain `intake.intake_answer` rows of the request (keys `web_updates_asked`, `_for_email`, `_for_both`, `_bad_address`, `_text_unavailable`, `_closed`; value `yes`, no words or address) under the conversation lock; a repeat or any mark after `Closed` writes nothing. `store_web_update_address` refuses Text and any input that is not one literal address (trimmed, one `@`, no `<`, `>` or whitespace, then `UpdateAddress::parse`) with no write or audit, else calls `privacy::api::store_web_chat_address`, `messaging::api::set_update_channel` (Email or Both) and `privacy::api::keep_conversation_address` in the caller's connection; any error leaves the rollback to the caller. It queues no outbox row.
- D-6658 (T878, D-5995, D-5997, D-6037, D-6101; INT-050, TXT-018, CON-025): `intake::web_update_choice` is step 11a, reached only from `web_dispatch.rs`: `raw_address_turn` appends `web_updates_ask` after the rendered card (or after the step 11 answer when `release_state.emergency`), marking `Asked` in the same page transaction; `answer_page_steps` lets `Choice::answer` settle her next reply after the hold lead, opt-out, 911, age and LIST checks and then re-shows the current card through `current_card_reply` (no timer touched). An address goes only through T892's `store_web_update_address` with the raw words of the prepared turn; an opt-out word or an age stop closes 11a with nothing set. `web_dispatch_rendered_with_number` takes T725's resolved homeowner number for `web_updates_text_how`; `web_dispatch_rendered` passes none (texting not live). No homeowner outbox row and no consent record on any branch.
- D-6673 (T545, D-6651, D-5848, D-5989; CON-005, CON-007, TXT-034): the chat-run request runs on the page: after the code `intake::web_chat`'s turn goes through web dispatch and answers `ChatAnswer::Page` (its replies shown, no homeowner outbox row); `open_verified` queues no consent text or TXT-041 line, writes the `web_chat` record once per session and audits `intake.consent_shown`; an open `sms` request gets no attach (`Checked::Stopped("web_existing_text_request", ..)`) and a later turn on it `ChatError::TextingLive`. The old chat-reply entry, `Entry::Chat` and (T546, D-6696) the service's chat entry are deleted. `site`'s chat shows the page replies with no notice; T801 owns the rest of the page.
- D-5767 (T801, D-6651, D-6691; CON-025, INT-041): the verified chat page renders web dispatch's replies inside one transaction (`server::chat_codes::ChatKeys::rendered_turn` over `intake::api::lock_chat_page` and `web_dispatch_rendered_with_number`) (T1000: a handed-off AI step adds a second transaction after the reading, section 2): the page renders before the turn's card and notice effects commit; no text-sent notice; an open `sms` request shows the fixed existing-text-request heading (ruling 5); `intake::api::chat_web_open` tells the site a session's request is web-run; `/request/photos` stays unmounted until T539.
- D-6684 (T876, D-5989, D-5995, D-5997; TXT-032, TXT-034, TXT-018): for a web-only request (a `web_chat` consent record and no `sms` one), the cards-out worker (`intake::cards_out::web_cards_email`) queues one `update.cards_out_web_email` email inside the recipients' transaction, before its commit, only when new recipients exist, through `messaging::api::queue_cards_out_email` (gate `cards_out_email_ready`: stored channel Email or Both, `privacy::api::update_status` not bounced, update footer set). It reuses `queue_update`: subject `[job]` plus the address row (the dedupe key), the quote-page link passed in from `replies::quote_link` under a savepoint rolled back when no row is created, and TXT-018's confirm link only while unconfirmed. It never calls `route`, `read_update_address` or `queue_email`; `UPDATE_TEMPLATES` is unchanged.
- D-6732 (T568, D-6725, D-6737, D-6752, D-6790; PICK-045): a new served non-emergency quote-page pick (`portals::pick_flow::store`, only on `PagePick::Picked` after the `still_bound` re-check) calls `picks::api::queue_page_pick_done` in its transaction: one `jobs.homeowner_text` event `page_pick_done`, IDs only, deduped per pick. `intake::job_texts` takes `picks::api::page_pick_done_waiting` (pick row before job row) before rendering and again in the insert transaction, names the business through `businesses::api::public_names`, keys hold and outbox rows per pick, and on a hard text refusal only calls `messaging::api::queue_page_pick_done_email` (unbounced update address, footer set, `/q/` stop control, one row per job and pick; the quote-page token rolls back when no row is written).

- D-6563 (T993, D-6471; INT-044, CON-021, SEC-041, PRIV-014): the carrier picture-text worker is split at the network fetch. `privacy::api::prepare_picture_text` fetches and cleans with no database handle and returns a `PreparedPicture` (cleaned photo or refusal, plus its `MediaState`); `store_prepared_picture` stores it; `delete_picture_text` is the idempotent provider delete; `take_picture_text` stays as their wrapper. `intake::api::PictureSource` gains `fetch`, `store` and `delete` (the legacy `take` stays a default for sources that only classify). `picture_text::fetch_and_keep` fetches with no lock held, then in one transaction locks homeowner and request, re-reads the inbox binding, open request, job, consent rows and opt-out, and only then stores and records the `photo_media` outcome; a stale request stores nothing, drives no step and discards the media at the provider. An outcome prefixed `delete.` or `discard.` records an owed provider delete, done after commit and then cleared.
- D-6784, D-6785 (T630, D-6774; TXT-024, WEB-007, INT-004, CALL-019, CALL-022): `intake::api::screen_for_page` (its three callers in `web_dispatch.rs` and `replies.rs` unchanged) runs `service::paused_page_emergency` for a 911-list page message while the homeowner line is paused (switched off, suspended or restored and waiting, or the `ops` `texting` or `all` pause on; a page message has no `To`, so no number check), in the page's own transaction after the INT-004 words: `messaging::api::load_lines`, `emergency_plan`, `raise_emergency` (claimed once per page message ID, so a replay raises nothing more), `ops::api::show_banner` by `BannerBy::System("intake.web_chat_message", <message>)`, `messaging::api::queue_paused_safety` and `intake::emergency::enqueue_safety_call` when the plan keeps the call. `opted_out` is false on this path (the vault is not read inside the page transaction); `calls::api::automated_call_gate` refuses a listed number before dialing.

- D-6715 (T901, D-6047, D-6683; INT-038, PRIV-007, PRIV-008, CON-025): `migrations/0223_intake_web_chat_age_stop.sql` adds `intake.web_chat_session.age_stopped` (boolean, default false; no words, no age). Any stated age under 18 or school form on a web chat session sets it, before or after the code; `web_chat::send_code`, `check_code` and every chat turn read it first (before the Verified shortcut, again under the session lock that opens a request) and answer INT-038's line (a post-code opt-out is still handled first, and on a 911 match INT-004's words come before the line, D-6716), with no Verify call, request or outbox row. An under-13 stop keeps the current row as a detached marker (`web_chat::forget_session`: contact, request and code cleared, flag set, the first message's language code kept, D-6716) and `age_purge::purge_sender` deletes every other session of her contact, on the web and SMS paths alike; on the verified page paths (`web_dispatch`, `replies::page_address_turn`) `web_chat::bar_for_stop` detaches or marks the session in the turn's transaction before `conversation::stop_if_under_18_for_page` runs the purge. The mark lasts the session's normal expiry; a new session starts clean.
- D-6745 to D-6747 (T863; PICK-029, PICK-013, PICK-055, TXT-034, D-6325): the pick code reads her conversation address only through `privacy::api::read_conversation_for_pick_code` (in `picks::email_code`); `picks.code_attempt.channel` is `sms`, `call` or `email` and an email attempt stores `dest_digest`, an HMAC-SHA256 under `ID_SECRET` (label `picks.code_dest`, attempt id, lowercased address), never the address (`migrations/0222_picks_code_email.sql`); a check compares channel and digest under the attempt lock. `portals::pick_flow::route_code` picks SMS, email or a tapped Verify call from `businesses::api::homeowner_texting_number` with the keys `server::pick_code_keys` builds from `LAFTLY_HOMEOWNER_NUMBER` and `LAFTLY_LAUNCH_DATE`.
- D-7175 (T975, D-6342, D-6930, D-7071; SEC-055, CON-025): `migrations/0226_intake_web_chat_challenge.sql` adds the web chat's code challenge to `intake.web_chat_session` (`code_purpose`, `code_generation`, `code_expires_at`, `code_sid`, `code_used_at`; IDs, a SID and times only). `intake::web_chat::send_code` claims it before Verify and completes only its generation; `check_code` reserves one of five tries (`wrong_tries`) on the live challenge before Verify and uses it once in the opening transaction. `intake::api::CodeStep::send_sid` (default: `send`, no SID) carries the Verify SID; only `server::chat_codes::ChatCodes` overrides it. No row lock is held across Verify. A new generation keeps the reserved tries while the replaced challenge is unused and unexpired (D-7178).
- D-7191 (T976, D-6342, D-6929; SEC-014, SEC-040, SEC-042): `migrations/0227_intake_web_chat_browser_admission.sql` adds `browser_digest` (SHA256 of the guard's cookie-derived `ChatCsrf`), `pre_code_turns` and `last_turn_id` to `intake.web_chat_session`. `site::chat` calls `intake::api::admit_chat` before any read, scrub, code, opt-out, vault or dispatch step on `POST /request` and `/request/photos`; new sessions count in `intake::limits::WEB_CHATS_PER_IP` (10 per trusted IP per clock hour) and unverified messages in `PRE_CODE_TURNS` (10 per session).
- D-7203 (T977, D-6342, D-6751; INT-047, BIZ-053): `migrations/0228_businesses_source_codes.sql` adds `businesses.source_code` (`code` primary key, `active`, `created_at`; format checks refuse `web`, `text` and any code with seven or more digits; `laftly_app` has SELECT, INSERT, UPDATE, no DELETE or TRUNCATE; no seeds). `businesses::api::resolve_source_code` is the exact-match read: `intake::web_chat::request_source` calls it when the chat session is created and again when the request opens, and `site::chat` calls it (through `intake::api::request_source`) before the page carries `g`, so only an active registered code is stored or echoed; anything else is `web`. `businesses::api::register_source_code` generates `g-` plus twelve consonants in the database; T981 adds the owner-guarded provisioning.
- D-6778, D-6793, D-7277 (T632; PICK-030, D-050): a third reader of `privacy.conversation_email`, `privacy::api::read_conversation_for_send` (`messaging` only, grant `(Messaging, ConversationSend)` over `[Email]`, action `vault_read.messaging.conversation_send`; the `(Messaging, Send)` grant stays the contact-email read's). `messaging::email::email_address` routes `EmailTo::Homeowner` rows whose template is in `CONVERSATION_TEMPLATES` (`opted_out_pick_terms_email`, `opted_out_pick_done_email`) to it at send time on a bare connection; with no row it audits the contact ID under `privacy.contact` (no field, not counted) and the drain drops the email, never falling back to `privacy.contact.email`.

## 9. Environments and deployment shape

Four environments: build, CI, test and live. Only live may use real data and live vendor accounts, and nothing is shared between test and live. Test and live do not exist yet. The full page is [09-environments.md](architecture/09-environments.md).

## 10. Off-database records and recovery

An audit stream, a web request log and the AI's structured readings are written outside the database as they happen. After a restore, replay reads Stripe charges and then Twilio’s sent texts. The streams are available for manual review only. A restored email queue can include messages already sent since the backup. Review outstanding email before either program starts ([runbook section 8](runbook.md)). Today all of this goes to a local folder; real object storage is not built yet (T134). The full page is [10-off-database-records.md](architecture/10-off-database-records.md).

## 11. Pinned stack versions

Every tool and library is pinned to an exact version, and a new library needs a decision entry. The full page is [11-pinned-versions.md](architecture/11-pinned-versions.md).

## 12. Keeping this file true

- This page holds the design. What a change built goes in the module's `NOTES.md`; why a choice was made goes in `docs/decisions.md`.
- A new module, table, cross-module call, status, timeout, adapter or pinned version changes the architecture pages in the same pull request. A new table adds a line to [03-tables.md](architecture/03-tables.md).
- Sections 3 to 6 are locked: changing them needs a decision entry (`scripts/check_plan_lock.py`, `docs/governance.md`).
- A new fact about sections 7 to 11 goes in that section's own page, not here.

The full rules are in [12-keeping-this-file-true.md](architecture/12-keeping-this-file-true.md). The build robot's design is in [harness-runner.md](architecture/harness-runner.md) and the CI checks are in [harness-checks.md](architecture/harness-checks.md).

## 13. Routes

Every HTTP route the `web` process serves or plans to serve, one row per method and path (T284, D-1868, D-2269). `Wired` is `yes` for a route `server::build_router` serves on `main` today, and otherwise `no: reason` for direct changes or the ID of the queued task that wires it. Keep task numbers out of the reason. The pull request that wires a route marks its row `yes`, adding the row if needed. `app/server/tests/route_wiring.rs` (TD-SEC-41) compiles this table in and probes the router `build_router` builds with every optional part configured: a `yes` row must reach its route, a pending row must not, and a malformed row, a duplicate row or a task ID not in `kit/tasks.json` fails with the row quoted, and a header other than `| Method | Path | Module | Wired |` or a missing separator fails with that line quoted. T285's runner check reads the same table at each task's close. `Module` is the crate that owns the handler or page. A path parameter is written `{name}`, as in the code. The test-control routes (`/__test/...`, compiled only with the `test-control` feature, SEC-035) are not app routes and are not listed. Routes whose path no constant or goal fixes yet (T133's signed inbound email, the owner pages of T304, T305 and T310, T309's help forms, and the public site pages no goal fixes a path for: home and how it works (T102), web chat (T103), services and "What we cover now" (T201), the Spanish pages including the Spanish data pages (T202, T221)) get their row from the task that wires them (D-2270). The site's legal pages (T221's goal: `/terms`, `/privacy`, `/sms-terms`, `/your-data`, `/business-data`) and T201's help page (`laftly.com/help`, D-289) and ROC page (`laftly.com/help/roc-complaint`, WEB-011) are listed, and so are T102's old directory paths (`/categories`, `/events`, WEB-012, D-3144). The T116 Stage 0.5 static set is not served by the `web` process and is not listed. The test checks only the rows listed: an axum router cannot list its routes, so a route served with no row passes.

| Method | Path | Module | Wired |
|---|---|---|---|
| GET | /q/{token} | portals | yes |
| POST | /q/{token} | portals | yes |
| POST | /q/{token}/pick | portals | yes |
| POST | /q/{token}/code | portals | yes |
| POST | /q/{token}/close | portals | yes |
| GET | /f/{token} | portals | yes |
| POST | /f/{token} | portals | yes |
| GET | /static/portals/feedback.css | portals | yes |
| GET | /static/portals/forms.css | portals | yes |
| GET | /static/portals/quote_page.js | server | yes |
| GET | /static/site/site.css | site | yes |
| GET | /c/{token}/{answer} | portals | yes |
| POST | /c/{token}/{answer} | portals | yes |
| POST | /webhooks/twilio/sms | server | yes |
| POST | /webhooks/twilio/status | server | yes |
| POST | /webhooks/twilio/voice | server | yes |
| POST | /webhooks/twilio/voice/status | server | yes |
| POST | /webhooks/twilio/voice/dialed-status | server | yes |
| POST | /webhooks/twilio/voice/safety-key | server | yes |
| POST | /webhooks/stripe | payments | yes |
| GET | /healthz | server | yes |
| GET | /b | portals | yes |
| POST | /b/open-cards | portals | yes |
| POST | /b/missed-cards-email | portals | yes |
| POST | /b/review-links | portals | yes |
| GET | /b/picks/{pick} | portals | yes |
| GET | /b/billing | portals | yes |
| GET | /b/billing/statement.csv | portals | yes |
| GET | /b/notices | portals | yes |
| POST | /b/notices | portals | yes |
| GET | /b/texts | portals | yes |
| POST | /b/texts | portals | yes |
| GET | /b/step-up | portals | yes |
| POST | /b/step-up/send | portals | yes |
| POST | /b/step-up/check | portals | yes |
| GET | /b/picks/{pick}/confirm | portals | yes |
| POST | /b/picks/{pick}/confirm | portals | yes |
| POST | /b/picks/{pick}/confirm/code | portals | yes |
| GET | /b/picks/{pick}/cant-take | portals | yes |
| POST | /b/picks/{pick}/cant-take | portals | yes |
| GET | /b/jobs/{j} | portals | yes |
| GET | /b/jobs/{j}/sample-pick | portals | yes |
| POST | /b/jobs/{j}/sample-pick | portals | yes |
| GET | /b/sign-in | portals | yes |
| POST | /b/sign-in | portals | yes |
| GET | /b/sign-in/{token} | portals | yes |
| POST | /b/sign-in/{token} | portals | yes |
| GET | /b/a/{kind}/{object}/{token} | portals | yes |
| POST | /b/a/{kind}/{object}/{token} | portals | yes |
| GET | /b/signup | portals | yes |
| POST | /b/signup/start | portals | yes |
| POST | /b/signup/send | portals | yes |
| POST | /b/signup/old | portals | yes |
| POST | /b/signup/letter | portals | yes |
| POST | /b/signup/identity-code | portals | yes |
| POST | /b/signup/email-code | portals | yes |
| POST | /b/signup/email-code/resend | portals | yes |
| POST | /b/signup/service-area | portals | yes |
| GET | /b/signup/inbox | portals | yes |
| POST | /b/signup/inbox | portals | yes |
| GET | /b/signup/capability | portals | yes |
| POST | /b/signup/capability | portals | yes |
| GET | /b/complaints | portals | yes |
| POST | /b/complaints/{complaint}/reply | portals | yes |
| POST | /b/not-a-fit/{object}/{token} | portals | yes |
| GET | /b/charges/{pick} | portals | yes |
| GET | /b/emergency-emails | portals | yes |
| POST | /b/emergency-emails | portals | yes |
| GET | /b/job-types | portals | yes |
| POST | /b/job-types | portals | yes |
| GET | /b/picks/{pick}/notices | portals | yes |
| GET | /b/phones | portals | yes |
| POST | /b/phones/approve | portals | yes |
| POST | /b/phones/reject | portals | yes |
| GET | /owner/sign-in | portals | yes |
| POST | /owner/sign-in | portals | yes |
| POST | /owner/sign-in/passkey | portals | yes |
| GET | /owner/step-up | portals | yes |
| POST | /owner/step-up | portals | yes |
| POST | /owner/step-up/passkey | portals | yes |
| POST | /owner/sign-out | portals | yes |
| POST | /owner/sign-out-everywhere | portals | yes |
| GET | /owner/home | server | yes |
| GET | /owner/settings | server | yes |
| POST | /owner/away | server | yes |
| POST | /owner/pause | server | yes |
| POST | /owner/fee-mode | server | yes |
| POST | /owner/category | server | yes |
| POST | /owner/texting | server | yes |
| POST | /owner/banner | server | yes |
| POST | /owner/alert-ack | server | yes |
| POST | /owner/call-homeowner | server | yes |
| POST | /owner/opt-out | server | yes |
| POST | /owner/stripe-answer | server | yes |
| POST | /owner/safety-call | server | yes |
| POST | /owner/spanish-conversations | server | yes |
| POST | /owner/business-texting | server | yes |
| GET | /owner/release | server | yes |
| POST | /owner/release | server | yes |
| GET | /owner/problem-reports | server | yes |
| POST | /owner/problem-complaint | server | yes |
| GET | /owner/refunds/{pick} | server | yes |
| POST | /owner/refunds/{pick}/refund | server | yes |
| POST | /owner/refunds/{pick}/evidence | server | yes |
| GET | /owner/audit-log | server | yes |
| GET | /owner/health | server | yes |
| GET | /owner/scorecard | server | yes |
| POST | /owner/scorecard/minutes | server | yes |
| GET | /owner/intake-report | server | yes |
| GET | /owner/money | server | yes |
| GET | /owner/money/csv | server | yes |
| POST | /owner/money/expense | server | yes |
| GET | /owner/digest | portals | yes |
| GET | /owner/help | portals | yes |
| POST | /owner/help/reply | portals | yes |
| POST | /owner/help/close | portals | yes |
| GET | /h | portals | yes |
| GET | /h/sign-in | portals | yes |
| POST | /h/sign-in | portals | yes |
| POST | /h/sign-in/code | portals | yes |
| POST | /h/texts-off | portals | yes |
| GET | /h/my-data | portals | yes |
| POST | /h/my-data/request | portals | yes |
| POST | /h/my-data/code | portals | yes |
| POST | /h/my-data/resend | portals | yes |
| GET | /h/requests/{job}/photos | portals | yes |
| POST | /h/requests/{job}/photos | portals | yes |
| GET | /photos/{token} | server | yes |
| GET | /terms | site | yes |
| GET | /privacy | site | yes |
| GET | /sms-terms | site | yes |
| GET | /your-data | site | yes |
| GET | /business-data | site | yes |
| GET | /es/your-data | site | yes |
| GET | /es/business-data | site | yes |
| GET | /help | site | yes |
| GET | /accessibility | site | yes |
| GET | /help/roc-complaint | site | yes |
| GET | / | site | yes |
| GET | /how-it-works | site | yes |
| GET | /es/how-it-works | site | yes |
| GET | /categories | site | yes |
| GET | /events | site | yes |
| GET | /services | site | yes |
| GET | /coverage | site | yes |
| GET | /request | site | yes |
| POST | /request | site | yes |
| POST | /request/photos | site | yes |
| GET | /business | site | yes |
| GET | /es/business | site | yes |
| GET | /business/help | site | yes |
| GET | /es | site | yes |
| POST | /q/{token}/updates | portals | yes |
| POST | /q/{token}/updates/confirm | portals | yes |
| POST | /b/quote/{job}/auto-confirm | portals | T731 |
| POST | /b/jobs/{j}/withdraw | portals | yes |
| POST | /b/jobs/{j}/quote | portals | yes |
| GET | /b/settings/service-area | portals | yes |
| POST | /b/settings/service-area | portals | yes |
| POST | /b/shared-inbox | portals | yes |
| GET | /b/contact-card.vcf | portals | yes |
| GET | /b/leave | portals | yes |
| POST | /b/leave | portals | yes |
| GET | /b/pause-reason | portals | yes |
| POST | /b/pause-reason | portals | yes |
| GET | /b/settings/towns-hours | portals | T735 |
| POST | /b/settings/towns-hours | portals | T735 |
| GET | /owner/ai | portals | yes |
| POST | /owner/ai/terms | portals | yes |
| POST | /owner/ai/policy | portals | yes |
| POST | /owner/ai/switch | portals | yes |
| GET | /owner/security | portals | yes |
| POST | /owner/security/passkey/options | portals | yes |
| POST | /owner/security/passkey | portals | yes |
| POST | /owner/security/authenticator | portals | yes |
| POST | /owner/security/authenticator/confirm | portals | yes |
| POST | /owner/security/remove | portals | yes |
| GET | /owner/security/password | portals | yes |
| POST | /owner/security/password | portals | yes |
| POST | /b/team/role | portals | yes |
| POST | /b/team/remove | portals | yes |
| POST | /b/billing/limit | portals | yes |
| GET | /b/team | portals | yes |
| GET | /help/my-data/{object}/{token} | portals | yes |
| POST | /help/my-data/{object}/{token} | portals | yes |
| GET | /b/addresses | portals | yes |
| POST | /b/addresses/request | portals | yes |
| POST | /b/addresses/confirm | portals | yes |
| POST | /b/addresses/remove-backup | portals | yes |
| GET | /b/help | portals | yes |
| POST | /b/help | portals | yes |
| POST | /help | server | yes |
