# Laftly architecture

Written in kit step K4 (`BUILD_BRIEF.md:598`). This file finalizes the module boundaries that `BUILD_BRIEF.md:124`–`BUILD_BRIEF.md:152` fixes, and pins the stack versions (`BUILD_BRIEF.md:121`). Since D-453 the server is Rust (`BUILD_BRIEF.md:105`); sections 2, 4, 5, 7 and 11 describe the Rust layout. It restates and arranges rules; where it had to choose, the choice is logged in `docs/decisions.md` (D-090 to D-100) and named here. If this file and a cited source disagree, the source wins and this file is the bug. Every PR that changes a boundary, table owner, state, timeout or pinned version updates this file in the same PR (`BUILD_BRIEF.md:489`).

Citations are `path:LINE`. "Changes file" means `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md`; "v9.3" means `sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md`. Requirement IDs (for example `PRIV-005`) are in `docs/spec/`.

**Parts (D-6022).** This file is the index. Sections 1 to 6 and 13 stay here: section 2's processes table and code layout, the locked sections 3 to 6 (`scripts/check_plan_lock.py`) and section 13's route table, which the route tests and the runner read. The rest moved verbatim into `docs/architecture/`: section 2's feature notes, one file per first-named crate (`docs/architecture/02-adapters.md`, `docs/architecture/02-ai.md`, `docs/architecture/02-businesses.md`, `docs/architecture/02-calls.md`, `docs/architecture/02-core.md`, `docs/architecture/02-intake.md`, `docs/architecture/02-jobs.md`, `docs/architecture/02-messaging.md`, `docs/architecture/02-ops.md`, `docs/architecture/02-payments.md`, `docs/architecture/02-picks.md`, `docs/architecture/02-portals.md`, `docs/architecture/02-quotes.md`, `docs/architecture/02-server.md`, `docs/architecture/02-site.md`); section 7 (`docs/architecture/07-adapters.md`); section 8 (`docs/architecture/08-contact-vault.md`); section 9 (`docs/architecture/09-environments.md`); section 10 (`docs/architecture/10-off-database-records.md`); section 11 (`docs/architecture/11-pinned-versions.md`); section 12's rules (`docs/architecture/12-keeping-this-file-true.md`); and the build machinery: section 7's runner paragraph with section 12's runner bullets (`docs/architecture/harness-runner.md`) and section 12's CI, smoke and plan-check bullets (`docs/architecture/harness-checks.md`). Read the parts your task lists. "Update `docs/architecture.md`" means this index plus the part a fact belongs in; T885 lets `kit/tasks.json` `shared_paths` name `docs/architecture/` (`scripts/validate_tasks.py` `ALLOWED_SHARED`) and merges two tasks' insertions into one part as the index's are, main's first (`runner/update_merge.py` `insert_only`, D-6048); the parts become shared when the plan change after T885 adds `docs/architecture/` to `shared_paths` and `kit/prompts/TEMPLATE.md`. Until then, put a new note in this index at the end of the section it belongs to, and that plan change moves it into its part.

---

## 1. Shape at a glance

One web app and one PostgreSQL database do all the work; every outside service sits behind an adapter (`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:44`; `BUILD_BRIEF.md:146`).

```
 Homeowner (text, web chat,      Business (email, portal  Casey (owner portal,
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

## 2. Processes and code layout

The verified intake page dispatcher shares the ZIP, trade, timing and question-bank state transitions with the text path. A page turn uses the existing `intake.intake_answer` table for its message-specific replay marker and commits it with the step markers; replies are rendered from current state, not stored (INT-043, D-6091).

| Process | Runs | Notes |
|---|---|---|
| `web` | The `server` binary (Axum on Tokio): pages, portals, web chat, webhooks, `/healthz` | Stateless; any number of replicas; server-rendered Askama pages that work without JS (`BUILD_BRIEF.md:106`) |
| `worker` | The `worker` binary: the scheduler and the task runner, polling `core.task` with `SELECT … FOR UPDATE SKIP LOCKED` | Timers, outbox sends, retries, nightly jobs (`BUILD_BRIEF.md:108`; JOB-006). Same image, started with a different command |

Both binaries are built from one Cargo workspace into one Docker image (`BUILD_BRIEF.md:119`), pinned by digest (SEC-021).

```
Cargo.toml           the workspace: members "app/*" and the Rust test-layer crates; every approved crate and its exact
                     version under [workspace.dependencies]; lints under [workspace.lints] (unsafe_code forbid; clippy
                     too_many_lines and excessive_nesting denied with their thresholds in clippy.toml; missing_docs;
                     every member sets [lints] workspace = true, which the architecture test checks, D-481)
Cargo.lock           committed
Dockerfile           multi-stage: cargo-chef planner, a builder that cooks the dependencies then builds both binaries
                     (`--release --locked`), and a `debian:trixie-slim` runtime pinned by digest with `ca-certificates`
                     and `libssl3t64` (Debian 13's name), running as user 10001; `RUSTUP_TOOLCHAIN` is set in the
                     builder so rustup does not fetch clippy and rustfmt; no `# syntax=` line; `Ci` logs in to Docker
                     Hub or uses a mirror because anonymous pulls are rate-limited (T019, D-491)
.sqlx/               offline query data from `cargo sqlx prepare --workspace -- --all-targets --all-features` (and `--check` placed before the `--`),
                     committed; every build and `Ci` run with SQLX_OFFLINE=true, and `Ci` fails on a stale entry
                     through `cargo sqlx prepare --check` after `sqlx migrate run` (D-481)
rust-toolchain.toml  the pinned Rust release (section 11)
clippy.toml          too-many-lines-threshold = 50, excessive-nesting-threshold = 4 (an unset or 0 threshold turns the
                     lint off, D-488, D-585)
deny.toml            cargo-deny policy: license allow-list, crates.io only, banned crates, yanked and unknown
                     sources denied, every ignore with a reason and expiry (SEC-021, SEC-045)
app/
  server/            composition root (a crate that depends on every module); details: `app/server/NOTES.md`
    src/lib.rs       `build_router()` and `register_handlers()`: the one composition both binaries call (D-481)
    src/main.rs      the `web` binary; `server migrate` is the release step (section 9)
    src/bin/worker.rs        the worker binary: `core`'s `Worker::run`, the claim loop (section 5)
    src/bin/rules_bridge.rs  the twin's JSON door to each crate's `api::rules` (T074, D-1592)
  core/              shared kernel (section 5); not a business module; details: `app/core/NOTES.md`
  <module>/          one crate per module in section 3, package name `laftly-<module>` (lib `laftly_<module>`), so
                     no first-party crate shadows Rust's built-in `core` or another standard name (D-484)
    Cargo.toml       depends only on the lower crates section 4 allows (the compiler refuses anything else)
    src/lib.rs       hand-written: `pub mod api;`, a private `mod` line for each other file below,
                     and `#[cfg(test)] mod tests;` (no automod, D-481)
    src/api.rs       the module's public functions and types; `pub mod rules` inside it re-exports the pure
                     decision functions (no I/O, no tables), which is how the rules_bridge and the property tests
                     of other crates reach them without a feature; everything else in the crate is private
    src/models.rs    row types and SQLx queries in the module's own Postgres schema, where the crate has tables
    src/rules.rs     pure decision logic (no I/O), where the crate has some; the main target of unit and property tests
    src/status.rs    the crate's status enums and every `match` on them, with clippy
                     `wildcard_enum_match_arm` and `match_wildcard_for_single_variants` denied on this module only (SEC-031, D-488); nothing outside it compares a
                     status with `==` or glob-imports one (`scripts/check_rust_rules.py`; D-590 lists the shapes it catches)
    src/service.rs   orchestration: transactions, calls to lower crates' api, audit rows; errors are a
                     `thiserror` enum per crate (no anyhow), mapped once in `server` to responses, never carrying a
                     `Redacted` value in `Display`
    src/handlers.rs  worker task handlers registered in server/src/registry.rs (timers and events)
    src/<feature>.rs one file per feature (most of `src/`); HTTP routes live in `server`, and `src/routes.rs` exists only in `payments` and `site`; T1016 adds a generated `MAP.md` that lists every file
    src/tests/       the crate's unit and property tests, one file per task, each declared by one `mod` line in
                     src/tests/mod.rs (a shared path); they see the crate's private items under `#[cfg(test)]`
                     and need no feature (D-481)
    templates/       Askama templates (checked when the crate compiles), served through askama_web; all
                     customer-facing words live in templates and message files, never in `.rs` string literals,
                     so the AI-smell scan sees them. A scan bans `|safe`, `escape = "none"` and a user value in an
                     href, src, style or script context. The `.vcf` contact card is not Askama: one function
                     escapes each field per RFC 6350 (backslash, comma, semicolon, newline) before it is written.
                     The shared layout of `docs/design/DESIGN_SPEC.md` lives in `app/site/templates/` and the
                     other crates reach it through `askama.toml` `dirs` (D-481)
    static/          CSS, fonts, images and `.ts` sources; `npm run build` (tsc) writes the `.js` beside each
                     source in the Docker build stage and before local and CI e2e runs (T173); the generated
                     `.js` is not committed (`npm run build` is `tsc --ignoreConfig --strict` over
                     `app/*/static/*.ts`); the image keeps only the `.js`, at `/srv/laftly/static/<crate>/`,
                     the `/static/<crate>/` paths templates load (D-1281); `server`'s `static_files.rs` serves
                     them with tower-http `ServeDir` under the security headers, from `LAFTLY_STATIC_DIR`
                     (else the image's folder in test and live, `app/<crate>/static/` in dev and CI), a year's
                     cache only for content-hashed names (T362, D-2633, D-3241)
migrations/          SQL files `0NNN_<slug>.sql`, NNN the owning task's serial position in the runner's order (D-485; gaps are
                     allowed, numbers only rise, and a number is frozen once applied to the test project, D-491), each
                     beginning `-- <module> (T###)`, `<module>` being the schema the migration touches (D-492) (line 2 when
                     `-- no-transaction` must be line 1), forward-only, each
                     tested; SQLx applies
                     any not yet applied in number order, including a lower number added later (checked, D-453).
                     On a fresh database the files run in number order, not task order; the architecture test
                     (`tests/integration/tests/architecture_migrations.rs`, T226) fails if a migration's number is
                     higher than that of a migration whose task depends on its own, whatever schemas they touch
                     (two tasks that may run in either order never fail), and each migration file names its
                     owning module in a leading comment (D-481, D-600); it also fails on dynamic SQL, which hides
                     a schema name from it: a `DO` statement, an `EXECUTE` that runs a string or a `format`/`quote_*`
                     call in a migration, or `DO`/`EXECUTE` in a query macro's SQL under `app/`, unless the file is
                     in the test's `DYNAMIC_SQL_ALLOWED` list with a reason (only 0019's role guard; a stale entry
                     fails too) (TD-SEC-36, T252, D-1677)
stand_ins/           Python fakes of Twilio, Stripe, Resend, Lob and the AI, served over HTTP by `stand_ins/server.py`
                     at the vendors' URL shapes, so the Rust adapters use the same client code everywhere (SEC-032)
tests/               the Rust test-layer crates integration, security and recovery (T168; integration in T175), each
                     reaching the app crates only through their `api` (package names and layout in `tests/README.md`);
                     every database test uses `#[sqlx::test(migrator = ...)]`, one fresh database per test (D-481)
twin/                the twin (Python) and its hard-failing gate, calling the Rust rules through rules_bridge
wargames/            the Phase 2 war games (Python, standard library): personas, scenario runner, chaos injectors and the
                     money reconciliation, driving the Railway test site's real entry points (T234, T235, D-1154)
```

Section 2's feature notes are in `docs/architecture/02-adapters.md`, `docs/architecture/02-ai.md`, `docs/architecture/02-businesses.md`, `docs/architecture/02-calls.md`, `docs/architecture/02-core.md`, `docs/architecture/02-intake.md`, `docs/architecture/02-jobs.md`, `docs/architecture/02-messaging.md`, `docs/architecture/02-ops.md`, `docs/architecture/02-payments.md`, `docs/architecture/02-picks.md`, `docs/architecture/02-portals.md`, `docs/architecture/02-quotes.md`, `docs/architecture/02-server.md`, `docs/architecture/02-site.md` (D-6022). New notes go here, below this line, until T885.

- SMS and web chat share the intake business phrase list (L-1645, D-7513). Scheduling questions stay on the homeowner path while provider offers receive the sign-up link.
- Web chat page AI hand-off (T1006, AI-029, AI-021, AI-004, INT-005, INT-021, PRIV-008, D-7308, D-7459): inside `intake::api::page_handing_off` (a scope of its own; the text path's `handing_off` hands off only texts) step 5's trade answer for the page sink writes the `ai_turn.<message>` marker, holds her scrubbed words and queues an `intake.ai_turn` backstop whose payload carries the chat session, and shows nothing from that step. `read_page(pool, (ai, env), session, &HandOff)` reads through `service::read_message` with `web_chat: Some(session)` (no call for an unverified code or before the consent record and area check; no connection held while the AI answers); `apply_page(tx, (session, vault), &HandOff, (pick, settings))` (`pick`: the `AiPick` of a reading sure of its trade, D-7596) runs on the caller's connection after `web_chat::lock_chat_page`, takes the homeowner lock, then shows nothing new (`None`) while a 911 text waits for SAFE, for a session gone, age-stopped or no longer this contact's and request's, or a number on the suppression list (`privacy::api::phone_digests`, `messaging::api::listing_key` and `still_unlisted`), or once the marker is taken or superseded; else claims it and runs `trade_check` with the page sink. Held words are purged on every apply outcome. A page backstop only purges the held words and leaves the marker waiting; SAFE's `ai_turn::claim_pending` claims every pending marker, purges its words and asks the trade question once. T1000 calls these three entries.
- Intake reads all eligible jobs for an opted-out pick reply under the homeowner lock after rechecking the request (L-1926, D-7526).
- Web chat AI turn (T1000, AI-029, AI-021, AI-028, AI-008, AI-023, INT-021, D-7271, D-7308): `server::chat_codes::ChatParts::rendered_turn` takes the pool (`site::api::ChatKeys::rendered_turn(&PgPool, ...)`; the site holds no connection for it). With the web process's one client (`ChatParts::with_ai`, set by `RouterParts::with_chat_ai` from `main`'s `shared_ai`) phase one runs `lock_chat_page`, the vault scrub and `web_dispatch_rendered_with_number` inside `intake::api::page_handing_off`, commits and releases its connection; `read_page` is awaited with none held; phase two takes a new transaction, `lock_chat_page` again (age stop, session, texting handoff), `apply_page`, commits, then renders both phases' replies. `intake::api::page_retry` makes a retried `POST` whose hand-off waits re-render with no call, apply or step, and an applied retry run with no hand-off. No client: one phase, AI-off, as before.

- Emergency screening (L-1673, INT-002, CALL-022) removes whole equipment phrases in English and Spanish before checking for hazards. A device name at the start of a longer word cannot hide a report of fire.
- Opt-out recovery (L-2219, L-2506, CON-035, CON-036) belongs to messaging. A carrier refusal ends the send. If the normal opt-out write fails, the help form and carrier handler can store a blind-index hold and enqueue its request ID together. The send gate respects the hold while the worker records the event. A later START preserves the earlier evidence and prevents replay from listing the number again. If neither write succeeds, the service raises an alert. The help receipt always gives STOP instructions without asserting that suppression succeeded.

- Intake holds the job lock from the final version check through email-only enqueue and commit (L-1726, D-7523).
- Calls (D-7538). The shared voice response formatter replaces XML-invalid characters before inserting text into TwiML.
- Verified fixes (L-1996, L-0711, L-1778, L-2723, D-7473). Intake records which property completed each request’s ZIP step. Licensing checks the request text separately from candidate labels. Businesses record applied class losses once per list date while rechecking offer eligibility. Payments report unresolved writes separately from differences in totals.
- Intake (D-7533). A page close locks the homeowner before the request, matching other page turns. It checks the open request and session while holding both locks.
- Verified fixes (L-1431, L-2168, L-0748, L-0658, D-7474). A payment-return task identifies the waiting job version and timer. Jobs checks older tasks through the core task key after the waiting pick is locked. Payments check refund attempts and timer deadlines again after provider calls. Messaging retains one safety-call allowance across a suspension until switch-on.
- Intake (D-7534). A held picture task queues one successor per parent task ID. Reclaiming that parent preserves the scheduled check.
- Safety call screening (D-7476) distinguishes CO compounds before folding punctuation. Locations and battery clues require whole phrases. The emergency text screen continues to check hazard stems.
- Intake enforces the single ZIP retry by checking request markers under the homeowner lock (L-1944, D-7514). Message arrival order cannot restore a spent retry.
- Intake (D-7535). The address step returns the cancellation explanation already queued by the close step. Only the close step queues it.
- Jobs records the first question set used for a job in `jobs.job_question_set` (D-7475). Intake supplies it and portals reads it through the jobs report API. Unrecorded versions remain unknown. Messaging serializes retention with contact activity and defers deletion during sends. Payment recovery verifies gross cents under the intent lock. Cancellation uses the locked job state, and voice callbacks preserve valid keypad symbols on retry.
- Privacy reads an update address and its status in one database snapshot. It audits the returned row before releasing the address. Messaging checks the row ID against the queued update (D-7512).
- Messaging (D-7477) separates drain leases from provider admission. A queued row can hold a lease. Sending reserves capacity. The latest uncertain usage survives backoff and drop separately from the first uncertain attempt, which controls the retry deadline. Apply migration 0245 with old workers stopped before starting updated workers. Intake binds consent to queued wording and checks replies across web and text. Licensing resumes from the same daily import.
- Messaging supplies both Eastern and Central clocks for Indiana 574 (L-2042, D-7516). Phoenix and Eastern still set the ordinary sending window.
- The HELP worker ends a permanently refused delivery and recognizes dropped email on replay (L-2156, D-7528).
- Worker alerts (D-7532). Each unregistered task kind can raise its own High alert. A task name outside the alert naming rules gets a fixed label and retains a distinct subject ID.
- The configured worker checks each minute for a missing email drain (D-7479). Core serializes this check by task kind with active leases and retries counting as scheduled work. A failed stale message settlement leaves the send claimed and delays only settlement. Intake locks the homeowner before the request. Quote admission releases its lookup connection before acquiring a counter connection.
- Licensing renders the translated agency name and date before inserting the license number verbatim on the card (L-2005, D-7515).
- Calls (D-7537). The masked dial response checks the callback text against XML 1.0 character rules before writing the attribute.
- For a caller notice, server supplies a picks release lookup to calls. The worker verifies the current release and locks its assignment until enqueue (D-7478). Businesses serialize emergency answers and first service-area writes. Portals distinguish unavailable verification from an incorrect code. Intake attempts each outstanding media cleanup, and the server alerts on final complaint-event failure.
- The messaging email drain checks for complete delivery markers within each field when it leases a row (L-2203, D-7517).
- Messaging (D-7536). The business notice log includes provider send failures when choosing the latest status for each message.
- Provider calls (D-7480). Sign-in mail returns the pool connection after admission and reacquires it for recording the outcome. Departure commits one opaque recovery task per removed card. The server registers its handler with the same detach configuration. The payment form serializes submissions through bank approval and the final status refresh.

- Payments constructs the nightly reconciliation task for both worker startup and recurring runs. The next 10 UTC determines its due time and daily key (L-0167, D-7521).
- Payments uses the payment method primary key to settle concurrent saves of the same card. Only the winning authorization persists (L-0777, D-7522).
- Privacy (D-7531). Stated-name rotation skips concurrent erasures and fills unused batch slots so a deleted name cannot signal completion while others remain.
- Businesses (D-7542). The daily pick retest worker releases member locks after each batch of up to 64 recipients.
- Verified fixes (D-7481). Payments reserves automatic evidence submissions and stores progress for open charge retries. Consent cleanup isolates failures by contact. The weekly check uses its scheduled week. Core records outstanding task deaths by day and kind. The worker restores alert checks independently of email delivery.
- Voice call plans require a callback with a host before Twilio form construction (L-2560, D-7520).
- Business texting eligibility validates all three filing strings for database-compatible text before beginning the filing transaction (L-2073, D-7527).
- Site (D-7539). The 404 banner cache uses the latest claim time to order completed reads.
- Verified fixes (D-7482). Webhook monitoring bounds outstanding writes. Read checks recover missing hours. License sweeps schedule their next day before processing and isolate individual failures. Alert email returns its connection before delivery. Core tracks task-specific alerts so the hourly check can recover missed notifications.
- Messaging serializes the prior listing check and suppression write with START under the phone lock, including portal requests (L-2216, D-7518).
- Charge recovery completes rollback on locked no-work results before the caller can wait for another provider page (L-0629, D-7524).
- Timer recovery classifies and revives each task under one row lock inside the audit transaction (L-2616, D-7529).
- Core (D-7540). Pool wait snapshots copy the acquisition statistics before inspecting the pool.
- Calls (D-7545). LINK replies read candidate PINs in the same statement that locks the live requests. The number of statements stays constant as pending lines grow.
- Server (D-7546). The local request log writer and nightly purge share the storage adapter’s resolved directory.
- Portals (D-7547). Business departure locks waiting picks first, then all affected jobs in UUID order before moving picks or withdrawing quotes.
- Portals (D-7548). Confirm always enforces the deadline and account rules. Only categories requiring an ROC license read the stored number and freshness record.
- Privacy (D-7549). Account deletion batches the authorized job IDs for photo removal and adds homeowner help request IDs only for message removal. Each returned object keeps its own deletion task.
- Messaging (D-7550). The email worker commits a pre-delivery drop and its required alert together, after verifying the queued lease.
- Licensing (D-7551). The ROC fallback batch includes prior lookup time and throttle delays when dating each subsequent lookup.
- Portals (D-7553). Data request link reuse checks the homeowner’s own request IDs against unused, unexpired links in two reads.
- Messaging (D-7555). The SMS worker retries a failed delay write once while the row is still queued and due, preserving concurrent claims and newer delays.
- Verified fixes (D-7483). Calls keeps dial evidence separately from audit delivery and commits each safety key with its effects. The chat code check gives back its database connection before provider work. Worker tasks stop at the earlier of their timeout and last confirmed lease expiry.

- Messaging skips the contact lookup for finished texts on retry exhaustion. The transactional write still checks for competing changes (L-2271, D-7519).
- Settlement uses the operations alert lock to keep one open missing-contact alert per pick during concurrent release retries (L-1540, D-7525).
- Business departure removes NUL characters from optional feedback before applying the character limit (L-2790, D-7530).
- Verified fixes (D-7484). Account notices and photo preparation release pooled connections during slow work. License standing checks isolate failures, signup keeps the committed binding and the health worker recovers interrupted observations from shared storage.

- Verified fixes (D-7485). Payments pages open-charge alerts. Messaging counts delivery outcomes by audience and serializes inbound retries with new messages from the same sender. Intake rechecks the first quote fallback and separates equipment terms from hazard descriptions.
- Verified fixes (D-7486). Intake retires stale card timers, quotes supplies the stored display number, messaging preserves receipt time and records missed scorecard breaches. Scrubbing and intake agree on school pickup wording.

- Verified fixes (D-7487). Portals validates expense grouping before cent conversion. Intake and privacy share age wording, including birthday and hedge forms. Intake checks explicit ranges before individual numbers and distinguishes clear heights after completed quotations.

- Verified fixes (D-7488). Intake keeps a problem report and transition together, rechecks START under lock and distinguishes age statements and negated emergency choices in their own readers.
- Verified fixes (D-7489). Intake distinguishes leasing requests and explicit cancellations. Licensing wraps the daily cursor at a date change. Messaging includes split clocks for Idaho and Quebec in quiet hours.

- Verified fixes (D-7490). Messaging checks quiet hours at handoff. Businesses and quotes share the core dollar parser. Quotes serialize Stripe answer filings while preserving the answer date.

- Verified fixes (D-7491). Messaging records pending settlement in messaging.send_cleanup. Payments owns expense submission identity. Businesses resolves the served terms before confirmation. Quote writes share the departure lock.

- Privacy (D-7541). Name detection reuses the end of the visible text when checking multiple sign-offs.
- Verified fixes (D-7492). Payments checks the current attempt before release. The worker watches the registered SMS chain. Privacy records pending deletion alerts through core task markers.

- Verified fixes (D-7493). Businesses rechecks signup and responder eligibility. Messaging links callbacks and sends under one lock and retries delivery reporting separately. Calls records stop receipts before suppression.

- Verified fixes (D-7494). Quotes serialize withdrawal with replacement. Messaging and licensing release database connections while waiting on providers.

- Verified fixes (D-7495 through D-7497). Catalog locks served choices. Intake ties eligibility to the current request. Portals reads quote state from one snapshot. Businesses rechecks coverage and locks before recording complaints.

- The owner digest reads open help deadlines through the ops API. Portals includes overdue requests in the same list as upcoming deadlines and displays the times in Arizona local time (D-7510).

- Ai (D-7543). The provider adapter passes the request ID through the server client on both success and HTTP failure.
- Verified fixes (D-7498 through D-7500). Payments checks report ranges and propagates ledger failures. Intake commits notifications and timers with their triggering writes. Messaging checks settlement ownership. Privacy processes local photo listings in pages.

- Portals uses the current phone list and texting availability to target text consent errors. Only a rendered checkbox can receive a summary link. Businesses still owns the consent write (D-7509).

- Intake (D-7544). Withdrawal errors preserve the audit category through both cancellation paths.
- Verified fixes (D-7501 through D-7503). Businesses and quotes batch historical lookups. Server records admission time separately from business time. Portals retains unsent drafts on repeated reply presses.

- Payments computes net per paid introduction in wide integer cents and narrows only the final quotient. Portals displays the optional figure without recomputing tax or deductions (D-7511).

- Verified fixes (D-7504 through D-7506). T1024 owns the leave reason check. Intake preserves pending job text links and accounts for newly opened requests. Businesses serializes mailbox changes and checks current recipients.

- Verified fixes (D-7507). Quotes supplies confirmed wording and structured price ranges together for the homeowner download. Portals masks free text and formats the recorded amounts. AI validates the terms link at the write boundary and shares that rule with the owner form.

- Test clock (D-7585). In a test-control build, an advance waits until no task holds a live lease, then jumps under a lock on `core.task`. A jump therefore never cancels a handler mid-send. Core logs a lease lost while a handler runs.
- Verified fix (L-1521, D-7552). Server renders the pilot scorecard on the minutes POST connection after the week is saved or refused.
- Pilot scorecard pre-launch (L-0530, D-7556; OPS-039): when `now` is before `ScorecardInputs::pilot_start`, `portals::scorecard::owner_scorecard_page` renders a pre-launch state, skips the reversed pilot window and every color, and still shows the weekly minutes form. At the launch instant the page shows week 1.
- The quote page treats the numeric `choose` hint and the language as independent display inputs. Invalid hints leave the last numeric choice intact. Neither input records a pick (D-7508).

## 3. Modules, what each owns, and its tables

Each module owns its files and its tables, and no module reaches into another's tables (`BUILD_BRIEF.md:126`). Each module's tables live in a Postgres schema named after it (D-091). "Calls" lists the lower crates whose `api` it may use, which are exactly the path dependencies in its `Cargo.toml`; `core` is always allowed and is not repeated.

| Module | Owns (`BUILD_BRIEF.md:128`–`BUILD_BRIEF.md:146`) | Tables (schema-qualified) | Calls |
|---|---|---|---|
| `ops` | Alerts, pause switches, safe mode, status banner, web-and-email mode, audit log (decisions and records only: every page that shows `ops` figures is a `portals` page, every email or call `ops` wants sent is a `messaging` handler on a `core.task` event, D-491); which alerts push to Casey's phone, the 9 a.m. and 3 p.m. daytime batch push (OPS-032) and the weekly digest of everything else; safe mode only from pushed alerts; the safety-voice-call setting, off until a TCPA attorney's written approval is recorded (CALL-019); web-and-email mode able to run the whole service (TXT-034); the business-texting switch and the filed written answer it needs (TXT-035); alerts to Casey by email and, for critical safety alerts, a call (OPS-035); help requests: HELP auto-answers (CON-034), one HELP notification per request to the alert address with hourly and daily limits, the owner help page and its screened reply box, and the business "Get help" form (OPS-036, BIZ-047, D-348); the sending-limit alert (OPS-004, D-351). `ops` is layer 1, so it never sends or reads anything itself: it records alerts and help requests as rows holding IDs only and enqueues `core.task` events, and the handlers of `messaging` (alert emails, HELP notifications, Casey's critical call through the voice adapter) and `portals` (the owner help page, the scorecard page reading `payments::api` and `intake::api`) do the sending and reading; a homeowner's help-message text lives in `privacy.message_body` and `ops.help_message` holds its reference (PRIV-001, D-482) (D-218, D-219, D-275, D-277, D-278, D-297, D-303, D-314) | `ops.audit_log` (append-only), `ops.alert`, `ops.alert_ack`, `ops.push_item` (OPS-032's non-alert push items, T204, D-4044), `ops.pause_switch`, `ops.switch_history`, `ops.safe_mode`, `ops.status_banner` (built by T279, D-1843), `ops.help_request`, `ops.help_message` (IDs and a `privacy.message_body` reference, never text), `ops.not_a_fit_answer`, `ops.minutes_entry` (T158, D-493) | — |
| `adapters` | One interface per vendor; real, sandbox and stand-in implementations chosen by configuration | none | — |
| `catalog` | Categories, job types, license rules, fee rules, feature switches (fee mode, category on/off) and numeric settings | `catalog.category`, `catalog.job_type`, `catalog.license_rule`, `catalog.fee_rule`, `catalog.setting`, `catalog.setting_history`; markets as reviewed data and job locations by ZIP centroid (INT-048, T248, D-1518): `catalog.market`, `catalog.market_town`, `catalog.zcta_centroid` | `ops` |
| `privacy` | The plain-code scrubber; the contact vault (field-level encrypted); the inbound reader that is the only code to see raw homeowner text (section 8); retention and purge jobs; photos | `privacy.contact`, `privacy.contact_index` (blind index), `privacy.message_body` (scrubbed homeowner message text, and scrubbed help-request text from a business text or a help email, T151, D-4044; owner-only read, cut at 30 days), `privacy.photo` (each photo's job, key version and storage key only; the encrypted photo bytes are in object storage behind the `storage` adapter, never in PostgreSQL, PRIV-023), `privacy.retention_hold`, `privacy.purge_run`; `privacy.business_mailbox`, `privacy.business_mailbox_index` and `privacy.staff_phone` (each business member's sign-in address by mailbox ID and texting phone by line ID, sealed, with the address's blind index; not homeowner contact fields, T412, D-3262) | `adapters`, `ops` |
| `ai` | Request reading through the AI adapter, and quote summarizing only while the owner setting "AI quote summaries" is on (off by default and at launch, PICK-003, D-373); strict schemas; accepts only `ScrubbedText`, homeowner and business quote text alike (AI-002) | `ai.reading` (fields only, no personal details), `ai.call_stat` | `adapters`, `privacy` (the `ScrubbedText` type only), `catalog` (the open trades for AI-005 and the CARD-010 restricted-word list, D-492), `ops` |
| `messaging` | Outbox and inbox (never send twice); templates in English and Spanish; quiet hours; opt-out keywords and the one suppression list fed by every channel (text, help email, email replies, help form, portal switch, owner-recorded requests) and checked before every text and automated call (CON-035, D-372); the sender directory (which numbers are business phones); delivery tracking; email and letters; the business-notice fan-out by each business's chosen channels (email by default; text or both only while business texting is on), every channel of one notice sent or held together, and email bounce and complaint handling (BIZ-019, BIZ-040, QH-005, D-307, D-308); one fixed sender name and address for business notices (SEC-025); the open-cards email at up to two times a day, with a waiting pick first (CARD-022, D-380; its lines come from `quotes::api` and `picks::api` through the `core.task` event that `quotes` enqueues, since `messaging` is below them, D-482), and the monthly missed-card account email (CARD-022, BIZ-044, D-330, D-331); the email footer with the LLC postal address and "Manage email notices" (SEC-028); the email-limit deferral of non-urgent emails above 90% of the daily limit, nothing dropped (OPS-038, D-381); no homeowner details in any business text (TXT-036). Business notices arrive with their recipients resolved: the enqueuing module (`quotes`, `picks`, `businesses`) looks them up through `businesses::api::notice_addresses` and puts opaque address IDs in the event payload, and `messaging` sends to what it is given, never calling `businesses` (D-491) | `messaging.outbox`, `messaging.inbox` (scrubbed homeowner text and flags; business text as sent), `messaging.sender_directory` (blind-indexed business and staff phones), `messaging.delivery_event`, `messaging.opt_out`, `messaging.opt_out_event`, `messaging.email_outbox`, `messaging.email_event`, `messaging.letter`, `messaging.mode_state` (texting switch, number suspension and launch channel, append-only, T279, D-1843), `messaging.inbox_contact` (each inbound text's vault contact, written once by `on_inbound_text`, the CON-022 five-year clock's inbound half, T321, D-3155), `messaging.webhook_event` | `adapters`, `privacy`, `catalog`, `ops` |
| `payments` | Stripe customers, optional saved cards, card authorization, on-session Confirm-and-pay charges started only by the business's press on the Confirm page (FEE-014, FEE-036, D-365), the one off-session exception being the optional auto-confirm charge on a quote the business ticked, offered only while Stripe's written answer is filed (PICK-048, D-401), the money view's set-aside and manual expenses outside the ledger (FEE-046, D-410), refunds, disputes, the per-charge evidence record (FEE-042), free first wins, the ledger, nightly reconcile | `payments.customer`, `payments.payment_method`, `payments.card_authorization`, `payments.intent_start` (when a pick's PaymentIntent create was first started, written before Stripe is called and never changed, FEE-047, D-7671), `payments.charge_attempt`, `payments.charge_evidence` (append-only), `payments.charge_three_ds` (each charged pick's 3-D Secure result as a boolean only, unknown read as false, T405, D-3118), `payments.ledger_entry` (append-only), `payments.refund`, `payments.dispute`, `payments.free_win`, `payments.webhook_event`, `payments.reconcile_run`, `payments.expense` (Casey's manual expenses list, FEE-046, never in the ledger; D-491), `payments.fee_terms` (the one row of fee terms in force, written by `switch_fee_mode`, T287, D-1871), `payments.pick_fee` (the fee fixed at each pick, written once by `picks` through `payments::api` in the pick's transaction, FEE-005, T287, D-1871), `payments.reconcile_open` (charges the nightly reconcile could not settle yet, retried until settled, T288, D-1872) | `adapters`, `privacy`, `catalog`, `ops` |
| `licensing` | Agency daily lists; live lookup at pick; other agencies; the city license list; handyman rules | `licensing.list_import`, `licensing.agency_record`, `licensing.city_license_entry`, `licensing.business_license`, `licensing.license_check` | `adapters`, `catalog`, `ops` |
| `businesses` | Sign-up, identity chain, job-type checklist, towns, tags, business consent records, pause rules (including PAUSE and BUSY, D-198), staff phones, team members and their roles (D-191), complaints and business replies (D-200), the channel preference and verified notice emails (BIZ-036, BIZ-040, SEC-024, D-307, D-312); the sign-up deliverability check with a sample card, backup notice addresses, the "Emergency emails at any hour" switch with its test emergency email, and the "reply OK, star, add to contacts" step; no automated-call consent is stored since no business is ever called (BIZ-037, BIZ-039, BIZ-042, BIZ-043, CON-019, D-328, D-329, D-344, D-346, D-352) | `businesses.business`, `businesses.town`, `businesses.service_area` (base ZIP and radius, BIZ-058, T248, D-1518), `businesses.job_type_choice`, `businesses.tag`, `businesses.staff_phone`, `businesses.team_member`, `businesses.consent_record`, `businesses.identity_attempt`, `businesses.signup_review`, `businesses.pause_event`, `businesses.complaint`, `businesses.channel_preference`, `businesses.email_verification` | `licensing`, `payments`, `messaging`, `catalog`, `adapters`, `ops` |
| `jobs` | The job lifecycle state machine (section 6); job numbers; status history; quote-page token hashes; private feedback and its share tick and removal reasons (JOB-017, T230, D-493) | `jobs.job`, `jobs.status_history`, `jobs.job_number`, `jobs.feedback`, `jobs.job_facts` (append-only narrowing rows of each job's category and candidate job type codes, T339, D-2330, D-3112) | `messaging`, `catalog`, `ops` |
| `calls` | Masked numbers from a pool, PIN routing, call sessions, call logs (never recorded), built on standard programmable voice, never Twilio Proxy (CALL-021, D-296) | `calls.number_pool`, `calls.call_session`, `calls.call_log`, `calls.call_start` (each call's start by parent CallSid, T262, D-1836), `calls.webhook_event`, `calls.safety_switch` (the owner-portal safety voice call switch with Casey's attorney approval, append-only, T407, D-3134) | `businesses`, `privacy`, `messaging`, `adapters`, `ops` |
| `quotes` | Who receives each job card, and the cards themselves; quote intake and parsing, including the required quote facts, pre-filled per job type from the business's last answers (D-233, D-283); eligibility rules; arrival order; original wording beside any summary | `quotes.job_card`, `quotes.quote`, `quotes.quote_bounce`, `quotes.quote_facts` (each quote's PICK-040 facts, T406, D-3134), `quotes.job_description` and `quotes.shown_card` (a job's scrubbed describing words and each card shown or released, with its digest, category and candidates, kept 3 years under PRIV-008, T411, D-3189) | `jobs`, `businesses`, `licensing`, `catalog`, `ai`, `privacy`, `messaging`, `ops` |
| `picks` | Pick by code; contact-method choice; confirm window of 4 business hours by email alone, counted from when the pick email is sent, with a reminder every business hour, each carrying the Hold link, the last one marked "Last reminder" (PICK-019, PICK-037, D-345, D-380); the homeowner's end-time and lapse re-pick texts (PICK-045, PICK-046); EMERGENCY pick emails, at night only to people with "Emergency emails at any hour" on (PICK-037, D-346; the EMERGENCY card email itself is `quotes`' card content, CARD-021, sent through `messaging`'s fan-out, D-482); no automated call to any business phone (BIZ-039, D-344); payment hand-off; release of contact details (portal and email only, PICK-024); losers notified | `picks.pick`, `picks.code_attempt`, `picks.release`, `picks.confirm_reminder` | `quotes`, `jobs`, `payments`, `calls`, `businesses`, `licensing`, `privacy`, `messaging`, `adapters`, `ops` |
| `intake` | Inbound SMS and web chat routing (from flags and `ScrubbedText`, never raw homeowner text); conversation state; homeowner consent; the one 911 text and its keyword list for gas, a CO alarm going off, smoke or fire, sparking or burning electrical, a downed power line and a person or pet hurt or trapped (INT-002, INT-004, D-436, D-7690); the one intake order (INT-043); photos, inspiration pictures and concept images (INT-044 to INT-046), photo checks running on Laftly's own server, never an outside AI, until zero retention (D-432); category matching; homeowners and properties | `intake.homeowner`, `intake.property`, `intake.conversation`, `intake.consent_record`, `intake.intake_answer`, `intake.emergency_event`, `intake.recruiting_demand`, `intake.golden_result` (OPS-040, T156, D-493), `intake.web_chat_session` (IDs, a key digest and times only, T103, D-4044); `intake.conversation.request_source` records how the request started (INT-047, T103, D-493, D-4044) | `picks`, `quotes`, `jobs`, `businesses`, `ai`, `privacy`, `catalog`, `messaging`, `ops` |
| `recovery` | Backup checks, the restore drill, replay with derived IDs | `recovery.backup_check`, `recovery.restore_drill`, `recovery.replay_run`, `recovery.replay_item` | the `api` of every module in layers 0–7 |
| `portals` | Homeowner page and portal, business portal, owner portal; their sign-in, sessions and second factors; the business action pages and signed single-purpose links in business emails that replace text keywords (BIZ-038, SEC-025, D-309), which act only from the page's button, never on opening (SEC-026), with Quote links that need no session, Confirm by link plus a Verify code, and the shared-inbox switch (SEC-004, SEC-027, D-333); the per-job notice log (BIZ-045, D-332); no service worker until the later app phase (BIZ-041) | `portals.session`, `portals.login_link`, `portals.code_try` (numbered code-check reservations, T272, D-1837), `portals.known_device`, `portals.owner_credential`, `portals.passkey`, `portals.totp_secret` (encrypted), `portals.recovery_code` (hashed), `portals.action_link` (hashed) | the `api` of every module in layers 0–7 |
| `site` | Public website in the daylight-and-evergreen look of `docs/design/DESIGN_SPEC.md` (D-3331); the web-chat page | none (web-chat text goes to `intake`) | `intake`, `catalog`, `ops`, `payments`, `businesses` (D-491) |

`core` owns `core.task` (the task queue and timers) and `core.rate_limit` (D-090).

Twelve v9.3 record types map onto these tables (`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:79`–`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:96`): Contact → `privacy.contact`; Homeowner, Property → `intake`; Request → `jobs.job`; Photo → `privacy.photo`; Contractor → `businesses.business` plus `licensing.business_license` and `payments.customer`; Job card, Quote → `quotes`; Pick → `picks.pick`; Ledger entry → `payments.ledger_entry`; Message → `messaging.outbox`/`messaging.inbox`, with homeowner message text in `privacy.message_body`; Alert/audit → `ops`.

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
2. **Events go up, calls go down.** When a lower module must tell a higher one something (Stripe says a charge succeeded; an inbound text arrives; a license lapses; an alert is raised), it enqueues a `core.task` with an event kind and IDs only, never personal details. `app/server/src/registry.rs` (`register_handlers()`) registers which module's handler runs for each kind (D-481). No module imports a higher one.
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
- **Task queue:** `core.task` (kind, IDs-only payload, `run_at`, attempts, lease, unique dedupe key). Workers claim with `FOR UPDATE SKIP LOCKED` (`attempts < max_attempts`, lease expired or null, ordered by `run_at`, the lease end computed in Rust from an injected clock), finish or fail with the lease owner in the `WHERE` (fencing: a stale owner's finish returns false), hold a lease that is renewed at half-life, and a crashed worker's lease expires so another picks the task up; `register_handlers()` returns the registry, which tests hold in a `OnceLock` (D-488); the trial of D-491 measured 100 tasks of 20 ms across two workers in 1.0 s and about 350 to 400 instant tasks per second, each exactly once. Every handler first re-checks the current status and does nothing if things moved on (JOB-006). The worker is one Tokio runtime running a claim loop of fixed concurrency (a `JoinSet` behind a semaphore), a poll interval with backoff, lease renewal for long handlers, a per-handler timeout, and nightly jobs inserted under date-derived dedupe keys so several replicas never double-run; on SIGTERM it stops claiming, drains within the host's grace period and releases its leases; `web` uses `axum::serve(...).with_graceful_shutdown` (D-481). Timestamps are `timestamptz` read and written through `jiff-sqlx` (D-481).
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

Moved verbatim to `docs/architecture/07-adapters.md` (the runner's logic paragraph: `docs/architecture/harness-runner.md`) (D-6022). New notes for this section go here, below this line, until T885.

- AI-001, AI-009, SEC-001, SEC-002, SEC-032 (T298, D-2065): `ai` (Claude API) adapter defaults to loopback stand-in in dev/ci/test, exact Claude HTTPS API in live; API mode is allowed in test/live only, with a missing live key producing an explicit AI-off endpoint. Both use `AiAdapter`; T299 wires the selection.

- Stand-in picture texts (D-6232, T915; INT-044, SEC-041): `/_stand_in/twilio/inbound` with `picture_fixture: true` and `media` a nonempty list of `image/png` stores a deterministic synthetic 640x480 RGB PNG (`stand_ins.twilio.fixture_png`, standard library only) per picture, sends `https://api.twilio.com` plus the media path as `MediaUrl{n}` and signs those final fields over the request's `url`; any other flag or media value is a 400 that changes nothing, and an absent or false flag is the legacy local URL and placeholder bytes. `TwilioPictureMedia::fetch_media` first asks `TwilioSms::fetch_stand_in_media`: `None` outside stand-in mode (sandbox and live keep `privacy`'s `fetch_twilio_media`); in stand-in mode the read runs only with `core::test_control` compiled, a Dev or Ci environment (`TwilioConfig::environment`) and the API base exactly `http://127.0.0.1[:port]/twilio`, and only for this account's exact canonical media URL with hex `MM`/`SM` and `ME` SIDs; it GETs the configured root (never the URL's host) with Basic auth through the no-redirect, no-proxy vendor client, read by `read_capped` under `FetchPolicy::twilio_media` (10 MiB, 20 s); anything else is a typed `FetchError` with nothing sent.
- Outbox sender quiet-hours seam (D-6241, D-6245, T923; QH-001, QH-003): `messaging::api::WindowCheck` is the function type `fn(&AreaCodes, &Outgoing, Timestamp) -> Result<Decision, QuietHoursError>` the outbox sender judges each row's number with at its send instant; `OutboxSender` holds `rules::retry` by default and `OutboxSender::with_window` swaps it for a test's fault-injecting function (the composition in `server` never calls it). A `QuietHoursError::Zone` holds the row `RETRY_LAST` and is retried; only an unknown area code or a non-North-American number expires it.

- Pick email Confirm link (PICK-037, PICK-050, BIZ-043; D-6494, D-6678 to D-6682, T994): `messaging::api::SendChecks::pick_email` (default `None`) is the seam; the server composition binds the mailbox to its member through `businesses::api::notice_mailboxes`, mints the Confirm link with `portals::api::mint_action_link` (that pick, business and member, from the send to the "Accept by"), and names the fee Confirm would charge now (the stored `payments::api::pick_fee`, or 0 for a fee-free job type, a free first win or a repeat customer, from `portals::api::decide_at_confirm` run in an always rolled-back transaction, as the Confirm page's own check) and the town and job type from the sent card (`quotes::api::sent_card`, `catalog::api::category`). No link: no email to that mailbox. The text keeps its template.

## 8. Contact vault data flow

Moved verbatim to `docs/architecture/08-contact-vault.md` (D-6022). New notes for this section go here, below this line, until T885.

- D-6216 (T922): besides `privacy`'s reader, the inbound route runs `messaging::api::detect_opt_out` on the raw `Body` before the scrub and passes on only its verdict (`messaging::api::on_received_read`), never the raw words, so a hidden character the scrub drops or an address answer cannot hide a revocation; this narrows D-868 and section 3's "only code to see raw homeowner text" (wording left for a plan change).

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

Moved verbatim to `docs/architecture/09-environments.md` (D-6022). New notes for this section go here, below this line, until T885.

## 10. Off-database records and recovery

Moved verbatim to `docs/architecture/10-off-database-records.md` (D-6022). New notes for this section go here, below this line, until T885.

## 11. Pinned stack versions

Moved verbatim to `docs/architecture/11-pinned-versions.md` (D-6022). New notes for this section go here, below this line, until T885.

## 12. Keeping this file true

Moved verbatim to `docs/architecture/12-keeping-this-file-true.md` (the rules) `docs/architecture/harness-runner.md` (the runner bullets) and `docs/architecture/harness-checks.md` (the CI, smoke and plan-check bullets) (D-6022). New notes for this section go here, below this line, until T885.

- Kept blocked and stopped work (D-6020, D-6023, T881): finish's `_keep_wip` also keeps a `stopped` head (the safety hand-in, `SAFETY_HAND_IN` alone or followed by `; `) and a `blocked` one (any BLOCKED ending that used an attempt; a permission block keeps nothing), even when origin had the task branch or the attempt continued a WIP, if the head is ahead of `wip_claim.remote_sha` or `wip_claim.continued_sha` (`wip.descends` in `env.root`); `wip_used` no longer stops a keep or an offer, `plan_gap` and `blocked` WIPs are offered after a `--plan-fix` requeue, and the plan-gap outbox item names the kept ref and sha.
- Continuing kept work over origin's branch (D-6020, D-6042, T882): `prepare_branch` (`runner/github_env.py`) also continues a `wip_continue` head when origin has the task branch, through `_over_origin`: if the task is no resync, origin's tip of the WIP ref is the recorded sha (`_wip_tip`) and origin's task-branch tip is an ancestor of it, the branch starts at the WIP head with main merged in (`_wip_start`: `base` "wip", `continued_from`, `wip_sha`) and keeps origin's tip as `remote_sha`, so the next push fast-forwards; the pull request and auto-merge rules run first as before. A WIP that does not descend, a gone or moved ref or a main conflict runs the usual origin path with `wip_dropped` naming why; a resync records "a resync never continues a WIP".
- Workflow and script checklist (D-6020, D-6055, T883): in the session prompt of `.github/workflows/backup-runner.yml`, step 3 tells the worker and every fix-round worker, and step 4 tells the reviewer to check (a miss being a finding), word for word, when the task owns or changes a path under `.github/workflows/` or `scripts/` or a `*.sh` file, to keep every tool's exit code, fail on errors a tool reports, and never count a skipped, missing or flaky result as passed; `tests/test_session_checklist.py` pins only those two sentences.
- Goal-length cap (D-6020, D-6055, T883): `scripts/gen_prompts.py --check` prints each goal's length in characters beside its token estimate and fails a QUEUED task (`kit/state.json` on `origin/claude/kit-state` via `git show`, or `--state PATH`; a task the state does not list counts as QUEUED) whose goal is over `GOAL_CAP_CHARS` (5500) and longer than on `--base` (default the merge base of `HEAD` and `origin/main`, so a branch behind `main` never counts `main`'s later trims as its own growth, D-6056; no merge base only reports); a malformed state or plan entry without an id is skipped; an over-cap goal that did not grow is a `WARN` line, and an unreadable state or base only reports. Rendered prompts do not change.
- Runner smoke at every hand-in (D-6021, D-6063, T884): `--after` (`runner/__main__.py` `after`) gives every hand-in with a hand-off file the runner's own full smoke of its head (`after_smoke_record`, then `GitHubEnv.after_smoke` unchanged: detached, `smoke_pending` until a verdict, a red held once as `smoke_red`, then `tests_failed`), the first round too; no hand-off file passes no record. `write_handoff` adds `smoke` {`sha` the last `smoke_runs` head the claim was judged on, `source` the env's `smoke_source`, `log` this job's `smoke-pre.log` beside `target/smoke` when its result is for that sha, else ""} (`handoff_smoke`). Session steps 3 and 5b tell every worker to skip the smoke; steps 3c and 4c no longer run it. Verdict, outage and environment (D-6089, T910): `_after_smoke_verdict` reds every finished smoke exit but 0, a signal too (smoke.sh runs `set -euo pipefail`), and lets through only a timeout (124 or `timed_out`) or a run that ended with no result; a submitted hand-in whose main read (`_read_main`: `main_head()` with its fetch held to `MAIN_FETCH_TIMEOUT`, 30 s for both token tries through the `HANDIN_FETCH` deadline; a `TimeoutExpired` or `RuntimeError` is an unread main, D-6103) is empty re-reads main after each of `MAIN_REREAD_WAITS` (10, 20, 40 s; `MAIN_REREADS` is their count, `SMOKE_POLL` unchanged) (`_handin_main`, after the D-551 missing-branch guard), then returns `vendor_outage` (`MAIN_UNREAD`: no gate, no smoke, nothing pushed, attempts unchanged, the transcripts' usage kept); `run_command` gives the pre-hand-in gate's child (`_gate_call`: only `bash <path ending /prehandin.sh>` after an optional `env K=V...` prefix, D-6103; the same test `_timeout_for` uses) `_gate_env()`, the session's env without `SMOKE_DROPPED_ENV`, which now also names `ACTIONS_ID_TOKEN_REQUEST_URL`, `ACTIONS_ID_TOKEN_REQUEST_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN` and `ANTHROPIC_API_KEY` (D-6103), so the smoke drops them too. Tests: `tests/test_runner_handin_smoke.py`, `tests/test_runner_after_smoke.py`.
- Merged-PR hand-over and per-binary test limit (D-6129, T914): the gate step "Hourly tick hands over to a dispatched run (D-518)" (`id: tick`) of `.github/workflows/backup-runner.yml` now also runs for a merged pull request (ref `refs/pull/<n>/merge`, which cannot save the cache): it dispatches exactly one `gh workflow run backup-runner.yml --ref main -f lane=$LANE` on the lane the gate picked (D-723) and writes `run=false`; a failed dispatch writes nothing and the cycle runs in this job as before (fail open, only the cache save lost). The schedule lines are unchanged. `scripts/smoke.sh` exports `CARGO_TARGET_<HOST_TRIPLE>_RUNNER` as `scripts/test_timeout.sh` right before its unchanged `cargo test --workspace --locked`; that script runs each test binary under `timeout --kill-after=10 300` with `--foreground` (the binary stays in the smoke's process group, so the runner's group kill of a stopped smoke ends it, D-6130), retries once only on 124 or 137 (printing the binary and the limit), returns every other status at once, and lets `TEST_TIMEOUT_SECS` (1 to 299) only shorten the limit. A hang now costs about 600 s, not the 2,100 s pre-smoke cap. Tests: `tests/test_runner_pr_handover.py`, `tests/test_smoke_timeout.py`.
- Quiet worker commit proof (T897, D-6041, D-6117, D-6501): rule (b) (`runner/review_proof.py` `authorship_problems`, via `_quiet_proven`) also accepts a non-merge commit with one exact-subject HEAD reflog commit/amend entry (`git reflog --date=iso-strict`), a unique subject since branch start, and a named worker-only (no path also a `--reviewer-agent` one, resolved) assistant Bash `git commit` call (optionally after one `cd <absolute path> && ` whose path resolves to the checkout's `git rev-parse --show-toplevel`, looked up only when such a prefix is present, D-6503, and before a `| head -1`) whose message subject matches, with exactly one successful tool result (for the `| head -1` form, which exits with head's status, the result text must also be empty or Git's `[<branch> <sha>] ` line, D-6502), at most 300 seconds before the reflog entry. Call times are floored to whole seconds; the first commit entry in reflog order at or after the call must be the target, including same-second ties. Anything unreadable or ambiguous gives no proof; plain commit lines remain the rule. Tests: `tests/test_runner_quiet_commit.py`.
- Reviewer doc-only fix (D-6021, D-6091, D-6092, D-6076, T886): `runner/review_proof.py` `doc_fixes` takes a reviewer's one commit as a doc fix when that reviewer's own text tags each changed path `DOC-ONLY: <path>:<line>` before the commit's `[<branch> <abbrev>]` line, the commit's first parent is in a `--worker-agent` transcript and `doc_only` passes: one parent; only same-mode (100644 or 100755) `M` edits of existing `.md` files (`--no-renames`, no binary), at most `MAX_DOC_LINES` (10) added plus deleted lines; and, by main's and by the parent's `kit/tasks.json` and `scripts/check_plan_lock.py` (via `git show`), each path owned by the task or a shared path under `docs/` or `app/` (or a crate `NOTES.md` beside a shared `CLAUDE.md`), never `docs/architecture.md`, a test, protected or locked (`wip.blocked_paths`), nor compiled in by a Rust file (`compiled_in`: `git grep -lE` over `RUST_DIRS`, then `scripts/check_include_paths.py`'s patterns, held equal by `tests/test_runner_doc_fix.py`; only an exact file match refuses, since a resolved folder such as the root or `app` is a run-time base). Anything unreadable refuses. Rule (a) then counts that reviewer's approval of the head when a tool result holds the head after its commit line; rule (b) passes the commit. The session prompt's step 4 gives the findings-round reviewer the rule word for word; step 5 then runs with no `--outcome`.
- Over-budget and suites-failed outcomes (D-6028, D-6089, D-6101, T889): `runner/cycle.py` `_after_worker` turns a session outcome `over_budget` into `record_over_budget`: the attempt counts and the task is BLOCKED at once, below or at `MAX_ATTEMPTS`, with a reason opening `over budget` and the session's `--log` kept as `last_failure`; `_free_marks` marks its history row `over_budget: true`. After `_keep_wip`, `finish`'s `_ending_outbox` writes either the plan-gap item or `T###-over-budget-a<attempt>` (the attempt, this attempt's last progress note, a WIP kept by this attempt only); a second stop (an earlier `requeues` `was` opening `over budget` or a marked history row) says a split or plan fix is due, advice only. `plan_fix_precheck` lets an over-budget BLOCKED task through with attempts left; plain `--requeue` still refuses it. FIX-MAIN's `over_budget` is an ordinary failure (no BLOCKED, no item). The outcome `suites_failed` (T888's second red hand-in suite) counts as `tests_failed`, and `_ending_kind` keeps its head as kind `review` with no reviewer evidence; an `over_budget` head is kept as the existing `blocked` kind; every keep still passes `_wip_refusal`.
- Worker attempt budget (D-6028, D-6035, D-6101, D-6103, T887): `runner/budget.py` (standard library) measures the worker side of an attempt, never the worker: every `~/.claude/projects/*/*/subagents/agent-*.jsonl` not present at the claim (the hand-off's `budget.before`, written by `write_handoff`) and not a reviewer's (an assistant Bash call that ran `python3 -m runner --renew --role reviewer`, by shell tokens with operators such as `;`, `&&` and `|` split off, D-6111; the ids stay in `budget.reviewers`), counted from scratch on each read over finished lines only, as `role_reading` counts tokens and turns. Caps: soft 8M tokens or 80 turns, hard 12M or 110; a task's `budget.attempt_tokens` or `budget.attempt_turns` int above the default hard cap sets the hard cap and soft `max(default soft, hard*2//3)`; anything else is ignored. A renewed lease of the claiming session (`runner/__main__.py` `renew`, result unchanged) also prints `budget: ok|wrap_up|stop <tokens>/<turns>` (`budget_report`); a `stop` is latched as the hand-off's `budget_stop` with the attempt and stays `stop`; an unreadable transcript prints `budget: unknown`, or `budget: stop` once latched (the latch wins, D-6111). `--after`'s `budget_outcome` turns the safety hand-in's `tests_failed` into `over_budget` when latched (`usage_limit` > `api_error` > latched stop > `tests_failed`), and `hold_hand_in` never holds an `over_budget` hand-in. The session prompt (`backup-runner.yml` steps 3, 4, 4c, 5, 6) has workers act on the line (wrap up; stop and return), renews after each worker returns, starts no worker past `stop` and ends the attempt `--outcome over_budget`; the cap is cooperative and no job is cancelled.
- Hand-in suites (D-6028, D-6101, D-6103, D-6139, T888): `runner/handin_suites.py` runs `tests/e2e` and the Ally suite on a worker's committed head when main's E2e/Ally rule matches it: the one `grep -Eq` of `.github/workflows/a11y.yml`'s `id: changes` step, read with `git show <main>:` at run time and run by the real `grep -Eq` over `git diff --no-renames --name-only main...head`; an unread main, rule, diff or grep exit 2 runs both. The run is a detached `python3 -m runner.handin_suites` child from the runner's checkout (its own session, a detached worktree of the head under `$TMPDIR/runner-suites`, E2e then Ally, each with `scripts/prehandin.sh --ally`'s `pg16_path` and `ally_ready` set-up and `npm run build`, without `SMOKE_DROPPED_ENV`), 540 s per runner call and 30 minutes in all; verdicts `green`, `red`, `flaky`, `timeout`, `unavailable`, kept per suite with the head's SHA in the hand-off's `suites` record. `python3 -m runner --suites` (before the review, inside `after_handoff`'s lease and IN_PROGRESS checks, never finishing) and `--after`'s `res_for` (`suites_first`, only for a `submitted` hand-in on a real `GitHubEnv` outside a dry run whose hand-off names the task and whose task branch exists locally) answer `suites_pending` (quiet, no log row), `suites_red` (held once; spec names and the last 150 redacted rows kept as `suites_log`), `suites_failed` (any red after that fix round: `collect_result(task, "suites_failed", ...)`), else today's `collect_result`. A new head reruns only suites without a finished non-red result. The workflow step "Stop the hand-in suites before the cache save" stops the child (`handin_suites.stop`). Tests: `tests/test_runner_handin_suites.py`.
- Chance re-run (D-6074, D-6086, D-6101, D-6103, D-6152, T908): `runner/chance_rerun.py` (standard library, pure) holds the log-row cleaning (`clean`; `ANSI`, `CONTROL`, `LOG_STAMP`, which `runner/github_env.py` imports) and `locations`/`marks`/`decide`. `GitHubEnv.pr_for` on an open PR (`_chance`) reports a failed check run with no conclusion when its Actions run (`RUN_URL` from `details_url`, read in `RUN_STATUS_READ`'s form) is not `completed`, whatever the switch; else, when `_may_rerun` (not dry, not FIX-MAIN, `RUNNER_CHECKS_TOKEN`, `kit/runner.json` `chance_rerun` exactly true, the cached state's task MERGE_PENDING on `reviewed_sha` or the last update's `to`, `main_red` unset), `_try_rerun` reads each failed job (`actions/jobs/<id>`, its whole log), the PR's files (pages 1 to 3) and the PR head's tree (`git ls-tree`), asks `decide`, commits `outbox/<task>-chance-rerun-<run>.md` alone to freshly fetched `claude/kit-state` (`_reserve`: a nonce in the message, a push counted only on porcelain flag ` `; an existing `outbox/` or `outbox/sent/` copy reads pending for `RERUN_FRESH` 600 s from its earliest commit, then as today), re-checks PR, fresh state and run (`_still_due`) and POSTs `actions/runs/<run>/rerun-failed-jobs` once with the job token (`RERUN_POST`, `_rerun_post`). Cached state pointers never move. Tests: `tests/test_runner_chance_rerun.py`.
- Delta re-review (D-6060, D-6061, D-6101, D-6160, T903): `kit/runner.json` `delta_review` (default `false`), read by `runner/__main__.py` `delta_review` like `smoke_ancestry_reuse` (on only for JSON `true`; not a `cycle.Config` field). On, `write_handoff` adds `"delta_review": true` to the hand-off only when `delta_review_allowed` finds the task's record in `cfg.graph` (never state-only metadata) with `review_areas` a nonempty list of strings each in `DELTA_REVIEW_AREAS` (accessibility, docs, harness, exact spelling); any other, unknown, mixed, missing or malformed list, or no graph record, has no key and so the whole review (D-6188, D-6201, T921); off, the hand-off has no such key and no runner-log row changes. `backup-runner.yml` steps 4, 4b and 4c carry inserted sentences read only when the hand-off carries it: every reviewer of step 4 (reviewer 1 and each NEW reviewer) is told before it runs to name its own `git rev-parse HEAD` in its report; the NEW reviewer after a `REVIEW-VERDICT: FINDINGS` gets reviewer 1's own `git rev-parse HEAD` (the session's `git rev-parse HEAD` before the fix-round worker is only a mismatch check) and report, verifies each finding, reads `git diff <reviewed head>..HEAD` and the whole diff against main of every file in `git diff --name-status <reviewed head>..HEAD`, and still approves the new head; no recorded head, a mismatch or a merge commit in the range means the whole diff, as do the reviewers of steps 3c, 5a, 5b, `review_missing` and a suites red. Step 4 otherwise still reviews the whole diff against main (D-4720).
- Worker effort (D-6060, D-6061, D-6101, D-6168 to D-6170, T904): `kit/runner.json` `effort_tasks` (default `[]`), read by `runner/__main__.py` `effort_tasks` like `smoke_ancestry_reuse` (`[]` unless a list of strings; not a `cycle.Config` field). `write_handoff` adds the task's `effort` only for a listed task on `attempts` 0 (a free requeue included) that is not a resync; an empty list adds no key. `backup-runner.yml` step 3 then sets the Agent tool's `effort` on that attempt's worker subagent (and its step 3d replacement) only; the session, reviewers and fix-round workers keep today's effort and `claude_args` is unchanged. `--after` reads the hand-off before `close_handoff`: when it carries `effort`, each `--after` row gains `effort_applied` from `--effort-applied` (a CLI level, else `unknown`); claim and `--renew` rows never do.
- Gate merge wait (D-500, D-6053, D-6061, T902, D-6298): the gate step `id: wait` of `.github/workflows/backup-runner.yml` keeps its cancelled (`run=false`) and non-success (run now) exits first in the shell, then each of at most 60 rounds (`sleep 15`, then "run anyway") reads the task's pull request number from the pulls list and `state`, `merged` and `mergeable_state` from `repos/{owner}/{repo}/pulls/{number}` (the list carries no `mergeable_state`), and asks `python3 -m runner.merge_wait` (`runner/merge_wait.py`, standard library, pure `decision`): merged or closed runs, an open pull request runs at once when `dirty` (a conflict) or `behind` main and waits on `unknown`, `blocked`, `clean`, `unstable` or anything else. A successful list with no pull request runs at once; a failed list or detail call, a non-numeric number, an empty field or a helper that fails or prints anything but `run` waits and retries (before D-6061 a failed call ran at once). Values reach the shell only through `env:` or `gh` output, double-quoted; the gate's `permissions` are unchanged. Tests: `tests/test_runner_merge_wait.py`.
- Pre-session smoke cap 50 minutes (D-7306, D-7317, T1005): `runner/github_env.py` `PRE_SMOKE_TIMEOUT` is 3,000 s (was 2,100 s, D-5682), for both the pre-session `--pre-smoke` and the detached background smoke (D-2560); the `backup-runner.yml` step "Run the start-routine smoke before the session (D-2028)" has `timeout-minutes: 55` (the cap plus 5 minutes, so the runner's own group kill and its result come first). `SMOKE_TIMEOUT` (540 s, in-session) is unchanged. Tests: `tests/test_runner_plan_half_smoke.py`, `tests/test_runner_pre_smoke.py`.
- Hermes intake checks (D-7427, D-7429, D-7430, T1019): `runner/hermes_intake.py` validates `hermes/ready/L-####` tips by the rules of `docs/reviews/hermes-intake-design.md` section 2 as pure functions over the injected `HermesGit` (`CliGit` is the real one; signatures only through `git -c gpg.ssh.allowedSignersFile=<main's runner/hermes_signers> verify-commit` with global and system git config off), notes each refused tip once under kit/state.json `hermes_notes`, and builds the HX entry (`hx_entry`) and hand-off (`handoff_prompt`, Hermes text only inside its quoted data block). Rule 6 is section 7's rules 6a to 6e (D-7435, D-7446, T1021): `rule_tests` reads each file's `git diff -U0` lines (`Change.diff`) against the region `region_start` finds, on the diff at the tip's parent and again on `HermesGit.main_diff` (the patch applied to main in a scratch index); optional `Hermes-Tier`/`Hermes-Strong` lines (`rule_tier`) are kept in the HX entry as `hermes_tier`/`hermes_strong` and stripped from the quoted manifest. `kit/runner.json` `hermes_intake` (false) and the interface live on `runner/__main__.py` `RunnerConfig`, a `cycle.Config` subclass; `--after`'s `collect` fails an HX hand-in whose head differs from its patch commit outside docs/decisions.md (`handin_refusal`). Claiming is T1020's. Tests: `tests/test_runner_hermes_intake.py`.

## 13. Routes

Every HTTP route the `web` process serves or a queued task's goal says it will serve, one row per method and path (T284, D-1868, D-2269). `Wired` is `yes` for a route `server::build_router` serves on `main` today, and otherwise the ID of the queued task that wires it; that task marks its own row `yes` in the same pull request, and a task that serves a route not listed adds its row as `yes`. `app/server/tests/route_wiring.rs` (TD-SEC-41) compiles this table in and probes the router `build_router` builds with every optional part configured: a `yes` row must reach its route, a task row must not, and a malformed row, a duplicate row or a task ID not in `kit/tasks.json` fails with the row quoted, and a header other than `| Method | Path | Module | Wired |` or a missing separator fails with that line quoted. T285's runner check reads the same table at each task's close. `Module` is the crate that owns the handler or page. A path parameter is written `{name}`, as in the code. The test-control routes (`/__test/...`, compiled only with the `test-control` feature, SEC-035) are not app routes and are not listed. Routes whose path no constant or goal fixes yet (T133's signed inbound email, the owner pages of T304, T305 and T310, T309's help forms, and the public site pages no goal fixes a path for: home and how it works (T102), web chat (T103), services and "What we cover now" (T201), the Spanish pages including the Spanish data pages (T202, T221)) get their row from the task that wires them (D-2270). The site's legal pages (T221's goal: `/terms`, `/privacy`, `/sms-terms`, `/your-data`, `/business-data`) and T201's help page (`laftly.com/help`, D-289) and ROC page (`laftly.com/help/roc-complaint`, WEB-011) are listed, and so are T102's old directory paths (`/categories`, `/events`, WEB-012, D-3144). The T116 Stage 0.5 static set is not served by the `web` process and is not listed. The test checks only the rows listed: an axum router cannot list its routes, so a route served with no row passes, and the task that merges a route adds its row.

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
