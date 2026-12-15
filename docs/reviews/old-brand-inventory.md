# Old brand inventory

Snapshot of `main` at `9decae0b6`, written by `python3 tests/docs/old_brand_inventory.py`. It goes stale with every merge: run it again rather than trusting these numbers. What to do with each kind is in `docs/reviews/old-brand-switch-plan.md`. Customer-visible text already says Laftly (`app/core/data/brand.json`, guarded by `tests/docs/test_brand_literals.py`); this lists what is left.

## Counts by form

| Form | Tag | Files | Matches |
|---|---|---|---|
| domain askhava.com | needs care | 317 | 950 |
| prose Ask Hava | rename | 606 | 3197 |
| name ask-hava-* | needs care | 10 | 58 |
| prose Hava alone | rename | 50 | 212 |
| env var ASKHAVA_* | needs care | 471 | 3457 |
| header X-Askhava-* | needs care | 11 | 19 |
| crate askhava-<name> | needs care | 1584 | 5166 |
| identifier askhava_<name> | needs care | 2052 | 16412 |
| setting askhava.<name> | needs care | 193 | 351 |
| other askhava | needs care | 549 | 774 |

## Counts by area

| Area | Files | Matches by form |
|---|---|---|
| app code | 730 | identifier askhava_<name> 3482, env var ASKHAVA_* 1293, crate askhava-<name> 705, prose Ask Hava 116, setting askhava.<name> 95, other askhava 73, domain askhava.com 31, header X-Askhava-* 4, prose Hava alone 3 |
| applied migrations (stay) | 98 | identifier askhava_<name> 300, prose Ask Hava 5, domain askhava.com 2, crate askhava-<name> 1 |
| build kit and scripts | 32 | crate askhava-<name> 299, identifier askhava_<name> 269, env var ASKHAVA_* 162, prose Ask Hava 123, name ask-hava-* 47, other askhava 40, domain askhava.com 28, prose Hava alone 22, setting askhava.<name> 22, header X-Askhava-* 2 |
| docs | 107 | prose Ask Hava 275, env var ASKHAVA_* 71, other askhava 40, domain askhava.com 36, identifier askhava_<name> 31, crate askhava-<name> 17, prose Hava alone 8, name ask-hava-* 6, header X-Askhava-* 1, setting askhava.<name> 1 |
| generated prompts (regenerate) | 991 | crate askhava-<name> 2424, prose Ask Hava 860, identifier askhava_<name> 737, domain askhava.com 368, env var ASKHAVA_* 250, other askhava 70, prose Hava alone 40, header X-Askhava-* 2, name ask-hava-* 1 |
| history (stays as written) | 659 | identifier askhava_<name> 5826, crate askhava-<name> 1287, env var ASKHAVA_* 1092, prose Ask Hava 1029, other askhava 338, setting askhava.<name> 139, domain askhava.com 134, prose Hava alone 64, header X-Askhava-* 8, name ask-hava-* 3 |
| keeps it on purpose | 4 | prose Ask Hava 32, prose Hava alone 13, other askhava 7, identifier askhava_<name> 4, setting askhava.<name> 4, crate askhava-<name> 3, env var ASKHAVA_* 2, header X-Askhava-* 2 |
| other config | 25 | crate askhava-<name> 206, identifier askhava_<name> 15, other askhava 4, prose Ask Hava 3, domain askhava.com 2, setting askhava.<name> 2 |
| sources (protected, stays) | 58 | prose Ask Hava 645, domain askhava.com 291, prose Hava alone 59, name ask-hava-* 1, other askhava 1 |
| tests | 501 | identifier askhava_<name> 5748, env var ASKHAVA_* 587, crate askhava-<name> 224, other askhava 201, prose Ask Hava 109, setting askhava.<name> 88, domain askhava.com 58, prose Hava alone 3 |

## Prose and domain by file, outside history, generated prompts, sources and old migrations

Doc files are listed one by one; code and tests are grouped by folder. Identifiers are not listed here (see the counts above): they change in one pass at the switch.

| Doc | Matches |
|---|---|
| `docs/catalog/trade_kb/trade_summaries.md` | 27 |
| `app/ai/data/word_022_phrases.json (keeps it on purpose)` | 20 |
| `docs/brains/email-deliverability.md` | 17 |
| `docs/threat-model.md` | 14 |
| `tests/docs/test_brand_literals.py (keeps it on purpose)` | 14 |
| `docs/brains/legal-terms-privacy.md` | 12 |
| `docs/brains/sms-compliance.md` | 12 |
| `scripts/trace_spec.py (keeps it on purpose)` | 10 |
| `docs/spec/businesses.md` | 9 |
| `docs/spec/fees.md` | 9 |
| `docs/spec/quotes-pick.md` | 8 |
| `docs/catalog/trade_kb/trades/hvac.yaml` | 6 |
| `docs/catalog/trade_kb/foundation/az_license_master.md` | 5 |
| `docs/catalog/trade_kb/trades/electrical.yaml` | 5 |
| `docs/catalog/trade_kb/trades/generator_ev.yaml` | 5 |
| `docs/catalog/trade_kb/trades/handyman.yaml` | 5 |
| `docs/catalog/trade_kb/trades/solar.yaml` | 5 |
| `docs/sources.md` | 5 |
| `docs/spec/intake.md` | 5 |
| `docs/spec/website.md` | 5 |
| `docs/spec/wording.md` | 5 |
| `docs/test-design.md` | 5 |
| `docs/architecture.md` | 4 |
| `docs/catalog/trade_kb/README.md` | 4 |
| `docs/catalog/trade_kb/foundation/part1_all_reasons.md` | 4 |
| `docs/catalog/trade_kb/trades/boat_dock.yaml` | 4 |
| `docs/catalog/trade_kb/trades/evaporative_coolers.yaml` | 4 |
| `docs/catalog/trade_kb/trades/golf_cart.yaml` | 4 |
| `docs/catalog/trade_kb/trades/pest_control.yaml` | 4 |
| `docs/catalog/trade_kb/trades/plumbing.yaml` | 4 |
| `docs/catalog/trade_kb/trades/pool_spa_repair.yaml` | 4 |
| `docs/catalog/trade_kb/trades/tree_trimming.yaml` | 4 |
| `docs/catalog/trade_kb/trades/water_heater.yaml` | 4 |
| `docs/catalog/trade_kb/trades/water_treatment.yaml` | 4 |
| `docs/spec/calls.md` | 4 |
| `docs/spec/messaging.md` | 4 |
| `BUILD_BRIEF.md` | 3 |
| `docs/brains/contractor-lead-experience.md` | 3 |
| `docs/brains/deploy-operations.md` | 3 |
| `docs/catalog/trade_kb/trades/gas_lines.yaml` | 3 |
| `docs/catalog/trade_kb/trades/home_inspection.yaml` | 3 |
| `docs/catalog/trade_kb/trades/landscaping_irrigation.yaml` | 3 |
| `docs/catalog/trade_kb/trades/pavers_concrete.yaml` | 3 |
| `docs/catalog/trade_kb/trades/pool_cleaning.yaml` | 3 |
| `docs/catalog/trade_kb/trades/roofing.yaml` | 3 |
| `docs/catalog/trade_kb/trades/rv_services.yaml` | 3 |
| `docs/catalog/trade_kb/trades/septic.yaml` | 3 |
| `docs/constitution.md` | 3 |
| `docs/catalog/license_map.yaml` | 2 |
| `docs/catalog/trade_kb/ABOUT.md` | 2 |
| `docs/catalog/trade_kb/foundation/part3_photo_playbook.md` | 2 |
| `docs/catalog/trade_kb/foundation/schema.yaml` | 2 |
| `docs/catalog/trade_kb/trades/appliance_repair.yaml` | 2 |
| `docs/catalog/trade_kb/trades/cabinets_countertops.yaml` | 2 |
| `docs/catalog/trade_kb/trades/carpet_cleaning.yaml` | 2 |
| `docs/catalog/trade_kb/trades/drywall.yaml` | 2 |
| `docs/catalog/trade_kb/trades/flooring.yaml` | 2 |
| `docs/catalog/trade_kb/trades/garage_doors.yaml` | 2 |
| `docs/catalog/trade_kb/trades/gutter_solar_cleaning.yaml` | 2 |
| `docs/catalog/trade_kb/trades/house_cleaning.yaml` | 2 |
| `docs/catalog/trade_kb/trades/junk_removal.yaml` | 2 |
| `docs/catalog/trade_kb/trades/locksmith.yaml` | 2 |
| `docs/catalog/trade_kb/trades/moving.yaml` | 2 |
| `docs/catalog/trade_kb/trades/painting.yaml` | 2 |
| `docs/catalog/trade_kb/trades/security_alarm.yaml` | 2 |
| `docs/catalog/trade_kb/trades/window_cleaning.yaml` | 2 |
| `docs/catalog/trade_kb/trades/windows_doors.yaml` | 2 |
| `docs/code-docs.md` | 2 |
| `docs/spec/job-cards.md` | 2 |
| `docs/spec/security.md` | 2 |
| `docs/spec/terms.md` | 2 |
| `AGENTS.md` | 1 |
| `CC_START.md` | 1 |
| `CLAUDE.md` | 1 |
| `app/core/data/brand.json (keeps it on purpose)` | 1 |
| `docs/ai-operating-manual.md` | 1 |
| `docs/architecture/12-keeping-this-file-true.md` | 1 |
| `docs/architecture/harness-checks.md` | 1 |
| `docs/brains/payments-stripe.md` | 1 |
| `docs/catalog/categories.yaml` | 1 |
| `docs/catalog/gas_keywords.yaml` | 1 |
| `docs/catalog/question_bank.yaml` | 1 |
| `docs/catalog/trade_kb/foundation/sources_foundation.md` | 1 |
| `docs/catalog/worked_examples.yaml` | 1 |
| `docs/compliance/reconciliation.md` | 1 |
| `docs/design/DESIGN_SPEC.md` | 1 |
| `docs/governance.md` | 1 |
| `docs/spec/consent.md` | 1 |
| `docs/spec/lifecycle.md` | 1 |

| Code or test folder | Files | Matches |
|---|---|---|
| `kit/tasks.json` | 1 | 138 |
| `tests/integration` | 44 | 94 |
| `app/portals` | 16 | 28 |
| `app/messaging` | 11 | 25 |
| `tests/docs` | 4 | 21 |
| `tests/contract` | 5 | 16 |
| `app/adapters` | 5 | 13 |
| `app/calls` | 5 | 13 |
| `app/intake` | 8 | 11 |
| `app/picks` | 8 | 11 |
| `tests/security` | 4 | 11 |
| `app/businesses` | 7 | 10 |
| `app/quotes` | 6 | 10 |
| `twin/app.py` | 1 | 10 |
| `tests/test_check_catalog.py` | 1 | 9 |
| `app/jobs` | 3 | 7 |
| `tests/test_trace_spec.py` | 1 | 7 |
| `app/payments` | 6 | 6 |
| `tests/test_check_ai_smell.py` | 1 | 6 |
| `twin/templates_es.json` | 1 | 5 |
| `.github/workflows` | 4 | 4 |
| `app/server` | 3 | 4 |
| `kit/schedule.json` | 1 | 3 |
| `scripts/check_legal_docs.py` | 1 | 3 |
| `scripts/pii_scan.py` | 1 | 3 |
| `twin/twin.py` | 1 | 3 |
| `app/core` | 2 | 2 |
| `app/licensing` | 2 | 2 |
| `app/ops` | 2 | 2 |
| `app/privacy` | 2 | 2 |
| `app/recovery` | 2 | 2 |
| `runner/github_env.py` | 1 | 2 |
| `tests/e2e` | 2 | 2 |
| `tests/test_pii_scan.py` | 1 | 2 |
| `Cargo.toml` | 1 | 1 |
| `Dockerfile` | 1 | 1 |
| `app/ai` | 1 | 1 |
| `app/catalog` | 1 | 1 |
| `package.json` | 1 | 1 |
| `runner/__main__.py` | 1 | 1 |
| `schemas/intake_reading.json` | 1 | 1 |
| `schemas/intake_writing.json` | 1 | 1 |
| `tests/fixtures` | 1 | 1 |
| `tests/recovery` | 1 | 1 |
| `twin/vendors.py` | 1 | 1 |

Tags: `rename` is plain wording; `needs care` changes a name something else depends on (see the switch plan). Forms counted: 10.
