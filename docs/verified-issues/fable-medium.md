# Medium referrals reviewed with Claude Fable

[Backlog](README.md) · [Remaining evidence](remaining.md) · [Original questions](claude-fable-questions.md)

The supplied Laftly Fable decisions - Medium.md contained 123 distinct answers at 96a52a5. All matched the question index. Reviewed at [main](https://github.com/casey451/askhava/tree/52ce8a3616910f585a05da16897ea08bf3b5bb99) on 2026-12-20T03:26:11Z. The intervening changes concern runner tooling, planning, documentation and tests. No application code or migration changed. Static evidence only. No tests were run or live systems inspected.

## Outcomes

71 referrals resolved. Of 51 proposed defects, 9 are confirmed within the scopes below, 4 conflict with documented decisions or describe prospective changes, and 38 still need evidence. Of 58 proposed dismissals, 53 stand and 5 remain open. Both duplicates point to unresolved primary findings. All 3 prior fixes and 9 open decisions were retained.

For security-sensitive reports the review used recorded design decisions and defensive evidence. Unverified claims stay open for qualified review. A dismissal concerns the stated requirement only. Each earlier report is preserved beneath its new assessment.

## Confirmed scope

- [L-1403](low/L-1403.md) — Signup uses different category switches for display and submission
- [L-1643](low/L-1643.md) — Retention check can use time from before a lock wait
- [L-1967](low/L-1967.md) — Unknown category or job keys escape unclear-row validation
- [L-1996](medium/L-1996.md) — Permit screen depends on candidate classification for water heater replacement
- [L-1999](low/L-1999.md) — Equivalent spellings yield inconsistent licensing exclusions
- [L-2547](low/L-2547.md) — Interrupted local photo writes fall outside orphan cleanup
- [L-2706](low/L-2706.md) — Overlapping backup requests can leave multiple pending rows
- [L-2922](medium/L-2922.md) — Departure can miss a business’s first quote
- [L-0233](low/L-0233.md) — Confirm prompts for an unusable code after attempts are spent

## Decisions in queue order

| Finding | Fable | Current | Severity | Reason or missing evidence |
| --- | --- | --- | --- | --- |
| [L-0103](medium/L-0103.md) | VALID | UNSURE | medium | SEC-014 and D-2206 require admission. Confirm that a failed lookup prevents delivery before relying on per-phone accounting. |
| [L-0796](medium/L-0796.md) | NOT_A_BUG | NOT_A_BUG | low | server/NOTES.md:159 and D-1475/1477 assign contact derivation to the server from the settled job before minting. |
| [L-0872](low/L-0872.md) | NOT_A_BUG | UNSURE | low | PRIV-026 restricts failed mail to opt-out. Fable reports no active caller. Verify that no supported email integration persists or reuses name memory. |
| [L-0896](low/L-0896.md) | VALID | UNSURE | low | AI-002/020 and privacy/NOTES.md:45 require full contact removal. Obtain accepted corpus coverage and a sanitized result for mixed spelling. |
| [L-0919](low/L-0919.md) | NOT_A_BUG | UNSURE | low | privacy/NOTES.md:37,72,174 defines field grants. Confirm coverage of every approved reader before closing on upstream checks. |
| [L-1184](medium/L-1184.md) | NOT_A_BUG | NOT_A_BUG | info | D-091/092 and SEC-027 require member scoping and module isolation without prescribing database row policies. |
| [L-1232](medium/L-1232.md) | NOT_A_BUG | NOT_A_BUG | info | payments/NOTES.md:361–367 restricts reads to the dispute API. Architecture §181 does not mandate row policies. |
| [L-1320](medium/L-1320.md) | NOT_A_BUG | NOT_A_BUG | low | D-1717 explicitly preserves consent history after unlinking. D-2707 requires fresh consent on number change. |
| [L-1403](low/L-1403.md) | VALID | VALID | low | LIC-002/003 and D-3101 require stored switches. app/server/src/business_signup.rs:638–641 displays stored categories but :1495 and app/portals/src/business_signup.rs:723 use file-based checks in app/businesses/src/signup.rs:193,232. |
| [L-1425](low/L-1425.md) | UNSURE | UNSURE | low | PICK-049 binds the tick to browser and quote. Decide expiry, consumption and withdrawal of unused ticks independently. |
| [L-1772](medium/L-1772.md) | NOT_A_BUG | NOT_A_BUG | low | order_dispatch.rs:1267–1295,3312–3351 derives jobs from the conversation before order.rs:685. D-2330 requires no second check. |
| [L-1773](medium/L-1773.md) | NOT_A_BUG | NOT_A_BUG | low | server/NOTES.md:128,357 and intake/NOTES.md:411,515 document context-aware processing before the second scrub. |
| [L-1939](medium/L-1939.md) | NOT_A_BUG | NOT_A_BUG | low | D-6342 and site/NOTES.md:95 put lifetime checks on admission to both POSTs. Challenge expiry is a separate clock. |
| [L-2108](low/L-2108.md) | NOT_A_BUG | UNSURE | low | D-5562 and messaging/NOTES.md:286–288 define update template pairing. Confirm all approved producers follow it before closing. |
| [L-2175](low/L-2175.md) | UNSURE | UNSURE | low | CON-033 and D-1806 require launch approval. Obtain the redacted channel and number type plus responsibility for checking refusal and approval. |
| [L-2259](medium/L-2259.md) | NOT_A_BUG | NOT_A_BUG | info | messaging/NOTES.md:12,16,18,63,82 and D-1378 require removal at terminal writes. No contrary terminal writer identified. |
| [L-2612](medium/L-2612.md) | NOT_A_BUG | NOT_A_BUG | info | ai/src/switch.rs:109 sorts equal effective dates by recording time. ai_zero_retention.rs:172–196 covers same-day replacement. |
| [L-2846](medium/L-2846.md) | NOT_A_BUG | NOT_A_BUG | low | D-3081 binds approval to the displayed timestamp and line. D-2707 assigns versions to consent. No timestamp collision established. |
| [L-2867](low/L-2867.md) | NOT_A_BUG | UNSURE | low | D-3564/3567 establish main-phone authority at reply. Clarify whether a concurrent replacement revokes in-flight decisions. |
| [L-2913](medium/L-2913.md) | NOT_A_BUG | NOT_A_BUG | low | picks/NOTES.md:48 and D-5664 identify no production auto-confirm caller. Revisit withdrawal timing when that integration ships. |
| [L-2917](low/L-2917.md) | VALID | UNSURE | low | PICK-048 permits withdrawal until pick. quotes/NOTES.md:181–183 leaves concurrent replacement order unspecified and Fable found no served route. |
| [L-0882](medium/L-0882.md) | NOT_A_BUG | NOT_A_BUG | low | AI-002 and D-146/800 explicitly preserve words when the first word after the trigger is common. Corpus expansion is separate. |
| [L-1618](medium/L-1618.md) | NOT_A_BUG | NOT_A_BUG | low | D-1274 and intake/NOTES.md:107,112,136 define request-specific approval by answer, job and digest. No contrary approved path identified. |
| [L-0032](medium/L-0032.md) | UNSURE | UNSURE | medium | SEC-032 and D-690 allow stand-ins. Decide permitted endpoints for real test accounts outside live. Fable refutes the setting-name claim. |
| [L-0800](medium/L-0800.md) | NOT_A_BUG | NOT_A_BUG | low | D-1739 and picks/NOTES.md:335,348 assign the checks to released_view. Direct portal reads are outside the approved design. |
| [L-0201](medium/L-0201.md) | VALID | UNSURE | medium | D-1725 requires a uniform page. D-3038/3218 cover admission failures. Obtain reviewed parity evidence for post-admission mail failure. |
| [L-0206](medium/L-0206.md) | NOT_A_BUG | NOT_A_BUG | low | decisions-current.md:708 sets a per-link budget. D-2348 separates business links and homeowner challenges. No per-provider-code rule established. |
| [L-0238](low/L-0238.md) | VALID | UNSURE | low | D-6435 documents local binding. Require the T939 completion record for provider identity. The plan cannot establish live provider behavior. |
| [L-0253](low/L-0253.md) | VALID | UNSURE | low | SEC-038 and D-4710 require fresh verification for changes. Clarify precedence and approved persistence outcome for overlapping first saves. |
| [L-0267](low/L-0267.md) | VALID | UNSURE | low | D-2348 limits resends. D-3295 defers answered-request refusal to confirmation. Clarify eligibility for resend after fulfillment. |
| [L-0314](medium/L-0314.md) | NOT_A_BUG | NOT_A_BUG | low | D-850/1303 distinguish delivery copies from token records. D-4327 recognizes queued email bodies with live links. Late delivery remains separate. |
| [L-0387](medium/L-0387.md) | VALID | UNSURE | medium | D-3040 permits retry. SEC-014 requires limits. Establish the applicable failed-send budget and documented accounting coverage. |
| [L-0393](medium/L-0393.md) | VALID | UNSURE | medium | D-1917 records an open design item. SEC-005/007 prescribe no storage layer. Obtain the accepted control and redacted attestation. |
| [L-0439](low/L-0439.md) | VALID | UNSURE | low | SEC-043 and portals/NOTES.md:271 define revocation. The unserved operation has no documented precedence over concurrent logout. |
| [L-0474](medium/L-0474.md) | VALID | NOT_A_BUG | low | D-4481 at docs/decisions.md:2448 expressly audits the press once per pick regardless of outcome, including Blocked and Failed. Outcome history would change that policy. |
| [L-0486](medium/L-0486.md) | VALID | UNSURE | medium | D-2208 and SEC-040 require explicit measured configuration. Obtain T135 deployment evidence and startup validation results separately. |
| [L-0566](medium/L-0566.md) | NOT_A_BUG | NOT_A_BUG | info | D-5913 limits consent to own lines. D-4039 specifies member and phone locks with version checks for mutable facts. |
| [L-0652](low/L-0652.md) | VALID | UNSURE | low | D-1422 requires immediate claims. free_wins.rs:80–110,353–367 reads visible rows. Establish whether enclosing Confirm and registration transactions serialize before concluding two waivers can commit. |
| [L-0792](medium/L-0792.md) | NOT_A_BUG | NOT_A_BUG | low | intake/NOTES.md:416,521 assigns request creation to the two callers before CarrierSafety. No separate lookup requirement. |
| [L-0821](low/L-0821.md) | VALID | UNSURE | low | D-5956(4) records a binding concern. D-7422 addresses rotation only. Obtain the vault owner's closure record and approved binding policy. |
| [L-0834](medium/L-0834.md) | NOT_A_BUG | NOT_A_BUG | low | D-5843/6563 and intake/NOTES.md:349,426 provide retry or final discard and provider cleanup. No contrary production path established. |
| [L-0976](low/L-0976.md) | VALID | UNSURE | low | D-4841 restricts continuation destinations. Obtain confirmation that final normalized destinations comply with adapters/NOTES.md:89–90. |
| [L-0987](low/L-0987.md) | UNSURE | UNSURE | low | ops/NOTES.md defines acknowledgement and resolution. Establish alert retention and deletion authority before changing the approved grant. |
| [L-0990](medium/L-0990.md) | NOT_A_BUG | NOT_A_BUG | low | server/NOTES.md:10 assigns startup catalog loading to the app role. The loader must upsert and prune under that role. |
| [L-1051](medium/L-1051.md) | NOT_A_BUG | NOT_A_BUG | low | businesses/NOTES.md:81,218–220 distinguishes mutable membership from immutable audit history. No approved writer moves a member between businesses. |
| [L-1080](medium/L-1080.md) | NOT_A_BUG | NOT_A_BUG | low | payments/NOTES.md:256–257,287 assigns same-business authorization to save_card. No separate composite key mandate. |
| [L-1102](medium/L-1102.md) | NOT_A_BUG | NOT_A_BUG | low | D-1544 and payments/NOTES.md:138–141,422 expressly allow refund reversals. Monotonic status would contradict provider reconciliation. |
| [L-1104](medium/L-1104.md) | NOT_A_BUG | NOT_A_BUG | low | D-4481/4534 and payments/NOTES.md:121–122 define one submission. No independent storage immutability mandate identified. |
| [L-1138](low/L-1138.md) | VALID | UNSURE | low | SEC-037 names revocation. privacy/NOTES.md:56 establishes expiry. Clarify independent pre-expiry revocation and obtain approved lifecycle evidence. |
| [L-1151](medium/L-1151.md) | NOT_A_BUG | NOT_A_BUG | low | portals/NOTES.md:79,142 documents owner realm checks. SEC-046 does not mandate a realm-specific foreign key. |
| [L-1164](medium/L-1164.md) | NOT_A_BUG | NOT_A_BUG | low | businesses/NOTES.md:83,376 preserves historical attribution at request time. SEC-024 does not require continuing membership. |
| [L-1176](medium/L-1176.md) | NOT_A_BUG | NOT_A_BUG | low | D-2094 at docs/decisions.md:1437 explicitly accepts daily count reset on identifier rotation. |
| [L-1190](medium/L-1190.md) | NOT_A_BUG | NOT_A_BUG | low | quotes/NOTES.md:44,96,181 requires a new record on renewal. No supported reactivation established. |
| [L-1219](medium/L-1219.md) | NOT_A_BUG | NOT_A_BUG | low | portals/NOTES.md:117,239–241 counts pending tries and defines one outcome transition. No separate database guard required. |
| [L-1220](medium/L-1220.md) | NOT_A_BUG | NOT_A_BUG | low | portals/NOTES.md:116,240 permits new, failed or stale pending records. No approved retake of a sent record. |
| [L-1240](medium/L-1240.md) | NOT_A_BUG | NOT_A_BUG | low | SEC-055 and portals/NOTES.md:152–154,221,306 define guarded use. Column permissions alone do not establish a supported reset. |
| [L-1246](medium/L-1246.md) | NOT_A_BUG | NOT_A_BUG | low | messaging/NOTES.md:63,82,201–202 specifies body clearing at terminal writes. No separate constraint mandate. |
| [L-1287](low/L-1287.md) | VALID | UNSURE | low | CON-022 and messaging/NOTES.md:242,253,309 require contact-specific purge. Obtain reviewed digest association coverage across all callers. |
| [L-1290](low/L-1290.md) | VALID | UNSURE | low | OPS-036 and ops/NOTES.md:67,80 permit status changes. Establish whether grants must be restricted to transition fields. |
| [L-1353](medium/L-1353.md) | VALID | UNSURE | medium | privacy/NOTES.md:170–172,200–201 requires same-user ownership. Obtain documented assurance of contact binding across resealing. |
| [L-1363](medium/L-1363.md) | VALID | UNSURE | medium | SEC-040 excludes X-Forwarded-For. Confirm approved configuration and startup enforcement against OPS-050. |
| [L-1364](medium/L-1364.md) | DUPLICATE | DUPLICATE | medium | L-1365 addresses the same generic header selection and proxy trust decision under SEC-040/053. |
| [L-1365](medium/L-1365.md) | VALID | UNSURE | medium | SEC-040/053 require approved proxy hostname and ranges. Obtain documented configuration validation and redacted deployment evidence. |
| [L-1370](low/L-1370.md) | UNSURE | UNSURE | low | portals/NOTES.md:351,358 specifies IPv6 aggregation for selected flows. Clarify units for remaining limits. |
| [L-1386](low/L-1386.md) | VALID | UNSURE | low | D-1846 requires holding missing checks. D-3806 establishes normal signup checks. Confirm reachability and disposition of legacy missing records. |
| [L-1392](low/L-1392.md) | VALID | UNSURE | low | decisions-current.md:221 retains D-3177. D-5301 addresses only part of the ownership concern. Obtain documented concurrency assurance. |
| [L-1400](low/L-1400.md) | VALID | UNSURE | low | D-6358 and businesses/NOTES.md:363 designate caller gates. Specify when eligibility must be rechecked before delivery. |
| [L-1401](medium/L-1401.md) | DUPLICATE | DUPLICATE | low | L-1400 addresses the same sign_in_lines eligibility timing. businesses/NOTES.md:361,363 separates sign-in from ordinary consent. |
| [L-1613](medium/L-1613.md) | ALREADY_FIXED | ALREADY_FIXED | low | D-7415 corrects the reported Spanish courtesy wording and intentionally retains de. Bare a remains a separate language-policy question. |
| [L-1638](medium/L-1638.md) | ALREADY_FIXED | ALREADY_FIXED | low | intake/NOTES.md:545 documents T906 rechecking under lock and refusing closed requests. Fable cites age_stop_races.rs:371,377,709,833,858. |
| [L-1643](low/L-1643.md) | VALID | VALID | low | D-3431 requires processing-time protection. D-3351 documents transaction-time now(). app/intake/src/conversation.rs:855–899 starts the transaction before the lock so eligibility can use stale time. No actual refill observed. |
| [L-1916](medium/L-1916.md) | NOT_A_BUG | NOT_A_BUG | low | D-1274 and intake/NOTES.md:186–187,286 define conversation previews. D-6038 scopes the separate lookup to job_texts. No inconsistent production pairing established. |
| [L-1917](medium/L-1917.md) | NOT_A_BUG | NOT_A_BUG | low | D-1274/1276 and intake/NOTES.md:187,287 require the last shown card for the conversation. Missing state returns Nothing. |
| [L-1935](medium/L-1935.md) | VALID | UNSURE | medium | SEC-055 defines subject-based attempts. D-7178 covers generation changes. Confirm cross-session subject identity and approved aggregate accounting. |
| [L-1967](low/L-1967.md) | VALID | VALID | low | app/licensing/src/class_map.rs:242–245 promises unknown-key errors. Lines 268–272,461–463 accept unchecked unclear keys then subtract exact matches. No shipped misgrant established. |
| [L-1968](medium/L-1968.md) | VALID | NOT_A_BUG | low | D-983 includes prospective names deliberately. license_map.yaml:202–208 restricts R-62 and tests/class_limits.rs:86–102 covers current grants. Future catalog drift alone does not violate LIC-045. |
| [L-1996](medium/L-1996.md) | VALID | VALID | medium | LIC-022 and D-2637 require independent text checks. handyman.rs:37–59,198–201,224–231 handles water-heater replacement through candidates. matching.rs:295–296,401–403,570 mitigates ordinary English intake. |
| [L-1999](low/L-1999.md) | VALID | VALID | low | D-7416 resolved dashes. D-2637 requires wording-independent exclusion. handyman.rs:311–319 lacks shared folding for equivalent spellings. No downstream incident established. |
| [L-2094](medium/L-2094.md) | NOT_A_BUG | NOT_A_BUG | low | messaging/NOTES.md:20,173,177,256 documents queued copies and clearing. SEC-037 gives no separate rendered-copy deadline. No active over-retention shown. |
| [L-2226](medium/L-2226.md) | NOT_A_BUG | NOT_A_BUG | low | D-5804 and messaging/NOTES.md:320 limit exports to current contact digests since creation. privacy/NOTES.md:31–34 documents uniqueness. No incorrect export established. |
| [L-2237](medium/L-2237.md) | NOT_A_BUG | NOT_A_BUG | low | D-2162 and D-5821 require retaining the dedupe key, alerting and manual recovery after ten failures. |
| [L-2373](low/L-2373.md) | VALID | UNSURE | low | D-3567 uses the newest digest. Establish whether the rollout permits different active versions to process replies concurrently. |
| [L-2398](medium/L-2398.md) | VALID | UNSURE | medium | D-1685 and calls/NOTES.md:17,36 document pre-prompt refusal and capped records. Confirm the concurrent comparison guarantee under CALL-025. |
| [L-2400](medium/L-2400.md) | NOT_A_BUG | NOT_A_BUG | low | D-2201 and D-6364 require ownership and a bound open line. No repeated ownership validation under the replay lock is specified. |
| [L-2514](medium/L-2514.md) | NOT_A_BUG | NOT_A_BUG | low | SEC-041 and D-724 concern supplied URLs. D-727 governs vendor clients without the alleged response ceiling. No supported failure established. |
| [L-2515](medium/L-2515.md) | NOT_A_BUG | NOT_A_BUG | low | D-688 requires HTTPS in live and permits HTTP stand-ins elsewhere. Constructor support alone is consistent with SEC-032. |
| [L-2520](low/L-2520.md) | VALID | UNSURE | low | D-724 and D-727 specify exclusions. Obtain the approved current address registry and a compliance record for those exclusions. |
| [L-2521](medium/L-2521.md) | NOT_A_BUG | NOT_A_BUG | low | SEC-041 and D-724/727 do not extend a transition-prefix policy to all retired IPv4 assignments. |
| [L-2535](medium/L-2535.md) | NOT_A_BUG | NOT_A_BUG | low | adapters/NOTES.md:61–62 defines configured feeds. No applicable SEC-041 ceiling or failed supported import established. |
| [L-2537](low/L-2537.md) | VALID | UNSURE | low | D-3750 requires separating stand-in mail from live delivery. Obtain approved endpoint override policy and sanitized deployment assurance. |
| [L-2540](medium/L-2540.md) | NOT_A_BUG | NOT_A_BUG | low | D-2200 explicitly declined additional request limits given the body ceiling and timeout. No independent field-count requirement or measured failure. |
| [L-2541](low/L-2541.md) | VALID | UNSURE | low | SEC-002 and SEC-039 govern configuration and verification. No wired consumer established. Confirm approved validation before enabling the integration. |
| [L-2547](low/L-2547.md) | VALID | VALID | low | app/adapters/src/storage.rs:139–146 cleans up during creation but :309–330 and tests/storage.rs:245–259 exclude temporary files from listing. app/privacy/src/purge.rs:281–287 depends on that list, leaving interrupted local writes outside cleanup. |
| [L-2588](medium/L-2588.md) | NOT_A_BUG | NOT_A_BUG | low | ai/NOTES.md:9,25–26 places NFKC before screening. Both cited compatibility signs normalize before the check. |
| [L-2640](low/L-2640.md) | VALID | UNSURE | low | D-689 and PRIV-017 require scrubbing. Obtain sanitized confirmation of the frame types reported and equivalent handling for each. |
| [L-2647](medium/L-2647.md) | ALREADY_FIXED | ALREADY_FIXED | low | core/NOTES.md:131 documents the replacement host parser and tests::url_host comparison with reqwest::Url. Fable cites 452e24de7e. |
| [L-2653](medium/L-2653.md) | NOT_A_BUG | NOT_A_BUG | low | D-688/690 distinguish required live and test lists from rejection of listed live identifiers in development. No mandatory development live list. |
| [L-2716](low/L-2716.md) | UNSURE | UNSURE | low | D-2730 governs edits and pause lifting. Determine whether initial signup uses display or submission revision in business_signup.rs:1905,2001. |
| [L-2757](medium/L-2757.md) | NOT_A_BUG | NOT_A_BUG | low | D-4072 and businesses/NOTES.md:234–235 define one check per member. No supported transfer or inconsistent sample-send association established. |
| [L-1133](medium/L-1133.md) | NOT_A_BUG | NOT_A_BUG | low | docs/architecture.md:181 prohibits cross-schema foreign keys. portals/NOTES.md:112,432–433 requires current membership and binds Confirm sessions to verified recipients. |
| [L-1289](low/L-1289.md) | UNSURE | UNSURE | low | CON-022 and D-4168/4387 permit web revocation but specify only a last-message clock. Decide the retention origin without any message. |
| [L-1510](medium/L-1510.md) | NOT_A_BUG | NOT_A_BUG | low | D-735 accepts a nightly false alarm after late commit. ops/NOTES.md:38–39 documents the wait and alert. No total duration limit inferred. |
| [L-1557](medium/L-1557.md) | NOT_A_BUG | NOT_A_BUG | low | privacy/NOTES.md:73,191 and docs/runbook.md:209–223 specify one ordered list per variable. Repeated settings are outside supported rotation. |
| [L-2189](medium/L-2189.md) | VALID | UNSURE | medium | messaging/NOTES.md:16 defines per-digest uniqueness. D-753(4) leaves cross-version directory reconciliation open. Obtain evidence of whether conflicting active matches can occur. |
| [L-0157](low/L-0157.md) | VALID | UNSURE | low | SEC-043 and D-3962 require logout. Establish a supported state where initialization fails while existing sessions remain usable. |
| [L-0144](medium/L-0144.md) | NOT_A_BUG | NOT_A_BUG | low | request_timeout.rs:5–8 and inbound_text.rs:348–367 intentionally cancel transactions. D-2763 and account-checklist.md:35–42 require configured redelivery. Deployment remains unverified. |
| [L-0233](low/L-0233.md) | VALID | VALID | low | SEC-055 and D-6435 preserve spent tries. app/portals/src/confirm_pay.rs:506,542–555,668–686 prompts for a code after delivery even when no tries remain. Only the misleading prompt is confirmed. |
| [L-0369](medium/L-0369.md) | VALID | UNSURE | medium | portals/NOTES.md:82 and D-2207 require event admission. Obtain reviewed coverage for homeowner refusals before declaring an exception or defect. |
| [L-0549](medium/L-0549.md) | VALID | UNSURE | medium | fees.md:24 requires in-page approval. D-944 allows Stripe.js. Obtain the applicable provider frame policy and evidence of which integration is deployed. |
| [L-0550](medium/L-0550.md) | NOT_A_BUG | NOT_A_BUG | low | portals/NOTES.md:80–81 and D-945 distinguish event storage from alerts. D-2207 separates later delivery failure from committed records. |
| [L-0818](low/L-0818.md) | NOT_A_BUG | UNSURE | low | privacy/NOTES.md:170–171 governs identical or changed addresses. Decide whether an unreadable prior value requires refusal or replacement. D-7422 concerns rotation. |
| [L-0922](medium/L-0922.md) | VALID | NOT_A_BUG | low | privacy/NOTES.md:73 directs correction before retry. docs/runbook.md:211–223 requires retaining the prior version until complete. Stopping is intended. |
| [L-0972](low/L-0972.md) | VALID | UNSURE | low | D-596 exempts check calls and D-2348 requires local reservation. Obtain the provider contract for ambiguous outcomes before asserting a retry defect. |
| [L-1493](low/L-1493.md) | VALID | UNSURE | low | D-1918 requires one-time bootstrap and a single delivery. SEC-044 forbids repeated creation. Establish supported recovery after output failure before inferring permanent lockout. |
| [L-2711](medium/L-2711.md) | NOT_A_BUG | NOT_A_BUG | low | backup_address.rs:325–357 filters absent members and inactive backups. email_due.rs:174–200 rechecks delivery under D-6345. No atomic snapshot requirement. |
| [L-2780](medium/L-2780.md) | VALID | NOT_A_BUG | low | D-1850(2) at docs/decisions.md:1321 explicitly retains the try on Verify errors. businesses/NOTES.md:122 confirms reservation. |
| [L-0940](low/L-0940.md) | VALID | UNSURE | low | messaging/src/consent_purge.rs:89–131 checks eligibility before deletion. D-4168/4387 do not settle whether arrivals through commit must change that decision. |
| [L-1609](low/L-1609.md) | UNSURE | UNSURE | low | age_school.rs:93–99,263–286 recognizes marks. D-6285 addresses punctuation after school forms. Clarify which marks break lead-to-form adjacency. |
| [L-2706](low/L-2706.md) | VALID | VALID | low | backup_address.rs:68–80,162–189,245–255 permits concurrent pending inserts under compatible locks. Migration 0145:9,36–37 requires replacement but uniqueness covers only verified rows. |
| [L-2050](medium/L-2050.md) | VALID | UNSURE | medium | D-765 requires all applicable zones. PL-383 was summarized indirectly. Obtain current dated 458 Mountain exchange evidence independent of the 541 footprint. |
| [L-2041](low/L-2041.md) | UNSURE | UNSURE | low | QH-003 and D-765 do not settle whether unofficial Eastern observance counts for 334. Verify coverage and the applicable clock rule. |
| [L-2922](medium/L-2922.md) | VALID | VALID | medium | D-3048 requires full withdrawal. quotes/src/business_left.rs:30–54 enumerates jobs before locking. quotes/src/intake.rs:646–673 saves under the job lock. portals/src/business_left.rs:181–194 ends links later so a first quote can be missed. |
| [L-1578](medium/L-1578.md) | NOT_A_BUG | NOT_A_BUG | low | D-3232 accepts missed detection with an unacknowledged alert. voice_status.rs:76–85 returns the required 500. No repeat delivery required. |
