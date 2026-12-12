# Phase 1 audit (fresh Opus, stage 5)

Merged report (T125, D-3891, D-4762): part 1 (T549) and part 2 (T550) are copied in below unchanged from `docs/audits/phase1-audit-part-1.md` and `docs/audits/phase1-audit-part-2.md`, which stay as the parts' records; part 3 (T125) follows them. Per D-5567, only this summary and `## Part 3` count toward T125's line budget; no runner check counts the copy exemption, so the reviewer applies it (D-7034).

## Summary

### Critical and High

None in any part. No finding holds the stage-5 proof (`docs/build-readiness.md:42`).

### Findings by severity, all three parts

| Part | Critical | High | Medium | Low | Total |
|---|---|---|---|---|---|
| Part 1 (T549) | 0 | 0 | 0 | 6 | 6 |
| Part 2 (T550) | 0 | 0 | 1 | 7 | 8 |
| Part 3 (T125) | 0 | 0 | 4 | 25 | 29 |
| **All** | **0** | **0** | **5** | **38** | **43** |

The five Medium findings: P2-01 (BIZ-023 add-member and owner email not built; plan change), P3-01 (SEC-038: linking a phone skips the step-up), P3-02 (AI-004, AI-008: public `Transport::post` bypasses scrub and gate), P3-03 (SEC-017: `messaging.webhook_event` keeps UPDATE and DELETE), P3-04 (OPS-015: replay covers charges and texts only).

### Every crate under `app/` and the checks run on it

All 19 crates ran `check_rust_rules.py`, `check_code_docs.py`, `check_crates.py`, `check_duplicates.py --strict` and `trace_spec.py` (each exit 0 on each part's base; same `app/` tree `552f66ae` in all three parts). Each crate's `CLAUDE.md` was read whole, its `NOTES.md` grepped by requirement ID, and its money, privacy, consent, sign-in and authorization paths read by line range (D-3891).

| Crate | Part | Extra checks |
|---|---|---|
| `payments`, `picks`, `quotes`, `jobs`, `catalog`, `licensing` | 1 | `cargo test --lib` 354 passed |
| `intake`, `businesses`, `messaging`, `privacy`, `calls` | 2 | `cargo test --lib` 1,249 passed |
| `portals`, `server`, `site`, `core`, `adapters`, `ai`, `ops`, `recovery` | 3 | no local tests (budget stop, below); suite evidence is `Ci` and `Ally` runs |
| `migrations/` (136 files, 0019 to 0225) | 3 | leading `--`, grants, append-only, plaintext PII, money checks |
| Served pages (WCAG 2.2 AA) | 3 | `Ally` run log, `tests/a11y/` suite, template greps |

### Open Gate C blockers, listed and not certified (D-6342, D-6390)

CR-WEBCHAT W01 to W08 (T975 to T980) and CR-OWNER O01 to O07 (T982 to T989) stay open and uncertified; the historical 19 red / 17 green run is not a fix. T991 and T992 are open stage-6 Gate C UI blockers. No part declares the web chat or the owner portal secure; the stage-5 checkpoint does not move.

## Part 1

Fresh Opus audit, part 1 of 3 (T549, D-3891, D-4762): the crates `payments`, `picks`, `quotes`, `jobs`, `catalog` and `licensing` (money and the pick path), read against `docs/spec/`, `docs/threat-model.md` and `docs/code-docs.md`. T550 writes part 2 beside this file; T125 merges both into `docs/audits/phase1-audit.md`. Findings are filed here; fixes are proposed, none is made by this part.

### Critical and High

None. No Critical or High finding in this part; the stage-5 proof (`docs/build-readiness.md:42`) is not held by part 1.

### Base audited

All checks and reads below are on one immutable base (D-6334). No sensitive code, test, spec or guide changed between the claim and this report.

| Item | Identity |
|---|---|
| Claim commit (`main`) | `9b81b47eadf67dd06bf8632c39f8ae35c9aa17fe` (T972 merged, D-7141; after T971, T698, T120) |
| Commit tree | `23219fdc30fbe302653dc8175c6840d23ff6b70d` |
| `app/` tree | `552f66aed82aab9c491b67dbabf676bdf142d901` |
| `migrations/` tree | `ad278daa0792d99264cb134cee74802e718656e3` |
| `tests/` tree | `810b74d3ba5d28289bab1bf6bb241055cee473f4` |
| `docs/spec/` tree | `da745a91096c54b6b50baf0743f5a69dd42e4520` |
| `docs/owner-guide.md` blob | `b8f4e13b26ab8ea17185aaaecb0641182b5e708d` |
| `docs/threat-model.md` blob | `c623563b1095486d985da10dcc0fe2d5351dff91` |
| `docs/code-docs.md` blob | `f2472885f5b22e222cdad0a4f4490361f8741706` |
| Crate trees | `payments` `4415ce2d`, `picks` `860ac80e`, `quotes` `50344512`, `jobs` `c466dbd3`, `catalog` `28686dcd`, `licensing` `2c6b9899` |

### Checks run (on the claim base)

| Check | Exit | Result for this group's paths |
|---|---|---|
| `python3 scripts/check_rust_rules.py` | 0 | `rust rules: 0 problem(s)` |
| `python3 scripts/check_code_docs.py` | 0 | `check_code_docs: 0 problem(s)` |
| `python3 scripts/check_crates.py` | 0 | `crates: 0 problem(s)` |
| `python3 scripts/check_duplicates.py --strict` | 0 | 15 groups, 15 kept, 0 findings. Two kept groups touch this part: `app/licensing/src/daily_lists.rs:78` `name` with `own_record.rs:44` `code` (two enums' strings that only look alike) and `app/picks/src/status.rs:205` `steps_run` with `:246` `connected` (FEE-022 and FEE-052 named rules). Both reasons hold on reading. |
| `python3 scripts/trace_spec.py` | 0 | 747 requirements, 2,729 citations, 0 errors; `docs/spec/licensing.md` 48 and `docs/spec/quotes-pick.md` 57 citations |
| `cargo test --locked -p askhava-payments -p askhava-picks -p askhava-quotes -p askhava-jobs -p askhava-catalog -p askhava-licensing` | 0 | 354 unit tests passed, 0 failed, 0 ignored (six `src/lib.rs` test binaries: 29, 18, 71, 114, 51 and 70; doc-tests 1); integration and security suites are `Ci`'s (run 48905193225, `Checks` and `Lint and slow tests` success) |

These are static checks and unit tests, not runtime proof.

Suite evidence (D-7034): no `Ci` run exists on the `main` push of `9b81b47` (the `ci` workflow ran on the task branch, not on the merge). The run on the merged branch head `4a161daac5` (`claude/task/T972-cleanup-server`) has the identical commit tree `23219fdc…` (`git rev-parse HEAD^{tree} 4a161daac5^{tree}`), so it ran this exact code:

- `ci` run 48905193225, conclusion success; job `E2e` 150406167560 success: `main` project 281 passed; `scripts/e2e_late.sh` "all 12 late journeys passed", among them all four sentinel specs (`sentinel.spec.ts` 4, `sentinel_j2.spec.ts` 5, `sentinel_j3.spec.ts` 3, `sentinel_j4.spec.ts` 3 tests); no `✘` line in the log.
- `a11y` run 48905193203 on the same head, conclusion success.

This satisfies D-6334's "verify sentinel evidence on final audited code after T972" by tree identity; no journey was run locally (D-7034). If T125 needs a run on the `main` SHA itself, that is a `workflow_dispatch` of `ci` on `main` (runner's call, not this part's).

### Method and coverage, per crate

Each crate's `CLAUDE.md` was read whole; `NOTES.md` was grepped by requirement ID and by the words "known gap", "not built", "not modelled" and "until T"; code was read only by line range on the money, privacy, consent, sign-in and authorization paths below (D-3891). ASVS references are the section numbers mapped in `docs/threat-model.md`; any item-level claim is "not rechecked against the tag; T140". No stage-5 item-level ASVS certification is made (SEC-022, TD-SEC-28).

| Crate | Guide (whole) | Ranges read | Requirements checked | Threat rows |
|---|---|---|---|---|
| `payments` | `app/payments/CLAUDE.md` (34 lines, 7,204 bytes) | `src/service.rs:105-299` (card save, authorization, fee-mode switch); `src/charge.rs:100-262` (`fee_matches`, `open_intent`, `confirm_and_pay`, `confirm_answer`); `src/rules.rs:40-72` (tiers); `src/refunds.rs:100-330` (`request_refund`, `run_refund_retry`, `claim`, `charged_of`, `store`, `finish`); `src/refund_rules.rs:50-80`, `:187-215` (`talked`, `decide_unreachable`); `src/free_wins.rs:58-78`, `:300-377` (window, `win_blocked`, `use_win`); `src/models.rs:40-56` (FEE-015 text and version); `src/pick_fee.rs:62-68` | FEE-001, FEE-005, FEE-007, FEE-010 to FEE-016, FEE-022, FEE-026, FEE-036, FEE-047, CALL-007 | A3, A5, T5, T6, T7, T14, I18 |
| `picks` | `app/picks/CLAUDE.md` (41 lines, 5,730 bytes) | `src/release.rs:1-40` (module contract) and its function map; `src/released_view.rs:85-175` (`released_view`, `authorize`, `viewable`, `decide`); `src/auto_confirm.rs:127-292` (`auto_confirm_plan`, `facts`, `auto_confirm`); `src/unreachable_refund.rs:160-190` (`decision_template`); `src/service.rs:20-28` | PICK-018, PICK-022 to PICK-024, PICK-048, PICK-053, PICK-056, FEE-014, FEE-022, PRIV-005, BIZ-043 | A1, A7, T14, T15, I3, I4, I6, I18 |
| `quotes` | `app/quotes/CLAUDE.md` (28 lines, 5,803 bytes) | `src/job_page.rs` item map and `:143-160` (`job_page`'s card-holder check) | CARD-023, CARD-019, PRIV-006, PRIV-008 | I2, I6, I20 |
| `jobs` | `app/jobs/CLAUDE.md` (30 lines, 3,931 bytes) | `src/quote_token.rs:95-118` (`resolve`: hash-only lookup, revoked tokens refused) | SEC-037, JOB-015, TXT-029 | A7, I5, T8 |
| `catalog` | `app/catalog/CLAUDE.md` (15 lines, 2,484 bytes) | guide and `NOTES.md` greps only | INT-048, FEE-010 | A8 |
| `licensing` | `app/licensing/CLAUDE.md` (31 lines, 5,220 bytes) | `src/imports.rs:195` (the under-half refusal); `src/service.rs:415-432` (`roc_check_allows_card`: latest check `active` and fresh) | LIC-027, CARD-015 | A8, S4 |

Cross-crate callers read to judge the two journey findings (D-6835): `app/portals/src/confirm_pay.rs:1869-1891` (`authorized`) and `:2225-2253` (the card save after a paid Confirm); `app/intake/src/job_texts.rs:113-132`; `app/messaging/templates/en.json:527-531`.

What each read showed, in short:

- Fees: tier edges match FEE-001 exactly (`app/payments/src/rules.rs:48-56`: under $500.00 is $25, $500.00 to $1,500.00 inclusive $75, above $199); the recurring rule is 4 months (`RECURRING_MONTHS`, `rules.rs:21`); the FEE-015 text in `models.rs:45-50` is the spec's word for word.
- Charge: `fee_matches` reads the stored `payments.pick_fee` and any open PaymentIntent before any Stripe call and refuses another business's press as `MovedOn` (FEE-005, D-1871); intent and attempt keys are derived per pick and per try; no transaction is held across Stripe in the ranges read (R11, FEE-016; T7, T14; V15.4, V2.3, not rechecked against the tag; T140).
- Refund: `claim` takes the `pick_intent` row lock, decides the step with `RefundStatus::next`, stores it with its hourly retry task in one transaction and calls Stripe only after commit; a disputed charge is blocked with one alert (FEE-026; T7).
- Free first win: strict 90-day window (`free_wins.rs:62-71`, FEE-010); `win_blocked` and `use_win` claim every entity key in one savepoint and roll back a lost race (FEE-011, FEE-012).
- Release: details only through a `ReleaseProof` from `payments`, never the phone, the claim row stored before the vault opens; the later view re-checks the seat under share locks (PICK-022 to PICK-024, BIZ-043; I3, I4, I6; V8.2, V8.3, not rechecked against the tag; T140).
- Auto-confirm: a text pick never charges, then the filed Stripe answer, the tick, a charged fee and each void condition, in that order (PICK-048, PICK-056, FEE-014).
- Quote-page token: looked up by hash only; a revoked token is `None` (SEC-037; I5, T8).
- Licensing: a list under half the previous one is refused (`imports.rs:195`, LIC-027); an ROC card needs the latest check `active` and fresh (CARD-015).

### The two journey findings (D-6835)

**J-1. Two `payments.card_authorization` rows for one paid Confirm with save-card.** Confirmed by reading; filed as finding P1-01 below. On a first paid Confirm, `authorized` (`app/portals/src/confirm_pay.rs:1888`) appends the acceptance through `accept_authorization` (`app/payments/src/service.rs:287-297`) at the terms' version, and after the charge the save (`confirm_pay.rs:2242`) calls `save_card`, whose `insert_card` (`service.rs:155-165`) appends a second acceptance row at `AUTHORIZATION_VERSION` with the same text and press time. Both are legitimate writers of an append-only table, so nothing fails; the evidence table then shows two acceptances for one click (T222 attempt 7, T851 attempt 4 saw them identical).

**J-2. A day-3 `unreachable_no_talked` email after a 50-second masked call answered by a person.** Not a defect. CALL-007 (`docs/spec/calls.md:11`) says a call answered by a person, whatever its length, means the business talked to the homeowner. `talked` (`app/payments/src/refund_rules.rs:59-61`) is any call with `Answer::Person`, with no duration test; `decide_unreachable` (`refund_rules.rs:187-215`) then answers `NoRefund(Unmet::Talked)`, and `decision_template` (`app/picks/src/unreachable_refund.rs:175`) maps that to `unreachable_no_talked`, whose text (`app/messaging/templates/en.json:530`) is "no refund of your introduction fee. A person picked up one of the calls". FEE-022 requires this decision email to say which condition was met. The journey observed the specified outcome; no fix.

### Findings

Severity, requirement ID, file and line, what was seen, and the smallest fix. Ordered by severity.

| # | Severity | Requirement | File:line | Observed | Smallest fix |
|---|---|---|---|---|---|
| P1-01 | Low | FEE-015 (A5; threat row T6, ASVS V16.4, not rechecked against the tag; T140) | `app/payments/src/service.rs:155` (`insert_card`), with `app/portals/src/confirm_pay.rs:1888` and `:2242` | A first paid Confirm with "Save this card" writes two acceptance rows for one press: one from `accept_authorization` at the terms' version, one from `insert_card` at `AUTHORIZATION_VERSION`. After a fee-mode switch (terms version above 2) the second row also states version 2 for a press that accepted the higher version. No money effect: `may_confirm` and the FEE-042 evidence read the latest acceptance at or before the press, and both rows are true text. | In `insert_card`, first `SELECT id FROM payments.card_authorization WHERE business_id = $1 AND text = $2 AND accepted_at = $3 ORDER BY version DESC LIMIT 1` and use that row as the card's `authorization_id`; insert a new row only when none is found. No migration. Add one case to `tests/integration/tests/setup_intent.rs` (or the paid-Confirm save test): one paid Confirm with save gives exactly one row. Owner: a `payments` build task. |
| P1-02 | Low | D-473 | `app/picks/CLAUDE.md:29` | The `## Never break` bullet is only "PICK-053: `tier_and_visit_pick`": no invariant and no guarding-test path (`docs/code-docs.md` section 2). The invariant exists in `app/picks/src/service.rs:25-27`. | Replace the bullet with: "PICK-053, D-2332: a tier pick stores the package and its fee, a stale package stores nothing, and the text reply keys its link token `IdSecret` v1: `tests/integration/tests/tier_and_visit_pick.rs`." |
| P1-03 | Low | D-473 | `app/jobs/CLAUDE.md:4` | `## Purpose` ends mid-list ("T179 job numbers, T014 quote-page tokens;"), left by T179 (8acf08c560). | End the sentence: "...T014 quote-page tokens." |
| P1-04 | Low | D-473 | `app/payments/CLAUDE.md:9-11`; `app/jobs/CLAUDE.md:23`; `app/catalog/CLAUDE.md:7`, `:11`; `app/licensing/CLAUDE.md:13` | Seven `## Never break` bullets name no guarding test, against section 2's "each with its guarding test": payments "Amounts are unsigned whole cents", "`LedgerError` carries no database message", "`ledger_append` runs on the caller's connection"; jobs "`JobsError` never carries a value"; catalog INT-048 (names only the file the Phoenix market lives in) and "`CatalogError` carries no value"; licensing "The older `eligibility` ... does not apply the ... handyman block". (Bullets guarded by a named script, `check_rust_rules.py` or `kit/layers.json` with `check_crates.py`, are counted as guarded.) | Append to each bullet the test that pins it (for example the `src/tests/ledger_append.rs` case for amounts, an error-`Display` test for the error types, `tests/security/tests/` for the eligibility caller rule), or, where none exists, a one-line test in the crate's `src/tests/`. Doc-only for bullets whose test exists. |
| P1-05 | Low | D-473 (TXT-029, JOB-015) | `app/jobs/NOTES.md:55` | "Known gaps (D-1811): the check-in and feedback templates, `problem_reply` missing from `intake`'s `JOB_TEXT_TEMPLATES` ..., and the callers of `schedule_check_ins` and `answer_check_in`" is now false: `PROBLEM_REPLY`, `CHECK_IN_DAY3`, `CHECK_IN_DAY14` and `FEEDBACK_REQUEST` are in `app/intake/src/job_texts.rs:113-129`, `problem_reply` is in `app/messaging/templates/en.json:132`, and `schedule_check_ins` is called from `app/picks/src/release.rs` (`check_ins_at_release`) and `answer_check_in` from `app/intake/src/check_in_replies.rs`. | Edit the line in place (a line a change made false, section 2): "the D-1811 gaps are closed: ...", naming the four files above. |
| P1-06 | Low | D-473 (CARD-018) | `app/quotes/NOTES.md:61` | "The handler calling it when a business becomes eligible is not built yet (D-1021)" is false: T677 built `late_cards::run_became_eligible`, registered at `app/server/src/lib.rs:1291` (`app/quotes/NOTES.md:261` says so). | Edit the line in place: "...is `late_cards::run_became_eligible` (T677, D-5075)". |

Six findings: 0 Critical, 0 High, 0 Medium, 6 Low (one FEE-015 evidence defect, five code-docs defects). Every `## Never break` change recipe sampled (`app/payments/NOTES.md:167`, the FEE-015 wording recipe) works as written: `AUTHORIZATION_TEXT` and `AUTHORIZATION_VERSION` are in `src/models.rs` and the named test `setup_intent.rs` exists.

### Known residuals, logged elsewhere and not re-filed

- `app/payments/NOTES.md:123`: a refund blocked by a dispute stays blocked after the dispute closes (D-1545); the reconcile surfaces it (`NOTES.md:130`). FEE-026 says "blocked and flagged", which the alert does; what happens after a closed dispute is unspecified. Kept as logged.
- `app/quotes/NOTES.md:56`: intake's coverage line still calls towns-only `coverage` (D-3362); a business serving only a non-market town is not found by radius (D-3360). Logged gaps in another crate's caller.

### Not inspected (residual)

Bounded review (D-3891): non-test Rust under these six crates is far past one context, so the following were not read line by line and rest on their guides' guarding tests and the checks above: `payments` `ledger.rs`, `handlers.rs`, `disputes.rs`, `reconcile*.rs`, `off_session.rs` (beyond its use in `auto_confirm`), `three_ds.rs`, `late.rs`, `money_view.rs`, `receipts.rs`; `picks` `confirm.rs`, `settle.rs`, `backup_choice.rs`, `pick_ended.rs`, `email_code.rs`, `share_consent.rs` and the text-pick path; `quotes` matching, card gate, `quote_card.rs`, `quote_facts.rs`, `photos.rs`, `late_cards.rs`; `jobs` `service.rs` state machine, `followups.rs`, `feedback_purge.rs`, `purge_events.rs`; all of `catalog/src`; `licensing` `class_map.rs`, `holder.rs`, `pest_report.rs`, `own_record.rs`. The PICK-018 email path, the confirm-code gate (SEC-027, SEC-055) and the Stripe card-ownership check on a chosen `pm_` live in `portals` and `server` (part 2's group) and were read here only where a D-6835 finding needed them. `app/picks/NOTES.md:84` ("the signed `{link}` and the contact-to-pick check are not built (D-1565)") was not re-verified.

## Part 2

Fresh Opus audit, part 2 of 3 (T550, D-3891, D-4762): the crates `intake`, `businesses`, `messaging`, `privacy` and `calls` (people, contact details and messages), read against `docs/spec/`, `docs/threat-model.md` and `docs/code-docs.md`. T549 wrote part 1 beside this file; T125 merges both into `docs/audits/phase1-audit.md` with part 3 and the summary. Attempt 2 (D-7156): the WIP ref `claude/wip/T550-a1` (b112e7dbbe) could not be reached (`git fetch origin claude/wip/T550-a1`: "couldn't find remote ref"; `git cat-file -t b112e7dbbe`: not a valid object), so its findings P2-01 to P2-14 are not copied here. This part was redone from the claim base, auditing first the areas that attempt listed as not reviewed: message-log retention, the inbox dedupe query, the remaining intake, businesses and calls paths, and the `job_texts` consent race. Its findings are numbered afresh from P2-01.

### Critical and High

None. This part has no Critical or High finding, so it does not hold the stage-5 proof (`docs/build-readiness.md:42`). One Medium finding needs a plan change, because no task owns the work: P2-01, BIZ-023's add-member path and owner email are not built.

### Base audited

All checks and reads below ran on one fixed base (D-6334). The app, migrations, tests and spec trees are the same as part 1's base `9b81b47`. Between `9b81b47` and this claim, `git diff --name-only 9b81b47 2301188c` lists only `docs/audits/phase1-audit-part-1.md`, `docs/decisions.md`, `kit/plan.lock`, `kit/prompts/T125.md`, `kit/prompts/T550.md` and `kit/tasks.json`, so only reports and the plan changed.

| Item | Identity |
|---|---|
| Claim commit (`main`) | `2301188c619b5bf26fefe23503a756c6a61b0c91` (T549 merged; after T971, T972, T120) |
| Commit tree | `16f2816e68daa8ee969b5c3941e554231caba408` |
| `app/` tree | `552f66aed82aab9c491b67dbabf676bdf142d901` (same as part 1) |
| `migrations/` tree | `ad278daa0792d99264cb134cee74802e718656e3` (same) |
| `tests/` tree | `810b74d3ba5d28289bab1bf6bb241055cee473f4` (same) |
| `docs/spec/` tree | `da745a91096c54b6b50baf0743f5a69dd42e4520` (same) |
| `docs/owner-guide.md` blob | `b8f4e13b26ab8ea17185aaaecb0641182b5e708d` |
| `docs/threat-model.md` blob | `c623563b1095486d985da10dcc0fe2d5351dff91` |
| `docs/code-docs.md` blob | `f2472885f5b22e222cdad0a4f4490361f8741706` |
| Crate trees | `intake` `9ea6cd64`, `businesses` `d599180a`, `messaging` `5e6a0dee`, `privacy` `b626c122`, `calls` `46547e63` |

### Checks run (on the claim base)

| Check | Exit | Result for this group's paths |
|---|---|---|
| `python3 scripts/check_rust_rules.py` | 0 | `rust rules: 0 problem(s)` |
| `python3 scripts/check_code_docs.py` | 0 | `check_code_docs: 0 problem(s)` |
| `python3 scripts/check_crates.py` | 0 | `crates: 0 problem(s)` |
| `python3 scripts/check_duplicates.py --strict` | 0 | 15 groups, 15 kept, 0 findings. Four kept groups touch this part: `app/businesses/src/backup_address.rs:59` / `email_verification.rs:82` `code_of` (each keyed by its own `CODE_ACTION`); `app/businesses/src/channel_preference.rs:31` / `app/portals/src/business_signup.rs:479`; `app/businesses/src/status.rs:65` / `:77` (two rules that today agree); `app/messaging/src/mailbox_code_mail.rs:48` / `signin_mail.rs:45`; `app/privacy/src/conversation_email.rs:339` / `update_email.rs:336` (each audits under its own subject). All reasons hold on reading. |
| `python3 scripts/trace_spec.py` | 0 | 747 requirements, 2,729 citations, 0 errors; citations per spec file: `businesses.md` 58, `calls.md` 25, `consent.md` 36, `intake.md` 50, `messaging.md` 46, `privacy.md` 31 |
| `cargo test --locked -p askhava-intake -p askhava-businesses -p askhava-messaging -p askhava-privacy -p askhava-calls --lib` | 0 | 1,249 unit tests passed, 0 failed, 0 ignored (`businesses` 37, `calls` 22, `intake` 1,037, `messaging` 66, `privacy` 87); `Ci` runs the integration and security suites |

These are static checks and unit tests. They do not prove runtime behaviour.

Suite evidence (D-7034): this code tree is the one part 1 cites. `ci` run 48905193225 and `a11y` run 48905193203 both concluded `success` (`gh run view`) on head `4a161daac52ffa69808ec039b86d2d7bb9ea1018`. That head has the same commit tree as `9b81b47`, whose `app/`, `migrations/` and `tests/` trees match this claim's (table above). No journey was run locally (D-7034). No `ci` run exists on `main`'s push of `2301188c` (`gh run list --commit` lists only `backup-runner` runs).

### Method and coverage, per crate

Each crate's `CLAUDE.md` was read whole. `NOTES.md` was grepped by requirement ID, by `(never N)` and by "known gap". Code was read only by line range, on the privacy, consent, opt-out, retention and authorization paths below (D-3891). Each guide was also checked by script:

- Every `(never N)` pointer in it resolves in its `NOTES.md`: none missing.
- Every test file it names exists: none missing.
- Every test-name prefix it names exists: all found; the `td_int_66_*` tests are macro-made in `app/intake/src/tests/age_stop_school.rs:47`.

| Crate | Guide (whole) | Ranges read | Requirements checked | Threat rows |
|---|---|---|---|---|
| `intake` | `app/intake/CLAUDE.md` (55 lines, 5,990 bytes) | `src/job_texts.rs:1-40`, `:268-395`, `:686-782` (`job_text_step`, `way`, `text_gate`, `paused_under_lock`, `hold`, `queue`); `src/rules.rs:420-437` (`split_name_address`); `src/conversation.rs:830-873` (`take_name_address`); `src/service.rs:1495-1500` (`may_text_request`) | CON-021, CON-028, QH-001, QH-006, QH-007, TXT-042, PICK-046, INT-027 | I3, I14, D4 |
| `businesses` | `app/businesses/CLAUDE.md` (36 lines, 6,982 bytes) | `src/team.rs:400-475` (`add_member`, `set_roles`), `:532-560` (`link_phone`); `remove_member`'s contract `:466-475` | BIZ-023, BIZ-033, CALL-012 | E6, S6 |
| `messaging` | `app/messaging/CLAUDE.md` (47 lines, 6,187 bytes) | `src/retention.rs:1-142` (`cut_bodies`, `message_log`); `src/handlers.rs:1-120` (`receive_inbound`, `receive_status`); `src/models.rs:80-115` (`first_event`, `insert_inbox`), `:1018-1030` (`drop_email`); `src/email_due.rs:240-315`; `src/purge.rs:1-115`; `src/rules.rs:386-404`, `:505-520`, `:600-670` (`detect_opt_out`, `sole_word`, `fold`); `src/keywords.rs:168-180`; `src/mode.rs:220-250` (`send_on_line`); `src/outbox_sender.rs:20-30`; `src/receipt_email.rs:190-230` | TXT-012, TXT-019, TXT-020, CON-008, CON-018, CON-035, PRIV-027, FEE-031 | S1, I21, D4, A5 |
| `privacy` | `app/privacy/CLAUDE.md` (40 lines, 7,460 bytes) | `src/api.rs:253-370` (`read_contact`, `read_for_release`, `read_for_pick_code`, `read_own_contact`, `read_for_owner`); `src/models.rs:220-322` (`GRANTS`, `grant_for`); `src/message_body.rs:1-31` | PRIV-003, PRIV-004, PRIV-005, PICK-023, CALL-005, SEC-046, SEC-047, TXT-020 | I3, I13, E2 |
| `calls` | `app/calls/CLAUDE.md` (30 lines, 5,202 bytes) | `src/link_reply.rs:40-140` (`link_pin`, `link_reply`, `lock_phone`, `refusals_today`) | CALL-011, CALL-012, CALL-025 | S7, S15 |

Cross-crate callers read to judge the areas above: `app/server/src/inbound_text.rs:10-40` and `:380-430` (inbound order, `receive_inbound` in the delivery's transaction, failure alert and retry); `app/server/src/lib.rs:2878-2900` (`register_notice_senders`); the `migrations/0042`, `0043`, `0089`, `0182` and `0207` outbox, inbox and email-outbox constraints; `app/portals/templates/business_team.html` and `app/portals/src/guarded_changes.rs:23-25`, `team_page.rs:22` (team routes).

What each read showed, in short:

- **Message-log retention (TXT-019, TXT-020, PRIV-027): holds.** A sent text keeps no body from the send on (`migrations/0042_messaging_outbox.sql:34`). Only `queued` and `sending` rows may hold a body (`0182:26`), and `cut_bodies` ends those as `failed` once they are 30 days old (`retention.rs:125-136`). Rows are never deleted, and the template ID stays. Unsent emails are dropped with their bodies at 72 hours, or 23 hours after a first unsure send (`email_due.rs:54-56`, `:248-260`). `privacy.message_body` loses rows after 30 days (`message_body.rs:30`). Twilio bodies are redacted on day 31 (`purge.rs:27`); see P2-05 for how the scan scales.
- **Inbox dedupe (TXT-012, SEC-039): holds.** `receive_inbound` writes the `webhook_event` row (`ON CONFLICT DO NOTHING RETURNING`) and the `inbox` row in one savepoint (`handlers.rs:58-66`). `server` calls it inside the delivery's transaction (`inbound_text.rs:404`), and a failed step records its alert and retry task in that same transaction (`:417-423`). So no repeat is processed twice, and no first delivery is marked seen without its effect. `messaging.inbox.message_sid` is also `UNIQUE` (`0043:22-25`).
- **`job_texts` consent race (CON-021, CON-028): not a defect.** `way` and `text_gate` read the `sms` consent record and `send_window` outside a transaction (`job_texts.rs:343-391`), so an opt-out can commit between that gate and `queue`'s insert (`:737-780`). A row queued that way is caught later: every homeowner row is checked again at send by `mode::send_on_line` through `optout::send_checked` (`mode.rs:228-249`; guide "A homeowner is re-checked at send" and `optout_flow.rs`). The consent record itself only grows (CON-022); only an opt-out ends it, and the send-time check catches that. One effect remains, and D-492 already accepts it: a `pick_lapsed` text that lists quotes records its PICK-016 Terms line when it is queued (`record_lapse_terms`, `:782`), even if the send-time check later blocks the row.
- **Vault grants (PRIV-003 to PRIV-005, PICK-023, CALL-005): hold.** `GRANTS` (`privacy/src/models.rs:227-299`) gives `(Picks, Release)` and `(Picks, ReleasedView)` only name, email and address, never the phone or `OnsiteContact`. It gives `(Calls, CallReadback)` only name and address, and gives the phone only to `Messaging`, `Calls` (bridge), `Picks` (pick code), the homeowner's own record and Casey's two owner purposes. `grant_for` refuses a request if any field it asks for is outside the grant (`:317-322`). `read_contact` also refuses any reader other than `Messaging` or `Calls` (`api.rs:268-273`).
- **Business team (BIZ-023, BIZ-033, CALL-012).** `add_member` and `set_roles` check `acting_owner` under a transaction, and `set_roles` keeps the owner's roles both set (`team.rs:405-466`). `link_phone` approves only the owner's own phone at once (`:540-545`). P2-01 covers what is missing.
- **LINK reply (CALL-011, CALL-025): holds.** `link_pin` accepts exactly "LINK" plus 4 ASCII digits (`link_reply.rs:60-65`). Each phone takes a transaction advisory lock before its refusal count is read, so parallel replies are counted one at a time, with at most 3 refusals a day (`:85-121`).
- **Opt-out detection (CON-008, CON-035).** The word lists match CON-008 (`rules.rs:386-404`). `fold` handles case, accents, apostrophes and hidden formatting characters, but not compatibility forms such as fullwidth letters (P2-02).

### The two journey findings (D-6835)

**J-3. The stored homeowner name keeps a trailing comma (`split_name_address`).** Confirmed by reading; filed as P2-03. `split_name_address` (`app/intake/src/rules.rs:424-436`) splits on whitespace and returns `words[..at].join(" ")` unchanged. Only the house-number word has its punctuation trimmed (`number`, `:425`). So "Zelda Fake, 123 Test St" stores the name "Zelda Fake,", and `take_name_address` seals that name in the vault (`conversation.rs:849-866`). The released view and the release email show it.

**J-4. `charge_receipt`'s queued time follows the real clock, not the app clock.** Confirmed by reading; filed as P2-04. `run_receipt_email` stamps every receipt row with `Timestamp::now()` (`app/messaging/src/receipt_email.rs:225`) and has no `_at(now)` form. `register_notice_senders` registers it without the worker clock (`app/server/src/lib.rs:2882-2900`). The business-notice handler beside it does get the worker clock. In production both clocks are the system clock, so there is no effect there. Under the manual clock (twin, journeys) they differ.

### Findings

Each finding has a severity, a requirement ID, a file and line, what was seen and the smallest fix. They are ordered by severity. ASVS references are to the mapped section and its `docs/threat-model.md` row, not rechecked against the tag; T140.

| # | Severity | Requirement | File:line | Observed | Smallest fix |
|---|---|---|---|---|---|
| P2-01 | Medium | BIZ-023 (threat row E6, ASVS V8.2, V8.3, not rechecked against the tag; T140) | `app/businesses/src/team.rs:405` (`add_member`), `:474` (`remove_member`); `app/businesses/CLAUDE.md:19` | BIZ-023 says "The owner can add team members ... and adding or removing one is logged and emailed to the owner". Adding and removing are logged (audit rows), but: (a) `add_member` has no caller outside tests (`grep -rn 'add_member\b' app`). The team page has forms only for role change and removal (`app/portals/templates/business_team.html:17`, `:30`), and the only team routes are `/b/team`, `/b/team/role` and `/b/team/remove` (`app/portals/src/team_page.rs:22`, `guarded_changes.rs:23-25`). So an owner cannot add a member. (b) Nothing emails the owner on an add or a removal. The guide records this as "no task sends BIZ-023's owner email yet" (D-963), and TD-BIZ-06 (`docs/test-design.md:630`) names the email, but `tests/integration/tests/team_members.rs` has no email assertion. A search of `kit/tasks.json` found no task that builds either part. | Plan change: one build task (portals, businesses, messaging) adds a step-up-guarded `/b/team/add` form beside role and remove (SEC-038, as `guarded_changes.rs` does) that calls `businesses::api::add_member`. In the same transaction as each add and removal, it queues one owner email through the account-email sender. It extends TD-BIZ-06 to assert one email per change. |
| P2-02 | Low | CON-008, CON-035 (threat rows I21, D4; ASVS V8.1, V2.3, not rechecked against the tag; T140) | `app/messaging/src/rules.rs:642` (`fold`); `app/messaging/src/keywords.rs:171` (`keyword`) | `fold` lower-cases, folds accents and marks hidden formatting characters, but applies no compatibility normalization. A fullwidth "ＳＴＯＰ" (U+FF33 ...) folds to "ｓｔｏｐ", which is alphanumeric and so kept, and it equals no listed word. The detector runs on the raw `Body` (`app/server/src/inbound_text.rs:18-19`), so a text that is only an opt-out word does not opt out. The scrubber's copy of the same text is normalized with NFKC (`app/privacy/src/scrub.rs:4`, `:22`) and reads "stop", so the two disagree. CON-035 says "an error falls on the opt-out side" (`rules.rs:510`). `keyword` (HELP, INFO, AYUDA) has the same gap. | In `fold` and `keyword`, apply NFKC before lower-casing (`unicode_normalization::UnicodeNormalization::nfkc`, already a workspace dependency through `privacy`; adding it to `messaging/Cargo.toml` needs a `docs/decisions.md` line). Add fullwidth and mathematical-bold "STOP" and "HELP" vectors to `tests::optout_words::td_con_04_*`. |
| P2-03 | Low | INT-027 (threat row I3, ASVS V14.2, not rechecked against the tag; T140) | `app/intake/src/rules.rs:436` | Judged under D-6835 (J-3): the name part keeps all trailing punctuation ("Zelda Fake," and "Zelda Fake -" both stay as typed). The address part keeps it too ("123 Test St!!"). The sealed name and address are what the business sees on release. | Trim non-alphanumeric characters from the end of both parts: `words[..at].join(" ").trim_end_matches(\|c: char\| !c.is_alphanumeric())`, and the same for the address. Add the comma, dash and "!!" cases to the INT-027 split tests. |
| P2-04 | Low | FEE-031, D-1030 (A) | `app/messaging/src/receipt_email.rs:225`; `app/server/src/lib.rs:2882` | Judged under D-6835 (J-4): the receipt row's `queued_at` and `not_before` follow the real clock while the email drain reads the worker clock (`EmailDrain::new(..., clock)`, `app/server/src/lib.rs:3026`). On a manual clock moved more than 72 hours ahead (twin, the late journeys), the next drain finds the new receipt older than `EXPIRE_AFTER` (`email_due.rs:56`, `:254`). It drops the receipt and raises the High `EXPIRED_ALERT`, so the FEE-031 receipt never goes. Production is unaffected, because both clocks are the system clock. | Add `run_receipt_email_at(pool, sender, task, now)` taking the worker's `now`, like `run_job_text_at`, and register it in `register_notice_senders` with the clock that `run_business_notice` already gets. Add a unit test with a fixed clock ahead of real time. |
| P2-05 | Low | PRIV-027, TXT-020 (threat row I9, ASVS V14.2, not rechecked against the tag; T140) | `app/messaging/src/purge.rs:55-63`, `:96-114` | The daily `queue_body_deletes` scan selects every inbox and outbox SID older than 31 days, all history included. It then attempts one `enqueue` per SID and relies on the dedupe key to make repeats no-ops. Inbox and outbox rows are kept for the consent-log period (CON-022), so each day's scan grows with every text ever sent, one statement per SID. The doc comment "that has none yet" (`:47`) describes a filter the query does not have. | Add `AND NOT EXISTS (SELECT 1 FROM core.task t WHERE t.dedupe_key = 'messaging.body_delete:' \|\| sid)` to both arms of the select (no code deletes `core.task` rows: `grep -rn 'DELETE FROM core.task'` finds none). Keep the dedupe key as the guard against races. |
| P2-06 | Low | D-473 (BIZ-051, TXT-035) | `app/businesses/CLAUDE.md:28` | The guide says "business text sends do not yet check `may_text`". That is false: since T573 the business outbox sender checks `may_text` before reading the number (`app/messaging/src/outbox_sender.rs:23-28`; `app/messaging/CLAUDE.md` "A business row is sent only from the business number after `may_text`", `tests/integration/tests/outbox_business_rows.rs`). The same guide's `:34` says so too. | Delete the clause "business text sends do not yet check `may_text`," from `:28`. |
| P2-07 | Low | D-473 (TXT-012) | `app/messaging/src/handlers.rs:12-13` | The `//!` says "The contract for the routing task that wires these to Twilio's webhooks (none exists yet, D-861)". That route exists: `app/server/src/inbound_text.rs:404` calls `receive_inbound` inside the delivery's transaction. | Replace "(none exists yet, D-861)" with "(`server::inbound_text`)". |
| P2-08 | Low | D-473, D-3347 | `app/intake/Cargo.toml:3`, `app/businesses/Cargo.toml:3`, `app/messaging/Cargo.toml:3`, `app/privacy/Cargo.toml:3`, `app/calls/Cargo.toml:3` | All five `description` lines begin "Ask Hava ...", a superseded brand (`CLAUDE.md`: brand Laftly, D-3347). Customers do not see these lines, but they are the first words a session reads about each crate. | Change "Ask Hava" to "Laftly" in the five descriptions. Package names (`askhava-*`) stay. |

Eight findings: 0 Critical, 0 High, 1 Medium, 7 Low. By kind: one unbuilt requirement, three behaviour defects, one scaling defect, and three code-docs defects. One `## Never break` change recipe was sampled: messaging `(never 21)`, `NOTES.md:302`. It names `message_log_retention.rs` with `td_txt_07_*` and `td_con_25_*`, and the file exists.

### Open Gate C blockers, listed and not certified (D-6342, D-6390)

- CR-WEBCHAT W01 to W08 stay open, uncertified stage-6 Gate C blockers: T975 (W01 to W03), T976 (W04, W05), T977, T978, T979 and T980. The historical run of 19 red and 17 green is not a fix and certifies nothing. This part declares no web-chat path secure.
- CR-OWNER O01 to O07 are confirmed red, open and uncertified Gate C blockers, planned as T982 to T989. This part does not declare the owner portal secure or waive any existing evidence.
- T991 (`shared-signin-needed-layout`) and T992 (`quote-card-presentation`) are open, uncertified stage-6 Gate C UI blockers. The stage-5 checkpoint does not move.

### Known residuals, logged elsewhere and not re-filed

- `app/businesses/CLAUDE.md:19` (D-963): a member who loses "Confirm and billing" keeps the phones it linked, and audit rows name the business, not the acting member (threat row E6; ASVS V16, not rechecked against the tag; T140). Both are logged gaps, so not re-filed. The missing owner email in the same line is filed as P2-01 because no task owns it.
- `app/businesses/CLAUDE.md:26` (D-1846): the sign-up route must call `start_signup_check` first. `app/server/src/business_signup.rs:925` and `:2146` do.
- `app/messaging/src/outbox_sender.rs:20`: the Twilio sent-log lookup that would settle an `unknown` row (OPS-017) is not built (logged).

### Not inspected (residual)

This review was bounded (D-3891). Non-test Rust in these five crates is about 83,000 lines (`intake` 35,499, `messaging` 17,042, `businesses` 14,854, `privacy` 10,620, `calls` 5,377), so the following were not read line by line. They rest on their guides' guarding tests and the checks above:

- `intake`: the web-chat and page steps (`web_*`, `page_*`), `age*.rs` and `age_school.rs`, the emergency flow, `consent_records`, the under-13 purge and `request_no_reply`.
- `privacy`: `scrub.rs` and `scrub_context.rs` (guarded by the 99% recall corpus), `vault.rs`'s seal and open, `photos.rs`, `media_fetch.rs`, `purge.rs`, `rotation_backlog.rs`, `business_contacts.rs`, `conversation_email.rs`, `update_email.rs`, `suppression_phone.rs` and `consent_phone.rs`.
- `messaging`: `optout.rs` beyond `send_checked`'s contract, `outbox_sender.rs` beyond its header, `retries.rs`, `email.rs`, the notice and digest senders, `consent_purge.rs`, `suppression_*.rs`, quiet hours (`send_window.rs`, guarded by `prop_quiet_hours_props`) and the templates.
- `businesses`: `status.rs`, `consent.rs` beyond `may_text`'s place, `backup_address.rs`, `email_verification.rs`, `own_quiet_times`, the sign-up checks and `join_facts`.
- `calls`: `voice.rs`, `lifecycle.rs`, `pins.rs`, the safety switch and its key retry, line close and turn binding.
- Not checked: whether the email drain is registered when no email-provider key is set. If it is not, unsent email bodies would outlive TXT-020's 30 days until it is.

## Part 3

Fresh Opus audit, part 3 of 3 (T125, D-3891, D-4762): the crates `portals`, `server`, `site`, `core`, `adapters`, `ai`, `ops` and `recovery`, `migrations/`, and the served pages' accessibility, read against `docs/spec/`, `docs/threat-model.md` and `docs/code-docs.md`. Findings are filed; no fix is made. ASVS references are the mapped section and its `docs/threat-model.md` row, not rechecked against the tag; T140; no stage-5 item-level certification (SEC-022, TD-SEC-28).

### Base audited

| Item | Identity |
|---|---|
| Claim commit (`main`) | `66cf7a7334329d2b479d3c1c2f31bca011c45300` (T550 merged) |
| Commit tree | `50c3b2f204e8c0d85f0802183bda4ba8efcee74f` |
| `app/` tree | `552f66aed82aab9c491b67dbabf676bdf142d901` (same as parts 1 and 2) |
| `migrations/` tree | `ad278daa0792d99264cb134cee74802e718656e3` (same) |
| `tests/` tree | `810b74d3ba5d28289bab1bf6bb241055cee473f4` (same) |
| `docs/spec/` tree | `da745a91096c54b6b50baf0743f5a69dd42e4520` (same) |
| `docs/owner-guide.md`, `threat-model.md`, `code-docs.md` blobs | `b8f4e13b`, `c623563b`, `f2472885` (same) |
| Crate trees | `portals` `215cb16d`, `server` `8477159a`, `site` `a14b0094`, `core` `ea1c7aa5`, `adapters` `b5ed91f9`, `ai` `dae604a2`, `ops` `de80a317`, `recovery` `5549541e` |

`git diff --name-only 9b81b47 66cf7a73` lists only the two part files, `docs/decisions.md`, `kit/plan.lock`, `kit/prompts/T125.md`, `kit/prompts/T550.md` and `kit/tasks.json`: report and plan changes only, so all three parts share one code, test, spec and guide base.

### Checks run (on the claim base)

| Check | Exit | Result for this group's paths |
|---|---|---|
| `python3 scripts/check_rust_rules.py` | 0 | `rust rules: 0 problem(s)` |
| `python3 scripts/check_code_docs.py` | 0 | `check_code_docs: 0 problem(s)` (it misses P3-06, P3-17, P3-18) |
| `python3 scripts/check_crates.py` | 0 | `crates: 0 problem(s)` |
| `python3 scripts/check_duplicates.py --strict` | 0 | 15 groups, 15 kept, 0 findings; nine kept groups touch this part (`portals` `address_changes.rs:98`/`guarded_changes.rs:48`, `business_auth.rs:221`/`step_up_page.rs:176`, `business_signup.rs:479`; `server` session-code, `try_from`, `see_other`, vault-holder and `signed_in` groups; `site` `not_found.rs:43`/`pages.rs:294`); reasons hold |
| `python3 scripts/trace_spec.py` | 0 | 747 requirements, 2,729 citations, 0 errors |

Static checks, not runtime proof. Suite evidence (D-7034): `ci` run 48905193225 (E2e success) and `a11y` run 48905193203 (job `Ally` 150406167557, success) on head `4a161daac5`, whose `app/`, `migrations/` and `tests/` trees equal this base's; and the nightly `a11y` run 48919434987 on `main` `9b81b47e` (job `a11y / Ally` 150454638403, success, about 26 minutes). No `a11y` or `ci` run exists on `main` `66cf7a73` or `2301188c` (`a11y.yml` runs on `claude/**` pushes and the nightly); later branch runs of 28 to 37 s were skips (`run=false: no Ally input changed`). No journey was run locally.

### Accessibility (WCAG 2.2 AA; A11Y-001, A11Y-002, A11Y-005, A11Y-008, A11Y-021)

`Ally` job 150406167557 log: `run=true` (line 259), `Running 1621 tests using 1 worker` (761), `1621 passed (23.8m)` (2387); no `✘`, failed, flaky or skipped test. Coverage: the route-inventory test passed (763, A11Y-002), 96 page states over 72 routes, each axe-scanned at 320, 768 and 1280 px (`WIDTHS`, `tests/a11y/fixtures.ts:27`; tags `wcag2a` to `wcag22aa`, `:30`; `REVIEWED_INCOMPLETE = []`, `:33`); 96 reflow tests at 320 px and 400% zoom (A11Y-008, e.g. line 632), plus text spacing and reduced motion; keyboard-only J1 and J2 at three widths (315-320), `j_full_keyboard` web chat, J1 and J2 (2379-2381), J3 (2382), J4 (2383). No `disableRules`, `exclude`, `test.skip`, `fixme` or `only` in `tests/a11y`; `NOT_PAGES` (`fixtures.ts:39-50`) holds 10 reasoned non-HTML routes. Template greps: every `<img` has `alt`, every `<html` has `lang`, no positive `tabindex`, no `user-scalable`/`maximum-scale`, every visible field has a `<label for>`; `main:focus { outline: none; }` (`app/site/static/site.css:302`) is the skip-link target only. No accessibility finding. Residual: 200% text-only resize (WCAG 1.4.4) is covered only by the stricter 400% reflow emulation; screen-reader (A11Y-022) and email (A11Y-019, A11Y-034) checks are outside this suite.

### Method and coverage, per crate

| Crate | Guide (whole) | Ranges read | Requirements checked | Threat rows |
|---|---|---|---|---|
| `portals` | 46 lines, 5,094 bytes | `session.rs:100-235`, `:315-374`; `security.rs:320-409`; `business_auth.rs:300-349`, `:427-494`, `:800-1069`, `:1170-1269`; `confirm_pay.rs:370-430`, `:1150-1269`, `:1640-1752`; `owner_auth.rs:236-305`, `:379-498`; `action_links.rs:256-495`, `:520-654`; `business_portal.rs:56-143`; `address_changes.rs:130-234`; `homeowner_portal.rs:115-297`; `pick_flow.rs:488-537`, `:585-684` | SEC-004, -005, -007, -008, -009, -012, -019, -024 to -027, -038, -042, -043, -046, -048, -055, BIZ-051, PICK-033, PICK-053, PRIV-021, CON-035 | S5, S6, S10, S12, S13, T3, T8, T12, T13, T14, I3, I6, I12 |
| `server` | 43 lines, 6,966 bytes | `lib.rs:15-40`, `:690-826`, `:1650-1665`; `main.rs:30-104`; `inbound_text.rs:240-400`, `:530-559`; `call_status.rs:76-112`; `inbound_voice.rs:130-150`, `:265-282`; `action_links.rs:190-300`, `:556-645`, `:1365-1405`; `job_page_route.rs:1-40`, `:116-135`, `:272-314`; `business_signup.rs:648-727`, `:1515-1566`; `homeowner_portal.rs:335-400`; `offdb_stream.rs:423-444`; `business_guarded_changes.rs:100-122`, `:246-270` | SEC-012, -014, -016, -019, -025, -026, -034, -038, -039, -042, -048, PRIV-016, OPS-007, OPS-011, BIZ-038, BIZ-040 | S1, S14, T8, T12, T13, I5, I6, I9, I12, D1 |
| `site` | 18 lines, 2,934 bytes | `not_found.rs:60-115`; `chat.rs:300-345`, `:495-530`, `:1195-1225`; `pages.rs:316-327`, `:697-725`; template wording greps | WEB-007, -020, -024, -027, WORD-002, BIZ-030, SEC-014, -040, -042 | I9, I12 |
| `core` | 34 lines, 5,876 bytes | `logging.rs:35-100`, `:195-225`; `settings.rs:300-330`, `:436-480`; `ids.rs:150-260`; `tasks.rs:200-230`, `:314-332`, `:386-416`; `clock.rs:30-60`; `brand.rs:400-421`; `rate_limit.rs:160-200`; `data/brand.json` | SEC-001, -002, -017, -035, -037, -039, -040, PRIV-016, -017, JOB-006, -007, WORD-001 | A2, I8, I9, I12, T6 |
| `adapters` | 24 lines, 4,543 bytes | `signatures.rs:115-402`; `base.rs:25-134`, `:320-439`; `config.rs:90-214`; `payments.rs:436-497` | SEC-002, -016, -017, -018, -032, -039, -049, -051, PRIV-016 | S1, S14, T8, A2, I8, I9, I10 |
| `ai` | 25 lines, 3,030 bytes | `lib.rs:1-22`; `api.rs:15-29`; `switch.rs:55-239`; `service.rs:160-279`; `models.rs:210-284`, `:308-316`; `privacy/src/scrub.rs:495-516` | AI-001, -004, -005, -006, -008, -021, -023, -028 | T4, I7, I20, I23 |
| `ops` | 22 lines, 3,035 bytes | `service.rs:20-139`; `safe_mode.rs:1-172`; `owner_alerts.rs:1-60`; `models.rs`, `help_requests.rs` greps | OPS-001, -003, -004, -010, -023, -024, PRIV-006, -016, -028, JOB-005 | A9, I17 |
| `recovery` | 18 lines, 3,200 bytes | `backup.rs:117-276`; `restore.rs:170-259`; `replay.rs:1-24`, `:153-169` | OPS-010, -013, -015, -016, -017, -051, PRIV-018, -024, SEC-052 | A9 |
| `migrations/` | n/a | all 136 files' first line; GRANT/REVOKE, trigger, PII-column and `*_cents` greps; `0043:1-20`, `0053:66-80`, `0070:18-48`, `0090:1-50`, `0110:1-28`, `0121:1-50`; `tests/integration/tests/schema_grants.rs:141-151` | OPS-010, FEE-028, SEC-017, PRIV-002, D-092, D-1520 | T6, A9 |

What the reads showed, in short:

- Cookies and CSRF: every portal cookie is `__Host-`, `Secure; HttpOnly; SameSite=Lax; Path=/` (`portals/src/session.rs:131-139`); `start_session` replaces the old session (`:167-194`); the CSRF token is compared in constant time (`:331-346`); `is_cross_site` reads `Sec-Fetch-Site` first (`security.rs:346-361`) (T3; V3.5, not rechecked against the tag; T140).
- Business sign-in (S6, T8): a link is 64 lower-case hex, used once under a lock (`business_auth.rs:802-807`, `:1208-1243`); a new device needs a Verify code with tries reserved first (`:1001-1042`). Owner idle end 30 minutes, capped at 12 hours (`owner_auth.rs:256-259`).
- Confirm and pay (I6, S12, T14): `mine` refuses another business's pick or a person without "Confirm and billing" with one 404 and an `authz_denied` event (`confirm_pay.rs:1236-1258`); `code_gate` runs before any Stripe call (`:1723-1751`).
- Action links (T12, T13): opening reads in a rolled-back transaction (`server/src/action_links.rs:266-285`); a `POST` needs `CsrfForm`; hashes are bound to kind, object and token (`portals/src/action_links.rs:273-279`).
- Webhooks (S1, SEC-016): every Twilio route calls `verified()` before the database (`server/src/inbound_text.rs:276`, `:288`), signing over `public_base`, not `Host` (`:302-303`); MACs compared in constant time, Stripe, Svix and Lob timestamps within 300 s (`adapters/src/signatures.rs:248`, `:338`, `:343-350`).
- Logging (I9, I5): the request log records the route template, never the URI (`server/src/offdb_stream.rs:429-432`); `Redacted` prints `[redacted]` and has no `Serialize` (`core/src/logging.rs:63-73`); link tokens are 16-byte salts and HMAC-SHA256 with redacted `Debug` (`core/src/ids.rs:156-250`).
- AI (T4, I7): the request has no `tools` key, is schema-constrained (`ai/src/service.rs:200-208`); the AI-008 gate allows live calls only with zero retention or the switch on with no record missing (`switch.rs:89-96`).
- Fees and wording (site): fees come from `payments::Tier::cents()` ($25 / $75 / $199, `site/src/pages.rs:325-327`); "by job size" wording and the WORD-002 contractor line are in the templates; "Commission" appears only in "Arizona Corporation Commission"; no "vetted", "best" or ranking.
- Migrations: every file opens with `--`; the ledger, audit log, switch history and consent tables revoke UPDATE, DELETE and TRUNCATE (`0090:45`, `0021:30`, `:66`, `0044:28`, `0053:62`, `0054:28`); no plaintext homeowner phone, email, name or address outside the vault.
- Safe mode fails closed (`ops/src/safe_mode.rs:61-74`); backups pass the password only in `PGPASSWORD` with a cleared environment and encrypt to an `age` recipient (`recovery/src/backup.rs:151-181`).

### Findings

Ordered by severity. ASVS: the mapped section and threat-model row, not rechecked against the tag; T140.

| # | Severity | Requirement | File:line | Observed | Smallest fix |
|---|---|---|---|---|---|
| P3-01 | Medium | SEC-038 (threat row S13; ASVS V6.3, not rechecked against the tag; T140) | `app/server/src/action_links.rs:1371-1402`; `app/portals/src/business_portal.rs:67`, `:87` | SEC-038 (`docs/spec/security.md:42`) requires a fresh Verify code within 5 minutes for "linking or approving a phone", even in a live session. `link_phone_post` checks the session, the link and the role, then calls `link_by_action`; it never calls `require_step_up`. `SensitiveChange::LinkPhone` is only declared (`:67`) and listed (`:87`); Approve does run the check (`server/src/action_links.rs:1294`). No decision exempts linking. | In `link_phone_post`, call `require_step_up(&mut conn, &principal, (SensitiveChange::LinkPhone, ACTION_ROUTE), now)` on its own connection before the transaction, answering as Approve does; add a test case to `app/server/tests/action_links_route.rs`. Owner: a `server` build task. |
| P3-02 | Medium | AI-004, AI-008 (threat rows I7, T4; ASVS V14.2, not rechecked against the tag; T140) | `app/ai/src/api.rs:20-21`; `app/ai/src/models.rs:222-269` | `api` exports `Transport` and `AdapterTransport`, whose `post` takes any `serde_json::Value`; any crate holding one can send unscrubbed text and skip the AI-008 gate. No caller outside `ai` does today (grep), so the rule rests on convention. | Make `post` crate-private (sealed trait or `pub(crate)` method), or have it take a request built only from `ScrubbedText`; add a compile-fail or `check_crates` guard. |
| P3-03 | Medium | SEC-017, D-092 (threat row T6, T8; ASVS V8, not rechecked against the tag; T140) | `migrations/0043_messaging_inbox_delivery.sql:15`; `tests/integration/tests/schema_grants.rs:151` | `messaging.webhook_event` (the inbound dedupe table) keeps the app role's UPDATE and DELETE from the `0042` default, pinned as `EDITS`; no code updates or deletes it. `payments.webhook_event` revokes both (`0124:35`). A compromised app role could delete dedupe rows and replay a delivery. | New migration `REVOKE UPDATE, DELETE, TRUNCATE ON messaging.webhook_event FROM askhava_app`; change the `schema_grants.rs:151` row (its owner); check `messaging.email_event` (`0089:82`) the same way. |
| P3-04 | Medium | OPS-015 (threat row A9) | `app/recovery/src/replay.rs:1-18`, `:153-169` | OPS-015 (`docs/spec/ops-recovery.md:19`) replays "one timeline in time order from vendor records (texts, emails, website actions, Stripe events, calls) ... with deadlines running in their place". `replay` runs Stripe charges, then texts, in two passes; emails, calls and website actions are not replayed, and no `app/recovery/NOTES.md` gap line names an owner (T139 is the drill, T949 ambiguous rows). D-4841 was not re-read for a narrowing. | Name the owning task for emails, calls, website actions and time order in a `NOTES.md` gap line, or log the narrowing in `docs/decisions.md`; otherwise a plan change adds a `recovery` task. |
| P3-05 | Low | D-473, D-3347 | `Cargo.toml:3` of `adapters`, `ai`, `catalog`, `core`, `jobs`, `licensing`, `ops`, `payments`, `picks`, `portals`, `quotes`, `recovery`, `server`; `app/ops/CLAUDE.md:4`; `app/recovery/CLAUDE.md:4`; `docs/threat-model.md:18` | The 13 descriptions not in P2-08 begin "Ask Hava" (only `site` says Laftly); prose comments too (e.g. `server/src/inbound_text.rs:202`, `portals/src/quote_page.rs:18`). `tests/docs/test_brand_literals.py:43` skips `Cargo.toml`. | One sweep: "Ask Hava" to "Laftly" in the descriptions, the two guides and the comments, with P2-08. |
| P3-06 | Low | D-473 | `app/portals/CLAUDE.md:21` | The "`refuse_cross_site` is never layered over webhooks" bullet names no guarding test, and no test guards it: `tests/security/tests/security_event_cap.rs` layers `refuse_cross_site` over a portal router only (`:70`), and its `td_sec_53_the_layer_is_on_the_four_webhook_routers` (`:364-375`) pins the `refused(` webhook-refusal layer on the four webhook routers, not the absence of `refuse_cross_site`; naming either would be a false guard. Not doc-only. | Add one source check beside `:364` asserting that no `refused(...)` webhook router in `app/server/src/lib.rs` is wrapped in `refuse_cross_site` (or an in-process test posting to a webhook route (for example `/webhooks/twilio/sms`, `app/server/src/inbound_text.rs:128`) with no `Origin` and expecting no cross-site refusal), then append that test's name to the bullet. Owner: a `server` or `portals` task. |
| P3-07 | Low | D-473 (PICK-053) | `app/portals/NOTES.md:92`, `:174` | Says the final Pick shows "Nothing was picked" "until T187's code step"; T187 is built (`NOTES.md:228`, `pick_flow.rs:494-495`). | Edit `:92` to "without code keys"; drop the done recipe at `:174`. |
| P3-08 | Low | D-473 | `app/portals/NOTES.md:277`, `:177` | `:277` says `ACTION_ROUTE` is "(not served yet)"; it is served (`server/src/action_links.rs:205`). `:177` is a recipe to serve the homeowner portal, already served (`server/src/homeowner_portal.rs:239`). | Edit both lines in place. |
| P3-09 | Low | D-473 (OPS-007) | `app/server/CLAUDE.md:29` | Names `health.rs` as the guard; no `app/server/src/health.rs` exists (route is `healthz.rs`, test `tests/integration/tests/health.rs`). | Name `tests/integration/tests/health.rs`. |
| P3-10 | Low | D-473 | `app/server/src/job_page_route.rs:15` | "answers and later details empty until T745 and T746"; both merged and `shown` fills answers (`:292-294`). | Reword to "later details empty". |
| P3-11 | Low | D-473 | `app/server/NOTES.md:304` | "business number stays `None` until T526"; T526 merged and `lib.rs:1662-1663` passes it. | Edit the line in place. |
| P3-12 | Low | D-473 (D-5854) | `app/server/NOTES.md:400`; `app/server/src/inbound_text.rs:543` | "`rerun` passes its `now()` for both until T849"; T849 merged but `rerun` still passes `(inbox_id, now, now)`. Production `real_now` equals `now`. | Either thread `real_now` into `rerun` or drop "until T849" citing D-5854. |
| P3-13 | Low | BIZ-023 | `app/server/src/business_guarded_changes.rs:246`, `:270` | A role change or removal returns to `/b`, kept "until T544's team page" (`NOTES.md:328`); T544 serves `/b/team`. | Return to `TEAM_ROUTE` in both, including the step-up `return=`. |
| P3-14 | Low | SEC-034 (threat row I5; ASVS V14.3, not rechecked against the tag; T140) | `app/server/src/job_page_route.rs:22`, `:131-132`; same order `address_changes.rs:174-175`, `business_step_up.rs:90-91`, `cant_take_route.rs:77-78` | "Every response is `no-store`", but `refuse_cross_site` is outside `no_store`, so its 403 has no `Cache-Control: no-store` (no homeowner data in it). `action_links.rs:213-214` orders them the other way on purpose. | Swap the two `.layer` calls as in `action_links`, or reword the comment. |
| P3-15 | Low | D-473 | `app/site/NOTES.md:35` | "`texting_on` is passed `false` until T526"; `pages.rs:697`, `:718-725` reads the stored switch. | Edit the line in place. |
| P3-16 | Low | ASVS V13.4 (threat row I12, not rechecked against the tag; T140) | `app/site/src/chat.rs:1199-1207` | The chat session key is a v4 UUID (122 random bits), below the 128 bits used for other tokens. | Use 16 random bytes as hex, or log the choice. |
| P3-17 | Low | D-473 | `app/core/CLAUDE.md` `## Never break`, "A new table in any schema" bullet; `app/core/NOTES.md:74` | The bullet's code span swallows "Guarded by `tests/integration/tests/schema_grants.rs`" and the sentence continues mid-span in `NOTES.md:74`. | Rewrite as one sentence ending with the test path. |
| P3-18 | Low | D-473 | `app/core/CLAUDE.md` `## Purpose`; `app/adapters/CLAUDE.md:4` | Both purpose paragraphs end mid-sentence at a semicolon ("... (`homeowner_terms`);", "T016 built Twilio texting, voice and Verify;"). | End each sentence. |
| P3-19 | Low | SEC-040 (threat row D1; ASVS V4, not rechecked against the tag; T140) | `app/core/src/rate_limit.rs:164-176` | The edge client-IP header is trusted whenever present; safe only if the edge always overwrites it (D-4292). Not verified against the deployed edge. | Record the edge overwrite in the runbook check, or accept the header only from the edge's address range. |
| P3-20 | Low | FEE-001 (threat row T5) | `migrations/0070_quotes_quote.sql:24`, `:43` | `quotes.quote.tier_cents bigint[]` has no check that each element is above 0, and may be non-NULL while `tier_names` is NULL. | Add `CHECK (0 < ALL(tier_cents))` and `CHECK ((tier_names IS NULL) = (tier_cents IS NULL))` in a new migration. |
| P3-21 | Low | D-473 | `app/adapters/CLAUDE.md:11`, `:12`, `:14`, `:15`, `:20`, `:21` | Six `## Never break` bullets name no guarding test. | Name the existing test for each, or a new one-line test. |
| P3-22 | Low | ASVS V13 (threat row I8, D1; not rechecked against the tag; T140) | `app/adapters/src/base.rs:336-345` | `exchange` reads the whole vendor response with `bytes()`, bounded only by the 15 s timeout. | Cap the bytes read, as `fetch_untrusted` does. |
| P3-23 | Low | AI-021 | `app/ai/src/service.rs:257-262`; `models.rs:308-316` | The daily cap is counted before the call and the row written after it, so concurrent intakes can overshoot the cap. | Take an advisory lock around count and reserve, or insert the row before sending. |
| P3-24 | Low | D-473 | `app/ai/CLAUDE.md:12`, `:13`, `:16` to `:19`, `:22` | Seven bullets name no guarding test. | Name the guarding test for each. |
| P3-25 | Low | D-473 (OPS-001) | `app/ops/CLAUDE.md:16` | Says safe mode "is read only by `payments`' `charges_paused`"; `server/src/release_sink.rs:127`, `:335` and `release_hold.rs:66` also call `safe_mode_on`. | Add the release readers to the bullet. |
| P3-26 | Low | D-473 | `app/ops/NOTES.md:2` | "nothing reads a switch yet"; `portals/src/owner_portal.rs:596`, `messaging/src/optout.rs`, `payments/src/handlers.rs`, `quotes/src/card_pool.rs` do. | Edit the line in place. |
| P3-27 | Low | D-473 | `app/ops/CLAUDE.md:12`, `:13` | The `OpsError` and "depends on core only" bullets name no test. | Name the guards (`check_crates.py` for the layer rule). |
| P3-28 | Low | OPS-013 | `app/recovery/src/backup.rs:174-180`, `:256` | The whole encrypted dump is buffered in a `Vec<u8>` before `put_object`; memory grows with the database. | Stream to storage, or record a size limit and alert. |
| P3-29 | Low | D-473 | `app/recovery/CLAUDE.md:10` | The "`backup_check` is append-only" bullet names no test. | Name `schema_grants.rs` or add one. |

Twenty-nine findings: 0 Critical, 0 High, 4 Medium, 25 Low (four behaviour or spec gaps at Medium; by kind of Low: 17 code-docs, 8 small code, schema or configuration defects). Every guarding test named in the eight guides' `## Never break` sections exists (checked by grep); the recipes sampled (`portals/NOTES.md:165`, `:171`) resolve.

### Known residuals, logged elsewhere and not re-filed

- Resend and Lob webhook routes (S14) are not mounted in `server`; `messaging::receive_email_event` waits for T659 (phase 2).
- A refused sign-up limit answers 500, not 429, as `app/server/tests/business_signup_route.rs:490` expects.
- `ai::read_intake` has no production caller; wiring is T299's (AI-028 budgets with it).

### Not inspected (residual)

Bounded review (D-3891); non-test Rust in this group is about 78,500 lines (`portals` 30,788, `server` 25,571, `adapters` 5,143, `core` 4,722, `site` 4,466, `ops` 3,439, `recovery` 2,277, `ai` 2,132). Not read line by line:

- `portals`: `business_signup.rs`, `business_actions.rs`, `data_download.rs`, all `owner_*` pages, `job_release.rs`, `data_request_link.rs`, `code_challenge.rs`, `text_consent_page.rs`, `checkin.rs`, `feedback.rs`, `help.rs`, `quote_page.rs`, `limits.rs`, `guarded_changes.rs`, `team_page.rs`, `business_left.rs`, `confirm_pay.rs:1763-2328`, templates and `static/*.ts`.
- `server`: `business_portal.rs`, `owner_*` (O01 to O07 known), `chat_codes.rs` and web chat (W01 to W08 known), `release_sink.rs`, `phone_approval.rs`, `help_forms.rs`, `picture_media.rs`, `inbound_text.rs:400-1300`, `vendor_alerts.rs`, `webhook_refusals.rs`, `rotate_keys.rs`, `bin/worker.rs`; per-route authorization tests (I6) and webhook body limits.
- `site`: most of `pages.rs`, `legal_pages.rs`, `assets.rs`, the photo path (`chat.rs:441-490`).
- `core`: `settings.rs:519-1000`, `db.rs`, `db_metrics.rs`, `test_control.rs`, `scrub_event`, rate-limit storage.
- `adapters`: `sms.rs`, `voice.rs`, `verify.rs`, `email.rs`, `letters.rs`, `storage.rs`, `card_detach.rs`, `license_sources.rs`, `payments.rs` past `:497`.
- `ai`: `output_checks.rs`, `writer.rs`, `schemas.rs`, `checklist.rs`, `service.rs:288-384`.
- `ops`: `alerts.rs`, `digest_rows.rs`, `scorecard_inputs.rs`, `volume_check.rs`, `status_banner.rs`.
- `recovery`: `restore.rs:260-696`, `service.rs`, `models.rs`, `replay.rs:170-325`.
- `migrations/`: trigger bodies (`0139`, `0157`, `0175`, `0202`, `0204`), effective grants of pre-`0110` tables beyond `schema_grants.rs`, vault column encryption (`0036`), purge DELETE grants.
- Not run: `cargo test` for this group (budget stop, below); `scripts/smoke.sh` is run by the runner on the hand-in head.

### Budget note

The runner answered `budget: stop` (16,061,881 tokens, subagent use counted, D-7156) after the reads above, so this part was written and committed without the local unit-test run or the prehand-in scripts. Attempt 2 (D-7162, December 12, 2026) added no audit scope: it corrected P3-06 (it named a test that does not guard the bullet) and ran `bash scripts/prehandin.sh` (exit 0, `prehandin: green`) and `bash scripts/prehandin.sh --ally` (exit 0, `green (not needed)`: this report changes no rendered page). Static checks, not runtime proof.

December 12, 2026 (attempt 4, D-7163): `main` moved past part 3's base `66cf7a7334` by `a38032b9cd` (D-7162), `e4b5e0f276` (hand-off) and `6dc26ae3ba` (D-7163), which change only `docs/decisions.md`, `docs/handoff/2026-12-12-1205.md`, `kit/plan.lock`, `kit/prompts/T125.md` and `kit/tasks.json`; the `app/` (`552f66ae`), `migrations/`, `tests/` and `docs/spec/` trees are unchanged, so no re-audit. P3-06 names no guarding test, and the two tests it cites are recorded as not guarding the bullet.
