# AGENTS.md: map of this repository

Laftly is a home-services quote service for Lake Havasu City: a homeowner asks for quotes by text or web chat, eligible local businesses answer, and the business the homeowner picks pays an introduction fee when it confirms. The code is Rust (Axum, Askama, SQLx, PostgreSQL 16). Internal names say `laftly` too (D-7603).

**Were you asked for a change directly, with no `T###` task?** Follow `CONTRIBUTING.md`: it is the whole path, and it says what you can skip. New to the project? Read `docs/status.md` (what works, what is not built, known problems) and `docs/buyers-guide.md` (one page of links). Resuming the paused build? Read `docs/CONTINUE-HERE.md` first. Rules for every session are in `CLAUDE.md`. This file only says where things are. If the two disagree, `CLAUDE.md` wins.

## Folder map

| Path | What it is |
|---|---|
| `app/` | The product. One Rust crate per module, package `laftly-<module>`. Lower layers never call higher ones (`kit/layers.json`): core; ops, adapters; catalog, privacy; ai, messaging, payments, licensing; businesses, jobs; calls, quotes; picks; intake; recovery, portals, site. |
| `app/<crate>/CLAUDE.md` | The crate's short guide: purpose, never-break list. |
| `app/<crate>/NOTES.md` | One fact per line, tagged by requirement ID. Grep it; never read it whole. |
| `app/<crate>/MAP.md` | One line per source file: what it does. |
| `app/server/` | The web layer: it serves the pages the other modules build and wires every module together. Holds the web process (binary `server`, `src/main.rs`), the `worker` binary (`src/bin/worker.rs`) and the twin's `rules_bridge` (`src/bin/rules_bridge.rs`). Every HTTP route is wired here. |
| `migrations/` | PostgreSQL migrations, numbered. Each starts with a comment saying what and why. |
| `docs/status.md`, `docs/buyers-guide.md` | Where the product stands, kept current; and the short guide for someone who may buy it. |
| `docs/spec/` | The requirements, one ID per line (`FEE-001` and so on). This is what to build. `docs/spec/index.md` explains the prefixes. |
| `docs/catalog/` | Data the app loads: categories, job types, license map, markets, question bank. |
| `docs/architecture.md`, `docs/architecture/` | The design: modules, layers, job states, routes. In the folder: `pictures.md` (start here), `03-tables.md` (every table), and one page per later section and per module. |
| `docs/decisions-current.md` | Decision digest; check its `Through D-####` header for the coverage boundary. Search it, don't read it whole. For later decisions and full entries, grep `docs/decisions.md` by `D-####`; never read the whole log. |
| `docs/test-design.md` | What each test layer proves, by `TD-` ID. Grep it. |
| `docs/voice.md`, `docs/copy/` | How customer words must sound, and the page and mail copy. |
| `docs/brand/` | The slogan, how to write new copy (`BRAND.md`), the approved website copy waiting to go on the site (`WEBSITE_COPY.md`), and the logo files (`logo/`). |
| `docs/design/`, `docs/brains/`, `docs/legal/`, `docs/compliance/` | The look of the pages, expertise notes, legal pages, compliance mapping. |
| `docs/deploy.md` | Putting it on a server: settings, first deploy, upgrade, roll back, backups. Never tried on a real host. |
| `docs/runbook.md`, `docs/owner-guide.md` | Running the live service: what goes wrong and what the owner checks. |
| `docs/audit/` | Build reviews from before and during the build: the pre-build audit and sweep, the process review, the Rust trials, and the performance baseline and review. The reviews are history; `perf-baseline*.json` are live (`perf/bench.py`, `tests/perf/`). |
| `docs/audits/` | Phase 1 audits and the stage-5 twin chaos run; T171's cold-start drill goes here too. History, not kept current. |
| `tests/` | Every test outside the crates. `tests/README.md` says which test goes where and how to run it. |
| `stand_ins/` | One Python server that fakes every vendor (Twilio, Stripe, Resend, Lob, Anthropic) at the vendor's URL shapes, for local runs and tests. |
| `twin/` | A Python simulation of the whole business built from the spec. It gets five rules from the app itself, through `rules_bridge`: the fee, quiet hours, job state changes, the job card and job types. Every other rule in it is a separate Python copy, so a green `Twin` says little about the app's own picks, refunds, consent or safety replies. It is a test model, not the app. Protected: only harness tasks change it. |
| `schemas/` | JSON schemas for the AI intake reading and writing calls. |
| `perf/` | Route benchmarks over seeded fake data. |
| `scripts/` | The checks that smoke and `Ci` run, plus plan tools. |
| `dev/` | `local.py`, which runs the whole product on your computer (`make run`), and `demo.py`, which then fills it with fake people, quotes and jobs (`make demo`). |
| `sources/` | The original source documents, read-only. They hold superseded values (old fees, old name). Start from `docs/spec/`, which cites these by line; `CLAUDE.md` gives the order of authority. |
| `.sqlx/` | Generated offline query data (`cargo sqlx prepare`). Never edit by hand. |

**Build machinery, not the app:** `runner/` (the build runner), `kit/` (the task plan `tasks.json`, generated `prompts/`, `plan.lock`), `.github/workflows/`, `.claude/`, `BUILD_BRIEF.md`, `docs/CONTINUE-HERE.md`, `docs/PREBUILD.md`, `docs/build-readiness.md`, `docs/pilot/`, `docs/handoff/`, `docs/reviews/`, `docs/audit/`, `docs/audits/`, `docs/for-casey-review.md`, `docs/archive/` (old papers nobody needs), the `tests/test_*.py` files, and the `claude/kit-state` branch.

## Before you edit

- Locked files (`scripts/check_plan_lock.py`) change only through a plan change: `docs/ai-operating-manual.md` section 7. Protected paths (`protected_paths` in `kit/tasks.json`) change only in a harness task or a plan change.
- Never add or remove lines above a line another file cites as `path:N`, or move the citations with it: `rg -n --no-ignore '<path>:[0-9]' docs/spec kit/tasks.json docs/test-design.md docs/runbook.md` lists them. `scripts/trace_spec.py` and `scripts/validate_tasks.py` fail only when a cited line is blank, past the end or in a missing file, so a green run does not prove it still says the right thing.
- Customer-facing words take the brand from `app/core/data/brand.json`, never a literal (`tests/docs/test_brand_literals.py` fails on one).

## Finding where a change goes

1. Find the requirement in `docs/spec/` and note its ID.
2. `rg -n '<ID>' app tests` finds the code and its tests.
3. The crate's `MAP.md` names the file; its `CLAUDE.md` says what must not break.
4. `grep -n '(change)' app/<crate>/NOTES.md` lists the crate's step-by-step recipes, such as changing a fee tier (`payments`), adding a category (`catalog`), editing a text (`messaging`; some questions, such as the ZIP one, are in `intake`) or adding a setting or migration (`core`).

Search `app/`, `docs/spec/` and `tests/` first. `docs/handoff/` and `kit/prompts/` are session history and generated prompts: they repeat rules, sometimes with old values. The root `.ignore` hides the generated prompts, `docs/handoff/`, and `docs/archive/` from `rg`; add `--no-ignore` when deliberately searching history.

## Patterns worth knowing

- **Pages:** `portals` and `site` build a page; `server` serves it. That is why both have files such as `business_signup.rs`.
- **`_at` functions** take the time as an input, so a test can choose it. The version without `_at` usually reads the clock.
- **`_for_page` functions** do for the web chat what the plain version does for a text.
- **Errors:** modules return their own named error type. `server`, which wires the programs together, mostly uses `std::io::Error`.
- **Events:** a lower module never calls a higher one. It queues a `core.task`, and `register_handlers` in `app/server/src/registry.rs` says which module handles it.

## Commands

- Run the product locally with fake vendors: `make run` (needs Docker; `dev/local.py` says how to use your own PostgreSQL).
- One crate's own tests: `make test MODULE=<crate>`.
- Most of what `Ci` checks: `bash scripts/smoke.sh` (starts a local PostgreSQL 16). It does not run the Playwright suites, coverage floors, named mutants or dependency audits.
- One crate: `cargo test -p laftly-<crate>`.
- One Python check: `python3 -m pytest tests/<path> -q`.
- Before a hand-in: `bash scripts/prehandin.sh`.

## Glossary

- **Laftly**: the brand (D-3347). **Ask Hava**, **askhava** and **Havasu Home Quotes** are older names. Identifiers say `laftly` too (crates, `LAFTLY_*` settings, schema and role names) since D-7603; only history, `sources/` and outside names such as the GitHub repository keep the old one.
- **Homeowner**: the person asking for quotes; code and docs call her "she". **Business**: a contractor that receives job cards. **Owner**: Casey, who runs the service.
- **Job card**: a job sent to eligible businesses. **Quote**: a business's answer. **Pick**: the homeowner's choice of a quote. **Confirm**: the picked business's press that accepts the pick and pays the fee.
- **Introduction fee**: what a business pays at Confirm, by job size ($25, $75, $199). Never call it a commission (WORD-004).
- **Vault**: `privacy`'s sealed store of homeowner contact details. **Scrubbed text** (`ScrubbedText`): homeowner text with contact details removed; the only text the AI sees.
- **Requirement ID** (`FEE-039`): a line in `docs/spec/`. **D-####**: a decision in `docs/decisions.md`. **T###**: a build task in `kit/tasks.json`. **TD-...**: an entry in `docs/test-design.md`.
- **Adapters**: one interface per vendor, with real, sandbox and stand-in versions chosen by settings.
- **Ci, Twin, Ally, Governance**: the four required checks (code, simulation, accessibility, change rules). **Smoke**: `scripts/smoke.sh`, the local copy of most of `Ci`.
- **Runner, lane, lease, keeper**: the build machinery that claims and runs tasks. **Harness task**: a task allowed to change protected paths.
- **Gate B**: Casey's own click-through and screen-reader check after the build. **Gate C**: going live.
