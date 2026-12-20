# Outstanding evidence

[Log](log.csv) · [Low and informational review](fable-followup.md) · [Medium review](fable-medium.md)

153 unresolved findings. Each report preserves earlier evidence. Security-sensitive referrals require qualified defensive review.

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

## low (135)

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
| [L-0891](low/L-0891.md) | security | AI-020 and D-7425 require domain screening. Obtain approved corpus results for supported endings. See AI-002, docs/spec/ai.md:6, AI-020, app/privacy/NOTES.md:45. |
| [L-1259](low/L-1259.md) | security | Establish retention and cleanup ownership for per-phone refusal digests. See PRIV-009, PRIV-010, docs/spec/privacy.md:13-14, D-3167. |
| [L-1384](low/L-1384.md) | security | D-1850(9) covers resends. Decide whether reopening after a different request counts as a resend. |
| [L-1438](low/L-1438.md) | security | D-494 assigns provenance to the ruleset. Establish whether the runner has the same duty and obtain the approved ruleset record. |
| [L-1457](low/L-1457.md) | security | server/NOTES.md:259 permits versions and counts. Obtain sanitized evidence of actual startup diagnostic fields. See app/server/NOTES.md:259, D-4418, D-4473, app/server/src/lib.rs:1020-1028. |
| [L-1932](low/L-1932.md) | security | Set the deletion trigger for a never-verified contact with no separate retention obligation. See PRIV-007, privacy.md:11, D-7402, docs/decisions.md:3844. |
| [L-2079](low/L-2079.md) | security | D-5229 supersedes Arizona-only handling for recipients with phones. Establish whether bundled zone lookup can fail in supported operation and which fallback is approved. |
| [L-2102](low/L-2102.md) | security | SEC-028 requires registration. A formatting marker cannot establish registration. Obtain redacted approval under account-checklist.md:142–143. |
| [L-2191](low/L-2191.md) | security | D-4418 requires version continuity. Establish supported bounds and migration behavior across suppression stores. See L-2321. See app/messaging/NOTES.md:18, NOTES.md:310, PRIV-31, D-4418. |
| [L-2390](low/L-2390.md) | security | D-2092 requires anonymous accounting outside E.164. Obtain the provider input contract and accounting policy. |
| [L-2451](low/L-2451.md) | security | site/NOTES.md:44 defines asset requirements. Obtain the approved asset inspection record. No noncompliant shipped asset established. See app/site/NOTES.md:44, docs/design/DESIGN_SPEC.md:96, D-4252, docs/decisions.md:2345. |
| [L-2452](low/L-2452.md) | security | site/NOTES.md:44 defines asset requirements. Obtain the approved asset inspection record. No noncompliant shipped asset established. See app/site/NOTES.md:44, app/site/src/assets.rs:24, D-3890, D-4629. |
| [L-2467](low/L-2467.md) | security | Determine required disclosure behavior when the AI switch cannot be read. See AI-026, docs/spec/ai.md:30, D-492, docs/decisions.md:666. |
| [L-2554](low/L-2554.md) | security | Establish exclusive storage-root ownership and supported concurrent namespace changes. See app/adapters/NOTES.md:37, D-726, docs/decisions.md:763, app/adapters/src/storage.rs:311-333. |
| [L-2651](low/L-2651.md) | security | D-690 and SEC-032 require consistent URL validation. Obtain reviewed license feed configuration coverage. |
| [L-2678](low/L-2678.md) | security | BIZ-022 requires quote parity. Clarify contact vocabulary and spoken-form coverage separately from D-7425 folding. |
| [L-2685](low/L-2685.md) | security | BIZ-022 requires quote parity. Clarify contact vocabulary and spoken-form coverage separately from D-7425 folding. |
| [L-2703](low/L-2703.md) | security | SEC-024 and BIZ-043 require an audit. Confirm whether pending cancellation qualifies as an address change and how it is recorded. |
| [L-2810](low/L-2810.md) | security | Specify whether the review-link rule applies to relative references after decoding and which redirects are supported. See D-3037, docs/decisions.md:1711, businesses/NOTES.md:97-98, app/businesses/src/links.rs:315-328. |
| [L-2817](low/L-2817.md) | security | D-3037 leaves digit repertoire unspecified. Determine whether D-7425 applies to review links. |
| [L-0055](low/L-0055.md) | security | SEC-042/048 require refusal and logging. Clarify event classification for malformed requests before parsing. |
| [L-0432](low/L-0432.md) | bug | SEC-007 and D-098 allow multiple factors. Specify resolution of simultaneous matches across factors. |
| [L-2298](low/L-2298.md) | bug | Obtain a supported cross-version example of conflicting line mappings or an authoritative uniqueness guarantee. See D-3566, docs/decisions.md:2042, messaging/NOTES.md:68, app/messaging/src/sender_pending.rs:22-44. |
| [L-1375](low/L-1375.md) | bug | Obtain the approved edge address representation and sanitized provider configuration record. See SEC-040, docs/spec/security.md:44, app/core/NOTES.md:47, docs/architecture/02-server.md:7. |
| [L-2044](low/L-2044.md) | bug | Province-wide overlay information does not establish assigned Dawson Creek exchanges for 236, 672, 778 and 257. Exclude 604. Confirm assignment or an explicit footprint-only D-765 rule. |
| [L-2045](low/L-2045.md) | bug | CRTC 2023-319 supports the 879 overlay. Confirm current Labrador assignments or an explicit footprint-only D-765 rule for Goose Bay clock display. |
| [L-2046](low/L-2046.md) | bug | Obtain Canadian numbering records for Lloydminster and a decision on its local clock exception. See D-765. |
| [L-2047](low/L-2047.md) | bug | The 448 overlay footprint includes both clocks. Obtain Central exchange allocation or an explicit geographic rule before changing D-1193 displays. No send violation established. See D-765, app/messaging/src/tests/quiet_hours.rs:144-147. |
| [L-2320](low/L-2320.md) | bug | TXT-013 and status.rs:32–41 define accepted names. Obtain the provider contract for single-recipient status events. |
| [L-2334](low/L-2334.md) | bug | templates.rs:326–335 totals units. Obtain provider split semantics for multi-unit characters and a sanitized boundary count before inferring billing differences. See TXT-044, docs/spec/messaging.md:48, UCS-2, app/messaging/src/templates.rs:310-337. |
| [L-0028](low/L-0028.md) | bug | SEC-010 requires repeated-key refusal. Confirm the affected form’s decoder contract and its own wire-format coverage before merging any route-specific changes. |
| [L-0164](low/L-0164.md) | reliability | D-3962 prescribes a redirect and cookie clearing. Confirm the partial-failure contract for sign-out. See SEC-043, portals/NOTES.md:142, docs/spec/security.md:47, app/portals/NOTES.md:142. |
| [L-0170](low/L-0170.md) | reliability | Establish the server cancellation contract and persistence requirement for interrupted event writes. See SEC-048, D-1870, docs/spec/security.md:52, app/server/NOTES.md:63–64. |
| [L-1282](low/L-1282.md) | reliability | Migration 0211 grants deletion. Decide the expiry and cleanup policy for inactive chat sessions. See PRIV-007, PRIV-008, migrations/0211_intake_web_chat_language.sql:3–4, migrations/0191_intake_request_source.sql:13–27. |
| [L-0251](low/L-0251.md) | reliability | Define paid-flow recovery after save-plan failure independently of the zero-dollar fallback. See portals/NOTES.md:382, D-4710, app/portals/NOTES.md:380–382, docs/decisions.md:2541. |
| [L-0394](low/L-0394.md) | reliability | D-4519(3) supersedes the old limit. Establish concurrent enforcement of the new 10,000-row ceiling. |
| [L-0436](low/L-0436.md) | reliability | Determine the supported recovery path for unreadable stored factors and whether the state occurs in supported deployments. See SEC-010, SEC-007, portals/NOTES.md:141, docs/spec/security.md:11. |
| [L-0880](low/L-0880.md) | reliability | D-1893 requires no cleared-contact read audit. Obtain reviewed ordering evidence for simultaneous purge. |
| [L-2251](low/L-2251.md) | reliability | Reconcile D-4005 current sender rules with historical replay following a number change. |
| [L-2395](low/L-2395.md) | reliability | calls/NOTES.md:36 requires one High alert. Establish the approved retry obligation after an alert-write failure. See app/calls/NOTES.md:36, D-6365, docs/decisions.md:3262, app/calls/src/pins.rs:334-360. |
| [L-2645](low/L-2645.md) | reliability | D-688/690 leave surrounding whitespace unspecified. Determine the supported configuration input contract. |
| [L-0282](low/L-0282.md) | reliability | SEC-048 requires request attribution. Obtain a sanitized denial-event record for this route. |
| [L-0854](low/L-0854.md) | reliability | Confirm the pinned library’s documented error contract. The attachment supplies no evidence of the claimed failure mode. See app/privacy/src/photos.rs:377, Cargo.toml:85, photos.rs:311-326, app/privacy/src/vault.rs:128-136. |
| [L-0973](low/L-0973.md) | reliability | D-2769/2771/5676 schedule typed provider outcomes. Obtain current T382 coverage distinguishing those outcomes from generic responses. See app/portals/NOTES.md:107, app/adapters/src/verify.rs:107-115, app/adapters/src/base.rs:304-321, stand_ins/twilio.py:418-433. |
| [L-1241](low/L-1241.md) | reliability | Distinguish the ten-minute challenge lifetime from the date its stored record must be deleted. See SEC-055, D-3294, PRIV-007, docs/spec/security.md:59. |
| [L-1298](low/L-1298.md) | reliability | D-4387 acknowledges later inbound activity. Clarify CON-022 ordering for arrivals committed after the purge. L-0940 concerns separate records. |
| [L-2274](low/L-2274.md) | reliability | Clarify whether TXT-014/015 require callback fallback when an address disappears after queueing. |
| [L-2562](low/L-2562.md) | reliability | Obtain the provider’s written call-creation retry guarantee. Sending an idempotency key alone does not establish its effect. See SEC-018, docs/spec/security.md:22, docs/decisions-current.md:549, D-847. |
| [L-2784](low/L-2784.md) | reliability | D-4072 specifies mailbox confirmation. Establish the supported recovery path after settlement failure given persisted completion state. |
| [L-0277](low/L-0277.md) | performance | SEC-010(c) and D-3028 specify results. Establish cost and workload within supported request limits. |
| [L-1177](low/L-1177.md) | quality | Set retention, purge authority and clock for PIN call and attempt records. See D-2092, PRIV-007, PRIV-009, migrations/0151_calls_pins_attempts.sql:16–17. |
| [L-2652](low/L-2652.md) | quality | D-1309 specifies an origin. Obtain approved evidence of public URL configuration compliance. |
| [L-0308](low/L-0308.md) | quality | D-5806 requires five masked sections. Obtain coverage mapping for the remaining sections before concluding assertions are absent. See app/portals/NOTES.md:460, D-5399, D-5805, D-5806. |
| [L-0309](low/L-0309.md) | quality | D-5750 requires link-only confirmation. Establish equivalent negative coverage across existing suites. No runtime defect demonstrated. See D-5748, D-5750, app/portals/NOTES.md:456–457, docs/decisions.md:2937. |

## info (3)

| Finding | Hermes category | Evidence and open question |
| --- | --- | --- |
| [L-0040](info/L-0040.md) | security | SEC-010 requires repeated-key refusal. Confirm the affected form’s decoder contract and its own wire-format coverage before merging any route-specific changes. |
| [L-0123](info/L-0123.md) | reliability | Decide what the acknowledgement must say when the request is recorded but delivery fails. See D-1936, docs/decisions.md:1358, app/portals/NOTES.md:147-148, D-1937. |
| [L-1531](info/L-1531.md) | quality | D-5410/5444 require strict processing. Obtain route-level wire-format assertion coverage before calling the shared helper inadequate. See SEC-010, docs/spec/security.md:14, app/server/NOTES.md:319, docs/decisions.md:2783. |
