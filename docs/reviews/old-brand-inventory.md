# Old brand inventory

Snapshot of the checkout at `e523b0d79`, written by `python3 tests/docs/old_brand_inventory.py`. It goes stale with every merge: run it again rather than trusting these numbers. What to do with each kind is in `docs/reviews/old-brand-switch-plan.md`. Customer-visible text already says Laftly (`app/core/data/brand.json`, guarded by `tests/docs/test_brand_literals.py`); this lists what is left.

## Counts by form

| Form | Tag | Files | Matches |
|---|---|---|---|
| external name | needs care | 65 | 188 |
| domain askhava.com | rename | 323 | 977 |
| fake domain askhava.test/.example | rename | 186 | 336 |
| prose Ask Hava | rename | 606 | 3243 |
| name ask-hava-* | rename | 9 | 63 |
| name ask_hava_* | rename | 48 | 119 |
| prose Hava alone | needs care | 56 | 250 |
| env var ASKHAVA_* | rename | 1373 | 4641 |
| header X-Askhava-* | rename | 13 | 22 |
| crate askhava-<name> | rename | 1589 | 5178 |
| identifier askhava_<name> | rename | 2536 | 17470 |
| setting askhava.<name> | rename | 28 | 36 |
| other askhava | rename | 522 | 746 |
| embedded askhava | rename | 12 | 37 |

## Counts by area

| Area | Files | Matches by form |
|---|---|---|
| app code | 730 | identifier askhava_<name> 3482, env var ASKHAVA_* 1310, crate askhava-<name> 705, prose Ask Hava 116, fake domain askhava.test/.example 90, other askhava 73, domain askhava.com 31, setting askhava.<name> 5, header X-Askhava-* 4, name ask_hava_* 3, prose Hava alone 3, embedded askhava 2 |
| build kit and scripts | 33 | crate askhava-<name> 300, identifier askhava_<name> 286, env var ASKHAVA_* 183, prose Ask Hava 125, other askhava 49, name ask-hava-* 48, domain askhava.com 29, prose Hava alone 25, fake domain askhava.test/.example 23, external name 10, name ask_hava_* 6, header X-Askhava-* 2, setting askhava.<name> 1 |
| docs | 106 | prose Ask Hava 272, env var ASKHAVA_* 61, external name 37, domain askhava.com 36, identifier askhava_<name> 32, crate askhava-<name> 17, other askhava 12, prose Hava alone 8, name ask_hava_* 3, fake domain askhava.test/.example 1, header X-Askhava-* 1 |
| generated prompts (regenerate) | 993 | crate askhava-<name> 2427, identifier askhava_<name> 1747, env var ASKHAVA_* 1314, prose Ask Hava 870, domain askhava.com 370, other askhava 80, prose Hava alone 43, external name 6, name ask_hava_* 3, fake domain askhava.test/.example 2, header X-Askhava-* 2, name ask-hava-* 2 |
| history (stays as written) | 666 | identifier askhava_<name> 5838, crate askhava-<name> 1293, env var ASKHAVA_* 1169, prose Ask Hava 1038, other askhava 259, domain askhava.com 137, fake domain askhava.test/.example 131, external name 115, prose Hava alone 65, name ask_hava_* 43, setting askhava.<name> 10, header X-Askhava-* 9, name ask-hava-* 2, embedded askhava 1 |
| keeps it on purpose | 8 | other askhava 68, prose Ask Hava 60, prose Hava alone 38, identifier askhava_<name> 23, domain askhava.com 22, external name 18, env var ASKHAVA_* 17, embedded askhava 14, name ask_hava_* 13, fake domain askhava.test/.example 12, name ask-hava-* 10, setting askhava.<name> 7, crate askhava-<name> 5, header X-Askhava-* 4 |
| migrations (renamed in place) | 98 | identifier askhava_<name> 300, prose Ask Hava 5, domain askhava.com 2, crate askhava-<name> 1 |
| other config | 25 | crate askhava-<name> 206, identifier askhava_<name> 15, other askhava 4, prose Ask Hava 3, domain askhava.com 2, setting askhava.<name> 2 |
| sources (protected, stays) | 59 | prose Ask Hava 645, domain askhava.com 290, prose Hava alone 62, name ask_hava_* 10, embedded askhava 4, external name 2, name ask-hava-* 1 |
| tests | 501 | identifier askhava_<name> 5747, env var ASKHAVA_* 587, crate askhava-<name> 224, other askhava 201, prose Ask Hava 109, fake domain askhava.test/.example 77, domain askhava.com 58, name ask_hava_* 38, embedded askhava 16, setting askhava.<name> 11, prose Hava alone 6 |

## Prose and domain by file, outside history, generated prompts and sources

Doc files are listed one by one; code and tests are grouped by folder. Identifiers are not listed here (see the counts above): they change in one pass at the switch.

| Doc | Matches |
|---|---|
| `docs/reviews/old-brand-inventory.md (keeps it on purpose)` | 31 |
| `docs/catalog/trade_kb/trade_summaries.md` | 27 |
| `tests/docs/test_old_brand.py (keeps it on purpose)` | 26 |
| `app/ai/data/word_022_phrases.json (keeps it on purpose)` | 20 |
| `docs/brains/email-deliverability.md` | 17 |
| `docs/threat-model.md` | 14 |
| `tests/docs/test_brand_literals.py (keeps it on purpose)` | 14 |
| `docs/brains/legal-terms-privacy.md` | 12 |
| `docs/brains/sms-compliance.md` | 12 |
| `tests/docs/old_brand_inventory.py (keeps it on purpose)` | 12 |
| `scripts/trace_spec.py (keeps it on purpose)` | 10 |
| `docs/spec/businesses.md` | 9 |
| `docs/spec/fees.md` | 9 |
| `docs/spec/quotes-pick.md` | 8 |
| `docs/catalog/trade_kb/trades/hvac.yaml` | 6 |
| `docs/reviews/old-brand-switch-plan.md (keeps it on purpose)` | 6 |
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
| `BUILD_BRIEF.md` | 1 |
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
| `kit/tasks.json` | 1 | 148 |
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
| `tests/e2e` | 3 | 5 |
| `twin/templates_es.json` | 1 | 5 |
| `app/server` | 3 | 4 |
| `migrations/0139_jobs_feedback.sql` | 1 | 4 |
| `.github/workflows` | 3 | 3 |
| `scripts/check_legal_docs.py` | 1 | 3 |
| `scripts/pii_scan.py` | 1 | 3 |
| `twin/twin.py` | 1 | 3 |
| `app/core` | 2 | 2 |
| `app/licensing` | 2 | 2 |
| `app/ops` | 2 | 2 |
| `app/privacy` | 2 | 2 |
| `app/recovery` | 2 | 2 |
| `runner/github_env.py` | 1 | 2 |
| `tests/test_pii_scan.py` | 1 | 2 |
| `Cargo.toml` | 1 | 1 |
| `Dockerfile` | 1 | 1 |
| `app/ai` | 1 | 1 |
| `app/catalog` | 1 | 1 |
| `migrations/0048_licensing_agency_rules.sql` | 1 | 1 |
| `migrations/0114_calls_pool.sql` | 1 | 1 |
| `migrations/0168_quotes_quote_facts.sql` | 1 | 1 |
| `package.json` | 1 | 1 |
| `runner/__main__.py` | 1 | 1 |
| `schemas/intake_reading.json` | 1 | 1 |
| `schemas/intake_writing.json` | 1 | 1 |
| `tests/fixtures` | 1 | 1 |
| `tests/recovery` | 1 | 1 |
| `twin/vendors.py` | 1 | 1 |

Tags: `rename` is what `scripts/old_brand_rename.py` rewrites and `--zero` holds at zero outside the kept areas; `needs care` is left for a person: the external names (Casey's steps) and "Hava" alone (see the switch plan, D-7316). Forms counted: 14.
