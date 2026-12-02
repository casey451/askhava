# PLAN-WEBCHAT — four decisions for Fable/overseer

Proposals, not already approved. Do not claim tasks conditional on a question until a ruling is recorded and reflected in the locked plan. All evidence is from the supplied package.

## Q1 — W04: is the chat bearer portable?
Evidence: CR-WEBCHAT W04, `app/site/src/chat.rs:215–237,324–341`, `app/server/src/chat_codes.rs:268–308`, `app/portals/src/session.rs:320–345`; W04 has one red and three controls. SEC-042 CSRF is not ownership. The site-seam tests inject trusted guard extensions; real cookie proof is still required.

- A (recommended): nonportable, bind to stable trusted cookie-derived proof on first admitted message, no raw bearer/CSRF stored, same-browser tabs allowed, explicit reauthentication/new session on browser change. Proposed expiry: 1 hour unverified inactivity, 24 hours verified inactivity, revoke on close/purge without erasing age bars or retention-required records. Keep a live identifier stable for the existing controls; fresh identifier on restart/re-authentication. Verify actual cookie rotation semantics before claiming. Do not use submitted form token as proof.
- B: portable bearer with explicit product-approved risk, short expiry, secure transfer/one-time reauthentication; requires a different contract and explicit review, not silently changing the red assertion. A naked bearer alone for opt-out is not recommended.

## Q2 — W05: pre-verification allowances
Evidence: SEC-014 governs verified new requests; `app/intake/src/limits.rs:31–38`; `webchat_w05_admission.rs` ALLOW=10; T950 B02 separately governs code sends (10/IP/hour and 5/number/Arizona day). Two W05 reds, two controls.

- A (recommended): 10 new sessions per trusted IP per clock hour; 10 unverified message turns per session lifetime, separate from send/check and verified-request quotas; no GET debit; durable atomic last-permit admission before scrub or session creation, missing IP fail closed in production. Refusal is an accessible response, no provider or work. Retain cheap mandatory safety/STOP/age behavior without an expensive-work bypass. Verified STOP remains available. Cleanup/expiry per Q1.
- B: configurable alternative with shared-IP usability review; record exact thresholds/windows and new tests before implementation. Do not lower the test's expected protection merely to pass; changing ALLOW requires a separate approved spec decision. Monitor fake quota tests and later bounded operational counts, not raw IP or message logs.

## Q3 — W07: campaign allowlist source and legacy attribution
Evidence: INT-047 and BIZ-053 (`docs/spec/intake.md:51`, `docs/spec/businesses.md:57`); syntax-only `app/intake/src/web_chat.rs:214–245`; `app/intake/src/scorecard_inputs.rs:69–83`; W07 has two reds and two controls. No configured registry/owner provisioning seam was identified in the package. The existing TD-INT-09 test assumes `flyer-7` is registered.

- A (recommended): one owner-controlled durable registry of generated opaque non-personal codes, strict exact lookup of active codes, unknown/reserved/contact-shaped -> web; only authorized registration, no arbitrary raw identifiers. T977 builds the web lookup and restricted registry seam and tests the configured positive. Fixture inserts existing `flyer-7` only in disposable DB to keep the original assertion. The BIZ-053 owner portal and business sign-up side must use the same source if required by the ruling; if not landed, scope a specific additional owner-route and signup task before Gate C. Inspect historical session/conversation/sign-up source rows and approve a bounded repair of unknown legacy values to web (no raw values in logs; preserve genuine text and registered codes); no unsupported claim that historical data has been cleaned.
- B: privileged deployment-managed exact allowlist temporarily, no arbitrary strings; record explicit deviation from owner portal and named restoration task before Gate C. A syntax regex alone is insufficient. Never seed fixture values in production.

Decision needed on actual provisioning and legacy remediation; if A needs extra owner route/business files, authorize a separate task with exact ownership before T979. No silent broadening of T977.

## Q4 — stage 5 vs stage 6 / Gate C
Evidence: 19 confirmed red assertions on main `3cb8aef` (`run-results-on-main.txt`), W01/W02 high, remaining medium. D-6304 put earlier confirmed defects in stage 6 due to schedule. T950 already owns B02 and T943 owns live ROC, both stage 6, with later broad war-game/cleanup owners. T299 also revisits chat.

- A (recommended candidate): fix W01–W08 in stage 5, after all prior stage-5 owners, before stage-6 overlapping owners; all remain Gate C blockers, T979 final served proof after T299/T943/T950. Account checkpoint dependency added if not already passed. No expansion of T950/T943 implementation budgets; their acceptance preserves earlier fixes. Stage-5 fixes prioritized W01–03, then W04–06, W07, W08.
- B: if stage-5 schedule cannot accommodate, explicitly move entire affected fix chain to stage 6, recalculate dependency order and migration serial numbers, before T299/T943/T950 or split out ordered successor tasks with exact ownership and proof. Do not simply change stage labels or insert an impossible stage-5 -> stage-6 dependency. No Gate C release before closure, and no real test site user exposure to vulnerable paths.

Recommendation is conditional on actual runner/claim state (not supplied). Opus review of final rulings, ownership, migration ordering and privacy/consent/money invariants before commit.
