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
