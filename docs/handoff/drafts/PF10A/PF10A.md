# PF10A — independent pre-claim plan-gap audit

Snapshot: `b185f734d` (as identified by the supplied job brief; no Git metadata to independently authenticate the commit). Read-only review of the ZIP. No production files changed, no network or vendor calls. This is static source and plan verification, not a runtime certification.

## Executive summary

| Task | Verdict | BLOCKER | RED | MINOR |
|---|---|---:|---:|---:|
| T975 | GAPS | 1 | 0 | 1 |
| T633 | GAPS | 1 | 0 | 3 |

Counts distinguish **actual plan/scope contradictions** from stale draft/plumbing observations. The two blockers require an explicit plan ruling. The minor items are actionable before claim, but are not independently grounds to stop a worker that can repair them entirely within its existing ownership. No new runtime failure is claimed. Additional required test work and historical failures are recorded separately, not counted as confirmed unowned-change gaps.

## T975 — web-chat atomic identity and challenge lifecycle

### T975-1 — BLOCKER, kinds 1/3/5: scope of provider-level purpose/session isolation is inconsistent with its later dependency

Evidence:

- `kit/prompts/T975.md:10`: “the provider-side TTL and the check-side SID comparison are not checked here” and “a provider approval for a different purpose/session must never be treated as this generation proof”. Both instructions are in the same goal.
- `app/adapters/src/verify.rs:41–54`: the send returns `Result<String, AdapterError>`; the check returns `Result<bool, AdapterError>`.
- `app/adapters/src/verify.rs:86–90`: `let form = [("To", to), ("Code", code)];` and `Ok(checked.valid)`. The response has a SID (`:33–36`) but the check discards it.
- `app/server/src/chat_codes.rs:97–106`: `sent.map(|_| ()).map_err(|_| ChatError::CodeStep)` and `self.verify.check_code(number.expose_secret(), code).await`.
- `docs/spec/security.md:59`: “A one-time code confirms only the purpose and subject it was sent for”.
- `kit/tasks.json:64847`: T939 explicitly identifies the same provider proof problem and plans one live challenge per destination, cancellation by SID or refusal of overlaps. `:64852–64859` makes T977 a predecessor of T939. The computed graph puts T975 before T939; T939 owns `app/adapters/src/verify.rs` (`:64869`) and the portals challenge code, not T975 (`:40551–40558`).

Why it breaks: generation fencing within a single web session protects local state but cannot by itself establish which provider challenge produced a boolean approval. Storing the send SID alone does not bind a subsequent approval to that SID. A local rule excluding simultaneous web-chat challenges can address the web-chat subset, but other code-purpose routes do not share this task's state. The plan expressly defers the provider check-side work while requiring a broader outcome that depends on it. This is not evidence of a demonstrated live-account takeover; provider reuse/cancel behavior needs the T131/T939 evidence. It is a concrete interface and acceptance conflict.

Smallest plan fix: explicitly assign T975 local generation fencing, one active web-chat challenge per destination (or equivalent fail-closed web-chat binding), stored send SID, and tests that can be proven with that seam. Assign cross-purpose/provider SID-bound proof to T939, with explicit Gate C prohibition until it passes. Ensure T939 is authorized to wire the web-chat path if necessary; its current ownership list does not include `app/intake/src/web_chat.rs` or `app/server/src/chat_codes.rs` (`kit/tasks.json:64867–64875`). Do not simply add T939 to T975's deps: the computed graph has T975 as a predecessor of T939 via T977, so that would introduce a cycle. If full provider isolation must be delivered in T975, extract an earlier provider-binding prerequisite and order it before T975 instead.

### T975-2 — MINOR, kinds 1/5: explicitly preserve the public CodeStep test seam while collecting the send SID

Evidence:

- `app/intake/src/web_chat.rs:84–95`: `CodeStep::send` returns `Result<(), ChatError>`; `check` returns `Result<bool, ChatError>`.
- `tests/integration/tests/web_chat.rs:45–49`: `impl CodeStep for FakeVerify` implements the existing unit-returning send. It is not owned by T975. The same contract is used across 28 other implementation matches outside the production `ChatCodes` implementation (including the comment-filtered source search matches described below; these are not necessarily 28 distinct files).
- `app/server/src/chat_codes.rs:100–101`: the existing provider SID is discarded.
- All three W01–W03 drafts, `:20–30`, implement the original signature; W01 `:71–79` and W02 `:85–94` have an additional barrier fake implementing it.

Why it breaks: a direct return-type change to the required `send` method would cause compilation failures in existing unowned fakes. That is an avoidable trap, not a necessary ownership expansion: an additive, defaulted SID-aware method can preserve the current contract. The production implementation must return the actual SID; a test-only or absent SID must not be mistaken for verified provider binding.

Smallest plan fix: specify a backward-compatible SID-aware extension to `CodeStep` with a default for existing recording fakes, overridden by `ChatCodes`. If the plan instead mandates changing `send`'s signature, expand ownership and order all affected test files, or split that interface migration into an earlier task. No evidence that the existing signatures already fail to compile on this snapshot.

Caller inventory for the signature hazard (source scan, excluding draft text):

- `app/intake/src/tests/page_timing_safety.rs:59`; `app/server/tests/web_chat_stops.rs:72`; `app/server/tests/home_request_box.rs:527`.
- `tests/integration/tests/web_card_address_list.rs:37`, `web_timing_safety.rs:37`, `guarded_direct_callers.rs:43`, `guarded_enqueue.rs:37`, `intake_order_job_unsure.rs:472`, `cards_out_email.rs:286`, `intake_second_miss.rs:609`, `web_update_store.rs:25`, `under_13_purge_sender.rs:629`, `web_age_bar.rs:77,90,729`, `web_card_on_page.rs:97`, `web_chat_paused_emergency.rs:41`, `web_chat_photos.rs:61`, `page_close_auth.rs:158`, `page_zip_auth.rs:41`, `consent_per_request.rs:38`, `web_chat_order_steps.rs:20`, `web_last_question.rs:26`, `web_update_choice.rs:50`, `request_no_reply.rs:669`, `web_chat.rs:45`, `vault_phone_grant_review.rs:53`, `web_dispatch_zip.rs:22`.
- Owned production call site: `app/server/src/chat_codes.rs:92–108,194–225`. The existing public `send_code` / `check_code` / `check_code_replay` signatures can be retained; do not require downstream callers to learn the internal generation representation.

### W01–W03 compatibility and current security evidence (not additional counted gaps)

All three drafts share the same fixture signatures. Static comparison against today's source:

| Draft evidence | Current definition | Result |
|---|---|---|
| all three `:20–30` CodeStep fake | `app/intake/src/web_chat.rs:74–96` | Signature matches; `live_number` has a default. |
| all three `:37–39` Vault constructor | `app/privacy/src/vault.rs:77–81` | Three secret arguments match. |
| all three `:47` ChatSettings | `app/intake/src/web_chat.rs:177–184` | Three fields match. |
| all three `:49–53` start/ChatIn/chat_message | `app/intake/src/web_chat.rs:130–147,244–249,301–309` | Signature, fields and AskNumber variant match. |
| all three `:56–61` send/check | `app/intake/src/web_chat.rs:858–864,928–945` | Arguments and results match. |
| W01 `:83–96` lookup and STOP | `app/intake/src/api.rs:189–192`, `app/privacy/src/vault.rs:515–519`, `app/messaging/src/send_window.rs:25–39,75` | Public seam still exists; runtime effects unverified. |
| W02/W03 `:67,72` verified marker and attempt counter | `migrations/0191_intake_request_source.sql:13–24` | Columns exist. Preserve them or adapt observations to authoritative generation state under the explicit plumbing rule. |

All 15 original test declarations are present (W01 four, W02 six, W03 five). No concrete pre-fix Rust signature mismatch identified in these checked interfaces. The copied tests have not been compiled here. The historical run is `docs/handoff/drafts/TESTS-WEBCHAT/run-results-on-main.txt:1–23`: five green controls and ten reds on 3cb8aef; not today's baseline.

Current code confirms the main reason for the repair:

- `app/intake/src/web_chat.rs:877–895` sets `code_sent_at` before `code.send(...).await?`. A failed provider send can leave the local sent marker true.
- `:1163–1180` checks the previously read attempt count then calls the provider before reserving the try. `:1188–1189` increments only a rejected attempt; an adapter error at `:1180` exits first. Concurrent calls can pass the same last-slot check.
- `:269–285` reduces the timestamp to `code_sent_at IS NOT NULL AS "sent!"`; `:1177` checks that boolean and not its age. Resends overwrite the timestamp at `:878`. No generation or expiry comparison is present here.
- `:1034–1055` already relocks and checks contact/sent state before commit. This is newer than the original tests-first premise; it narrows the race and means historical W01 results must not be manufactured. It does not bind two generations for the same contact.

Required additional coverage (owned test work, not a plan gap on its own):

- W03 `:95–97` checks expiry at minute 31 for a send at minute 1; `:124–128` checks at minute 12 after a resend at minute 9. Neither pins the exact ten-minute boundary. Add a separate exact-boundary test, preserving both originals.
- W03 `:22–24,101–105` models definitive failure only; add an ambiguous failure / stale send completion case with a recording fake. Do not infer provider success from an error. W01 `:113–120` uses different phones; add concurrent same-phone sessions with distinct generation identities, subject to T975-1's scope ruling.
- W01 `:148–152` uses a fixture-held `SHARE` lock on `privacy.contact_index` and insists A verifies while B is blocked. Re-run this under the new synchronization scheme; keep its identity/security invariants and correct only fixture scheduling if approved by the prompt's bounded plumbing exception. Existing handoff `TESTS-WEBCHAT-HANDOFF.md:70` anticipates this fixture adaptation.
- W02 `:102–106` checks the outbox count is unchanged on replay, not necessarily zero before replay. Add explicit zero ordinary SMS and zero SMS-consent assertions for successful web-only flows. `docs/spec/consent.md:29` specifies `web_chat` consent that never permits a text. Do not replace the existing consent count of 1 with 0: web-page consent is required.
- `tests/integration/tests/web_chat.rs:772,780–811` (`t801_web_sessions_each_record_consent_once`) requires idempotent same-session replay returning the existing request, and a separately verified same-phone session recording its own consent. T975's acceptance allows returning the existing coherent result. Preserve that choice and identity validation; no unowned assertion change is necessary. A blanket refusal of all repeats would break `:807`.
- `app/intake/src/age_purge.rs:64–74` deletes web-chat sessions by contact and then purges the vault contact. Prefer additive fields on the existing row, or enforce deletion/cascade for any new generation table within the owned migration. A separate unlinked challenge table would risk an unowned purge change; a necessary gap is not proven because the task can use the row or cascade.
- `migrations/0191_intake_request_source.sql:24` enforces verified implies non-null contact and sent timestamp. The additive migration must preserve already verified rows and invalidate only unverified legacy proof as specified; do not null verified sent timestamps indiscriminately.
- `app/intake/src/web_dispatch.rs:140–141` reads old session fields and is owned. Other production references to the session include `age_purge.rs:66`, `handlers.rs:496`, and `models.rs:329`; retaining existing fields/foreign-key semantics avoids necessary unowned changes.

### T975 ordering, rules, budget and fake data

Computed transitive graph over `kit/tasks.json`: 834 ancestors; all 7 owned paths checked against every task's explicit `owns` entries. No unordered overlap. T801, T866, T901, T906, T823 and T548 are predecessors; T939 is a successor. T939 is not a missing earlier build. T975's only migration, 0226, is the next free number after `migrations/0225_licensing_full_class.sql`; no ancestor owns a migration numbered 0226 or later. A check for other future task changes would require current task status and merge history, not included.

Budget: 600 changed lines, 7 owned paths. Original copied drafts are excluded under D-6239; actual product and new test delta cannot be determined before implementation. No demonstrated overrun. Use small helpers under the 50-line rule; no requirement inherently forces a >50-line function. Existing integration-layer raw SQL is not an `app/` query violation; keep new app SQL in checked macros and within intake's schema. `tests/integration/tests/architecture_migrations.rs:16–17,659–677,681` documents and enforces this. No new external crate is demonstrated necessary. No e2e/a11y file is owned or supplied as a T975 starting draft; the W01–W03 Rust integration tests use fictional 555-01xx phone data. The e2e allocation rule is not a reason to reject these integration fixtures.

## T633 — browser tamper part 2 and SEC-033

### T633-1 — BLOCKER, kind 5: valid bearer-token substitution is not universally a denied authorization attempt

Evidence:

- `kit/prompts/T633.md:10`: requires every token route to test “another actor's token” and says the cases leave all tracked rows unchanged and log the expected refusal.
- `app/portals/src/quote_page.rs:487–511`: `Path(raw): Path<String>` is parsed and loaded; `ensure_pre_session(jar)` provides the form cookie but no independent homeowner identity is required.
- `app/portals/src/quote_page.rs:557–569`: `let Some(job) = resolve(db, token)...` and `Ok(Some((job, row.status)))`. A valid token resolves its own job; there is no other actor/object to compare on this route.
- `docs/spec/security.md:30`: GET shows a page without performing the action or consuming its link. `docs/spec/quotes-pick.md:15`: “Quote-page tokens stop working 30 days after the job closes.” The plan cannot simply redefine all valid bearer links as denied.
- `app/server/tests/business_account_route.rs:699–705` (`td_sec_49_notice_log_not_a_fit_and_refusals`) posts to `/b/not-a-fit/{job}/t0ken` under a legitimate session and asserts 200 plus “Thanks, got it”. A token-only rejection expectation for that signed-in route contradicts an existing guarding test.
- `docs/handoff/drafts/IMPL-BJ/NOTES.md.txt:69–76` already flags bearer semantics and the signed-in not-a-fit exception.

Why it breaks: swapping to another valid standalone bearer capability is not the same as modifying an object parameter behind an independently authenticated identity. A valid quote bearer must show its authorized page; a legitimate signed-in not-a-fit flow can use its session/card permission rather than the token segment. Forcing refusal for every such case needs a product/spec change and likely unowned route/test changes. T633 owns only `tests/integration/tests/browser_tamper.rs`, not the handlers or the existing business-account test. This does not waive object/token mismatch coverage for routes where the object, actor, state and token actually are bound.

Smallest plan fix: add an explicit route-by-route bearer vs session/object-binding matrix to T633's goal. Standalone valid bearers should open exactly their own permitted page without effects on GET; unknown/revoked/expired and independently mismatched targets should fail. Consumed POSTs should obey SEC-026's idempotency contract where applicable. For not-a-fit, separately test signed-in card authorization and anonymous action-link binding. Do not require a valid bearer to fail solely because a test named it as belonging to a different actor. If the owner intends stronger binding, change the spec and schedule product implementation before closing this test-only task.

### T633-2 — MINOR, kinds 4/5: starting patch fails to apply over the actual T548 landing

Reproduced on the exact extracted tree:

```
$ git apply --check docs/handoff/drafts/IMPL-BJ/T633.patch.txt
error: patch failed: tests/integration/tests/browser_tamper.rs:267
error: tests/integration/tests/browser_tamper.rs: patch does not apply
exit=1
```

The file is now 965 lines with eight SQLx test functions at `tests/integration/tests/browser_tamper.rs:733,751,793,824,859,893,915,939`. The patch's context at `docs/handoff/drafts/IMPL-BJ/T633.patch.txt:33–41` no longer applies; additional old context at `:124–156` expects `picked` directly building a business and the old incomplete end-of-file notes. Current source `:570–586` uses `picked_at` and variable cents, and `:939–965` contains the newer state-forbidden case. This is real drift, not a failing product assertion.

Smallest plan fix: regenerate the starting patch against this exact landing, preserve all eight test bodies and all helper behavior they depend on, compare old/new assertions and vectors, run `git apply --check` and targeted tests. The prompt already explicitly permits reconciliation; this does not require expanded ownership. Do not copy IMPL-AC's old file over main. Because the patch cannot apply, exact preservation after application cannot be verified; no new patched source was created in this read-only audit.

### T633-3 — MINOR, kinds 4/5: additional compile-time collisions in a naive patch rebase

- `docs/handoff/drafts/IMPL-BJ/T633.patch.txt:150,228`: `quoted(pool, business)`; current `tests/integration/tests/browser_tamper.rs:490` requires `(pool, business, cents: u64)`. Current `:572` calls `picked_at(pool, phone, 32_500)`; `:586` passes `cents` to `quoted`.
- Patch `:161` imports `askhava_jobs::api::{job_number, quote_token::issue}`; current test already defines `async fn job_number(pool: &PgPool, job: Uuid) -> i64` at `:670–674`. Patch `:426` expects the public `&mut PgConnection -> Result<i64, JobsError>` version (`app/jobs/src/service.rs:101`). Importing the same name creates a namespace collision; the local helper and public API also have different return types.

Smallest plan fix: adapt newly added fixture call to pass its explicit fake quote price; factor the owner helper out of `picked_at` without removing its amount parameter. Reuse the current `job_number(pool, job).await` helper or alias the public API, leaving existing calls untouched. All changes fit the owned file; count only once as a stale-draft/plumbing issue.

### T633-4 — MINOR, kinds 4/5: SEC-033 positive-control asset configuration is not supplied by default

Evidence:

- Patch `:504–507`: “the full checkout must have the built quote script in StaticRoot::default()”; requires `page.status == 200` for `/static/portals/quote_page.js`.
- `app/server/src/lib.rs:404–410` uses `StaticRoot::default()` for `RouterParts::from(Hooks)`; `app/server/src/static_files.rs:74–78` defaults to `Self::Built(image_dir())`, not the source-tree folder. `:29–32` names the image path.
- `app/server/tests/static_files_route.rs:1–3`: “Ci builds no `.js`”; `:39–40` demonstrates constructing the router with an explicit `StaticRoot::Built(root)`.
- `docs/handoff/drafts/IMPL-BJ/run-results.md:15–18` reports the quote-script positive control historically returned 404. The supplied source tree contains `app/portals/static/quote_page.ts`, but not the built `.js` file.

Smallest plan fix: give the test its real built asset root, using the existing public router configuration and arrange the build artifact in the prescribed test workflow. A dummy script can test routing but cannot certify the actual production script contains no sentinel. If existing CI cannot provide the real asset, authorize a suitable harness build prerequisite; do not skip the 200/control or declare the scan complete. Whether a CI edit is unavoidable cannot be determined without `.github/` and `scripts/`. The owned fixture adjustment is available, hence no counted unowned-change RED at present.

### T633 historical red controls and remaining coverage (not counted as additional proven gaps)

`docs/handoff/drafts/IMPL-BJ/run-results.md:12–19` reports 48/51 on a different base, including 44 T548 cases and 4/7 new test cases. Three 404 positive controls were historical, not rerun here. The asset issue is addressed above. Two further controls need fixture repair:

- `td_sec_14_action_link_wrong_binding_expired_and_unknown`, patch `:254–265`, expects a real quote action door to open; use the already-served fixture pattern in `app/server/tests/door_matrix.rs:1713` and `app/server/tests/action_links_route.rs:443–446`, with correct job/card/action state, actor, clock, and route composition.
- `td_sec_14_not_a_fit_foreign_job_and_unknown_object`, patch `:331–344`, expects its own card to answer; `app/portals/src/not_a_fit.rs:120–124` explicitly returns `NoCard` when `job_trade` is absent. Existing positive control `app/server/tests/business_account_route.rs:699–705` shows a legitimate signed-in card path. Rebuild the fixture rather than allowing 404. The current snapshot has not reproduced these failures after a clean rebase, so no unsupported claim about their exact root cause.

The partial patch is **not** a complete TD-SEC-14 suite. `docs/handoff/drafts/IMPL-BJ/NOTES.md.txt:65–81` explicitly enumerates omitted vectors. Relevant current route evidence: `app/portals/src/quote_page.rs:76,80` (quote, close), `app/portals/src/pick_flow.rs:125,128` (pick, code), `app/portals/src/update_channel.rs:42,45` (updates, confirm), `app/portals/src/checkin.rs:38`, `app/portals/src/feedback.rs:48`, `app/server/src/business_signin.rs:99–100`, `app/portals/src/action_links.rs:57`, `app/portals/src/not_a_fit.rs:24`, `app/server/src/homeowner_portal.rs:1014` (photo token), `app/portals/src/data_request_link.rs:41` (data request). Add missing authorized controls and rejected cases under the actual route semantics in T633-1, including homeowner/complaint states and events, and enumerate any extra served token routes at claim. T731's auto-confirm is a later task and is expressly excluded in the prompt; do not report that missing route as a gap. The full scan is mandated at `docs/test-design.md:744` and `docs/spec/security.md:37`; the patch `:494–518` explicitly scans only a subset of surfaces and one emailed-token sentinel. No full closure until every required surface and sentinel has a meaningful positive control. Snapshot all required rows and use the current T548 saved-card and fee assertions rather than replacing them with weaker counts.

The T548 landing is longer than the earlier draft. Eight test declarations are present, including press nonce, payment-method cells, pick URLs, job URLs, and own-pick forbidden state. Test declaration count is not the count of individual tamper vectors; do not equate eight Rust functions with eight cells or the historical 44 with 44 functions. Keep the old tests byte-identical where possible and preserve their fixture semantics. Existing test helpers `snapshot`, `saved_cards`, `rows_of`, `refuses` at `:612,635,650,684` are useful for extensions.

### T633 ordering, rules, budget and fake data

The graph gives T633 663 transitive ancestors. It has only one explicit owned path; T548 is its only other explicit owner and is a direct dependency. T674 and T801 are ancestors. T731 is downstream. No unordered owner or migration number collision. T823 is neither a predecessor nor successor of T633 in the graph; the historical IMPL-BJ result used its head, but no mandatory new T823-only API dependency has been established from the draft. Do not assume the historical combined base is identical to this one.

Budget: 800 changed lines. Historical patch records 439 changed lines (`IMPL-BJ/NOTES.md.txt:59`), not the rebased final delta. Current 965-line file length is not the changed-line budget. The many unimplemented cells could take more than 800 lines, but that is not a proven arithmetic overrun; obtain a real rebase and estimate/count the remaining actual delta. Only byte-identical copied lines qualify under the stated exemption. No need for a new external crate established. Keep the test in `tests/integration/`; the raw and multi-schema snapshot reads there do not violate the app-layer SQL macro/cross-schema rule. No new e2e/a11y files are requested for T633, so the e2e phone allocation list does not apply to its fake integration phone fixtures.

## Can't tell / verification limits

- Can't tell whether current W01–W03 compile and which are red/green at b185f734d: no `cargo`/`rustc` available in this environment and no PostgreSQL test run. Checked interfaces and schemas statically, not every generic trait bound or fixture execution. Historical results are not current evidence.
- Can't tell whether the complete T633 suite can pass or fit 800 changed lines, or T975 fit 600, before the rebased/implemented changes exist. The exact starting T633 patch fails; no patch was applied or repaired for this audit.
- Can't tell the exact full CI asset build, SQLx metadata workflow, smoke/prehandin behavior, scanner exceptions or Twin/Ally results (not in the snapshot: `.github/`, `scripts/`, `runner/`, `stand_ins/`, `twin/`, `.sqlx/`). The archive has Rust source for the architecture check but not all surrounding build infrastructure.
- Can't tell the authoritative complete wording of historical decisions or whether a later ruling resolves a contradiction (not in the snapshot: `docs/decisions.md`). Used only the prompt's excerpts and supplied spec/test-design text.
- Can't tell actual Verify service reuse/replacement/cancellation/TTL behavior, or the full T131 measurement and production account configuration. The adapter interface insufficiency is static evidence; no real provider call was made.
- Can't tell which other unfinished tasks will merge before claim or whether an earlier/later plan has already been adjusted (no live task state, Git metadata or external access). Graph verification is against this archive only.
- This is a focused pre-claim plan-gap review, not a comprehensive audit of the entire ~30 MB repository, or a validation of a separate Hermes report. No Hermes findings export is in the archive's top-level job/repository structure. No claim of zero other security defects.

## Recommended claim order

1. Resolve the T975/T939 binding boundary and retain the compatible test seam before claiming T975.
2. Rule on T633 bearer/session semantics, refresh its starting patch on the exact T548 landing, arrange real asset build and rerun the positive controls. Count the completed matrix before claiming closure.
3. Run each named targeted test and required gates on the actual claim base; record real red/green baselines and retain all safety assertions. Escalate only a demonstrated ownership, rule, spec or budget violation.
