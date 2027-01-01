# Laftly gap amendment

**Local proposal • 29 December 2026 • keep paused.** Based on e9be3ba66 including local work beyond main 076647453. This document is a proposed addition to the blueprint. Astra approved the local plan. D-7717 is reserved. No task claims or release authorization. The numbered headings trace to the checklist. D01–D11 are local labels.

## Formal task allocation

These are local, provisional task records. Recheck IDs against main, state and concurrent proposals before integration. Casey authorized Astra to perform independent reviews in place of Opus or Fable. Existing runner model settings stay unchanged. All original checks and work restrictions remain. The task graph below takes precedence over earlier local labels. Delivery of the cleanup code is scheduled early in this proposal. The first live account still starts the R-53 clock. No hosted exercise or customer contact is authorized here.

| Task | Gap | Check | Direct prerequisites | Gate |
|---|---|---|---|---|
| [T1072](../kit/prompts/T1072.md) | 6 · Mail replay | mail_restore | T949 | T139 |
| [T1073](../kit/prompts/T1073.md) | 7 · Replay clearance | release_hold | T952 | T139 |
| [T1074](../kit/prompts/T1074.md) | 8 · Pest report | pest_pause | T713 | pest opening and T942 rehearsal |
| [T1075](../kit/prompts/T1075.md) | 11 · Pick deadline | all_failed | T784, T943 | pick release |
| [T1076](../kit/prompts/T1076.md) | 12 · Billing mail | charge_reply | T986 | billing release |
| [T1077](../kit/prompts/T1077.md) | 15 · Effect replay | lease_expiry | T1072 | T237 and T140 |
| [T1078](../kit/prompts/T1078.md) | 17 · Team journey | member_lifecycle | T1051 | business access |
| [T1079](../kit/prompts/T1079.md) | 18 · Text replies | reply_matrix | T960 | advertised commands |
| [T1080](../kit/prompts/T1080.md) | 19 · Delivered actions | mail_actions | T1051 | notice release |
| [T1081](../kit/prompts/T1081.md) | 20 · Notice ledger | notice_history | T659, T1080 | business history |
| [T1082](../kit/prompts/T1082.md) | 21 · Reporting and preferences | report_totals | T784, T1081 | owner reporting |
| [T1083](../kit/prompts/T1083.md) | 22 · Review notices | review_due | T1041 | signup |
| [T1084](../kit/prompts/T1084.md) | 23 · Updated record | record_changed | T1050, T1083 | signup |
| [T1085](../kit/prompts/T1085.md) | 24 · Trade launch | trade_open | T1084 | trade opening |
| [T1086](../kit/prompts/T1086.md) | 25 · Sample reply | sample_ok | T1076 | signup |
| [T1087](../kit/prompts/T1087.md) | 31 · Alert acknowledgement | ack_one | T135, T1069 | owner rollout |
| [T1088](../kit/prompts/T1088.md) | 38 · Response limits | body_limit | T127 | provider rehearsal |
| [T1089](../kit/prompts/T1089.md) | D01 · Account expiry | account_expiry | T1062 | R-53 |

Amended tasks by finding — T133 (28), T135 (37), T136 (10), T139 (16), T235 (14), T687 (2), T689 (map 7), T942 (8), T949 (7).

Additional ordering constraints — T131 after T1088 · T132 after T1088 · T133 after T1088 · T134 after T1088 · T139 after T1072, T1073, T136 · T235 after T132, T795, T796, T953 · T237 after T1075, T1076, T1077, T1078, T1079, T1080, T1081, T1082, T1083, T1084, T1085, T1086, T1087, T1089 · T140 after T1077 · T143 after T1072, T1073, T1074, T1075, T1076, T1077, T1078, T1079, T1080, T1081, T1082, T1083, T1084, T1085, T1086, T1087, T1088, T1089 · T942 after T1074.

## Decision D-7717

Should the remaining plan require reproducible delivery, eligibility, recovery and owner evidence before exposure? Use the checks below to close the documented gaps without repeating completed work. Keep all requirement IDs, D-035, CALL-026 and D-7707. Tighten the exercise sequence in D-3080 by recording recovery targets first. Retain the written exception process for a miss. No changes to frozen sources or current service behavior. Evidence includes docs/accounts/README.md lines 14–15, docs/spec/intake.md line 27, docs/spec/businesses.md line 24, docs/spec/licensing.md line 51 and docs/test-design.md entries TD-LIC-35, TD-PICK-66 and TD-OPS-05.

The runner reserved D-7717 for this amendment. See [the decision entry](decisions.md) and [owner actions](for-casey-review.md). Before integration, refresh main and state, reconcile earlier provisional decisions, recheck the task IDs and run the remaining required checks. The full edit scope, including permitted D-7627 submodule folders, is in `kit/tasks.json`.

## How to use the checks

New means a separate follow-up with a proposed test name and bounded file list. Add only the named integration test plus the listed files. Extend means the existing task's full owns list and tests still apply. Listed paths on other entries are evidence to consult. Prerequisites on decisions identify evidence needed before signoff, never instructions to run the build. All gates are proposed holds. For every new or extended task require a second reviewer from the named domain, independent Astra review for protected or architectural work, unchanged caller tests, Ci, Twin and Ally. Use synthetic data. Attach candidate SHA, test name, result and reviewer. Store redacted IDs and timestamps only. Split schema, route registration or additional provider work before extending any scope. Serialize shared files by checklist order after their existing owners. Do not allocate migration numbers here.

## Cross-cutting release checks

- T942 adds license-change evidence across pick paths. Rehearse item 8 before relying on its pause. T949 must prove durable holds. Items 6 and 7 add reconciliation and operator clearance before T139.
- T689 requires the served action, eligible void and retry in tests/integration/tests/auto_confirm_wiring.rs. Confirm the paid race suppresses stale notices. A separate harness review must prove registration in app/server/src/registry_notices.rs and the registry test before removing picks.auto_confirm_voided in tests/task_kinds_deferred.json. Keep auto-confirm closed until both pass.
- T136 J1 after the relevant D-7705 and D-7706 tasks must cover guest and saved requests, email and separately approved phone choice, consent withdrawal, cancellation, refund, deletion, legal hold and release. Check exactly one channel, no guest-to-account leak and correct retention. T145 requires a reviewed result for each offered path.
- T135 uses an empty install and populated upgrade before T136. T139 follows recovery clearance. T235 requires reconciled baseline. T144 requires human evidence. T145 also requires item 34 and resolution of every failed journey. No simulated result authorizes production use.

## Original map cross-check

1. Worker and storage → 37
2. Eligibility → 2, 8, 9 and T942
3. Restored mail → 6–7
4. Payments → 14–15
5. Incoming mail → 12, 25
6. Sharing → 34, D04 and T136
7. Automatic confirmation → T689 above
8. Notice log → 20–21
9. Ledger → 36
10. Operator absence → 33
11. Stale evidence → 4–5, 41. Locating 85 mutation anchors does not prove a mutation run.

## Work register

### 1 · Runner records

**Decision · Operator reconciliation**
- Prerequisites or evidence — T1011 T127 T511 T1020
- Gate — restart
- Review — Build operator
- Reference — `docs/CONTINUE-HERE.md`

**state_delta** — Keep T127 closed. Require designated Astra review, CI and runner DONE for T1011. T511 needs stage 6 proof via T514 and T237 before T143. Recheck T498 savings then. Do not requeue T1020 or revive T1023.

Compare the current plan, state and local commits. Check T511’s evidence, T1020’s hold and T1023’s retirement. Verify T1011 independent review and recorded completion before clearing T127.

### 2 · Handyman price examples

**Extend · T687**
- Prerequisites or evidence — D-035 and current class map
- Gate — T959 then quote release
- Review — Product and licensing
- Scope — `app/quotes/src/project_limit.rs`, `app/server/src/action_links.rs`, `app/quotes/src/tests/project_limit.rs`, `app/server/tests/project_limit_route.rs`, `app/server/tests/per_visit_quote_route.rs`, `app/quotes/src/formats.rs`, `app/server/src/action_links/`

**TD-LIC-35** — Test the full-job certification and range top. Only the isolated class check can accept the higher figures. Preserve TD-PICK-66.

Keep D-035. Correct the examples or approve a mapping change. Test both sides of $1,000 and each independent class cap.

### 3 · Account migration instructions

**Covered · Account guide correction**
- Prerequisites or evidence — T1031 T1032 T1045 T1046 T1047 T1049 T1052 T1057
- Gate — T135
- Review — Engineering
- Reference — `docs/accounts/README.md`

**account_slots** — Use tables.md filenames. Run both migration paths with identical final schema and preserved rows.

Align the guides with the reserved filenames. Verify a fresh install and upgrade in rehearsal. Keep published migrations intact.

### 4 · Task scope and capacity

**Decision · Operator scope review**
- Prerequisites or evidence — T507 T625 T133 T784 T825 T900
- Gate — each claim
- Review — Build operator
- Reference — `scripts/plan_health.py`

**scope_matrix** — Use the warning register. Preserve interfaces or split a caller change before execution. Re-measure at claim.

Check changed names and rerun unchanged callers. Recalculate budgets when due and split only if still necessary. Review T133, T784, T825 and T900 first.

### 5 · Evidence and status drift

**Covered · Deletion evidence review**
- Prerequisites or evidence — T945 T946 T947 T948
- Gate — Gate C
- Review — Engineering
- Reference — `docs/risk-register.md`

**retention_boundaries** — Reuse b3b757cd0. T945 race two connections through hold and release. T946 verify multiple requests and retained legal evidence in the server test. T947 reuse 0285 and prove stopped child plus ordinary purge. T948 stagger sibling close dates. Report residual failures individually.

Reconcile status, risk register, task counts and handoff against the merged revision. Match T945–T948 to existing fixes and outstanding tests before duplicating work.

### 6 · Email after a restore

**New · T1072 · Mail replay**
- Prerequisites or evidence — T949
- Gate — T139
- Review — Recovery
- Scope — `app/recovery/src/replay.rs`, `app/messaging/src/replay_sent.rs`, `tests/integration/tests/mail_restore.rs`

**mail_restore** — Match by stable logical send key across recreated tasks. Restore before acceptance, suppress known deliveries, quarantine unmatched rows across two restarts. Record disposition without recipient data.

Restore an older snapshot after an accepted send. Include tasks that recreate mail. Prove zero duplicates and hold unknown deliveries for review.

### 7 · Held texts and job numbers

**New · T1073 · Replay clearance**
- Prerequisites or evidence — T949
- Gate — T139
- Review — Recovery
- Scope — `app/recovery/src/restore.rs`, `app/jobs/src/job_lookup.rs`, `tests/integration/tests/release_hold.rs`

**release_hold** — Require reviewed release or discard with reason, time and opaque key. Missing business history or unknown high-water mark keeps sending and allocation stopped. Advance past all issued numbers, allocate concurrently, restart and assert disjoint sets.

Rehearse missing history, business recipients and restart. Provide an audited decision to release or discard holds and prove numbers stay unique before reopening.

### 8 · Pest license complaints

**New · T1074 · Pest report**
- Prerequisites or evidence — LIC-047
- Gate — pest opening and T942 rehearsal
- Review — Licensing
- Scope — `app/server/src/homeowner_portal.rs`, `app/businesses/src/pest_identity.rs`, `app/portals/src/owner_complaint.rs`, `tests/integration/tests/pest_pause.rs`

**pest_pause** — An authenticated homeowner report pauses pest routing immediately, including queued offers and old picks. Duplicate reports stay paused. Clear only with a searchable replacement record and documented review.

Connect reporting to the pause and owner review. Prove new offers and picks stop until cleared, or keep this category closed.

### 9 · Three agencies outside the lookup

**Decision · Casey agency exclusions**
- Prerequisites or evidence — T134 T943
- Gate — signup and routing
- Review — Licensing
- Reference — `app/businesses/src/license_standing.rs`

**agency_denial** — For septic pumping, alarms and home inspection test zero routes on missing, expired or withdrawn evidence. Require named agency, renewal and withdrawal fixtures before each separate opening.

Keep routing closed for each until an agency record can be verified, renewed and withdrawn. Explain the limit at signup.

### 10 · Contact within 24 hours · INT-023

**Extend · T136**
- Prerequisites or evidence — T135
- Gate — Gate C
- Review — Operations
- Scope — `docs/phase2/e2e-test-site.md`

**callback_clock** — Record creation, delivery failure, alert, escalation and callback times. Test early emergency keyword and ordinary case separately under INT-023. Log unreachable outcomes without treating an alert as a completed call.

Rehearse unavailable text, failed email and no reachable channel. Verify one timely owner alert, escalation and actual follow-up within the promise.

### 11 · Missed pick emails

**New · T1075 · Pick deadline**
- Prerequisites or evidence — T659 T784
- Gate — pick release
- Review — Messaging
- Scope — `app/server/src/resend_webhook.rs`, `app/picks/src/confirm.rs`, `tests/integration/tests/all_failed.rs`

**all_failed** — PICK-019 requires every send to every recipient to fail, including repeated sends. All failed on non-emergency adds one business hour once with no homeowner text. Mixed, spam delivery, emergency and replay add none. Race last bounce with expiry and check the page.

Exercise all, some and repeated bounces at the deadline. Extend once only when eligible and show the correct deadline.

### 12 · Billing replies by email

**New · T1076 · Billing mail**
- Prerequisites or evidence — T133 T742 T740
- Gate — billing release
- Review — Support
- Scope — `app/intake/src/handlers.rs`, `app/portals/src/owner_help.rs`, `tests/integration/tests/charge_reply.rs`

**charge_reply** — Bind explicit references to sender, role and charge. Use the latest authorized charge for generic billing questions (BIZ-032). Handle valid sample OK first. Deny stale, forged or cross-business references. Keep opt-outs separate. Replay produces one thread and one authorized reply.

Prove a permitted billing question reaches the right charge and gets a reply. Route other requests to support without charge details.

### 13 · Emergency coverage

**Decision · Casey emergency ruling**
- Prerequisites or evidence — T242 T243
- Gate — before advertising or routing
- Review — Owner
- Reference — `docs/for-casey-review.md`

**emergency_matrix** — Keep affected categories closed pending signed scope. Include smoke ambiguity, late safety warnings, suspended SMS, no responder and native-reviewed translations. Require corrected copy and rerun before opening.

Decide launch scope. Check the documented examples, paused texting, late warnings, no respondent and translated messages. Restrict unsupported coverage and state the limits.

### 14 · Historical payments and pending refunds

**Extend · T235**
- Prerequisites or evidence — T132 T953 T795 T796
- Gate — Gate C
- Review — Payments
- Scope — `wargames/money.py`, `wargames/reconcile.py`, `tests/wargames/test_reconcile.py`, `docs/phase2/money-war-game.md`

**attempt_balance** — Sign off a zero baseline or quarantine every unmatched historic attempt before import. Reconcile delayed Confirm, cancellation, dispute, pending and partial refund twice. Match provider IDs, amounts, final release and ledger.

If importing records, reconcile old attempts first. In test mode prove cancellation, delayed success, partial refund and dispute outcomes against the ledger. Record an empty baseline if starting fresh.

### 15 · Repeated work during provider calls

**New · T1077 · Effect replay**
- Prerequisites or evidence — IC-28
- Gate — T237 and T140
- Review — Engineering
- Scope — `app/core/src/tasks.rs`, `app/adapters/src/base.rs`, `tests/integration/tests/lease_expiry.rs`

**lease_expiry** — Inventory each outbound effect including SMS, email, letter, verification, storage and payments. Expire the claim between acceptance and persistence, start a second worker and replay. Record one effect or durable stop per adapter. Split any adapter fix by owner.

Simulate expiry between acceptance and recording the result. Confirm one intended effect or a held item for each provider and a clear owner record.

### 16 · Restore and rollout criteria

**Extend · T139**
- Prerequisites or evidence — T135 T136
- Gate — Gate C
- Review — Owner and operations
- Scope — `docs/phase2/restore-drill.md`, `tests/recovery/tests/railway_drill.rs`

**TD-OPS-05** — Casey signs RTO and RPO before starting. Restore marker rows and photo bytes, measure outage and loss, reverse cutover and rehearse handoff. Require targets met or recorded exception under D-3080. Track each journey failure through fix and repeat or explicit narrowing.

Set acceptable downtime and data loss before the drill. Assign every failed journey a fix and retest or a recorded scope decision. Verify files, database, rollback and owner handover.

### 17 · Team invitations and attribution

**New · T1078 · Team journey**
- Prerequisites or evidence — T1050 T1051 T1067
- Gate — business access
- Review — Businesses
- Scope — `app/server/src/business_contacts.rs`, `app/portals/src/business_auth.rs`, `app/businesses/src/team.rs`, `tests/integration/tests/member_lifecycle.rs`

**member_lifecycle** — Test role limits on served pages, second factor before Confirm, attribution in owner history, removal invalidating sessions, phone links and further notices.

Invite, verify, confirm and remove a member through real pages. Verify the owner sees the correct person and removed members lose access.

### 18 · Text commands and pick questions

**New · T1079 · Text replies**
- Prerequisites or evidence — T683 T577 T960
- Gate — advertised commands
- Review — Messaging
- Scope — `app/server/src/inbound_text.rs`, `app/picks/src/text_confirm.rs`, `tests/integration/tests/reply_matrix.rs`

**reply_matrix** — Enforce TXT-037 before parsing. In text-enabled mode test YES, CONFIRM, SÍ and CONFIRMAR, sole-pending YES and own-phone proof or valid 30-minute session under PICK-033. Confirm replies return fee and link without charging. Cover HOLD, AWAY and questions independently of clicks. Reject wrong sender and ambiguous jobs. Route unsupported help to support and withdraw unsupported promises.

Exercise each advertised command through inbound text with valid, stale and ambiguous job numbers. Remove unsupported wording.

### 19 · Missing email links

**New · T1080 · Delivered actions**
- Prerequisites or evidence — T577 T678
- Gate — notice release
- Review — Businesses
- Scope — `app/messaging/src/business_notices.rs`, `app/server/src/action_links.rs`, `tests/integration/tests/mail_actions.rs`

**mail_actions** — Extract charge-question and after-hours links from recipient mail, verify correct job and role without JavaScript. Deny replay, expiry and wrong business. No phone-link action.

Click links in delivered test mail. Confirm each opens the intended action. Keep masked-line actions dormant under CALL-026.

### 20 · Notice history · BIZ-045

**New · T1081 · Notice ledger**
- Prerequisites or evidence — T678 T659 • after #19, T659, T678
- Gate — business history
- Review — Messaging
- Scope — `app/messaging/src/business_notices.rs`, `app/portals/src/business_portal.rs`, `tests/integration/tests/notice_history.rs`

**notice_history** — BIZ-045 covers card, open cards, pick, reminder, correction, release and account events. Compare hold, send, per-address status, first open and action times through duplicate and reordered events.

Send, open and act on each supported notice. Compare the business log with the recorded events, including failures.

### 21 · Reporting and job preferences

**New · T1082 · Reporting and preferences**
- Prerequisites or evidence — T735 T784 #20
- Gate — owner reporting
- Review — Operations
- Scope — `app/server/src/owner_reports.rs`, `app/businesses/src/channel_preference.rs`, `tests/integration/tests/report_totals.rs`

**report_totals** — Distinguish jobs from addresses. Include duplicate events and never-answered jobs. Compare known elapsed times, saved preferences and opt-out at dispatch.

Use known sent, delivered, bounced and quoted jobs. Reconcile counts and response times. Verify saved preferences affect the next eligible job.

### 22 · Signup still under review

**New · T1083 · Review notices**
- Prerequisites or evidence — T133
- Gate — signup
- Review — Businesses
- Scope — `app/businesses/src/signup.rs`, `app/server/src/registry_emails.rs`, `tests/integration/tests/review_due.rs`

**review_due** — BIZ-020 calls review_due and review_told. Notify both record and signup addresses within 24 hours and every seven days until decision. Text only eligible consented numbers. Never include a code. Retry without duplication.

Show a waiting applicant receives one update at the promised time and approval stops reminders.

### 23 · Changed license record · BIZ-026

**New · T1084 · Updated record**
- Prerequisites or evidence — BIZ-026 • after #22
- Gate — signup
- Review — Businesses
- Scope — `app/businesses/src/signup.rs`, `app/portals/src/business_signup.rs`, `tests/integration/tests/record_changed.rs`

**record_changed** — Exercise unchanged, changed and repeated record through signup. Show the updated-record acknowledgement only on change and restart the checks.

Change a test record, sign up again and verify the acknowledgement appears only for the updated record.

### 24 · Trade opening · BIZ-031

**New · T1085 · Trade launch**
- Prerequisites or evidence — T133 • after #22, #23, T133
- Gate — trade opening
- Review — Businesses
- Scope — `app/businesses/src/signup.rs`, `app/server/src/registry_emails.rs`, `tests/integration/tests/trade_open.rs`

**trade_open** — BIZ-031 couples claim_launch_notice to durable dispatch. Repeat opening after interruption. Suppress ineligible and opted-out addresses.

Open a trade twice and prove one notice per eligible business, or remove the promise.

### 25 · Sample email reply · BIZ-042

**New · T1086 · Sample reply**
- Prerequisites or evidence — T133 • after #12, T133
- Gate — signup
- Review — Messaging
- Scope — `app/businesses/src/deliverability_check.rs`, `app/intake/src/handlers.rs`, `tests/integration/tests/sample_ok.rs`

**sample_ok** — Bind record_ok_reply to verified sender and current sample. Duplicate OK advances once. Keep stale, billing, stop and support replies in their own paths.

Reply OK to the sample, verify the correct signup advances once and unrelated replies stay separate.

### 26 · Recruiting · BIZ-048

**Conditional · Casey recruiting hold**
- Prerequisites or evidence — BIZ-048
- Gate — before first campaign
- Review — Owner
- Reference — `app/businesses/src/api.rs`

**recruit_stop** — Keep off pending authorization. Test requested delivery, stop link, queued suppression and later suppression.

Keep this channel off until a requested send, stop and subsequent suppression are demonstrated.

### 27 · Individual phone unlink · CALL-012

**Obsolete · CALL-026 exception**
- Prerequisites or evidence — CALL-012
- Gate — masked-line reconsideration
- Review — Product
- Reference — `app/businesses/src/team.rs`

**phone_unlink** — Individual unlink remains dormant. Preserve team removal cleanup. If calling returns, require owner-only unlink with other lines unaffected.

Document the scope exception now. Require an individual unlink test only if the feature returns.

### 28 · Identity letter and voice code

**Extend · T133**
- Prerequisites or evidence — BIZ-002
- Gate — identity launch
- Review — Identity team
- Scope — `app/adapters/src/resend_real.rs`, `app/adapters/src/lob_real.rs`, `stand_ins/resend.py`, `app/adapters/src/email.rs`, `tests/contract/test_sandbox_t133.py`, `stand_ins/lob.py`, `app/businesses/src/email_verification.rs`, `tests/integration/tests/email_reverify.rs`, `app/adapters/src/signatures.rs`, `stand_ins/server.py`, `docs/account-checklist.md`

**letter_redemption** — Walk from record contact fallback to mailed challenge through signup, then test expiry, fresh redemption and replay. Casey decides separate voice route before any promise. Keep it off meanwhile.

Verify the full letter request, delivery simulation, expiration and redemption. Decide whether to offer homeowner voice codes separately.

### 29 · Photos, design and quote notes

**Conditional · Casey media scope**
- Prerequisites or evidence — T137 T1004
- Gate — before claims
- Review — Product
- Reference — `app/quotes/src/quote_card.rs`

**media_fallback** — Trace each photo, design image and quote note to its recipient, including rejected uploads, omitted-photo wording and unavailable checks. Hide optional output pending acceptance.

Prove each input reaches the correct view with a clear fallback. Keep optional features hidden until accepted.

### 30 · AI quote summaries

**Conditional · Casey summary hold**
- Prerequisites or evidence — T1004
- Gate — before summary exposure
- Review — Product
- Reference — `app/quotes/src/quote_card.rs`

**summary_fallback** — Require explicit opt-in to scope. Compare exact amounts, ranges and periods, preserve originals on missing or incorrect output.

Decide whether the feature belongs in scope. If kept, compare summaries with quoted amounts and show original quotes when unavailable.

### 31 · Owner controls

**New · T1087 · Alert acknowledgement**
- Prerequisites or evidence — owner authorization
- Gate — owner rollout
- Review — Operations
- Scope — `app/server/src/owner_tools.rs`, `tests/integration/tests/ack_one.rs`

**ack_one** — Acknowledge one alert twice with unrelated work still open. Reject non-owner access. Keep town editing absent pending a separate invalid-town rejection test.

Test acknowledgement without closing unrelated work. Require town validation before enabling edits.

### 32 · Spanish journeys

**Decision · Casey language scope**
- Prerequisites or evidence — T825 T1026
- Gate — before signup
- Review — Product
- Reference — `docs/for-casey-review.md`

**language_matrix** — Record coverage separately for text, request, quotes, business and accounts. Disclose English transitions. Require native safety review and end-to-end evidence per advertised path.

Document language boundaries before signup. Walk through each advertised Spanish path and commission native review of safety copy first.

### 33 · Single operator

**Decision · Casey continuity**
- Prerequisites or evidence — T141
- Gate — T144
- Review — Owner
- Reference — `docs/runbook.md`

**owner_absence** — Name authorized substitute or sign accepted outage. Time pause, recovery access, escalation and return with fake data. Verify access removal after handback.

Rehearse an unavailable owner, recovery access, service pause and return. Record who can act, or the downtime accepted with one operator.

### 34 · External decisions

**Decision · Casey approvals**
- Prerequisites or evidence — T1011
- Gate — T127 and T145
- Review — Owner
- Reference — `docs/for-casey-review.md`

**approval_register** — File entity, host, image rights, board garage-door ruling, Stripe introduction-fee acceptance and written Twilio answer for direct phone sharing. Publish policy before registration. Require Casey decision plus carrier approval or email only. Keep one channel under D-7705.

Record each answer. Verify the corrected Twilio question, phone-sharing decision, policy publication before registration and Stripe fee-model acceptance. Keep unsupported options off.

### 35 · Human acceptance

**Decision · Casey human review**
- Prerequisites or evidence — T171 T144
- Gate — Gate C
- Review — Owner
- Reference — `docs/for-casey-review.md`

**human_walk** — Capture dated walkthroughs by owner, screen-reader user, native reviewer and cold maintainer. Include unused chat number wording and failed-step repeats. Enforce D11 separately.

Record human results, fixes and repeat checks. Include privacy wording for unused chat numbers. Track professional review deadlines in the postponed list.

### 36 · Ledger write window

**Covered · 0288 rehearsal**
- Prerequisites or evidence — T135
- Gate — populated upgrade
- Review — Database operator
- Reference — `migrations/0288_payments_ledger_stripe_idx.sql`

**write_pause** — Reuse existing local index. Compare empty and populated upgrade, pause writers, record lock wait and elapsed time, rollback on overrun and compare row counts. Inspect both query plans and preserve multiple ledger rows per Stripe ID. No migration renumbering.

Time a representative upgrade before applying to a populated ledger. Record write pause and rollback. A fresh empty database has different exposure.

### 37 · Live configuration and image

**Extend · T135**
- Prerequisites or evidence — T134
- Gate — T136
- Review — Operations
- Scope — `docs/deploy.md`, `tests/docs/test_deploy_settings.py`, `app/core/src/rate_limit.rs`, `tests/integration/tests/client_ip_header.rs`

**image_boot** — Use disposable host, exact digest and restricted role. Record settings names, migrations, web and worker health, remote upload and restored hash, rollback, same-revision nightly and image results.

Verify exact image, configuration inventory, migration order, live-mode worker with remote storage, photo recovery and rollback on a disposable host. Check nightly and image results for the candidate revision.

### 38 · Provider response handling

**New · T1088 · Response limits**
- Prerequisites or evidence — IC-29 • after #15
- Gate — provider rehearsal
- Review — Adapters
- Scope — `app/adapters/src/base.rs`, `tests/integration/tests/body_limit.rs`

**body_limit** — Approve byte limit per service before T131 through T134 exercises. Test exact limit, one over, chunked, truncated and invalid bodies. Bound reads, classify retries and log only safe metadata.

Agree expected response limits per service. Use synthetic fixtures to prove predictable failure and retry behavior.

### 39 · Build records and ownership

**Decision · Harness maintainer**
- Prerequisites or evidence — T267
- Gate — before relying on controls
- Review — Build maintainer
- Reference — `scripts/check_plan_lock.py`, `scripts/validate_tasks.py`

**governance_diff** — IC-35 land lock inventory support before locking the register. IC-36 confirm T267 landed, remove fixture from both shared lists atomically. R-37 record reviewed per-job workflow permissions and passing backup test separately.

Decide and document the two governance changes. Close the existing workflow review with evidence under the project process.

### 40 · Work lost on retries

**Conditional · Operator retry audit**
- Prerequisites or evidence — T1020
- Gate — before retry automation
- Review — Build maintainer
- Reference — `runner/cycle.py`

**retry_preservation** — Keep switch off. Count reviewed work lost after smoke and synthetic-data save refusals separately. At recurrence reproduce in disposable repo, restore approved diff only, rerun all checks and retain refusal safeguards.

Track recurrences. Test safe recovery of an approved attempt without weakening existing checks.

### 41 · Documentation and maintainability

**Decision · Maintainer evidence**
- Prerequisites or evidence — T142
- Gate — before cleanup signoff
- Review — Engineering
- Reference — `docs/status.md`

**maintainer_repro** — IC-31 audit stale guides. Casey supplies R-19 sources or records absence. Verify redacted causes, repeat flaky browser seeds and attach current duplication scan before assigning fixes. Keep thresholds.

Reconcile missing sources, record useful error causes without customer data, reproduce intermittent failures and check current duplication results before assigning changes.

### 42 · Redesign and public wording

**Conditional · Casey redesign hold**
- Prerequisites or evidence — BIZ-030
- Gate — before publication
- Review — Product
- Reference — `docs/brand/WEBSITE_COPY.md`

**public_claims** — Require separate approval for design, licensed images, copy, native Spanish review and legal fee summary. Map every claim to a passing journey before publishing.

Keep the hold. Open a separate plan for the redesign, copy, imagery, Spanish review and BIZ-030 legal review when authorized.

### 43 · Pilot cost and tracking

**Decision · Casey pilot register**
- Prerequisites or evidence — budget approval
- Gate — before pilot
- Review — Owner
- Reference — `docs/risk-register.md`

**pilot_calendar** — Record cost ceiling, remaining effort and weekly review date. Track requests, failed introductions over released picks, complaints, refusals, held refunds, first account and pilot end. Escalate thresholds immediately, including D11.

Set a review calendar and budget. Assign someone to record pilot volume, failed introductions, complaints, account start and refund holds.

### D01 · The 18-month clock and its two warning emails (first sentence of PRIV-036)

**New · T1089 · Account expiry**
- Prerequisites or evidence — T1052 T1062
- Gate — R-53
- Review — Owner
- Scope — `app/portals/src/account.rs`, `app/server/src/registry_purges.rs`, `app/messaging/src/update_emails.rs`, `tests/integration/tests/account_expiry.rs`

**account_expiry** — Casey records first live account UTC and exact merge-by date (+12 calendar months) in R-53 at creation. Daily scan rechecks inactivity and open requests under lock. Send once at minus 60 and 7 days when email exists, retry transient failure, alert on missed run or failed delivery. Keep one minute before 18 months, delete at boundary, cancel stale reminders on activity, protect open requests, verify no-email and separate 90-day phone rule. Review monthly until merged.

It must merge within 12 months of the first live account. R-53 in the [risk register](risk-register.md) holds the date

### D02 · An address per job, so two requests at two addresses can be open at once

**Conditional · Casey address review**
- Prerequisites or evidence — T1057
- Gate — address expansion
- Review — Owner
- Reference — `docs/accounts/README.md`

**two_addresses** — Count refusals monthly and complaints immediately. Demonstrate two concurrent addresses without cross-disclosure.

The refusal shows 10 times in a month, or at the first complaint

### D03 · A customer authenticator app or passkeys, and a passkey library upgrade for stronger signature types

**Conditional · Casey account methods**
- Prerequisites or evidence — T1052
- Gate — method enablement
- Review — Owner
- Reference — `docs/accounts/README.md`

**account_methods** — Review release availability monthly and at first request. Require supported enrollment, sign-in, recovery and revocation.

The first customer asks, or the upgrade is out

### D04 · Sharing both phone and email, as the customer's own extra tick

**Conditional · Casey approvals #34**
- Prerequisites or evidence — D-7705
- Gate — dual release
- Review — Owner
- Reference — `docs/accounts/README.md`

**dual_choice** — Check weekly numerator and denominator. Require separate affirmative choice, provider clearance and privacy review. Default remains a single channel.

The owner asks, or businesses press "I couldn't reach them" on more than 15% of released picks in the pilot

### D05 · A weekly line for the owner: refunds, dollars and held refunds

**Conditional · Casey pilot register #43**
- Prerequisites or evidence — first held refund
- Gate — next weekly report
- Review — Owner
- Reference — `docs/accounts/README.md`

**held_totals** — Match count, amount and holds to dated ledger totals.

The first refund is held

### D06 · Checking whether a phone number has a new holder

**Conditional · Casey number review**
- Prerequisites or evidence — launch
- Gate — day 90
- Review — Owner
- Reference — `docs/accounts/README.md`

**changed_holder** — Schedule at launch and record reassignment decision and proof that a new holder never inherits old requests.

Reviewed within 90 days of launch

### D07 · A mailing-list box on "Your details"

**Conditional · Casey marketing review**
- Prerequisites or evidence — policy and counsel
- Gate — before enrollment
- Review — Owner
- Reference — `docs/accounts/README.md`

**mailing_consent** — Record policy and legal approval, test unchecked default, consent evidence and unsubscribe.

The policy allows marketing email and a lawyer has seen it

### D08 · A look check of the account pages after the site redesign

**Conditional · Casey redesign hold #42**
- Prerequisites or evidence — design authorization
- Gate — redesign release
- Review — Owner
- Reference — `docs/accounts/README.md`

**account_layout** — Attach desktop, mobile and accessible walkthrough results.

The redesign's own plan change

### D09 · Account pages in Spanish

**Conditional · Casey language scope #32**
- Prerequisites or evidence — owner request
- Gate — Spanish account release
- Review — Owner
- Reference — `docs/accounts/README.md`

**account_spanish** — Keep English disclosed until translated sign-in, recovery and deletion pass native review.

The owner asks. Accounts are in English at launch

### D10 · Removing the unused masked-line code and its rules

**Conditional · CALL-026 exception #27**
- Prerequisites or evidence — 90 live days and written approval
- Gate — code retirement
- Review — Owner
- Reference — `docs/accounts/README.md`

**masked_retirement** — Verify zero callers and update rules in a separately reviewed change. Revisit unlink only on reactivation.

After 90 days live, with Twilio's yes on file

### D11 · A paid outside security test and one paid lawyer's review of all of `docs/legal/` (closed as not required, D-7732)

**Conditional · Casey human review #35**
- Prerequisites or evidence — D-7707
- Gate — earliest threshold
- Review — Owner
- Reference — `docs/accounts/README.md`

**professional_reviews** — Schedule both paid reviews early. File dated reports, remedial actions and repeat results before the earliest event even if accounts stay off. Suspend expansion or pilot intake before crossing an unmet threshold.

Both before accounts are switched on live, and in any case before a second service area, 200 requests or the end of the pilot, whichever is first (D-7707)
