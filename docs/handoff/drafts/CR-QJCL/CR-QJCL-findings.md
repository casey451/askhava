# CR-QJCL — Laftly static review

**Verdict: FAIL — remediation required before launch.** Snapshot: supplied CR-QJCL.zip only. No source code changed, no regression tests executed; severity is reviewer-assigned. Paths are relative to `repo/` in the package.

| Critical | High | Medium | Low |
|---:|---:|---:|---:|
| 0 | 2 | 3 | 0 |

## Findings

### Q01 | High | PICK-020, LIC-007 | Live lookup not wired into pick execution
- Requirement: `docs/spec/quotes-pick.md:24`; `docs/spec/licensing.md:11`.
- Evidence: `app/picks/src/confirm.rs:124–155` implements live lookup and fallback. A search of application Rust sources for calls to `check_at_pick` found only the definition. `app/picks/src/service.rs:554–620` moves the job, rereads page availability, fixes the fee and emits the pick event without the live check or current account check. `app/quotes/src/api.rs:195–205` defines page unavailability by withdrawal/unavailability markers. `app/picks/src/confirm.rs:203–219` checks stored freshness, not live ROC status.
- Failure: a licensed business received a card and quoted when Active. The latest daily check remains fresh, but the live source now says Inactive. The homeowner can select it without any live lookup; a fresh stored result can also satisfy the later Confirm gate.
- Minimal fix: wire the existing lookup into the common pick orchestration, for page, text and backup picks wherever applicable. Enforce current account status and the result before committing the pick, fee or notice. Do not hold a database row lock over external HTTP; revalidate the local eligibility/quote state at commit. Preserve the defined Unknown fallback and wait behavior.
- Regression: seed an active ROC business with a fresh daily Active result and a valid quote; fake live source returns Inactive. Select the quote through a production entry point. Expect exactly one live lookup, no waiting pick/fixed fee/pick notice for that business, and the prescribed ineligible handling. Control: live Active permits one pick. Add Unknown with and without a fresh daily Active result; verify backup selection also cannot bypass the gate.

### Q02 | High | PICK-020, LIC-012, LIC-043, LIC-047 | Existing cards bypass current trade eligibility
- Requirement: `docs/spec/quotes-pick.md:24`; `docs/spec/licensing.md:51–52`.
- Evidence: `app/quotes/src/quote_rules.rs:34–81` derives the format/license kind and historical handyman flag but does not reload the holder or re-evaluate eligibility. `app/quotes/src/intake.rs:647–668` checks card, time, job state and edit restrictions before writing. `app/portals/src/confirm_moves.rs:75–107` reduces eligibility to primary category ROC requirement, stored account status and a fresh check of the bound ROC number. It discards license refusals for non-ROC categories. `app/licensing/src/rules.rs:120–151` requires unpaused pest attestation and matching category, or both agency and ROC coverage for dual-license trades. `app/licensing/src/pest_report.rs:55–85` pauses the pest license without changing account status.
- Failure: a pest business receives a valid card, then its pest license is paused following a report. An existing card can still be used for quote submission, and an existing quote can be confirmed while the account remains Active. A fresh Active ROC number alone also does not establish that it covers the actual job.
- Minimal fix: centralize current per-job candidate eligibility using the existing holder/class map rules. Call it at quote submit/read-back, pick and Confirm, including retries and backup promotion. Recheck under the relevant transaction; do not infer agency eligibility from the lack of a ROC requirement.
- Regression A: seed an active pest business with a qualifying attestation and card; invoke report_pest_license_wrong; attempt submit and separately attempt Confirm on a pre-existing quote. Expect no saved/visible new quote and no acceptance/payment/contact release. Control: same business before pause succeeds.
- Regression B: keep business Active with a fresh Active ROC number but remove the class covering the carded job while retaining a different valid trade. Expect rejection for the original job, not a blanket rejection of its other eligible trade. Use valid fixtures and test actual served path; not executed here.

### Q03 | Medium | LIC-014, LIC-019, LIC-025, LIC-030, LIC-031, PICK-020 | Valid handyman cannot Confirm
- Evidence: `app/licensing/src/rules.rs:96–108` returns HandymanCard for matched city-list businesses on allowed job types. `docs/catalog/categories.yaml:74–92` permits a handyman for plumbing repair/drain clearing, which uses firm format. `docs/spec/licensing.md:23,29,34–35` describes the permitted under-$1,000 path. `app/portals/src/confirm_moves.rs:75–107` demands ROC freshness for any ROC category; `app/picks/src/confirm.rs:203–219` rejects absent fresh Active check. `docs/decisions.md:2582` documents the category-level design, but does not explicitly waive the handyman eligibility requirement.
- Failure: a matched, active handyman with no ROC number receives an allowed minor job, submits a certified $250 quote and is selected. Confirm refuses the absent ROC check despite the valid alternative eligibility path.
- Minimal fix: derive the actual lawful eligibility mode for that job/quote (not only category kind); use the existing handyman rules and current city-list standing, certification and price restrictions. Keep ROC checks for jobs that actually require them. Implement with Q02 to avoid a permissive blanket bypass.
- Regression: active matched handyman, no ROC, drain clearing, no permit, certified $250, valid pick and confirmation window; expect eligibility and successful Confirm using the existing payment fixture. Negative controls: $1,000, missing certification, unmatched city license and gas/permit work remain refused.

### Q04 | Medium | PICK-008, PICK-042 | Accepted-quote receipt can renumber the selected quote
- Evidence: `app/quotes/src/models.rs:356–373` assigns persistent shown_number; `app/portals/src/quote_page.rs:113–138` displays that number. `app/quotes/src/api.rs:195–205` orders rows by received_at,business_id, then `:544–570` computes receipt number from raw list index + 1. `app/portals/src/quote_page.rs:163–171,651–662` and `app/intake/src/accepted_quote.rs:79–97` propagate the number.
- Failure: two submissions share a timestamp but the business UUID ordering differs from the stored shown order. The homeowner picks the displayed #1, but the accepted receipt labels it #2. The business binding itself remains correct in this scenario.
- Minimal fix: use the persisted shown/pick number rather than raw list position in the accepted receipt.
- Regression: choose UUID A < B. Save B then A using identical received_at; assert B displayed #1, A #2. Select B and settle. Both accepted page and email must identify B as #1 with B's price and words.

### Q05 | Medium | PICK-042, PICK-040 | Accepted quote omits required structured facts
- Requirement: `docs/spec/quotes-pick.md:46` explicitly requires type, amount, quote facts and original words.
- Evidence: `app/quotes/src/quote_facts.rs:81–99` stores/reads trip fee, parts, permit, may_change, Spanish and visit fields. `app/quotes/src/api.rs:544–570` builds accepted quote with only number, price, visit date, original. `app/portals/src/quote_page.rs:148–172` and `app/intake/src/accepted_quote.rs:79–97` cannot carry the omitted fields.
- Failure: a homeowner accepts a quote with meaningful structured facts, but the accepted receipt and email do not preserve them. A business's free-text words are not a substitute for the actual form selections.
- Minimal fix: extend the accepted-quote read model using the existing fact reader and render those fields in both page and localized email, preserving the selected quote's facts and visit part. Do not add contact details to the receipt.
- Regression: save a firm quote with valid nondefault structured answers for trip fee, parts, permit, may_change, Spanish, and visit part; ensure the original words do not repeat those answers. Settle and render the accepted page and email. Assert the exact chosen facts and visit part appear, without another business's values or private homeowner information. Check English and Spanish email variants.

## Controls checked (bounded static conclusions)
- Initial card licensing checks all candidate job types and rejects uncovered candidates: `app/quotes/src/rules.rs:294–317`.
- Initial card pool checks account/consent and removes ROC classes for unacceptable checks: `app/quotes/src/card_pool.rs:382–426`.
- Pure pest and dual-agency eligibility rules reject missing/paused or uncovered credentials: `app/licensing/src/rules.rs:120–151`.
- Quote submit/AI branch now acquires job lock before state/edit check and write: `app/quotes/src/intake.rs:647–673`; previous M02 correction documented at `docs/decisions.md:3162`.
- Withdrawal checks pair, edit status and pick restriction under lock: `app/quotes/src/edit_withdraw.rs:99–127`.
- Fee is fixed in pick transaction after quote marker and chosen fee checks: `app/picks/src/service.rs:589–620` (not a complete fee matrix validation).
- Job move validates transition; guarded update, history, audit, timer and text enqueue are transactional: `app/jobs/src/service.rs:163–185`.
- Timer checks version and timer version and passes both to guarded update: `app/jobs/src/service.rs:248–280` (not a guarantee for all non-timer races).
- Catalog reload turns off removed, prohibited or classless ROC categories and audits change: `app/catalog/src/service.rs:69–104`.
- Stored displayed quote numbering is used by live quote list: `app/portals/src/quote_page.rs:113–138` (receipt is Q04).

## Excluded / previously owned
- Per-visit schedule discarded and class project limits not enforced in form route: already assigned T687, `docs/handoff/drafts/CR-MONEY/CR-MONEY-findings.md:35–36`. Not counted again.
- Fee edit race M02: correction documented at D-6227 (`docs/decisions.md:3162`), visible in current source. Did not rerun its eight tests.
- LIC-023 split-job check deliberately excluded by owner ruling D-2407 (`docs/decisions.md:1532`; `docs/spec/licensing.md:27`).
- Missing persisted license end/bond dates in Confirm explicitly recorded plan decision D-5017 (`docs/decisions.md:2613`), not a separate finding.
- Do not reopen earlier money, communications, vault, portal, retention or texting-rule findings on the basis of this review.

## Limits and follow-up
- No compiler, PostgreSQL integration suite, concurrency harness, live ROC/Stripe/Twilio services, browser E2E, branch coverage or mutation tests were executed. Vectors are proposed tests expected to expose the behavior in the supplied snapshot, not confirmed red tests.
- No independently fetched main or commit comparison; no source edits. The package was the sole source. No claim of exhaustive line-by-line coverage of all four crates or every caller, all $0/recurring fee branches, all state interleavings, complete authorization, wording, privacy or crate-doc consistency. These still need the T549 audit.
- Priority: fix Q01 and Q02 together with Q03, then Q04 and Q05. Run regression vectors against unchanged main first, keep red tests, and verify after patches. Maintain layer/API boundaries; do not weaken licensing gates to make fixtures pass.
