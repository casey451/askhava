# CR-PORTALS — three-pass static review

**Verdict: FAIL pending regression verification.** Do not mark the portal authentication, shared-inbox Confirm, photo approval, or SEC-055 controls ready solely on this snapshot.

| Critical | High | Medium | Low | Total |
|---:|---:|---:|---:|---:|
| 0 | 3 | 2 | 1 | 6 |

Six candidate findings, not runtime-confirmed defects. P01, P02 and P06 are direct source-level mismatches; P03 requires a faithful provider test; P04 is a pool-contention vector; P05 is a session-specific UI/availability defect candidate. No live accounts, provider credentials, external requests or real personal data were used. No application files were modified. Cargo and PostgreSQL client were not available on PATH; no Rust tests, database migrations, browser journeys or provider tests were run. Three targeted static passes are not three independent model audits or exhaustive line-by-line review of the entire repository.

The archive has `repo/` and `example/CR-COMMS-findings.md`, but no `README_REVIEW_BRIEF.md`. I inferred the scope and report format from its name, the example, the portal architecture, specifications, existing findings and handoff. All paths/line numbers below are relative to the included `repo/`. Verify against the intended main revision before assigning work.

## 1. Controls observed in the inspected paths

- `app/portals/src/session.rs:154–195,203–226`: session rotation deletes the old token, creates a fresh random token, stores its digest, removes the pre-session cookie and rejects expired sessions. Realm-specific extraction is present in `business_auth.rs:309–335` and `app/server/src/homeowner_portal.rs:426–438`.
- `app/portals/src/owner_auth.rs:379–391,474–497,572–595,603–645` and `models.rs:470–483`: owner password and factor checks, atomic monotonic TOTP step consumption, owner idle/fresh-factor checks, and refusal of recovery codes as fresh factors. `owner_auth.rs:695–708` implements server-side sign-out everywhere with audit.
- `app/portals/src/action_links.rs:450–485,532–578,602–622`: action tokens are bound to kind/object/send channel, have one-use guarded updates, recheck current roles and preserve the shorter text-started session lifetime. The already-used lookup checks removed status. The removed-business sign-in issue is existing C06, not a new finding.
- `app/portals/src/code_challenge.rs:56–121,130–142` and `data_download.rs:324–361`: homeowner code attempts require a local challenge and an atomic try reservation; challenge consumption and the data action share a transaction. P03 is about binding the provider's actual proof, not missing all local safeguards.
- `app/portals/src/business_auth.rs:997–1038` and `step_up_page.rs:354–438`: new-device sign-in and step-up require an existing sent record, reserve tries before Verify and consume a record before completing a session or freshness write. P02 is specifically the different Confirm paths.
- `app/portals/src/business_portal.rs:118–142`: the sensitive-change gate reads freshness for the current session ID, not merely the member. P05 concerns the send screen and challenge selection, not a bypass of this gate.
- `app/server/src/homeowner_portal.rs:1090–1108` binds photo upload jobs to the current homeowner. `app/intake/src/photos.rs:337–344,358–409` filters card photos by job, serializes photo answers under the homeowner lock and refuses answers once the card is shown. P01 concerns *which photo* the answer names, not the previously repaired cross-job bug.
- `app/server/src/action_links.rs:194–213,549–565` applies cross-site middleware, no-store and CSRF form extraction; `app/server/src/homeowner_portal.rs:1195–1219` verifies multipart CSRF and rejects unknown/repeated parts. P06 concerns a separate parser.

## 2. Findings and tests-first handoff

Use fake data only, an isolated migrated database, a controllable clock and local recording Verify/storage transports. Start on unchanged source. A vector that already passes is a regression pin, not a justification for changing code. Never print codes, bearer tokens, photo plaintext or payment credentials. Severity reflects predicted impact, not proof of production exploitability.

### P01 — High — photo approval is not bound to the photo previewed

**Evidence:** `app/portals/templates/photo_upload.html:8–17`; `app/portals/src/photo_upload.rs:33–45,70–89`; `app/server/src/homeowner_portal.rs:1225–1266`; `app/intake/src/photos.rs:358–409`; `app/privacy/src/photos.rs:502–509`. Rules INT-044 (`docs/spec/intake.md:48`), CARD-013, D-5082 and D-5084 (`docs/decisions.md:2675–2677`).

The displayed preview is specific to a photo, but its form submits only CSRF and `yes`/`remove`, and the server passes only job plus answer. The locked operation selects the newest unconfirmed photo at execution time. A later upload in a second tab or another device changes the target. The lock prevents simultaneous duplicate rows for the same selected photo but does not bind the answer to the viewed photo. It can confirm an image containing identifying details without that image being reviewed, remove the wrong image, or let an old press confirm another unreviewed photo. This is distinct from V09 (photo-link read policy) and the D-5084 cross-job fix.

**Vector:** As one synthetic homeowner with a job not yet shown as a card, upload A (a benign image) and retain its preview form. Upload B at a later fake time (distinct harmless fixture standing in for an unreviewed image). Submit A's retained form. Expected: A alone is confirmed, or the stale form is refused; B remains unconfirmed and is excluded from `confirmed_photos`. Predicted: B is confirmed. Repeat using remove, then double-submit A while both photos are pending. Assert the photo IDs, audit/answer rows, and the actual card photo list. Include wrong-job and already-shown-card controls.

**Fix direction:** carry a photo-specific opaque reference in the form and bind it to job/homeowner, preview and current state under the existing lock. A stale/repeated press must not select another photo. Preserve the existing cascade and queued object deletion.

### P02 — High — Confirm code paths lack a local purpose/pick challenge

**Evidence:** `app/portals/src/confirm_pay.rs:520–548,584–619,639–672,685–717,1636–1659`; `app/server/src/action_links.rs:781–829,840–870`; `app/adapters/src/verify.rs:39–55,74–90`; `app/portals/src/code_challenge.rs:22–40`. Rules SEC-055 (`docs/spec/security.md:59`), SEC-027 (`:31`), SEC-004. D-2348 (`docs/decisions.md:1512`) is the earlier purpose-binding decision.

Both Confirm sends derive a request key using the pick, but neither persists a local challenge for that pick. Both checks accept only person/business, not the pick or action-link identifier, and immediately ask Verify by destination and code after broad rate limiting. The link code path can then create a business session; signed-in shared-inbox Confirm can proceed on a provider-valid code. The local challenge enum contains only homeowner sign-in/copy/delete. Thus the application's contract does not establish that the code was sent for this Confirm, or that its local per-challenge five-try/one-use rule holds. Provider-side limits do not establish purpose binding. D-2348's original implementation scope was homeowner codes; SEC-055's current text is broader. The intentional one-factor Confirm policy is not being challenged.

**Vector:** using the existing fake Verify adapter, set up one member and two distinct eligible picks with live links. Send a code for only the first pick; test the second pick's code-check route before any send for it. The fake accepts the still-valid proof only for the synthetic destination, reflecting the adapter contract. Expected: no Verify check, no new session, no Confirm/charge/release on the second pick. Predicted: a check reaches Verify and may proceed. Separate tests for a shared-inbox session and the signed-out link, and for the correct pick, expiry, replay, five attempts and resend. Do not conflate a redirect to the confirmation page with an actual charge; test each boundary separately.

**Fix direction:** persist and validate purpose, person, pick/action instance, destination generation, expiry, try count and one-time consumption. Preserve distinct session lifetime and shared-inbox rules. Resolve provider proof binding jointly with P03 rather than introducing another destination-only challenge.

### P03 — High (provider-dependent) — overlapping homeowner challenges cannot distinguish the provider's proof

**Evidence:** `app/portals/src/code_challenge.rs:4–10,56–95,104–142`; `app/portals/src/homeowner_portal.rs:152–171,183–224`; `app/portals/src/data_download.rs:237–259,324–361`; `app/adapters/src/verify.rs:33–55,63–90`. SEC-055 and PRIV-031. This is a residual of the earlier T346/D-2348 purpose fix, not its original no-challenge defect.

The purpose/subject advisory lock permits separate live challenges for the same phone. Each send discards the provider verification SID, and every check asks the same configured service by `To` and `Code` alone. If the provider reuses a pending verification/code for that destination, as the challenge implementation itself describes for resends, two purpose-local rows do not distinguish which action the provider proof was for. Even if the provider replaces the pending code, the older local row can accept the later purpose's proof. A signed-in user with an open delete request and a concurrent sign-in or copy challenge is a useful regression case. No claim of access without the relevant session/phone or of actual Twilio behavior on this exact flow is made. A mock that simply accepts a universal constant is insufficient to establish the real provider behavior.

**Vector:** use a stateful fake that tracks one pending verification per destination and consumes approval; test both reuse-on-send and replacement-on-send modes. With a valid homeowner session, send copy and delete challenges within one window, then submit the proof associated with the other purpose against the delete request. Repeat in the opposite ordering and for sign-in. Expected: mismatched proof refuses before delete, no confirmed audit or purge. Predicted: destination-only check approves while the other local challenge is live. Verify exact provider semantics separately in an authorized sandbox before choosing remediation. Pin an isolated correct-purpose request and no-live-challenge refusal as controls; existing tests cover the latter.

**Fix direction:** use provider-supported purpose-isolated verification (for example, separately scoped services where appropriate) or an app-controlled proof that is genuinely scoped to the operation; otherwise serialize outstanding challenges per destination with an explicit invalidation policy. Simply storing a SID is insufficient if the provider reuses it across purposes. Keep the local atomic try/consumption controls and document the provider contract.

### P04 — Medium — owner authentication nests pool acquisition

**Evidence:** `app/portals/src/owner_auth.rs:538–562` acquires a connection and invokes `admit_owner_account(pool, ...)` on the invalid-passkey path while still using the first connection later; `app/server/src/owner_signin.rs:404–433` acquires a connection before `admit_owner_step_up(&owner.pool, ...)`; `app/portals/src/limits.rs:179–180,206–215`; `app/core/src/db.rs:110–115`; `app/core/src/settings.rs:596–600`. SEC-040/SEC-043; operational availability and fail-closed behavior.

A pool of one is an allowed configuration. Each nested acquisition waits for a connection that the same request holds. With a larger saturated pool, concurrent requests can also contend until acquire timeout. On step-up, an admission error follows the same branch as a limit refusal and signs the user out. The invalid-passkey path can fail before recording the auth failure. This is not a bypass and does not mean the default ten-connection deployment always stalls.

**Vector:** boot a test router with pool max=1 and a short acquisition timeout. Seed valid owner state. Exercise a bad passkey response and a valid owner TOTP step-up separately. Expected: bounded normal refusal/success, with correct audit/security events and no erroneous sign-out; predicted: nested acquire times out, producing an error or sign-out. Repeat with pool max=2 and barriers holding one connection per concurrent request. Compare a healthy larger pool; no sleep-only race assertions.

**Fix direction:** perform counter admission before acquiring the connection used for the remainder of the request, or release it before another pool acquisition and revalidate necessary state. Preserve the deliberate passkey account-limit exemption for valid assertions; do not put Argon2 before the passkey check.

### P05 — Medium — business step-up send screen treats another session's factor as fresh

**Evidence:** `app/portals/src/step_up_page.rs:194–236,247–280,290–309,419–438`; `app/portals/src/business_portal.rs:118–142`; D-5314, D-5665, D-5699 (`docs/decisions.md:2746,2897,2916`); SEC-038.

The step-up record key and `records()` query are member/bucket scoped. `decide()` returns `Fresh` when any right try in the current five-minute bucket exists, without considering which session obtained it. The actual guarded-change gate correctly requires the current session's freshness. Thus session B can be shown Fresh because session A passed the code, while B cannot use a sensitive action and is not offered a new code until the bucket changes. Conversely a successful step-up in B overwrites the member's session-specific freshness marker. This is an availability/UX inconsistency, not authorization escalation. Scope of the one-fresh-session-at-a-time policy needs confirmation.

**Vector:** create two sessions for one synthetic business member. At a fixed time well inside a bucket, pass step-up in A. In B, verify that `require_step_up` denies; then request a code. Expected: B either receives its own valid challenge or gets an explicit session-specific waiting response; it must not claim its session is fresh. Predicted: `BusinessStepUpScreen::Fresh`, then continued denial. Test both A and B with independent cookies and a later bucket. Ensure B cannot change any guarded setting using A's freshness.

**Fix direction:** decide freshness using current session, separate successful session state from send throttling; choose an explicit session-bound challenge or a clear waiting state consistent with the one-current-session policy. Preserve existing member/business limits and avoid opening extra provider attempts.

### P06 — Low — business step-up form silently accepts duplicate fields

**Evidence:** `app/server/src/business_step_up.rs:187–217,232–276`; SEC-010 (`docs/spec/security.md:14`).

The custom Vec-pair parser rejects unknown keys but overwrites prior `csrf`, `return` and `code` values. Unlike serde's ordinary typed duplicate rejection, duplicate fields are accepted with last value winning. No CSRF or OTP bypass is established; this violates the explicit typed-input rule and creates request ambiguity.

**Vector:** submit each duplicate key separately to the send and check routes with a valid synthetic business session and otherwise correct CSRF. Include first-invalid/last-valid and reversed ordering. Expected: parse refusal and zero send/check/counter/session mutation; predicted: the final field wins and the route may run. Positive control is a normal form; unknown field remains refused.

**Fix direction:** use `#[serde(deny_unknown_fields)]` with defaulted optional fields where required or explicitly reject duplicate names before assignment. Keep the existing same-site return-path validation and CSRF controls.

## 3. Three-pass record

| Pass | Scope actually examined | Result |
|---|---|---|
| 1 — authorization/data-flow | Session creation and extraction; owner password, TOTP, passkey, session refresh and logout; business sign-in/device code; Confirm code send/check and link consumption; homeowner sign-in/data actions; photo upload/answer | Traced the relevant boundaries to SQL or adapter calls; found P01–P04. |
| 2 — specifications/decisions and existing reports | SEC-004/005/008/009/010/019/027/038/040/043/055, INT-044, PRIV-031; D-2348, D-5082/D-5084, D-5314/D-5665/D-5699; CR-VAULT, CR-AGE2, CR-TEXT-RULES, CR-MONEY, CR-COMMS and COMMS rulings; latest included handoff | Confirmed P01 is not the fixed cross-job issue; P03 is a residual rather than the original T346 defect; identified P05 and P06; removed duplicate findings. |
| 3 — adversarial regression design and negative controls | Stale forms/two pending photos; mismatched code purpose/pick and local vs provider proof; pool of one and saturation; two sessions in a bucket; repeated form keys | Each candidate has a falsifiable test, scope limitation and fix direction. Static review only, no vectors executed. |

### Existing decisions and exclusions — do not duplicate work

- The included `docs/handoff/drafts/CR-COMMS/RULINGS.md` and `docs/handoff/2026-12-01-0300.md:33–44` assign C05/C07 to T930, C06 to T931, C02/C03/C04 to T932 and C08 to T933. Do not re-open the removed-business sign-in issue as P07. C01 was ruled not a defect. The prior C04 race is accepted at the owner-defined boundary.
- T927 and T929 own the quote-edit/pick fee and fingerprint problems respectively; T797 owns M03. This report does not reassign those.
- CR-VAULT V01–V11 and the prior age/texting reviews are not re-reported here. P01 is not V09: it concerns approval of an image the homeowner did not actually review, not bearer-link lifetime.
- `docs/spec/privacy.md:35` explicitly says signing into the portal counts for a copy request; `/h`'s authenticated download without a second code is not independently a defect.
- `docs/decisions.md:2238` (D-3962) explicitly serves the owner step-up UI with TOTP, although SEC-043 names passkey or TOTP. Do not report passkey-only step-up as a newly confirmed bypass; verify owner enrollment/operational policy if passkey-only recovery is required.
- Text-started Confirm's 30-minute session and one-factor Confirm are recorded product/security decisions (SEC-004); P02 does not propose silently eliminating them.

## 4. Additional unresolved tests (not counted)

- `app/server/src/homeowner_portal.rs:1283–1298` checks card state before storing an upload; `:1225–1242` stores and issues the preview separately. D-5082 requires no upload changes after first card show. A deterministic barrier across card show and upload storage should verify the boundary; distinguish storage of an orphan/unconfirmed image from inclusion on the card. Do not count this as a disclosure without tracing the card snapshot.
- `app/portals/src/code_challenge.rs:130–142` checks unused state only at final consumption, not generation/expiry; caller passes the earlier request timestamp after the provider await. Test a slow approval crossing expiry/new generation and decide the intended linearization point before filing a separate defect.
- Full owner-route power matrix, browser cache/header behavior, action-link replay and cross-tenant ID substitution across every route remain to be executed. No inference of blanket security from the controls listed above.

## 5. Recommended order and verification

1. P01: pin photo-specific approval and stale-form behavior before modifying code; include the existing cross-job and card-shown pins.
2. P02/P03: use one coordinated auth/Verify design review; establish provider contract, challenge generation and the exact transaction boundary for session, Confirm and delete. Do not just duplicate the existing homeowner challenge enum for Confirm and assume this fixes provider scope.
3. P04: correct pool nesting without changing the passkey rate-limit policy. P05: reconcile session freshness and UX. P06: repair parser and test duplicate refusal.
4. Run existing targets where present: server `photo_upload_route`, `homeowner_portal_route`, `action_links_route`, `business_step_up_code_route`, `business_step_up_route`, `owner_auth_limits`, `owner_signin_route`, `owner_portal_route`; security `code_purpose`, `pick_code`, `owner_auth`, `cookies_csrf`, `session_proof_compile_fail`; portal unit tests for `code_challenge`, `data_download`, `business_auth`, `step_up_page` and `confirm_pay`; the existing door matrix and served portal Playwright suites. Include standard workspace checks and the new vectors on the same merged revision. These are recommended targets, not executed results.

**Gate recommendation:** block security sign-off for the affected controls until P01/P02 have passing vectors and P03's provider assumption is resolved. Record the eventual ruling and actual test evidence for each candidate, including any that are dismissed. No changes or task assignments were made by this review.
