# Where tests live

What each test layer proves is in `docs/test-design.md` section 2. This page says where each kind of test sits and how to run it. Rust tests that touch the database need PostgreSQL 16 and `DATABASE_URL`; `bash scripts/smoke.sh` sets both up and runs everything below except the Playwright suites, the twin gate and the named mutants.

| Location | What goes there | Run it |
|---|---|---|
| `app/<crate>/src/tests/` | Unit and property tests (`prop_<name>.rs`) of one crate's own code, mostly its pure `rules`. About 80 source files also end in a `#[cfg(test)] mod tests` block of their own. | `cargo test -p askhava-<crate> --lib` |
| `app/server/tests/` | Tests of the served app: routes, middleware and the binaries, through the server crate. | `cargo test -p askhava-server --test <file>` (`<file>` is the file name without `.rs`) |
| `tests/integration/tests/` | Cross-crate tests against a real database, one fresh database per test (`tests/integration/src/lib.rs` has the shared helpers). Package `askhava-integration`. | `cargo test -p askhava-integration --test <file>` |
| `tests/security/tests/`, `tests/security/ui/` | Authorization, tokens, headers, webhook forgery and other attack cases; `ui/` holds compile-fail proofs (trybuild) with their expected `.stderr`. Package `askhava-security`. | `cargo test -p askhava-security` |
| `tests/recovery/tests/` | Backup export and restore drills. Package `askhava-recovery-tests`. | `cargo test -p askhava-recovery-tests` |
| `tests/fixtures/` | Not tests: the shared fake-data crate (`askhava-fixtures`: fake names, 555-01xx phones, example.com emails) and its own checks. | `cargo test -p askhava-fixtures` |
| `tests/contract/` | Python: each vendor stand-in in `stand_ins/` against the vendor's API shapes, and the twin's `rules_bridge` contract. | `python3 -m pytest tests/contract -q` |
| `tests/docs/` | Python: scans of templates, pages and documents for required and banned wording, the brand guard, terms-match-code checks. | `python3 -m pytest tests/docs -q` |
| `tests/e2e/` | Playwright journeys against the running app and stand-ins. | `npx playwright test --config tests/e2e/playwright.config.ts tests/e2e --project main`; the clock-advancing journeys run one at a time through `bash scripts/e2e_late.sh [spec ...]` (needs `DATABASE_URL`) |
| `tests/a11y/` | Playwright accessibility checks (axe at 320, 768 and 1280 px, keyboard journeys). The `Ally` check. | `npx playwright test --config tests/a11y/playwright.config.ts` |
| `tests/perf/` | Route benchmarks (Python) and the web vitals spec (Playwright). | `npx playwright test --config tests/perf/playwright.config.ts` |
| `tests/twin/` | Python test of the twin gate itself. The gate run is `twin/gate.py`. | `python3 -m pytest tests/twin -q` |
| `tests/mutation/mutants.toml` | Named mutants: code breaks that a listed test must catch. | `python3 scripts/run_named_mutants.py --base origin/main` |
| `tests/test_*.py` | Python tests of the build machinery: the runner (`test_runner_*.py`) and the `scripts/` checks. Not product tests. | `python3 -m pytest tests -q` (runs every Python test) |

Data files here: `coverage_floor.json` (the branch-coverage floors `Ci` enforces), `task_kinds_deferred.json` (worker task kinds with no handler yet, checked by `tests/integration/tests/task_registry.rs`), `conftest.py` (puts the repo root and `scripts/` on the Python path).

## Adding a test

- A pure rule of one crate: `app/<crate>/src/tests/`.
- A route or page as served: `app/server/tests/`.
- Several crates or the database together: `tests/integration/tests/`.
- An attack or access case: `tests/security/tests/`.
- New integration files start with the owning crate or feature, one spelling per feature (`web_chat_`, not `webchat_`). Older files keep their names until the build ends, because queued tasks name them by path.
- When a crate guide or note names a test, give its repo path (`tests/integration/tests/age_stop_races.rs`), not the bare file name.
