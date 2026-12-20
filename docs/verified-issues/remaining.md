# Outstanding evidence

[Log](log.csv) · [Low and informational review](fable-followup.md) · [Medium review](fable-medium.md)

321 unresolved findings. Each report preserves earlier evidence. Security-sensitive referrals require qualified defensive review.

## medium (15)

| Finding | Hermes category | Evidence and open question |
| --- | --- | --- |
| [L-0103](medium/L-0103.md) | security | SEC-014 and D-2206 require admission. Confirm that a failed lookup prevents delivery before relying on per-phone accounting. |
| [L-0032](medium/L-0032.md) | security | SEC-032 and D-690 allow stand-ins. Decide permitted endpoints for real test accounts outside live. Fable refutes the setting-name claim. |
| [L-0201](medium/L-0201.md) | security | D-1725 requires a uniform page. D-3038/3218 cover admission failures. Obtain reviewed parity evidence for post-admission mail failure. |
| [L-0387](medium/L-0387.md) | security | D-3040 permits retry. SEC-014 requires limits. Establish the applicable failed-send budget and documented accounting coverage. |
| [L-0393](medium/L-0393.md) | security | D-1917 records an open design item. SEC-005/007 prescribe no storage layer. Obtain the accepted control and redacted attestation. |
| [L-0486](medium/L-0486.md) | security | D-2208 and SEC-040 require explicit measured configuration. Obtain T135 deployment evidence and startup validation results separately. |
| [L-1353](medium/L-1353.md) | security | privacy/NOTES.md:170–172,200–201 requires same-user ownership. Obtain documented assurance of contact binding across resealing. |
| [L-1363](medium/L-1363.md) | security | SEC-040 excludes X-Forwarded-For. Confirm approved configuration and startup enforcement against OPS-050. |
| [L-1365](medium/L-1365.md) | security | SEC-040/053 require approved proxy hostname and ranges. Obtain documented configuration validation and redacted deployment evidence. |
| [L-1935](medium/L-1935.md) | security | SEC-055 defines subject-based attempts. D-7178 covers generation changes. Confirm cross-session subject identity and approved aggregate accounting. |
| [L-2398](medium/L-2398.md) | security | D-1685 and calls/NOTES.md:17,36 document pre-prompt refusal and capped records. Confirm the concurrent comparison guarantee under CALL-025. |
| [L-2189](medium/L-2189.md) | bug | messaging/NOTES.md:16 defines per-digest uniqueness. D-753(4) leaves cross-version directory reconciliation open. Obtain evidence of whether conflicting active matches can occur. |
| [L-0369](medium/L-0369.md) | reliability | portals/NOTES.md:82 and D-2207 require event admission. Obtain reviewed coverage for homeowner refusals before declaring an exception or defect. |
| [L-0549](medium/L-0549.md) | reliability | fees.md:24 requires in-page approval. D-944 allows Stripe.js. Obtain the applicable provider frame policy and evidence of which integration is deployed. |
| [L-2050](medium/L-2050.md) | bug | D-765 requires all applicable zones. PL-383 was summarized indirectly. Obtain current dated 458 Mountain exchange evidence independent of the 541 footprint. |

## low (289)

| Finding | Hermes category | Evidence and open question |
| --- | --- | --- |
| [L-0872](low/L-0872.md) | security | PRIV-026 restricts failed mail to opt-out. Fable reports no active caller. Verify that no supported email integration persists or reuses name memory. |
| [L-0896](low/L-0896.md) | security | AI-002/020 and privacy/NOTES.md:45 require full contact removal. Obtain accepted corpus coverage and a sanitized result for mixed spelling. |
| [L-0919](low/L-0919.md) | security | privacy/NOTES.md:37,72,174 defines field grants. Confirm coverage of every approved reader before closing on upstream checks. |
| [L-1425](low/L-1425.md) | security | PICK-049 binds the tick to browser and quote. Decide expiry, consumption and withdrawal of unused ticks independently. |
| [L-2108](low/L-2108.md) | security | D-5562 and messaging/NOTES.md:286–288 define update template pairing. Confirm all approved producers follow it before closing. |
| [L-2175](low/L-2175.md) | security | CON-033 and D-1806 require launch approval. Obtain the redacted channel and number type plus responsibility for checking refusal and approval. |
| [L-2867](low/L-2867.md) | security | D-3564/3567 establish main-phone authority at reply. Clarify whether a concurrent replacement revokes in-flight decisions. |
| [L-2917](low/L-2917.md) | security | PICK-048 permits withdrawal until pick. quotes/NOTES.md:181–183 leaves concurrent replacement order unspecified and Fable found no served route. |
| [L-0238](low/L-0238.md) | security | D-6435 documents local binding. Require the T939 completion record for provider identity. The plan cannot establish live provider behavior. |
| [L-0253](low/L-0253.md) | security | SEC-038 and D-4710 require fresh verification for changes. Clarify precedence and approved persistence outcome for overlapping first saves. |
| [L-0267](low/L-0267.md) | security | D-2348 limits resends. D-3295 defers answered-request refusal to confirmation. Clarify eligibility for resend after fulfillment. |
| [L-0439](low/L-0439.md) | security | SEC-043 and portals/NOTES.md:271 define revocation. The unserved operation has no documented precedence over concurrent logout. |
| [L-0652](low/L-0652.md) | security | D-1422 requires immediate claims. free_wins.rs:80–110,353–367 reads visible rows. Establish whether enclosing Confirm and registration transactions serialize before concluding two waivers can commit. |
| [L-0821](low/L-0821.md) | security | D-5956(4) records a binding concern. D-7422 addresses rotation only. Obtain the vault owner's closure record and approved binding policy. |
| [L-0976](low/L-0976.md) | security | D-4841 restricts continuation destinations. Obtain confirmation that final normalized destinations comply with adapters/NOTES.md:89–90. |
| [L-0987](low/L-0987.md) | security | ops/NOTES.md defines acknowledgement and resolution. Establish alert retention and deletion authority before changing the approved grant. |
| [L-1138](low/L-1138.md) | security | SEC-037 names revocation. privacy/NOTES.md:56 establishes expiry. Clarify independent pre-expiry revocation and obtain approved lifecycle evidence. |
| [L-1287](low/L-1287.md) | security | CON-022 and messaging/NOTES.md:242,253,309 require contact-specific purge. Obtain reviewed digest association coverage across all callers. |
| [L-1290](low/L-1290.md) | security | OPS-036 and ops/NOTES.md:67,80 permit status changes. Establish whether grants must be restricted to transition fields. |
| [L-1370](low/L-1370.md) | security | portals/NOTES.md:351,358 specifies IPv6 aggregation for selected flows. Clarify units for remaining limits. |
| [L-1386](low/L-1386.md) | security | D-1846 requires holding missing checks. D-3806 establishes normal signup checks. Confirm reachability and disposition of legacy missing records. |
| [L-1392](low/L-1392.md) | security | decisions-current.md:221 retains D-3177. D-5301 addresses only part of the ownership concern. Obtain documented concurrency assurance. |
| [L-1400](low/L-1400.md) | security | D-6358 and businesses/NOTES.md:363 designate caller gates. Specify when eligibility must be rechecked before delivery. |
| [L-2373](low/L-2373.md) | security | D-3567 uses the newest digest. Establish whether the rollout permits different active versions to process replies concurrently. |
| [L-2520](low/L-2520.md) | security | D-724 and D-727 specify exclusions. Obtain the approved current address registry and a compliance record for those exclusions. |
| [L-2537](low/L-2537.md) | security | D-3750 requires separating stand-in mail from live delivery. Obtain approved endpoint override policy and sanitized deployment assurance. |
| [L-2541](low/L-2541.md) | security | SEC-002 and SEC-039 govern configuration and verification. No wired consumer established. Confirm approved validation before enabling the integration. |
| [L-2640](low/L-2640.md) | security | D-689 and PRIV-017 require scrubbing. Obtain sanitized confirmation of the frame types reported and equivalent handling for each. |
| [L-2716](low/L-2716.md) | security | D-2730 governs edits and pause lifting. Determine whether initial signup uses display or submission revision in business_signup.rs:1905,2001. |
| [L-1289](low/L-1289.md) | bug | CON-022 and D-4168/4387 permit web revocation but specify only a last-message clock. Decide the retention origin without any message. |
| [L-0157](low/L-0157.md) | reliability | SEC-043 and D-3962 require logout. Establish a supported state where initialization fails while existing sessions remain usable. |
| [L-0818](low/L-0818.md) | reliability | privacy/NOTES.md:170–171 governs identical or changed addresses. Decide whether an unreadable prior value requires refusal or replacement. D-7422 concerns rotation. |
| [L-0972](low/L-0972.md) | reliability | D-596 exempts check calls and D-2348 requires local reservation. Obtain the provider contract for ambiguous outcomes before asserting a retry defect. |
| [L-1493](low/L-1493.md) | reliability | D-1918 requires one-time bootstrap and a single delivery. SEC-044 forbids repeated creation. Establish supported recovery after output failure before inferring permanent lockout. |
| [L-0940](low/L-0940.md) | bug | messaging/src/consent_purge.rs:89–131 checks eligibility before deletion. D-4168/4387 do not settle whether arrivals through commit must change that decision. |
| [L-1609](low/L-1609.md) | bug | age_school.rs:93–99,263–286 recognizes marks. D-6285 addresses punctuation after school forms. Clarify which marks break lead-to-form adjacency. |
| [L-2041](low/L-2041.md) | bug | QH-003 and D-765 do not settle whether unofficial Eastern observance counts for 334. Verify coverage and the applicable clock rule. |
| [L-0338](low/L-0338.md) | security | Decide whether an audit row for this operation must name the acting member as well as the business. See app/portals/src/emergency_switch_page.rs:243-257, app/businesses/src/emergency_switch.rs:105-121, BIZ-007, docs/spec/businesses.md:11. |
| [L-0968](low/L-0968.md) | security | D-4841 and adapters/NOTES.md:90 require account confinement. Obtain approved normalized destination coverage alongside L-0976. See app/adapters/NOTES.md:90, D-4842, docs/decisions.md:2569, app/adapters/src/base.rs:274-281. |
| [L-2133](low/L-2133.md) | security | Confirm production worker topology and maximum clock skew relative to the email claim lifetime. See app/messaging/src/email_due.rs:51, email_due.rs:202-219, app/messaging/src/models.rs:980-1003, app/messaging/NOTES.md:313. |
| [L-2670](low/L-2670.md) | security | D-7426 distinguishes number words from digit runs. Obtain BIZ-022 and PICK-007 corpus coverage for separators. |
| [L-2785](low/L-2785.md) | reliability | Establish whether a supported check can lack a destination and how it counts against the attempt budget. See app/businesses/src/signup_record.rs:105-128, app/server/NOTES.md:213-215, D-1849, docs/decisions.md:1320. |
| [L-0152](low/L-0152.md) | security | D-1686 requires provider attestation mapping. Obtain the provider’s accepted value contract. |
| [L-0335](low/L-0335.md) | security | businesses/NOTES.md:373 establishes switch serialization. Decide precedence against simultaneous role changes. See app/businesses/NOTES.md:77, D-2008, NOTES.md:373, app/portals/src/emergency_switch_page.rs:243-256. |
| [L-0702](low/L-0702.md) | security | D-1777 requires link attribution. Obtain refusal event coverage separately from L-0205 exhaustion. See SEC-048, docs/spec/security.md:52, app/portals/NOTES.md:118, app/portals/src/business_auth.rs:902-915. |
| [L-1393](low/L-1393.md) | security | BIZ-040 defines lifetime. Determine clock authority and acceptable skew. See D-1846, D-1847, D-1850, docs/decisions-current.md:205. |
| [L-2105](low/L-2105.md) | security | messaging/NOTES.md:92 defines display format. Confirm allowed display-name characters. See app/core/NOTES.md:53, app/core/src/brand.rs:180-197, app/messaging/NOTES.md:92, app/messaging/src/email.rs:50-59. |
| [L-0015](low/L-0015.md) | security | SEC-010 requires repeated-key refusal. Confirm the affected form’s decoder contract and its own wire-format coverage before merging any route-specific changes. |
| [L-0029](low/L-0029.md) | security | SEC-010 requires repeated-key refusal. Confirm the affected form’s decoder contract and its own wire-format coverage before merging any route-specific changes. |
| [L-0099](low/L-0099.md) | security | Obtain the approved inventory of business email producers with recipient and subject association requirements. See app/server/NOTES.md:279, D-6225, docs/decisions.md:3156, BIZ-037. |
| [L-0106](low/L-0106.md) | security | Clarify whether the send-time parity requirement extends to verification responses. See D-4013, docs/decisions.md:2526, app/server/NOTES.md:287, NOTES.md:314. |
| [L-0118](low/L-0118.md) | security | PRIV-031 specifies email links for listed numbers. Clarify resend eligibility and applicable suppression checks. |
| [L-0130](low/L-0130.md) | security | Obtain the governing timing requirement and approved response parity evidence. No measured difference established. See app/server/NOTES.md:302, docs/spec/security.md:23, SEC-019, app/server/src/homeowner_portal.rs:1101-1120. |
| [L-0158](low/L-0158.md) | security | Clarify the cache policy on early refusals and obtain reviewed coverage independent of ordinary responses. See app/server/NOTES.md:89, app/portals/NOTES.md:179, app/server/tests/owner_signin_route.rs:7, app/server/src/owner_signin.rs:154-157. |
| [L-0177](low/L-0177.md) | security | SEC-024 requires removal to end access. Obtain reviewed evidence of revocation timing for existing links and sessions. |
| [L-0204](low/L-0204.md) | security | SEC-024 requires removal to end access. Obtain reviewed evidence of revocation timing for existing links and sessions. See app/portals/NOTES.md:238, docs/spec/security.md:28, SEC-024, app/portals/src/business_auth.rs:773-799. |
| [L-0264](low/L-0264.md) | security | D-3266 and PRIV-031 require contact masking. Obtain approved download fixtures covering punctuation. |
| [L-0405](low/L-0405.md) | security | D-1919 specifies counter storage. Determine the required order of simultaneous updates. |
| [L-0734](low/L-0734.md) | security | adapters/NOTES.md:31 requires provider ID checks. Obtain separate assurance of refund association. See app/payments/NOTES.md:119-120, docs/decisions.md:1250, D-1753, app/payments/src/refund_stripe.rs:71-88. |
| [L-0893](low/L-0893.md) | security | AI-002/020 and privacy/NOTES.md:45–48 govern removal. Obtain reviewed corpus results for this specific shape. |
| [L-0895](low/L-0895.md) | security | AI-002/020 and privacy/NOTES.md:45–48 govern removal. Obtain reviewed corpus results for this specific shape. See app/privacy/NOTES.md:45, app/privacy/NOTES.md:46, D-2622, docs/decisions.md:1574. |
| [L-0897](low/L-0897.md) | security | AI-002/020 and privacy/NOTES.md:45–48 govern removal. Obtain reviewed corpus results for this specific shape. See app/privacy/NOTES.md:45, AI-020, docs/spec/ai.md:24, D-4765. |
| [L-1014](low/L-1014.md) | security | D-850 refers to table enforcement while messaging/NOTES.md:55 describes writer clearing. Reconcile the intended independent storage guarantee. No retained body established. See SEC-037, app/messaging/NOTES.md:16, D-3106, docs/decisions.md:1759. |
| [L-1857](low/L-1857.md) | security | intake/NOTES.md:370,542 documents session checks. Establish treatment of already-issued links on refusal. See app/intake/src/replies.rs:779-785, app/intake/src/handlers.rs:481-484, replies.rs:748-752, app/jobs/src/quote_token.rs:41-52. |
| [L-2582](low/L-2582.md) | security | ai/NOTES.md:55 and D-7426 specify number words and punctuation. Obtain approved tens vocabulary and screening results. See CARD-008, app/ai/NOTES.md:55, docs/spec/job-cards.md:12, D-988. |
| [L-2592](low/L-2592.md) | security | Clarify how CARD-008 combines number words and digits under D-1025. |
| [L-2709](low/L-2709.md) | security | businesses/NOTES.md:83 requires refusal auditing. Clarify D-1991 main-address refusals under D-1988. |
| [L-2739](low/L-2739.md) | security | businesses/NOTES.md:119,326 describes named mail. Determine applicable input and rendering rules. See app/messaging/src/api.rs:219-226, app/businesses/NOTES.md:119, app/businesses/src/complaints.rs:569-583, app/businesses/src/notice_emails.rs:785-803. |
| [L-2938](low/L-2938.md) | security | Decide whether system labels must remain visually distinct from homeowner-approved description text. See CARD-012, docs/spec/job-cards.md:16, CARD-019, FEE-045. |
| [L-0102](low/L-0102.md) | security | Obtain an approved per-request memory budget and representative workload for the supported form parser. See app/server/NOTES.md:302, app/server/src/homeowner_portal.rs:43-53, PRIV-025, docs/spec/privacy.md:29. |
| [L-0183](low/L-0183.md) | security | D-5298 requires acting-member authorization. Verify the documented association between the authorized member and the confirmed change. See SEC-024, docs/spec/security.md:28, D-5298, docs/decisions.md:2794. |
| [L-2174](low/L-2174.md) | security | D-1806 requires verification before launch. Obtain the authoritative approval record. See CON-033, docs/spec/consent.md:37, D-1806, app/messaging/NOTES.md:168. |
| [L-2193](low/L-2193.md) | security | messaging/NOTES.md:74,274 differentiates Blocked and Unknown. Determine precedence for late refusal. See CON-014, app/messaging/NOTES.md:74, app/messaging/src/models.rs:726-738, optout.rs:589-633. |
| [L-2638](low/L-2638.md) | security | PRIV-016 and D-689 require redaction. Obtain approved coverage for separator classes. |
| [L-0202](low/L-0202.md) | security | D-1725 and portals/NOTES.md:121 require response parity. Confirm handling of partial and failed delivery. |
| [L-0362](low/L-0362.md) | security | D-4293 specifies IPv6 grouping. Clarify normalization of mapped addresses for help requests. |
| [L-0428](low/L-0428.md) | security | SEC-007/044 and portals/NOTES.md:151 leave diagnostic handling open. Obtain approved redaction evidence. See owner_auth.rs:186-187, SEC-007, SEC-044, app/portals/NOTES.md:151. |
| [L-0434](low/L-0434.md) | security | Establish the response timing requirement and reviewed parity evidence. Generic refusal wording alone cannot resolve timing. See D-1921, docs/decisions.md:1353, app/portals/NOTES.md:141, SEC-040. |
| [L-0556](low/L-0556.md) | security | SEC-042 and portals/NOTES.md:72–73 require pre-session binding. Clarify empty values. |
| [L-0599](low/L-0599.md) | security | Obtain the approved mailto construction rule and supported-client behavior before inferring a recipient change. See app/site/NOTES.md:30, app/server/NOTES.md:83, app/portals/src/job_release.rs:118-128, app/portals/src/pick_flow.rs:1521-1532. |
| [L-0754](low/L-0754.md) | security | Obtain T135 completion and the provider-approved header record. See L-0486 for the related startup decision. See SEC-040, docs/spec/security.md:44, SEC-049, app/core/NOTES.md:47. |
| [L-0805](low/L-0805.md) | security | privacy/NOTES.md:151,195 limits BusinessText to phone. Mailbox refusal coverage unclear. |
| [L-0817](low/L-0817.md) | security | docs/decisions.md:3269,3429 distinguishes whole-message and explicit address capture. Shared character rules unclear. |
| [L-0852](low/L-0852.md) | security | privacy/NOTES.md:77,191 covers vault settings and rotation. Temporary key lifetime unspecified. |
| [L-0867](low/L-0867.md) | security | docs/decisions-current.md:463 specifies first-word readback. CALL-005 requires first name. Supported name order unclear. |
| [L-0877](low/L-0877.md) | security | PRIV-016, PRIV-026 and privacy/NOTES.md:10 govern inbound handling. Diagnostic forms unspecified. |
| [L-0891](low/L-0891.md) | security | AI-002 and privacy/NOTES.md:45,204 require domain removal. Shared core/NOTES.md:130 coverage unclear. |
| [L-0914](low/L-0914.md) | security | PRIV-024 and privacy/NOTES.md:34–35 address rotation. Transient buffer lifetime unspecified. |
| [L-0917](low/L-0917.md) | security | privacy/NOTES.md:33,36–37 specifies audited reads. D-753 covers access. Explicit clearing requirement unclear. |
| [L-0920](low/L-0920.md) | security | SEC-047 and D-750 require purpose alerts. privacy/NOTES.md:43 addresses precondition refusals. Classification unclear. |
| [L-0950](low/L-0950.md) | security | messaging/NOTES.md:227 D-3217 inserts links at provider time. HTML representation unverified. |
| [L-0952](low/L-0952.md) | security | adapters/NOTES.md:31 D-728 requires vendor ID validation. Customer ID coverage unverified. |
| [L-0964](low/L-0964.md) | security | adapters/NOTES.md:14,39–40 protects parsed SMS. Raw provider buffer lifetime unclear under TXT-020. |
| [L-1065](low/L-1065.md) | security | intake/NOTES.md:15 keeps UPDATE for pause closure under CON-029 and D-1229. Identity-field policy unclear. |
| [L-1082](low/L-1082.md) | security | payments/NOTES.md:58,287 permits removed_at updates per TD-SEC-33. Storage finality unclear. |
| [L-1091](low/L-1091.md) | security | adapters/NOTES.md:31 requires validation before use. payments/NOTES.md:22 specifies pick association. Persistence format unknown. |
| [L-1114](low/L-1114.md) | security | calls/NOTES.md:45,63,91 allows audited closure updates. Subsequent corrections unspecified. |
| [L-1139](low/L-1139.md) | security | privacy/NOTES.md:56,87 specifies ten minutes and TD-PRIV-04. Storage lifetime enforcement unclear. |
| [L-1143](low/L-1143.md) | security | privacy/NOTES.md:20,116 grants photo and link deletion under T092. Independent deletion need unknown. |
| [L-1157](low/L-1157.md) | security | businesses/NOTES.md:218–220 requires current membership under SEC-024. Association after membership changes unverified. |
| [L-1169](low/L-1169.md) | security | messaging/NOTES.md:182–183 allows mutable delivery timestamps. Identity update authority unclear. |
| [L-1236](low/L-1236.md) | security | jobs/NOTES.md:74,115 requires irreversible purge per TD-PRIV-22. Timestamp authority unknown. |
| [L-1259](low/L-1259.md) | security | calls/NOTES.md:113,117 sets daily accounting without specifying retention. |
| [L-1263](low/L-1263.md) | security | docs/architecture.md:181 prohibits cross-schema keys. messaging/NOTES.md:226 covers phone_approval.rs. Transfer association unclear. |
| [L-1272](low/L-1272.md) | security | privacy/NOTES.md:139–140 defines transactional reindexing. Version cardinality unclear. |
| [L-1274](low/L-1274.md) | security | ops/NOTES.md:66 defines opening and reminder through digest_rows.rs. Other field updates unclear. |
| [L-1284](low/L-1284.md) | security | intake/NOTES.md:306,531 covers mutable language and verification. Session identity authority unspecified. |
| [L-1291](low/L-1291.md) | security | ops/NOTES.md:67,80 names sole help-keyword writer. Identity mutation unclear. |
| [L-1301](low/L-1301.md) | security | recovery/NOTES.md:12–14 requires append-only replay IDs. Storage-level subject enforcement unspecified. |
| [L-1333](low/L-1333.md) | security | intake/NOTES.md:485,518–519 documents scoped INT-038 deletion. Separate database authority unclear. |
| [L-1345](low/L-1345.md) | security | portals/NOTES.md:456–457 D-5750 requires guarded single use and audited act_once. Storage immutability unclear. |
| [L-1346](low/L-1346.md) | security | privacy/NOTES.md:157 D-5421 requires new identity and cleared state on replacement. Independent enforcement unclear. |
| [L-1356](low/L-1356.md) | security | docs/spec/privacy.md:6 and privacy/NOTES.md:170–172 require encryption. Storage length rules unspecified. |
| [L-1382](low/L-1382.md) | security | docs/spec/businesses.md:52 and businesses/NOTES.md:106 require honest subjects. Single-line validation unclear. |
| [L-1383](low/L-1383.md) | security | BIZ-048 docs/spec/businesses.md:52 and businesses/NOTES.md:106 require functioning opt-out. Destination verification unclear. |
| [L-1384](low/L-1384.md) | security | businesses/NOTES.md:221 sets carryover and SEC-055 addresses active challenges. Episode end unspecified. |
| [L-1385](low/L-1385.md) | security | businesses/NOTES.md:111–112 closes earlier requests. SEC-055 permits reuse. Same-second replacement unclear. |
| [L-1389](low/L-1389.md) | security | businesses/NOTES.md:111 requires refusal audit. Line 353 D-5301 rejects occupied addresses before request opening. Separate audit unverified. |
| [L-1435](low/L-1435.md) | security | AGENTS.md:13,36 distinguishes notes and machinery. Canonical filename exceptions unspecified. |
| [L-1438](low/L-1438.md) | security | AGENTS.md:68–69 lists Ci, Twin and Ally. Required producer provenance unspecified. |
| [L-1447](low/L-1447.md) | security | server/NOTES.md:354,424 requires uniform rejection. SEC-048 classification of malformed routes unclear. |
| [L-1457](low/L-1457.md) | security | SEC-001 and PRIV-016 restrict logs. core/NOTES.md:45 covers structured logging. Startup diagnostics unclear. |
| [L-1491](low/L-1491.md) | security | docs/spec/security.md:48 and portals/NOTES.md:270 restrict bootstrap. Buffer lifetime unspecified. |
| [L-1494](low/L-1494.md) | security | SEC-001 and SEC-044 prohibit logging and restrict bootstrap. Handoff channel unspecified. |
| [L-1511](low/L-1511.md) | security | PRIV-029 and server/NOTES.md:129,363,429 cover alerts and retries. Segment handling after discontinuity unclear. |
| [L-1513](low/L-1513.md) | security | docs/spec/privacy.md:33 and server/NOTES.md:129 specify 30-day retention and nightly cleanup. Inaccessible stores unspecified. |
| [L-1525](low/L-1525.md) | security | server/NOTES.md:319 D-5410 covers EvidenceBody. SEC-048 requires CSRF refusal events. Parser classification unclear. |
| [L-1548](low/L-1548.md) | security | server/NOTES.md:11–13,161 and docs/spec/privacy.md:32 cover release and redaction. Transient copies unspecified. |
| [L-1549](low/L-1549.md) | security | docs/spec/security.md:36,40 permits development stand-ins. Non-live release transport limits unclear. |
| [L-1804](low/L-1804.md) | security | intake/NOTES.md:425,452 requires request consent. docs/decisions.md:3150 describes photo links. Issuance versus eligibility timing unclear. |
| [L-1819](low/L-1819.md) | security | D-6563 docs/decisions.md:3379 requires inbox rechecks. intake/NOTES.md:426–427 covers rebind. Legacy absence policy unclear. |
| [L-1932](low/L-1932.md) | security | docs/decisions.md:3844 and intake/NOTES.md:533 cover normalization and admission. Unverified contact retention unspecified. |
| [L-1934](low/L-1934.md) | security | D-7175 docs/decisions.md:3766 covers send reservation. intake/NOTES.md:485 covers age stops. Pending cancellation unclear. |
| [L-1962](low/L-1962.md) | security | docs/spec/licensing.md:39,47 and licensing/NOTES.md:54,75 exclude unclear coverage. Unknown label handling unspecified. |
| [L-2023](low/L-2023.md) | security | licensing/NOTES.md:58,81 requires one match and cites signup_own_record.rs. Blank input admission unverified. |
| [L-2037](low/L-2037.md) | security | D-7027 docs/decisions.md:3719 addresses test timestamps in license_lookup_failures.rs:264. Exact tie ordering unspecified. |
| [L-2079](low/L-2079.md) | security | messaging/NOTES.md:51,112 and docs/decisions.md:2709 cover quiet hours. Zone lookup failure unspecified. |
| [L-2102](low/L-2102.md) | security | D-1380 and D-3095 docs/decisions.md:1064,1761 define one checked PostalAddress for all senders under SEC-028. Syntax can establish format but cannot prove private mailbox registration. Actual approved mailbox evidence remains external. L-2104 concerns the specific PO box grammar. |
| [L-2107](low/L-2107.md) | security | docs/spec/privacy.md:20,32 and messaging/NOTES.md:21,227–228 restrict tracing. Diagnostic content unverified. |
| [L-2191](low/L-2191.md) | security | messaging/NOTES.md:312 and docs/runbook.md:214–223 require version continuity. Unsupported versions unspecified. |
| [L-2212](low/L-2212.md) | security | docs/spec/security.md:21 requires idempotence. messaging/NOTES.md:242–243,309 covers purge. Late events beyond retention unclear. |
| [L-2289](low/L-2289.md) | security | messaging/NOTES.md:51,126 and docs/spec/privacy.md:20,32 restrict phone handling. Temporary lifetime unclear. |
| [L-2390](low/L-2390.md) | security | D-2092 docs/decisions.md:1435 assigns nonstandard callers shared accounting. docs/spec/calls.md:29 sets limits. Leading zeros unclear. |
| [L-2408](low/L-2408.md) | security | docs/spec/calls.md:29 and docs/spec/privacy.md:20,32 cover readback and logs. Speech buffer lifetime unspecified. |
| [L-2451](low/L-2451.md) | security | site/NOTES.md:44 prohibits EXIF and XMP. Independent asset verification unknown. |
| [L-2452](low/L-2452.md) | security | site/NOTES.md:44 describes embedded SVG. Permitted markup policy unclear. |
| [L-2467](low/L-2467.md) | security | docs/spec/ai.md:30 requires disclosure when enabled. site/NOTES.md:32,37 covers fallback. Switch uncertainty unspecified. |
| [L-2517](low/L-2517.md) | security | docs/spec/security.md:36 and adapters/NOTES.md:21,24,87 distinguish stand-ins. Credentialed transport policy unclear. |
| [L-2549](low/L-2549.md) | security | docs/decisions-current.md:476 and adapters/NOTES.md:37 require repeatable deletion. Interruption durability unspecified. |
| [L-2554](low/L-2554.md) | security | adapters/NOTES.md:37 specifies isolation. Concurrent namespace ownership unknown. |
| [L-2583](low/L-2583.md) | security | docs/spec/ai.md:23 and docs/decisions-current.md:616 assign business names to callers. Required aliases unclear. |
| [L-2594](low/L-2594.md) | security | docs/decisions-current.md:616,623 covers capitals. docs/spec/ai.md:23 prohibits invented facts. Additional coverage unclear. |
| [L-2613](low/L-2613.md) | security | docs/spec/ai.md:8 and docs/decisions-current.md:450 require scrubbed inputs and safe diagnostics. Emission unverified. |
| [L-2614](low/L-2614.md) | security | ai/NOTES.md:53 identifies WriteSources. core/NOTES.md:45 requires redaction. Source emission unknown. |
| [L-2619](low/L-2619.md) | security | core/NOTES.md:33–35,53 and messaging/NOTES.md:92 describe compiled names. Allowed characters unclear. |
| [L-2621](low/L-2621.md) | security | core/NOTES.md:53 and messaging/NOTES.md:92 specify alignment. Mailbox grammar unclear. |
| [L-2633](low/L-2633.md) | security | docs/spec/privacy.md:32 and core/NOTES.md:45 require masking. Parser error coverage unclear. |
| [L-2636](low/L-2636.md) | security | docs/decisions-current.md:450 and core/NOTES.md:49 prohibit personal telemetry. Encoded contact coverage unverified. |
| [L-2637](low/L-2637.md) | security | core/NOTES.md:45,122 specifies templates and safe IDs. Additional metadata unclear. |
| [L-2651](low/L-2651.md) | security | core/NOTES.md:131 documents L-2649 host agreement. License preprocessing coverage unverified. |
| [L-2676](low/L-2676.md) | security | BIZ-022 and PICK-007 exclude links. core/NOTES.md:130 defines multilingual labels. Profile coverage unknown. |
| [L-2678](low/L-2678.md) | security | PICK-007 names singular invitations. BIZ-022 excludes channel directions. Plurals unspecified. |
| [L-2679](low/L-2679.md) | security | BIZ-022 lists channels. D-1703 specifies whole words. List exhaustiveness unclear. |
| [L-2685](low/L-2685.md) | security | businesses/NOTES.md:377 and core/NOTES.md:129 cover normalization. BIZ-022 omits spoken punctuation. |
| [L-2701](low/L-2701.md) | security | SEC-038 and businesses/NOTES.md:234 distinguish freshness and request timing. Clock skew unclear. |
| [L-2703](low/L-2703.md) | security | SEC-024 and businesses/NOTES.md:83,236 cover change and removal. Pending cancellation classification unspecified. |
| [L-2810](low/L-2810.md) | security | D-3037 and businesses/NOTES.md:97–98 prohibit embedded links. Relative references unspecified. |
| [L-2815](low/L-2815.md) | security | businesses/NOTES.md:98 and D-3037 require decoded screening. Interpretation depth unclear. |
| [L-2817](low/L-2817.md) | security | businesses/NOTES.md:98 defines digit rule. core/NOTES.md:129 normalizes scripts. Review-link parity unverified. |
| [L-2937](low/L-2937.md) | security | quotes/NOTES.md:36,58 documents screened timing fields. Standalone diagnostics unverified. |
| [L-0055](low/L-0055.md) | security | SEC-042 and SEC-048 require refusal and event logging. server/NOTES.md:204,338 covers signup. Malformed form order unclear. |
| [L-0432](low/L-0432.md) | bug | portals/NOTES.md:141,268–269 and owner_auth.rs tests:169–181 document replay rules. Multiple matching enrolled factors remain unspecified. |
| [L-0477](low/L-0477.md) | bug | docs/spec/quotes-pick.md:52 and docs/decisions.md:2458 require newest dated filing. owner_portal.rs:1759–1770 parses civil dates. owner_tools.rs:533–555 covers ordinary dates. Allowed year range unconfirmed. |
| [L-0716](low/L-0716.md) | bug | payments/models.rs:679–695,805–810 validates individual amounts without a sum bound. reconcile.rs:365–375,397–413 accumulates pages. D-2304 docs/decisions.md:1494 uncaps catch-up. reconcile_catch_up.rs:329 tests 250 charges. No supported provider volume reaching i64 totals established. |
| [L-1622](low/L-1622.md) | bug | order.rs:267–271 records the card before dispatch. cards_out.rs:268–278,357–368 recognizes approved cards and emergency reruns. quotes/job_text.rs:296–306 conflates ineligible timestamps with previous sends. cards_out.rs integration:438–492 covers changed, missing and repeated cards. Can a supported worker clock precede recorded_at on first send? |
| [L-1735](low/L-1735.md) | bug | Documented controls only. jobs/NOTES.md:15 specifies replacement revokes the previous live link. intake/NOTES.md:90–91,146 requires version eligibility and a working link, citing homeowner_job_texts.rs. Whether distinct pending notices are superseded before dispatch remains unverified. |
| [L-1861](low/L-1861.md) | bug | Documented controls only. intake/NOTES.md:85–86,275 describes count and split workflows, while :430–431,501 documents unique request resolution and job_request_resolution.rs. Whether each coverage caller guarantees the same association remains unverified. Related L-1863. |
| [L-1936](low/L-1936.md) | bug | Documented controls only. T103.md:9 requires admission before creating a new request. intake/NOTES.md:109–110 specifies transactional accounting, :412,509 distinguishes fresh opening from attachment and cites web_dispatch_zip.rs. Does a committed attachment count under SEC-014? |
| [L-2298](low/L-2298.md) | bug | D-3566 requires rollback on directory conflict. messaging/NOTES.md:224 describes pending links. Same-line agreement throughout version rotation unverified. |
| [L-2368](low/L-2368.md) | bug | D-6364 and call_turn_binding.rs cover concurrent connects. calls/NOTES.md:127–128,156 describes fallback and parent locking. Serialization with concurrent first start unverified. |
| [L-2787](low/L-2787.md) | bug | D-1699 deferred Lob composition. D-1849 and email_verification.rs:214 distinguish letter episodes. Printed code association requires integration evidence. |
| [L-0404](low/L-0404.md) | bug | portals/NOTES.md:141,474,498 and D-6248 cover passkeys and limits. Removal during issuance is unspecified. |
| [L-0526](low/L-0526.md) | bug | scorecard.rs:269–273,349–352 gets averages. payments/scorecard_inputs.rs:41–53,69–79 requires exactly one paid introduction and net loss of 2^63 cents. No supported amount history established. |
| [L-0802](low/L-0802.md) | bug | business_contacts.rs:30–31,134–146 documents characters while citing octets. Accepted mailbox encoding and delivery provider byte ceiling unknown. |
| [L-1375](low/L-1375.md) | bug | SEC-040 and core/NOTES.md:47 define trust. docs/architecture/02-server.md:7 covers attribution. Production mapped IPv6 representation and equivalent IPv4 requirements remain unverified. |
| [L-1467](low/L-1467.md) | bug | server/NOTES.md:8,53,117 rejects partial job_text_keys and allows optional retry in Dev/CI under D-3173. Worker startup parity unverified. |
| [L-1480](low/L-1480.md) | bug | server/NOTES.md:259,280 distinguishes vault checks and conditional email scheduling. D-3750 allows inactive drain. Partial settings policy with email off unspecified. |
| [L-1581](low/L-1581.md) | bug | PICK-042 docs/spec/quotes-pick.md:46 requires accepted copy. intake/NOTES.md:31–32 and accepted_quote.rs:4–11 require current accepted pick. accepted_quote_email.rs:302,385 leaves concurrent ending unresolved. |
| [L-2044](low/L-2044.md) | bug | D-765 requires geographic completeness. libphonenumber map_data.txt:469,476–477,504,1223,1526 distinguishes 250 from the listed overlays and does not substantiate Dawson Creek coverage for each. area_codes.json:20,24 and tests/area_codes.rs:33–39 do not settle this. |
| [L-2045](low/L-2045.md) | bug | area_codes.json:14,25 uses St Johns alone for 879. libphonenumber map_data.txt:1376,1825 lists a second offset but not the same zone as 709. This is insufficient for Labrador seasonal rules. Phoenix and Newfoundland already bound ordinary sends. |
| [L-2046](low/L-2046.md) | bug | area_codes.json:18–19 uses Regina. libphonenumber map_data.txt:650,954,1202 does not establish the proposed Lloydminster assignment. rules.rs:214–223 already covers ordinary Edmonton hours via Phoenix and Regina. Display completeness remains open. |
| [L-2047](low/L-2047.md) | bug | area_codes.json:2–3 gives 850 two zones and 448 one. libphonenumber map_data.txt:944 assigns 448 Eastern only. Florida overlay area coverage remains unresolved. Phoenix and Eastern already constrain ordinary sends. |
| [L-2104](low/L-2104.md) | bug | SEC-028 requires an approved mailbox. server/NOTES.md:31,239 documents configuration without prescribing syntax or registration evidence. |
| [L-2186](low/L-2186.md) | bug | models.rs:263,372–381 timestamps claims. Migration 0182:17 permits missing times. outbox_sender.rs:289 bounds recovery. Legacy priority between creation and claim is unspecified. |
| [L-2320](low/L-2320.md) | bug | TXT-013 docs/spec/messaging.md:17 and status.rs:29–40 cover ordinary results. handlers.rs:88 and outbox_end_states.rs:202–205 cover internal states. Partial delivery support unverified. |
| [L-2334](low/L-2334.md) | bug | templates.rs:310–335 totals units. template_registry.rs:189–194 tests boundaries. TXT-044 docs/spec/messaging.md:48 omits multi-unit splitting. |
| [L-2745](low/L-2745.md) | bug | businesses/NOTES.md:295 D-3552 lists both cutoffs. contact_ids.rs:28–35,67–72 recognizes either for business_contacts.rs:87. Integration :158–196 covers backups. Later removal extension unclear. |
| [L-2885](low/L-2885.md) | bug | capability.rs:406–407 calls service.rs:478–505,514–543 logging replacements. business_edit_lock.rs:30–49 covers concurrency. Unchanged normalization audit semantics unspecified. |
| [L-2928](low/L-2928.md) | bug | card_pool.rs:207–225,278–297 resolves pairs separately from fee lookup. cards_out.rs:621 consumes it. categories.yaml:270,702 lists distinct free names. card_lines.rs:241–269 tests categories. Conflicting free pairs unverified. |
| [L-0028](low/L-0028.md) | bug | SEC-010 docs/spec/security.md:14 and server/NOTES.md:316 D-5246 require 422 on invalid changes. Repeated-token parity unclear. |
| [L-0119](low/L-0119.md) | reliability | D-1936–1939 and server/NOTES.md:291,406 define single-use confirmation and independent GET with 500 on failure. Fulfillment timing for PRIV-031 unspecified. |
| [L-0120](low/L-0120.md) | reliability | portals/NOTES.md:153–154 and server/NOTES.md:291,344 cover reservations and homeowner_portal_route.rs. Outage guidance unspecified. |
| [L-0121](low/L-0121.md) | reliability | portals/NOTES.md:146 requires uniform feedback. server/NOTES.md:291 omits separate check storage failures. Internal counting policy unclear. |
| [L-0164](low/L-0164.md) | reliability | SEC-043 and portals/NOTES.md:142,443 require session termination. server/NOTES.md:233–234 names owner_signin_route.rs. Cleanup after successful revocation unclear. |
| [L-0170](low/L-0170.md) | reliability | server/NOTES.md:63–65,249 and D-1870 cover bounded webhook logging. SEC-048 interrupted response durability unspecified. |
| [L-1282](low/L-1282.md) | reliability | intake/NOTES.md:243,485,518–519,531 covers age markers and expiry. PRIV-007 and PRIV-008 do not specify inactive session retention. |
| [L-1527](low/L-1527.md) | reliability | OPS-008 docs/spec/ops-recovery.md:12 requires separate indicators. server/NOTES.md:312–313 D-5128 acknowledges limited validation. Intended distinction between acceptance and matching unclear. |
| [L-2538](low/L-2538.md) | reliability | D-1288 docs/decisions-current.md:679 and adapters/NOTES.md:18,48,68 define nightly comparison. Invalid representation handling unverified. |
| [L-0125](low/L-0125.md) | reliability | server/NOTES.md:302,319 D-5410 and photo_upload_route.rs cover repeated parts. Interrupted multipart handling unverified. |
| [L-0251](low/L-0251.md) | reliability | confirm_moves.rs:185–188 commits before confirm_pay.rs:2002–2006,2033–2034,2165–2178 reads optional state. portals/NOTES.md:380–382 covers zero-dollar fallback. saved_card.rs:707,770 covers read errors. Paid continuation unspecified. |
| [L-0388](low/L-0388.md) | reliability | portals/NOTES.md:118–119 requires short transactions. signin_admission.rs:345,549 covers waits. Whether refusal has another network await before connection reuse remains unverified. |
| [L-0394](low/L-0394.md) | reliability | D-4519 section 3 docs/decisions.md:2442 supersedes D-1919. The table ceiling is separate from address admission and expiry. Concurrent issuance within the approved limits remains unverified. L-0395 covers the earlier global admission design. |
| [L-0433](low/L-0433.md) | reliability | SEC-007 and portals/NOTES.md:141,268 specify one-time recovery. Code consumption if session creation fails remains unsettled. |
| [L-0436](low/L-0436.md) | reliability | portals/NOTES.md:45–47,141 and SEC-007 require registered factors. Readiness for unreadable stored records unclear. |
| [L-0491](low/L-0491.md) | reliability | D-3032 portals/NOTES.md:94–99 separates provisional and binding choices under PICK-049. Abandoned retention unclear. |
| [L-0578](low/L-0578.md) | reliability | D-1919 portals/NOTES.md:46,141 requires single use. Overlapping ceremony ownership unspecified. |
| [L-0581](low/L-0581.md) | reliability | portals/NOTES.md:180 and A11Y-030 address server refusal. Empty browser result support unverified. |
| [L-0873](low/L-0873.md) | reliability | CON-035 and privacy/NOTES.md:67,79,190 D-802 assume provider envelope. Plain-text representation guarantee unknown. |
| [L-0874](low/L-0874.md) | reliability | SEC-002 SEC-051 and privacy/NOTES.md:67,190 require validation and refusal. Operator distinction between bad configuration and refusal unclear. |
| [L-0880](low/L-0880.md) | reliability | privacy/NOTES.md:39–40 and picks/NOTES.md:84–85 require Removed after purge. Concurrent cutoff unclear. |
| [L-0913](low/L-0913.md) | reliability | PRIV-024 and privacy/NOTES.md:34 require OS randomness. Failure handling contract unknown. |
| [L-0978](low/L-0978.md) | reliability | adapters/NOTES.md:89–90 documents 1000 requested messages per page and 200 pages. recovery/NOTES.md:11 covers aggregation. OPS-017 sets no byte budget. |
| [L-1387](low/L-1387.md) | reliability | D-5699 docs/decisions.md:2916 and businesses/NOTES.md:358–359 require session-bound freshness. business_step_up_route.rs:213,261 covers subsequent freshness. Concurrent membership outcome remains unverified. |
| [L-2024](low/L-2024.md) | reliability | D-2954 docs/decisions.md:1670 specifies one fixed-format row. licensing/own_record.rs:169–178 and imports.rs:198–204 parse physical lines. signup_own_record.rs:232–277 covers quoted fields. Embedded newline support unverified. |
| [L-2072](low/L-2072.md) | reliability | messaging/business_eligibility.rs:123–136 parses date text. core/db.rs:158–160 delegates options to SQLx. business_eligibility.rs:96–118 covers normal round trip. Supported non-ISO sessions unverified. |
| [L-2251](low/L-2251.md) | reliability | D-4005 docs/decisions.md:2281 requires supplied sender numbers. recovery/replay.rs:253–278 uses only those. replay_ids.rs:230–257 covers ambiguous entries. Historical number continuity across backups unverified. |
| [L-2325](low/L-2325.md) | reliability | D-4513 and D-5013 cover startup and retirement. Configured version maximum relative to database format unclear. |
| [L-2395](low/L-2395.md) | reliability | calls/NOTES.md:36,74 and pin_routing.rs:323 require one High alert. D-6365 covers counting. Alert failure recovery unclear. |
| [L-2539](low/L-2539.md) | reliability | adapters/NOTES.md:34–35,58,66 covers value-free refusals and webhook_forgery.rs. Configuration failure diagnostics unclear. |
| [L-2645](low/L-2645.md) | reliability | D-688 and D-690 cover environment checks and account trimming. Secret whitespace handling unspecified. |
| [L-2648](low/L-2648.md) | reliability | SEC-032 and core/NOTES.md:131 cover destination restrictions and url_host tests. Full host parsing at startup unverified. |
| [L-2650](low/L-2650.md) | reliability | core/NOTES.md:112 and D-4707 require validated export recipients. Consumer parser agreement unverified. |
| [L-0192](low/L-0192.md) | reliability | D-3040 records failed sends. D-3039 distinguishes abandoned checks and wrong codes. Required diagnostic categories unspecified. |
| [L-0278](low/L-0278.md) | reliability | D-3039 counts pending checks. D-3040 permits retry for failures and stale reservations. Provider recovery after approved but unrecorded outcomes unverified. |
| [L-0282](low/L-0282.md) | reliability | SEC-048 requires request ID, route and actor. portals/NOTES.md:450 and step_up.rs identify the denial. Served request correlation unverified. |
| [L-0302](low/L-0302.md) | reliability | portals/NOTES.md:475 D-6265 records fingerprint before saving. payments/NOTES.md:416 covers association. Failed save retention unspecified. |
| [L-0389](low/L-0389.md) | reliability | portals/NOTES.md:239–241 covers stale reservation recovery under TD-SEC-38. Separate diagnostic rule unspecified. |
| [L-0697](low/L-0697.md) | reliability | payments/NOTES.md:215–216 covers TD-INT-39. docs/architecture.md:181 omits generated-tree and link policies. |
| [L-0854](low/L-0854.md) | reliability | privacy/NOTES.md:87,108–112 covers rotation. rust-production.md:280 forbids explicit unwrap outside startup. Library failure contract unverified. |
| [L-0973](low/L-0973.md) | reliability | portals/NOTES.md:107 handles provider 4xx as terminal in Confirm. adapters/NOTES.md:16,32,51 does not establish universal semantics. |
| [L-1241](low/L-1241.md) | reliability | SEC-055 and portals/NOTES.md:48,305–306 describe challenge metadata and lifetime. Deletion deadline unspecified. |
| [L-1298](low/L-1298.md) | reliability | messaging/optout.rs:223–226,721–751 and intake/consent_purge.rs:115–123 serialize keyed writes. A keyless sweep can purge. Whether active contacts lack complete keys during rotation is unclear. See consent_purge.rs:290,652. |
| [L-1394](low/L-1394.md) | reliability | businesses/NOTES.md:112,221–222 requires five checks and 30-minute carryover. email_verification.rs:381 covers resends. Whether recorded submissions must also stop is unclear. |
| [L-1441](low/L-1441.md) | reliability | docs/architecture/harness-runner.md:11,18,25 covers leases and expiry. test_runner_lanes.py:150–169 covers ordinary structures. Malformed versus vacant policy unclear. |
| [L-1443](low/L-1443.md) | reliability | docs/architecture/harness-runner.md:11 and test_runner_lanes.py:150–169 describe supported task records. Malformed review-record validation responsibility unclear. |
| [L-1641](low/L-1641.md) | reliability | intake/NOTES.md:52,418,564 describes D-7424 suppression and D-7405 latest-ask ordering. A delayed re-ask predating an answer remains unverified. |
| [L-2274](low/L-2274.md) | reliability | messaging/NOTES.md:89–93 requires early read and address-free queue. privacy/NOTES.md:59 permits removal. Callback eligibility after removal unclear. |
| [L-2327](low/L-2327.md) | reliability | docs/architecture/08-contact-vault.md:65–66 requires active counterpart before retirement. privacy/NOTES.md:149 covers subsequent writes. Commit-time guarantee unverified. |
| [L-2397](low/L-2397.md) | reliability | calls/NOTES.md:127–129 requires vault-only recovery. docs/spec/calls.md:12 mandates finished-call logging. Dual-role recovery ambiguous. |
| [L-2403](low/L-2403.md) | reliability | server/NOTES.md:58–59 reserves 500 for database errors. privacy/NOTES.md:122 covers erasure. docs/spec/calls.md:13 sets closure conditions. Open line surviving contact removal unverified. |
| [L-2407](low/L-2407.md) | reliability | calls/routing.rs:320–326,341–344 escapes markup. twiml_escape.rs:58–82 covers URLs and markup. Accepted XML character inventory unclear. |
| [L-2556](low/L-2556.md) | reliability | adapters/storage.rs:311–324 propagates type errors to privacy/purge.rs:286–289. tests/storage.rs:247–265 covers missing prefixes. Supported filesystem metadata behavior unclear. |
| [L-2562](low/L-2562.md) | reliability | calls/owner_calls.rs:101–126 assumes one call per alert. adapters/voice.rs:151–161 forwards the key. test_twilio_voice_contract.py does not establish provider deduplication on uncertain creation. |
| [L-2665](low/L-2665.md) | reliability | core/tasks.rs:486,615,629,668–675,700–701 drops join results and logs returned outcomes. core/NOTES.md:71,108 covers reclaim. Task-specific panic event requirement unclear. |
| [L-2702](low/L-2702.md) | reliability | D-5301 covers rejection at request and confirmation. D-1988 requires membership. Address addition before delivery unsettled. |
| [L-2704](low/L-2704.md) | reliability | D-1988 sets five checks in 30 minutes. businesses/NOTES.md:236 sets separate freshness. Submission counting after exhaustion unspecified. |
| [L-2707](low/L-2707.md) | reliability | BIZ-043 D-1987 requires one notice per change. Separate removal after re-addition not documented. |
| [L-2772](low/L-2772.md) | reliability | businesses/NOTES.md:373 documents after_hours_cover.rs serialization. D-4072 covers inbox membership. Removal ordering against emergency preferences unverified. |
| [L-2784](low/L-2784.md) | reliability | D-4072 makes confirmation and settlement atomic. businesses/NOTES.md:372 covers guarded completion. Provider recovery after failed settlement unspecified. |
| [L-2834](low/L-2834.md) | reliability | D-4072 specifies returned-address filtering. D-6345 preserves membership checks. BIZ-040 requires old-address notification. Suppression precedence unclear. |
| [L-0258](low/L-0258.md) | performance | picks/NOTES.md:50 defines six normalized digits. server/NOTES.md:291 covers admission. Fourth-audit dispositions:14 identifies body limit. Field-specific resource budget unspecified. |
| [L-0195](low/L-0195.md) | performance | D-1726 portals/NOTES.md:112,246 requires membership each request. Team size and query cost unavailable. |
| [L-0427](low/L-0427.md) | performance | SEC-043 portals/NOTES.md:269,443 requires offline screening and owner_auth.rs cases. Approved list size and attributable cost unknown. |
| [L-1057](low/L-1057.md) | performance | portals/NOTES.md:10–11,476 describes bounded sweeps and session_sweep.rs. SEC-043 omits lookup budgets. Active volume unknown. |
| [L-2812](low/L-2812.md) | performance | businesses/NOTES.md:97–99 specifies 500 characters and separate retrieval limits. BIZ-052 and business_links.rs at :262–263 cover validation. Earlier allocation budget unspecified. |
| [L-0277](low/L-0277.md) | performance | SEC-010 permits dedicated parser. portals/NOTES.md:33 requires repeated fields count as absent. Processing cost at supported limits unknown. |
| [L-0361](low/L-0361.md) | performance | portals/NOTES.md:351,466 identifies served caller. messaging/NOTES.md:325 describes linear matching. Effective size and total processing budget unverified. |
| [L-2281](low/L-2281.md) | performance | messaging/NOTES.md:325 D-5384 documents linear pass per phrase and optout_words coverage. Allocation impact unknown. |
| [L-2323](low/L-2323.md) | performance | messaging/NOTES.md:264,284 and server/NOTES.md:326 cover capped passes and suppression_rekey.rs. Repeated skipped-row workload unverified. |
| [L-2399](low/L-2399.md) | performance | calls/NOTES.md:33,157 specifies exact-match routing. CALL-017 fixes pool size without bounding active lines. call_turn_binding.rs covers retries. Cost unknown. |
| [L-0172](low/L-0172.md) | quality | R5 requires sanitized diagnostics. server/NOTES.md:63–65,249 specifies capped refusal logging and security_event_cap.rs. Database-error categorization unclear. |
| [L-1577](low/L-1577.md) | quality | CALL-022 docs/spec/calls.md:26 requires logging key presses. calls/NOTES.md:60 and server/NOTES.md:238 specify processing. Absent-response semantics unclear. |
| [L-1177](low/L-1177.md) | quality | calls/NOTES.md:17,36,68 D-2092 and pin_routing.rs describe daily counters and append-only deduplication. Retention unspecified. |
| [L-1373](low/L-1373.md) | quality | core/NOTES.md:85–88 D-1953 and portals/NOTES.md:189 cover alerts. PRIV-016 limits logs. Shared storage-failure telemetry unverified. |
| [L-2522](low/L-2522.md) | quality | adapters/NOTES.md:94 D-5670 requires key-free Debug and names card_detach tests and business_leave_route.rs. Fixture alignment unverified. |
| [L-2652](low/L-2652.md) | quality | core/NOTES.md:5,69,77 D-1309 requires HTTP(S) origin. Settings coverage of origin restrictions unverified. |
| [L-2697](low/L-2697.md) | quality | businesses/NOTES.md:83,236 D-329 and SEC-048 require refusal auditing. Storage versus actor denial classification unknown. |
| [L-0308](low/L-0308.md) | quality | portals/NOTES.md:460 D-5806 requires five masked sections. server/NOTES.md:376 names data_download_contents.rs. Individual assertion coverage unclear. |
| [L-0309](low/L-0309.md) | quality | portals/NOTES.md:187,305–307,456–457 D-5750 requires email-only confirmation for listed numbers. TD-SEC-60 and data_request_opted cover separate flows. No-action case unverified. |
| [L-0600](low/L-0600.md) | quality | catalog/NOTES.md:48 and server/NOTES.md:275–276 D-4644 cover category codes and job_types_route.rs. Unique HTML ID guarantee unclear. |
| [L-0797](low/L-0797.md) | quality | privacy/NOTES.md:37,83,174,202 documents phone exclusion and realm_tests. Exact assertions unverified. |
| [L-0812](low/L-0812.md) | quality | privacy/NOTES.md:24–27 specifies contact and column binding under TD-PRIV-30. L-0815 documents reads elsewhere. Fixture equivalence unclear. |
| [L-0813](low/L-0813.md) | quality | privacy/NOTES.md:24–27 requires column binding. TD-PRIV-30 does not enumerate independent column coverage. |
| [L-0925](low/L-0925.md) | quality | privacy/NOTES.md:28–33 identifies shared_email_tests TD-PICK-52. Synthetic fixture and assertion correspondence unverified. |
| [L-0949](low/L-0949.md) | quality | messaging/NOTES.md:227 D-3217 requires one row per link. business_signin_route.rs distinct issuance coverage unclear. |
| [L-0962](low/L-0962.md) | quality | adapters/NOTES.md:95–96 covers configured retrieval. server/NOTES.md:391 names picture_media tests. Lower-level byte assertion unverified. |
| [L-0966](low/L-0966.md) | quality | adapters/NOTES.md:95–96 documents redirect refusal and sms::tests. Distinction from later retrieval error unverified. |
| [L-2396](low/L-2396.md) | quality | CALL-025 and calls/NOTES.md:17 define versioned daily records. Maximum version versus storage capacity unverified. |
| [L-2871](low/L-2871.md) | quality | BIZ-033 and businesses/NOTES.md:296,337 distinguish owner and member links. Member action actor unspecified. |

## info (17)

| Finding | Hermes category | Evidence and open question |
| --- | --- | --- |
| [L-0462](info/L-0462.md) | security | docs/decisions-current.md:651 D-3890 prescribes fixed owner paths. docs/architecture.md:418–420 lists parameterized refund routes. Exception unclear. |
| [L-0695](info/L-0695.md) | security | payments/NOTES.md:33,215 specifies caller scan. docs/architecture.md:181 sets lexer precedent. Literal handling unverified. |
| [L-1450](info/L-1450.md) | security | server/NOTES.md:367 documents withdrawal results. docs/spec/security.md:15 requires escaping. Notice provenance unclear. |
| [L-0075](info/L-0075.md) | security | docs/spec/security.md:6 and core/NOTES.md:31 require validated settings. Duplicate-source precedence unspecified. |
| [L-0076](info/L-0076.md) | security | server/NOTES.md:320–321 and businesses/NOTES.md:220 require authorized pending changes. Input limits unspecified. |
| [L-0169](info/L-0169.md) | security | portals/NOTES.md:468 and server/NOTES.md:385 require current line and version in text_consent_route.rs. Concurrent transfer unsettled. |
| [L-0242](info/L-0242.md) | security | docs/spec/security.md:52 and docs/architecture.md:198 require request IDs without provenance. |
| [L-1409](info/L-1409.md) | security | businesses/NOTES.md:100 specifies keyed digests under BIZ-026. Historical compatibility approval unknown. |
| [L-0040](info/L-0040.md) | security | docs/spec/security.md:14 requires repeated-key rejection for manual forms. portals/NOTES.md:165,191 covers CsrfForm and cookies_csrf.rs. Route coverage unclear. |
| [L-0123](info/L-0123.md) | reliability | PRIV-031 D-1936–1939 and portals/NOTES.md:147–148,307 require receipt tracking and resend. Resuming the same receipt after failure unverified. |
| [L-2393](info/L-2393.md) | reliability | CALL-003 requires four digits. calls/NOTES.md:17,33 documents uniqueness and serialized allocation. Incompatible stored assignments unverified. |
| [L-0221](info/L-0221.md) | quality | D-1914 restricts complaint replies to the member business. portals/NOTES.md:137,354 lists business_portal coverage without confirming a distinct-business fixture. |
| [L-1531](info/L-1531.md) | quality | SEC-010 server/NOTES.md:319 D-5410 and D-5444 require strict parsing. Submitted form encoding coverage unclear. |
| [L-1537](info/L-1537.md) | quality | D-6232 server/NOTES.md:391 names authenticated fixture fetch and deletion. Exact opaque value comparison unverified. |
| [L-2329](info/L-2329.md) | quality | D-4418 messaging/NOTES.md:249,310 requires refusal on unavailable versions. Hermes describes a hypothetical conversion. Supported storage domain unclear. |
| [L-0231](info/L-0231.md) | quality | portals/NOTES.md:202,219 assigns refusal and no-store coverage to checkin tests, checkin.spec.ts and auth_matrix.rs. Served assertion mapping unclear. |
| [L-2622](info/L-2622.md) | quality | T291.md:9 and core/NOTES.md:53 require lowercase hostname and sender alignment. Numeric labels and address literals unspecified. |
