# CR-BSAC — Laftly security and correctness review

## 1. Verdict: CHANGES REQUIRED

| Severity | New findings |
|---|---:|
| Critical | 0 |
| High | 1 |
| Medium | 3 |
| Low | 0 |
| Total | 4 |

Static review of the supplied CR-BSAC snapshot, following README_REVIEW_BRIEF.md. Paths below are relative to `repo/` inside the archive. Severity reflects the demonstrated control failure, not an assertion that production has been exploited. No code was changed, and proposed test vectors were not compiled or executed. Zero critical findings is not a certification of absence.

## 2. Findings

### B01 | HIGH | OPS-017, OPS-019 | Ambiguous replay rows remain sendable

**Requirement.** `docs/spec/ops-recovery.md:21`; `docs/decisions.md:1624` (D-2764) and `:2281` (D-4005): an ambiguous match must be listed for the operator and never resent.

**Evidence.**
- `app/messaging/src/replay_sent.rs:229–262`: identifies ambiguous matches, including one provider SID shared by multiple candidate rows.
- `app/recovery/src/replay.rs:265–279`: the ambiguous branch only adds a report item; it does not transition the outbox row. A refused mark also only adds an item.
- `app/recovery/src/replay.rs:290–324`: records the replay run and items, but does not make those outbox rows ineligible for future sends.
- `app/messaging/src/models.rs:405–417`: the ordinary sender selects queued rows by audience and due time, without excluding ambiguous replay rows.
- `app/messaging/src/outbox_sender.rs:257–293,301–322,376–392`: ordinary worker runs the usual eligibility and send path. `app/messaging/src/service.rs:301–339,349–367`: claims the row, rechecks suppression and calls the carrier; no replay-item gate is present here.
- `app/recovery/src/tests/replay_ids.rs:254–276`: TD-OPS-04 asserts ambiguous report items for two queued rows but never runs the ordinary sender afterward. The test name promises more than the assertions establish.

**Failing scenario.** A backup holds two queued messages whose recipient and text are identical, and one was actually sent before recovery. Replay cannot identify which one, reports both as ambiguous, and leaves them queued. After the operator ends the texting pause, any still-eligible row can be submitted again to the carrier. The carrier might deduplicate a particular request, but the app has not enforced the required no-resend rule. The incident runbook explicitly restarts the worker and subsequently ends pauses (`docs/runbook.md:135–158`).

**Smallest fix.** Add a messaging-owned, audited, durable non-sendable recovery-hold transition for ambiguous queued rows. Ensure held rows cannot be claimed through any ordinary path; do not mark a row sent without evidence. Record the hold before replay is considered successful; preserve it across restarts and repeated replays. Apply the same policy to a refused match if the row would otherwise remain send-eligible, not to rows already terminal. Require explicit adjudication to release a recovery hold. Do not substitute a temporary `not_before` delay or an operator alert for the hold.

**Regression vector (extend TD-OPS-04).** Use the existing two-row ambiguity case at `app/recovery/src/tests/replay_ids.rs:254–276`, but give both rows valid open jobs, current consent, valid destination, open sending line and permitted hours so normal eligibility checks cannot mask the defect. Seed a listed carrier send, replay, end pauses, then run the actual sender with a recording carrier. Assert both IDs are listed and neither is claimable, and the ordinary sender makes zero carrier-send attempts for them. Repeat after reopening the database and rerunning replay. A uniquely matched row must be marked sent; an independently proven unmatched eligible row must still be sendable. On the supplied code, the ambiguity branch does not remove the rows from the queued eligibility set. Count attempts, not only stand-in accepted messages: fake idempotency may conceal a second submission (D-2764).

### B02 | MEDIUM | SEC-014 | Public web-chat code sends omit application rate limits

**Requirement.** `docs/spec/security.md:18`: rate limits per phone, IP and applicable business on request intake and code sends.

**Evidence.**
- `app/server/src/chat_codes.rs:268–296`: CSRF/cross-site guard obtains the client IP and attaches it to the request; this guard does not debit a code-send budget.
- `app/site/src/chat.rs:389–399,474–487`: the `number` step discards the available IP and calls `keys.send` without it. The `code` step separately receives IP (`:491–510`).
- `app/server/src/chat_codes.rs:99–107`: delegates directly to intake `send_code`.
- `app/intake/src/web_chat.rs:622–649`: checks verified session and opt-out, updates `contact_id` and `code_sent_at`, then sends; no phone/IP send quota or minimum resend interval is consulted on this path. The idempotency input includes session ID and current second (`:646`).
- `app/server/src/chat_codes.rs:72–83` and `app/adapters/src/verify.rs:73–90`: forwards the request to Verify without adding an app quota. Code-check try limits in `app/intake/src/web_chat.rs:680–693` are not a code-send limit.

**Failing scenario.** A client with valid pre-session CSRF tokens can request codes repeatedly for the same non-opted-out phone across sessions or seconds, or cycle through phones from the same IP. The app reaches the paid provider without first enforcing the specified send limits. Provider-side limits may mitigate the impact; their production configuration cannot be established here.

**Smallest fix.** Carry the verified client IP into the number/send path. Reuse the existing durable rate-limit mechanism, with independent canonical-phone and client-IP budgets, and consume the budget before the provider call. Make concurrent budget checks atomic; keep phone values out of logs and use the existing privacy-preserving keying convention. Use the approved code-send thresholds rather than inventing them. Provide a safe missing-IP policy and a consistent resend refusal.

**Regression vector.** With a recording `CodeStep`/Verify stand-in, valid CSRF and fixed injected time: make requests below the configured limit, then exceed it by using fresh sessions with the same canonical phone; assert no additional provider call. Separately vary phones from the same trusted test IP and assert that IP quota stops calls. Run parallel requests against the final available permit; at most one reaches the provider. Include a normal permitted send and opt-out denial. Use the actual configured limits; this finding does not invent numeric code-send thresholds. On the supplied path, distinct session/second keys reach the send call without either application quota.

### B03 | MEDIUM | OPS-051, OPS-013 | Restore validation misses append-only tables

**Requirement.** `docs/spec/ops-recovery.md:55` (OPS-051): restore fails for an object with wrong ownership or app-role UPDATE/DELETE on an append-only table. `app/recovery/NOTES.md:19` requires every new append-only table to join the list. `app/core/CLAUDE.md:17` also prohibits TRUNCATE.

**Evidence.**
- `app/recovery/src/restore.rs:57–64`: hard-coded list of five protected tables, omitting `jobs.status_history` and `jobs.job_facts`.
- `app/recovery/src/restore.rs:338–352`: checks only the listed tables for missing objects and app-role UPDATE/DELETE. TRUNCATE is also not checked, despite the broader core contract.
- `app/recovery/src/restore.rs:365–401`: monthly test restore relies on this check before reporting success and dropping the temporary database.
- `app/jobs/CLAUDE.md:13,21` and `app/jobs/NOTES.md:24–25`: the two omitted tables are expressly append-only.
- `migrations/0031_jobs_state_machine.sql:28–37`: creates `jobs.status_history` and revokes UPDATE, DELETE and TRUNCATE from `askhava_app`.

**Failing scenario.** If a later migration or operational grant accidentally permits deletion of job history, the source database's dump can carry that grant into the monthly restore. With otherwise correct ownership and protected-table grants, `check_restored` reports success even though the app role can rewrite history. This is a verification coverage failure, not evidence that current migrations actually grant the forbidden permission.

**Smallest fix.** Expand and centralize the append-only inventory, at minimum adding the demonstrated omissions; reconcile it against all current migrations and module contracts. Add a consistency check so future append-only tables cannot escape the restore inventory. Check effective TRUNCATE privileges too, in keeping with core's contract. Keep the ownership and missing-table checks.

**Regression vector.** Use the real PostgreSQL throwaway-restore fixture described at `app/recovery/NOTES.md:20`. With source ownership otherwise correct, temporarily grant DELETE on `jobs.status_history` to `askhava_app` as migrator, dump, restore and run the check. Expected: `RestoreError::Grant` and a failed monthly restore record, not a pass. Repeat for UPDATE on `jobs.job_facts` and TRUNCATE on a protected table. A clean migrated source must still pass. Use disposable databases only. The supplied query cannot detect the first two grants because the tables are absent from its input.

### B04 | MEDIUM | SEC-001, SEC-052 | Credential-bearing database URL query survives argv sanitization

**Requirement.** `docs/spec/security.md:5` (secret handling); recovery's explicit process-list invariant at `app/recovery/src/backup.rs:117–118`, `app/recovery/src/restore.rs:188–191` and `app/recovery/NOTES.md:18`.

**Evidence.**
- `app/core/src/settings.rs:535–536,952`: migration, restore-admin and backup URL values are stored as secret strings; these reads do not reject query parameters.
- `app/recovery/src/backup.rs:119–130,149–160`: removes the parsed URL's userinfo password, then uses the remaining URL as `--dbname` argument to pg_dump.
- `app/recovery/src/restore.rs:192–219`: same pattern for monthly test-restore tools.
- `app/recovery/src/service.rs:118–139`: same pattern for the operator's pg_restore.

**Failing scenario.** If a configured database URI contains a password in its query rather than userinfo (e.g., `postgresql://backup@db.example.invalid/db?password=FAKE_SENTINEL`), the password-removal call leaves the query intact and the child process receives the sentinel in argv. This violates the documented invariant independently of whether the database connection succeeds. Actual production configuration and host process-inspection permissions were not supplied, so actual credential disclosure cannot be asserted.

**Smallest fix.** Use one shared, strict database-command URL parser for all three builders. Reject credential-bearing query parameters, including decoded parameter names, or explicitly normalize supported credentials into the isolated child environment; permit only reviewed non-secret query options. Reject conflicting duplicate parameters and report only a fixed error code. Preserve the supported userinfo-password behavior and percent decoding. Consider passing a validated explicit database name rather than allowing arbitrary query overrides when targeting the throwaway database.

**Regression vector.** Build commands without starting a real child. Inspect `Command::get_args()` and, where relevant, `get_envs()` for each builder using synthetic inputs with `?password=FAKE_SENTINEL`, `?%70assword=FAKE_SENTINEL`, and a userinfo password combined with a query credential. Assert rejection with a non-secret error or that no credential appears in argv. Positive control: supported userinfo password is absent from argv and passed only in the intended child environment; a permitted non-secret query option remains usable. Current helpers only clear userinfo, so the plain query sentinel remains. No real credentials are needed.

## 3. Controls checked and found sound (limited to cited code)

- Team owner authorization: `app/businesses/src/team.rs:296–347` binds acting and target member to the business, rejects removed members, locks current member, and checks the owner bit for owner-only actions.
- Web-chat cross-site/CSRF protection: `app/server/src/chat_codes.rs:268–296` rejects invalid posted tokens before dispatch and installs the cross-site refusal layer.
- Visitor-specific home token caching: `app/server/src/chat_codes.rs:315–332` sets `Cache-Control: no-store` on token-bearing home-page responses.
- SMS error classification: `app/messaging/src/service.rs:322–339,372–382` distinguishes proven refusal from unknown delivery outcome rather than blindly treating all carrier failures as unsent.
- SMS replay matching: `app/messaging/src/replay_sent.rs:229–262` excludes already-used provider SIDs, checks sending lines and identifies ambiguous candidates instead of falsely declaring a unique match; B01 concerns disposition after matching.
- Replay vendor retry: `app/recovery/src/replay.rs:175–188` bounds the number of calls and returns a vendor error after exhaustion rather than manufacturing an empty result.
- Replay charge pagination: `app/recovery/src/replay.rs:190–213,216–223` reads successive provider pages and separates booked, already-booked, unmatched and refunded outcomes. This is not a re-audit of payment-ledger internals.
- Backup encryption: `app/recovery/src/backup.rs:165–179` finishes age encryption of the input stream before returning ciphertext.
- Database restore atomicity: `app/recovery/src/service.rs:128–145` uses `--single-transaction --exit-on-error`, clears the inherited environment, suppresses raw tool output and maps failures to fixed errors; B04 is a separate argument-sanitization exception.
- Monthly restore ownership check: `app/recovery/src/restore.rs:311–337` checks relations, functions, types and non-public schemas for wrong owners; `:394–401` attempts cleanup even when an earlier check failed. B03 concerns the permission inventory, not the ownership SQL.
- Webhook cryptography primitives: `app/adapters/src/signatures.rs:235–296,329–349` includes HMAC comparison and timestamp-window handling for the relevant signing formats. Not a guarantee that every server route invokes them.
- Log redaction primitives: `app/core/src/logging.rs:48–78,159–165,224–239` redacts the reviewed secret wrappers, filters SQL query events from stdout and strips Sentry context. Not a universal log-safety guarantee.
- Public wording spot check: `app/site/templates/home.html:124`, `app/site/templates/business.html:99`, `app/site/templates/es_home.html:51`, `app/site/templates/es_business.html:98` use “Commission” in the proper name Arizona Corporation Commission, not as the description of Laftly's introduction fee. Do not mechanically reject that legal name.

## 4. Exclusions, limitations and unresolved verification

- D-3177 (`docs/decisions.md:1811`) explicitly records the backup-address/main-address change gap; it is not a new CR-BSAC finding.
- D-4005 (`docs/decisions.md:2281`) explicitly allows unreadable business recipients to be classified as ambiguous. B01 does not criticize that classification; it identifies the missing enforcement of the same decision's never-resend instruction.
- D-4971 (`docs/decisions.md:2609`) makes role bootstrap an operator step; no finding for the drill not bootstrapping roles. The actual drill restores then directly replays (`app/recovery/src/service.rs:156–175`); the runbook separately directs the operator to confirm ownership and grants before switching (`docs/runbook.md:127–146`). I cannot establish that this manual confirmation is performed in production. I have not counted the absence of an automatic drill grant gate separately from B03.
- Prior CR-VAULT request-ID logging issue and prior CR-RETENTION restore/deletion verification issues were excluded rather than counted again. See the supplied prior findings in `docs/handoff/drafts/CR-VAULT/` and `docs/handoff/drafts/CR-RETENTION/`.
- Cannot establish production vendor quotas, actual URL formats, process-list visibility, secret-manager settings, complete production logging behavior, provider idempotency semantics, or actual restore/worker-switch procedure from this snapshot alone. B01 tests attempted submissions rather than relying on vendor deduplication; B04 is conditional on credential-bearing input.
- This is a targeted static review of the requested crates and their selected server/cross-crate callers. I did not exhaustively prove every inbound route's signature enforcement, all business session/removal/leave races, every accessibility or wording requirement, every audit caller's payload, or every line of the archive. These remain in scope for the independent T550/T125 audit and full test runs. Do not treat the checked controls list as blanket permission to skip all related code.
- No live services, real customer data, external sources, production operations, Rust compilation, PostgreSQL test cluster or regression execution were used. Test vectors are proposed, not passing-test claims. The archive does not establish the deployed commit or current runtime configuration.

## 5. Recommended handoff order

1. B01: recovery/messaging coordination; require worker-after-replay regression before clearing the recovery gate.
2. B02: public chat code-send abuse control; cover canonical phone, IP and concurrency.
3. B03: restore privilege inventory and real database regression.
4. B04: shared safe database tool command builder and command-argument regressions.

Have the independent reviewer reproduce each failing assertion against the supplied main snapshot, confirm the fix, and rerun the relevant integration and architecture checks. No changes to the locked specification or accepted residuals are proposed.
