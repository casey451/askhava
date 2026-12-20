# Laftly | Questions for Claude Fable

Please answer the 460 outstanding evidence requests for [casey451/askhava](https://github.com/casey451/askhava). Return a Markdown decision record. Do not change software, tests, migrations or repository files.

[Medium · 123](#medium) · [Low · 320](#low) · [Informational · 17](#informational) · [Prior log](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/log.csv) · [Review method](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/second-pass.md)

## What to return

1. Work in order within each section. Start with the specific decision or missing fact in each entry. Treat the earlier notes as leads. All 460 are UNSURE. Entry headings reproduce unverified Hermes titles. Treat them as allegations.
2. Cite the controlling decision, requirement or provider contract with revision and line numbers. Distinguish intended behavior from what the current main branch establishes. Identify superseded rules. For ordinary software questions compare the original citation, callers, constraints and existing tests. Record the main SHA you actually reviewed.
3. Use one answer for genuinely shared rules and list every affected ID. Give a separate disposition for each ID. A shared policy alone does not make two defects duplicates.
4. For security-sensitive matters use only established defensive documentation, approved settings, existing remediation records and redacted evidence. Give defensive recommendations only. Leave unverified security claims open. Do not probe systems, develop exploits or request credentials, personal data or raw production logs.
5. If a source is inaccessible, identify it. For missing business decisions, list the viable choices and the consequence of each. For deployment or runtime questions, name the smallest sanitized record that would settle the issue. Never invent policy or claim an unobserved result.

## Answer format

- **ID and verdict** — VALID, ALREADY_FIXED, NOT_A_BUG, DUPLICATE with primary ID, or UNSURE. Include confidence and reviewed severity.
- **Answer** — Give the specific rule, value, point in time, supported configuration or required outcome.
- **Evidence** — Cite sources, revisions and relevant lines. Explain any conflicting evidence. Distinguish existing test coverage from execution.
- **Consequence** — Compare required and established behavior. For a confirmed defect give the smallest correction, files affected, implications and regression objective. Otherwise give the reason for closure or the precise remaining dependency.

## Reading the entries

The [review snapshot](https://github.com/casey451/askhava/blob/96a52a5b760a1a9e1c0393aad98321a47f13a1bd/docs/decisions.md) used main 96a52a5b760a1a9e1c0393aad98321a47f13a1bd. Report links point to 9fbdef3d84ef3bb2a235ca1427970a17289788e5. Each source link opens the original Hermes citation. Priority is the original queue position. The 308 security-category entries and 152 other entries include questions about policy, deployment and evidence. Apply the defensive limits across all categories.

## Medium

### L-0103 · Database acquisition failure bypasses per-contact send throttling

**Answer needed** — Can delivery proceed without affirmative admission during a database outage?

**Review notes** — docs/spec/security.md:18 requires per-phone and per-IP limits. app/server/NOTES.md:287,314 documents admission before sending.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0103.md) · [app/server/src/homeowner_portal.rs#L344](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L344) · security · priority 5

### L-0796 · ReleaseMint::mint does not bind contact_id to pick_id, and read_for_release trusts it unchecked

**Answer needed** — Who certifies contact ownership before minting?

**Review notes** — docs/decisions-current.md:682,773 separates clearing and minting. app/payments/NOTES.md:102–103 establishes business/job association. app/privacy/NOTES.md:37 binds the read to the proof.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0796.md) · [app/privacy/src/api.rs#L143](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/api.rs#L143) · security · priority 9

### L-0872 · OptOutOnly emails can modify remembered homeowner names

**Answer needed** — Are durable name updates excluded from restricted processing?

**Review notes** — docs/spec/privacy.md:30 expressly prohibits failed-authentication email from changing data except opt-out. app/privacy/NOTES.md:52,67 distinguishes remembered names and restricted mail.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0872.md) · [app/privacy/src/reader.rs#L243](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/reader.rs#L243) · security · priority 10

### L-0896 · Spelled 'at' before a literal domain cuts only one local-part label, leaking the rest

**Answer needed** — Does approved coverage require complete removal of mixed-format addresses?

**Review notes** — docs/spec/ai.md:6,24 requires email removal including spelled forms and defines corpus recall. app/privacy/NOTES.md:45 confirms the policy.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0896.md) · [app/privacy/src/scrub.rs#L1062](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/scrub.rs#L1062) · security · priority 12

### L-0919 · read and read_audited ignore grant.fields, so the grant does not limit which columns open

**Answer needed** — Is field eligibility consistently applied across every approved read path?

**Review notes** — app/privacy/NOTES.md:37,72 specifies grants for reader, purpose and fields. Line 174 documents narrowed release fields and vault_phone_grant_review.rs.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0919.md) · [app/privacy/src/vault.rs#L652](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/vault.rs#L652) · security · priority 15

### L-1184 · No row-level security on a per-member security switch; tenant isolation rests entirely on app WHERE clauses

**Answer needed** — Does the isolation policy require an additional database boundary?

**Review notes** — docs/spec/security.md:31 and app/portals/NOTES.md:42,161,415 specify personal shared-inbox settings, step-up and fresh Confirm codes. No documented mandate for database row-level security found.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1184.md) · [migrations/0148_portals_shared_inbox.sql#L16](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0148_portals_shared_inbox.sql#L16) · security · priority 17

### L-1232 · Row-level security is not enabled on payments.charge_three_ds

**Answer needed** — Which additional readers, if any, are approved?

**Review notes** — app/payments/NOTES.md:150–151,173,361–367 specifies append-only pick authentication evidence, three_ds_record.rs and the dispute handler. No database row-policy mandate found.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1232.md) · [migrations/0172_payments_three_ds.sql#L7](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0172_payments_three_ds.sql#L7) · security · priority 18

### L-1320 · Consent's line_id has no foreign key to its business's staff_phone row, so per-number consent can point at another business's line

**Answer needed** — Does policy require business-to-line integrity independently of the application, including after unlinking?

**Review notes** — app/businesses/NOTES.md:312–315,369 documents member and phone locks, number-version matching, preserved historical versions and phone_change_consent.rs.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1320.md) · [migrations/0204_businesses_consent_per_number.sql#L19](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0204_businesses_consent_per_number.sql#L19) · security · priority 19

### L-1403 · Served category list uses the stored switch, but sign_up validates only against the file map

**Answer needed** — Does served acceptance independently revalidate the stored switch at submission?

**Review notes** — docs/spec/licensing.md:6,50 and app/businesses/NOTES.md:88,257–258 explicitly distinguish stored category presentation and file-based sign-up checks.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1403.md) · [app/businesses/src/signup.rs#L130](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/signup.rs#L130) · security · priority 20

### L-1425 · Unbound share tick never expires and cannot be withdrawn

**Answer needed** — Unbound expiry and withdrawal rules — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — docs/spec/quotes-pick.md:21,26,53 and app/picks/NOTES.md:112,223–225 require a tick on final Pick, browser and quote binding, and logging with the pick. Unbound expiry and withdrawal rules remain unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1425.md) · [app/picks/src/share_consent.rs#L61](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/picks/src/share_consent.rs#L61) · security · priority 21

### L-1772 · No association check between answer.conversation and narrowing target job

**Answer needed** — Does the narrowing writer independently require the target job to belong to the answering conversation?

**Review notes** — app/intake/NOTES.md:284,313,431,547 documents bank_turn, per-job answer storage and job_request_resolution.rs.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1772.md) · [app/intake/src/order.rs#L209](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/order.rs#L209) · security · priority 22

### L-1773 · Stateless vault_name and NameMemory in keep_words drop prior conversation names

**Answer needed** — Does every supported keep_words caller receive that same contextual scrub?

**Review notes** — app/privacy/NOTES.md:8–9,52 expressly requires prior stated names in read_inbound_for. app/intake/NOTES.md:411,515 documents replay and EDIT coverage.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1773.md) · [app/intake/src/order.rs#L187](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/order.rs#L187) · security · priority 23

### L-1939 · verified_page accepts a session key with no age limit and no verified_at check

**Answer needed** — Which page reads require renewed verification?

**Review notes** — app/intake/NOTES.md:531–533 distinguishes a ten-minute code challenge and 24-hour verified POST admission. app/site/NOTES.md:95 documents chat and photo POST admission.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1939.md) · [app/intake/src/web_dispatch.rs#L133](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/web_dispatch.rs#L133) · security · priority 25

### L-2108 · Notice/template mismatch bypasses confirmed update-address routing

**Answer needed** — Is that pairing required of every authorized producer?

**Review notes** — messaging/NOTES.md:286–288 documents paired Notice::Update and update-prefixed templates, current-address validation and update_email_sends.rs.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2108.md) · [app/messaging/src/email.rs#L220](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/email.rs#L220) · security · priority 27

### L-2175 · may_carry and launch_channel are advisory only; nothing in mode.rs's send path enforces them

**Answer needed** — Which launch operation ensures the effective line and template policy?

**Review notes** — docs/decisions-current.md:526,574 restricts toll-free fallback to approved homeowner use. messaging/NOTES.md:101,168,190–191 separates channel configuration from line switches.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2175.md) · [app/messaging/src/mode.rs#L475](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/mode.rs#L475) · security · priority 28

### L-2259 · Body cut skips unsent rows in statuses other than queued/sending, so their bodies outlive 30 days

**Answer needed** — Does every terminal failure remove content?

**Review notes** — messaging/NOTES.md:12,16,18,63,82 documents body-free expired, unknown, sent, blocked and age-cut rows. :20,62 does not specify body handling for independent retry exhaustion.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2259.md) · [app/messaging/src/retention.rs#L129](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/retention.rs#L129) · security · priority 29

### L-2612 · Privacy-policy selection has no deterministic tie-breaker

**Answer needed** — Which is authoritative?

**Review notes** — ai/NOTES.md:15,20,48,59 requires current wording and rejects duplicate versions. The policy day rule does not specify precedence for different versions effective together.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2612.md) · [app/ai/src/switch.rs#L108](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/ai/src/switch.rs#L108) · security · priority 30

### L-2846 · Approval binds to the number by timestamp only, not by the number itself

**Answer needed** — Is number_set_at guaranteed unique per change?

**Review notes** — businesses/NOTES.md:309 and portals/NOTES.md:416,492 explicitly associate approval with line and shown number_set_at. businesses/NOTES.md:312 separately defines number_version for consent.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2846.md) · [app/businesses/src/phone_approval.rs#L47](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/phone_approval.rs#L47) · security · priority 31

### L-2867 · Main-phone authorization is vulnerable to a TOCTOU race

**Answer needed** — When must main-phone authority remain current?

**Review notes** — docs/decisions-current.md:228 requires a main-phone LINK reply. businesses/NOTES.md:296 documents transactional linking and link_reply.rs. The advisory lock described concerns refusal counts.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2867.md) · [app/businesses/src/reply_link.rs#L63](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/reply_link.rs#L63) · security · priority 32

### L-2913 · Re-tick after the pick can end the pre-pick live tick and dodge the charge

**Answer needed** — Does a later replacement preserve the authorization effective at pick time?

**Review notes** — docs/spec/quotes-pick.md:52 permits withdrawal until pick time. quotes/NOTES.md:96 describes replacement of live ticks. picks/NOTES.md:114 excludes later ticks.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2913.md) · [app/quotes/src/auto_confirm_box.rs#L112](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/quotes/src/auto_confirm_box.rs#L112) · security · priority 33

### L-2917 · Concurrent untick can miss a replacement live tick

**Answer needed** — Which version does withdrawal target?

**Review notes** — quotes/NOTES.md:44,96,183 defines one live tick, replacement and authorized withdrawal. docs/spec/quotes-pick.md:52 defines the cutoff but not concurrent preference ordering.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2917.md) · [app/quotes/src/auto_confirm_box.rs#L167](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/quotes/src/auto_confirm_box.rs#L167) · security · priority 34

### L-0882 · Articles and possessives in the common-words list let a name after them pass unscrubbed

**Answer needed** — Does the approved corpus cover names following common introductory words?

**Review notes** — docs/decisions-current.md:99 permits contextual uncommon-word matching with 99% corpus coverage. privacy/NOTES.md:45–47 documents first-word exceptions.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0882.md) · [app/privacy/src/scrub.rs#L33](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/scrub.rs#L33) · security · priority 37

### L-1618 · send_approved loads stored_card by job and digest without checking conversation ownership

**Answer needed** — What documented invariant binds the conversation to that approved job?

**Review notes** — intake/NOTES.md:37,107,187–189 describes per-job approval and digest. :213–215 describes consent, SAFE and job-lock controls. docs/decisions-current.md:332 requires current approval.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1618.md) · [app/intake/src/cards_out.rs#L265](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/cards_out.rs#L265) · security · priority 39

### L-0032 · Base URL checked after stand-in default selection but key_name misused; http allowed for Stripe API in non-live

**Answer needed** — Permitted non-live transports for departure with real test accounts versus stand-ins — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — core/NOTES.md:41,131 and docs/decisions.md:748 describe environment safeguards. Permitted non-live transports for departure with real test accounts versus stand-ins remain undocumented.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0032.md) · [app/server/src/business_leave_routes.rs#L137](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/business_leave_routes.rs#L137) · security · priority 44

### L-0800 · read_released opens any contact for any business session; no pick, release or tenant binding

**Answer needed** — Approved consumers of this boundary — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions-current.md:458 assigns release checks to picks::api::released_view. docs/decisions.md:1333,1335 specifies actor audits and purge refusal. Approved consumers of this boundary remain unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0800.md) · [app/privacy/src/api.rs#L563](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/api.rs#L563) · security · priority 45

### L-0201 · Send failure turns the sign-in form into an account-existence oracle

**Answer needed** — What user-facing response does the sign-in policy require after an admitted email fails to send?

**Review notes** — docs/decisions-current.md:683 requires a uniform screen. docs/decisions.md:1714,2092 covers refusal and lookup errors. Missing evidence concerns post-admission mail failures.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0201.md) · [app/portals/src/business_auth.rs#L731](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_auth.rs#L731) · security · priority 47

### L-0206 · Code tries are capped per link, but the Verify code is bound to the destination, not the link

**Answer needed** — Does the provider contract count a verification challenge per destination, link or another unit, and how does that align with the approved attempt budget?

**Review notes** — docs/decisions-current.md:701,708 sets local limits. docs/decisions.md:2092 describes business admission before Verify. Provider challenge identity relative to local links remains unestablished.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0206.md) · [app/portals/src/business_auth.rs#L1027](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_auth.rs#L1027) · security · priority 49

### L-0238 · Verify approval is not bound to the pick or purpose whose local try was reserved

**Answer needed** — Which completed decision or release record establishes the approved purpose and pick association for verification?

**Review notes** — docs/decisions.md:3305 D-6435 covers purpose, pick and actor proofs and confirm_code_pick_binding.rs. Provider identity is assigned to T939. Lines 3453–3454 describe plans without completion evidence.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0238.md) · [app/portals/src/confirm_pay.rs#L629](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/confirm_pay.rs#L629) · security · priority 50

### L-0253 · Concurrent first-card saves can bypass step-up authentication

**Answer needed** — Concurrent first-save precedence — Which operation takes precedence and what final state is required?

**Review notes** — docs/decisions.md:3228 requires step-up for a different card. portals/NOTES.md:450 covers session freshness. Concurrent first-save precedence is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0253.md) · [app/portals/src/confirm_pay.rs#L2101](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/confirm_pay.rs#L2101) · security · priority 51

### L-0267 · Resend texts codes for already-answered requests and has no rate limit, so each challenge re-open adds guesses and SMS cost

**Answer needed** — Resend eligibility after fulfillment and delivery budget — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — portals/NOTES.md:148,152–153,307 restricts confirmation to unanswered requests and retains attempts on challenge reuse. Resend eligibility after fulfillment and delivery budget remain unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0267.md) · [app/portals/src/data_download.rs#L217](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/data_download.rs#L217) · security · priority 53

### L-0314 · Full link URL with the bearer token is persisted in the email outbox, contradicting 'never stored'

**Answer needed** — Does the storage prohibition include queued delivery copies, and when must they be removed?

**Review notes** — app/portals/NOTES.md:456–457 documents single-use links, expiry and data_request_opted_out.rs. docs/spec/security.md:41 covers reproducible issuance. Neither specifies permitted lifetime of delivery copies.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0314.md) · [app/portals/src/data_request_link.rs#L128](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/data_request_link.rs#L128) · security · priority 54

### L-0387 · Failed code sends can be re-reserved without limit or backoff

**Answer needed** — The applicable failed-send budget — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — app/portals/NOTES.md:116–119 explicitly allows another press following failed business delivery, distinct from homeowner challenges. docs/spec/security.md:18 requires general send limits. The applicable failed-send budget is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0387.md) · [app/portals/src/models.rs#L124](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/models.rs#L124) · security · priority 57

### L-0393 · TOTP secrets stored without application-layer encryption

**Answer needed** — Which storage layer must protect enrolled factors, and what redacted attestation documents compliance?

**Review notes** — docs/spec/security.md:9,11,47 and app/portals/NOTES.md:141 specify factors, recovery and freshness. They do not establish the required storage protection layer or effective infrastructure controls.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0393.md) · [app/portals/src/models.rs#L342](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/models.rs#L342) · security · priority 58

### L-0439 · Password change does not re-check that the session is still live inside its transaction

**Answer needed** — Which event takes precedence when session revocation overlaps a password change?

**Review notes** — docs/spec/security.md:47 establishes invalidation and session freshness. app/portals/NOTES.md:142,269 describes password changes ending other sessions. Neither resolves ordering when session revocation and maintenance overlap.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0439.md) · [app/portals/src/owner_auth.rs#L734](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_auth.rs#L734) · security · priority 60

### L-0474 · Owner refund audit row is written for Blocked or no-op outcomes and deduplicated per pick, so it does not record what happened

**Answer needed** — Is the refund audit unit a press, a pick or a successful change, and how should blocked and repeated actions be represented?

**Review notes** — app/portals/NOTES.md:364 explicitly documents request_refund followed by audit_once per pick and owner_refund.rs. docs/spec/security.md:10 requires every owner action logged. Whether repeat or blocked presses are distinct actions remains unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0474.md) · [app/portals/src/owner_portal.rs#L860](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_portal.rs#L860) · security · priority 61

### L-0486 · Default client-IP policy trusts an unverified request header

**Answer needed** — Which approved deployment record identifies the authoritative client address source and trust boundary?

**Review notes** — app/server/NOTES.md:242 documents configured client policy in served page picks. docs/spec/security.md:44 assigns effective header verification to deployment under OPS-050. The target deployment record remains unavailable.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0486.md) · [app/portals/src/pick_flow.rs#L340](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/pick_flow.rs#L340) · security · priority 62

### L-0566 · Ownership check runs outside record's transaction and lock (TOCTOU)

**Answer needed** — The effect of concurrent membership changes — Which operation takes precedence and what final state is required?

**Review notes** — docs/architecture/02-businesses.md:14 requires the member’s linked phones. app/portals/NOTES.md:468 and businesses/NOTES.md:312 document number-version checks. The effect of concurrent membership changes remains unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0566.md) · [app/portals/src/text_consent_page.rs#L188](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/text_consent_page.rs#L188) · security · priority 63

### L-0652 · Claims cover only keys recorded before the win, so a concurrently recorded shared key allows a second win

**Answer needed** — Concurrent registration versus award ordering — Which operation takes precedence and what final state is required?

**Review notes** — app/payments/NOTES.md:83–84 explicitly requires keys learned after a win to be claimed and describes concurrent claim rollback. Line 193 cites free_wins.rs. docs/decisions-current.md:384 confirms D-1422. Concurrent registration versus award ordering remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0652.md) · [app/payments/src/free_wins.rs#L354](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/payments/src/free_wins.rs#L354) · security · priority 65

### L-0792 · CarrierSafety exemption accepts nonexistent requests

**Answer needed** — Missing request context — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — app/intake/NOTES.md:352,416,521 limits CarrierSafety to initial carrier workflows and describes an existing web-only request in consent_per_request.rs and guarded_enqueue.rs. Missing request context is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0792.md) · [app/intake/src/consent_guard.rs#L67](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/consent_guard.rs#L67) · security · priority 68

### L-0821 · Seal binds only the movable row ID, not the contact or the table, so a relocated ciphertext still opens

**Answer needed** — Current context guarantees — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions.md:3269 D-5956(4) explicitly records a limitation of row-scoped protection. D-7422 at :3860 addresses rotation. app/privacy/NOTES.md:170–172 documents contact-specific access. Current context guarantees remain unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0821.md) · [app/privacy/src/conversation_email.rs#L231](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/conversation_email.rs#L231) · security · priority 70

### L-0834 · Successful media fetch can bypass provider deletion on photo-cleaning errors

**Answer needed** — The exact preparation-error handoff — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — app/intake/NOTES.md:349–351,426 documents no-outcome final discard, retries and durable deletion tracking. docs/decisions.md:2986 D-5843 names fetch and storage failures. The exact preparation-error handoff is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0834.md) · [app/privacy/src/media_fetch.rs#L213](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/media_fetch.rs#L213) · security · priority 72

### L-0976 · next_page_uri root check bypassable with percent-encoded dot segments

**Answer needed** — Final normalized destination enforcement — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions.md:2568 D-4841 limits continuation requests to the configured host and account path. app/adapters/NOTES.md:89–90 documents the page cap and destination checks. Final normalized destination enforcement is unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0976.md) · [app/adapters/src/sms_list.rs#L121](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/sms_list.rs#L121) · security · priority 82

### L-0987 · App role keeps DELETE on ops.alert, so raised alerts can be erased rather than resolved

**Answer needed** — Required alert deletion authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — app/ops/NOTES.md:12,22,30,62 distinguishes append-only audit and switch history from alerts resolved by acknowledgement. docs/decisions.md:1122 D-1520 says changed defaults leave existing grants intact. Required alert deletion authority remains unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0987.md) · [migrations/0021_ops_audit.sql#L14](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0021_ops_audit.sql#L14) · security · priority 83

### L-0990 · App role gets full write access to every catalog table, including loader-only and reviewed-only data

**Answer needed** — The approved loader and runtime roles for original tables — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — app/catalog/NOTES.md:11–12 distinguishes restricted market columns from the original category and rule tables. docs/decisions.md:1122,1196 documents narrower defaults without retroactive grant changes. The approved loader and runtime roles for original tables remain unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0990.md) · [migrations/0027_catalog_module.sql#L13](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0027_catalog_module.sql#L13) · security · priority 84

### L-1051 · Unrestricted UPDATE lets the app rewrite business_id/mailbox_id of audit rows

**Answer needed** — Permitted business reassignment — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — app/businesses/NOTES.md:51–52,174–175 identifies mutable team membership with separate audit rows. Lines 111–112,353 authorize controlled mailbox changes. docs/decisions.md:1122 leaves existing table grants unchanged. Permitted business reassignment remains undefined.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1051.md) · [migrations/0056_businesses_team_members.sql#L44](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0056_businesses_team_members.sql#L44) · security · priority 86

### L-1080 · Payment method can reference another business's authorization

**Answer needed** — Same-business ownership enforcement across all authorized writers — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — app/payments/NOTES.md:16,259,379,402 documents atomic save_card acceptance and card storage from Confirm. docs/decisions.md:1103 restricts later method updates to removal. Same-business ownership enforcement across all authorized writers remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1080.md) · [migrations/0093_payments_customers_cards.sql#L31](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0093_payments_customers_cards.sql#L31) · security · priority 88

### L-1102 · Refund status can move backward; no transition guard in schema

**Answer needed** — Which refund transitions are final, and does the requirement assign enforcement to the database or the writer?

**Review notes** — app/payments/NOTES.md:138–141 explicitly permits provider failures or cancellations after success, requires compensating ledger entries and serializes refund writes. Line 422 names refund_reread_state.rs. Whether database-level transition enforcement is required remains open.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1102.md) · [migrations/0102_payments_refunds_disputes.sql#L38](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0102_payments_refunds_disputes.sql#L38) · security · priority 90

### L-1104 · Dispute evidence submission can be cleared or reattributed

**Answer needed** — Storage-level correction authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — docs/decisions.md:2439,2448 D-4534 and D-4481 document locked owner submission, pick association, single audit and AlreadyIn handling. app/payments/NOTES.md:121–122 separates owner and automatic submission. Storage-level correction authority remains unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1104.md) · [migrations/0102_payments_refunds_disputes.sql#L39](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0102_payments_refunds_disputes.sql#L39) · security · priority 91

### L-1138 · No way to revoke a leaked photo link before expiry

**Answer needed** — Individual revocation before expiry — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — docs/spec/security.md:41 SEC-037 expressly requires individual photo-link reissue or revocation. privacy/NOTES.md:15,20,56 describes expiry and purge authority. Individual revocation before expiry remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1138.md) · [migrations/0125_privacy_photos.sql#L19](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0125_privacy_photos.sql#L19) · security · priority 95

### L-1151 · portals.owner_session foreign key does not constrain session realm to owner

**Answer needed** — The approved enforcement boundary for stored associations — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — docs/spec/security.md:50 assigns realm proof creation to matching extractors. portals/NOTES.md:79,142 covers owner proofs and expiry. The approved enforcement boundary for stored associations is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1151.md) · [migrations/0135_portals_owner_auth.sql#L44](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0135_portals_owner_auth.sql#L44) · security · priority 97

### L-1164 · No constraint tying requested_by to backup_address.business_id

**Answer needed** — Historical requester attribution after changes — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — businesses/NOTES.md:83–84,376 documents owner-or-self authorization and transactional membership checks under L-2698. Historical requester attribution after changes remains unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1164.md) · [migrations/0145_email_reliability.sql#L30](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0145_email_reliability.sql#L30) · security · priority 99

### L-1176 · Rotating ID_SECRET resets every caller's daily PIN-try count

**Answer needed** — Must the daily caller budget survive identifier rotation, and when may that accounting restart?

**Review notes** — docs/decisions-current.md:473 requires daily caller accounting. docs/spec/privacy.md:28 addresses rotation without specifying continuity of that daily accounting.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1176.md) · [migrations/0151_calls_pins_attempts.sql#L25](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0151_calls_pins_attempts.sql#L25) · security · priority 101

### L-1190 · Unticked authorization records can be reactivated

**Answer needed** — Is withdrawal final for the same authorization record across all approved writers, or may a fresh grant reuse it?

**Review notes** — quotes/NOTES.md:44,96,181,187 specifies one live authorization, stamped withdrawal and invalidation. No evidence establishing finality for all approved writers.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1190.md) · [migrations/0156_quotes_auto_confirm.sql#L32](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0156_quotes_auto_confirm.sql#L32) · security · priority 102

### L-1219 · Unrestricted UPDATE on code_try.outcome lets a recorded try be rewritten, including wrong to right

**Answer needed** — Approved corrections to completed outcomes — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:31,117 distinguishes reserved, correct, incorrect and abandoned outcomes. docs/decisions-current.md:685 requires prior admission. Approved corrections to completed outcomes are unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1219.md) · [migrations/0167_portals_code_tries.sql#L34](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0167_portals_code_tries.sql#L34) · security · priority 104

### L-1220 · Unrestricted UPDATE on code_send allows a 'sent' send to be retaken, breaking the one-send invariant

**Answer needed** — Single successful delivery across all writers — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:31,116 permits new, failed and stale-pending reservations. Single successful delivery across all writers remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1220.md) · [migrations/0167_portals_code_tries.sql#L31](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0167_portals_code_tries.sql#L31) · security · priority 105

### L-1240 · Column UPDATE grant lets the app lower tries or clear used_at; no CHECK enforces the stated invariants

**Answer needed** — Which approved control guarantees attempt and consumption finality for every authorized writer?

**Review notes** — docs/spec/security.md:59 and portals/NOTES.md:152–154,221 require preserved attempts and single use. No conclusive finality evidence for every approved writer.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1240.md) · [migrations/0176_portals_code_challenge.sql#L28](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0176_portals_code_challenge.sql#L28) · security · priority 107

### L-1246 · New terminal states do not enforce message-body deletion

**Answer needed** — Which expiration states require immediate message removal and which permit scheduled cleanup?

**Review notes** — messaging/NOTES.md:201–202 requires unknown and expired states without bodies. Line 63 covers unknown. Scheduled cutoff :82 does not settle immediate removal for every expiration.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1246.md) · [migrations/0182_messaging_outbox_not_before.sql#L26](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0182_messaging_outbox_not_before.sql#L26) · security · priority 108

### L-1287 · Purge guard checks one contact but deletes by unrelated caller-supplied digests

**Answer needed** — Contact association across cleanup entry points — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — intake/NOTES.md:328 derives per-number keys and defers keyless contacts. messaging/NOTES.md:242,253,309 documents transactional cleanup. Contact association across cleanup entry points remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1287.md) · [migrations/0195_messaging_consent_purge.sql#L58](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0195_messaging_consent_purge.sql#L58) · security · priority 110

### L-1290 · Table-wide UPDATE grant on help_request exceeds the stated scope

**Answer needed** — Permitted request identity changes — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — ops/NOTES.md:67–68 identifies one help-request writer and transactional joins. core/NOTES.md:70,74 requires explicit wider grants. Permitted request identity changes remain unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1290.md) · [migrations/0194_help_requests.sql#L23](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0194_help_requests.sql#L23) · security · priority 111

### L-1353 · Ciphertext not bound to contact_id; granted UPDATE lets a row be re-pointed at another contact

**Answer needed** — Who may change the association after creation — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — app/privacy/NOTES.md:170–172,200–201 describes one address per contact, own-message capture and audited readers. Who may change the association after creation remains unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1353.md) · [migrations/0218_privacy_conversation_email.sql#L17](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0218_privacy_conversation_email.sql#L17) · security · priority 112

### L-1363 · Client IP configuration permits the prohibited X-Forwarded-For header

**Answer needed** — What approved configuration validation record identifies permitted client address headers?

**Review notes** — docs/spec/security.md:44 SEC-040 requires a measured edge-overwritten client address. app/core/NOTES.md:26,47 explicitly excludes X-Forwarded-For. The approved configuration validation record is missing.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1363.md) · [app/core/src/rate_limit.rs#L142](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/rate_limit.rs#L142) · security · priority 113

### L-1364 · CF-Connecting-IP can bypass the Cloudflare trust restrictions

**Answer needed** — Does every supported deployment enforce both conditions?

**Review notes** — docs/spec/security.md:44 and app/core/NOTES.md:47 require both approved proxy status and Cloudflare network provenance. docs/architecture/02-server.md:7 names the chat consumer.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1364.md) · [app/core/src/rate_limit.rs#L142](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/rate_limit.rs#L142) · security · priority 114

### L-1365 · ASKHAVA_CLIENT_IP_HEADER=cf-connecting-ip bypasses the proxied-host and Cloudflare-range gate

**Answer needed** — Which documented normalization policy governs configuration names under SEC-040?

**Review notes** — app/core/NOTES.md:26,47 and app/server/NOTES.md:242 document a shared edge policy. SEC-040 in docs/spec/security.md:44 does not describe configuration name normalization.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1365.md) · [app/core/src/rate_limit.rs#L142](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/rate_limit.rs#L142) · security · priority 115

### L-1370 · Per-IP buckets key IPv6 on the full /128, so address rotation bypasses every per-IP limit

**Answer needed** — Does the approved IPv6 accounting unit represent a single address or a prefix, and which policy sets it?

**Review notes** — docs/spec/security.md:18,44 specifies per-IP limits. app/core/NOTES.md:85–87 documents additional phone, account and global counters. No IPv6 prefix grouping requirement was identified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1370.md) · [app/core/src/rate_limit.rs#L198](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/rate_limit.rs#L198) · security · priority 116

### L-1386 · Sign-up hold fails open when no check row exists

**Answer needed** — What independent proof covers a missing check?

**Review notes** — app/businesses/NOTES.md:223 explicitly documents D-1846 no-check-row treatment. app/server/NOTES.md:218 says an admission refusal does not start a check. docs/spec/businesses.md:44 requires verification before activation.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1386.md) · [app/businesses/src/email_verification.rs#L182](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/email_verification.rs#L182) · security · priority 117

### L-1392 · Mailbox ownership check is vulnerable to a concurrent mailbox move

**Answer needed** — Has D-3177 been superseded?

**Review notes** — app/businesses/NOTES.md:161 records D-3177 concerning concurrent main and backup changes. Line 376 describes a membership lock for L-2698 rather than a documented mailbox ownership decision.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1392.md) · [app/businesses/src/email_verification.rs#L411](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/email_verification.rs#L411) · security · priority 118

### L-1400 · Removed businesses are not excluded from eligible texting lines

**Answer needed** — Is the same decision required immediately before code delivery?

**Review notes** — app/businesses/NOTES.md:299,363 and app/portals/NOTES.md:477,500 document account-level exclusion from sign-in links and principals. app/server/NOTES.md:389 separately names member_code_to.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1400.md) · [app/businesses/src/sign_in_lines.rs#L60](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/sign_in_lines.rs#L60) · security · priority 119

### L-1401 · Consent check skips may_text's removed-business condition

**Answer needed** — Which account check governs pending sign-in texts?

**Review notes** — app/businesses/NOTES.md:336,361 distinguishes current-number consent from the removed-business rule in may_text. app/portals/NOTES.md:477 documents separate sign-in gates.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1401.md) · [app/businesses/src/sign_in_lines.rs#L57](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/sign_in_lines.rs#L57) · security · priority 120

### L-1613 · Any 'por'/'a'/'de' right after a level suppresses a student statement

**Answer needed** — Under INT-038, which Spanish preposition contexts distinguish a student statement from a reference to a location?

**Review notes** — D-7415 docs/decisions.md:3852 narrows the Spanish errand exception but explicitly leaves another preposition unchanged. docs/for-casey-review.md:4000 resolves courtesy phrases only. Remaining preposition contexts still require an INT-038 language decision.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1613.md) · [app/intake/src/age_school.rs#L416](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/age_school.rs#L416) · security · priority 123

### L-1638 · Request-open check runs before the homeowner lock and is never re-checked (TOCTOU with the under-18 stop)

**Answer needed** — Does every job-opening path also revalidate current open status after waiting?

**Review notes** — app/intake/NOTES.md:137,419,542 describes request creation locks, underage closure and page ZIP revalidation.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1638.md) · [app/intake/src/conversation.rs#L137](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/conversation.rs#L137) · security · priority 125

### L-1643 · Retention calculation uses PostgreSQL transaction-start time

**Answer needed** — Which instant controls when work spans the cutoff?

**Review notes** — app/intake/NOTES.md:54 specifies the later of supplied time and database now for the 180-day address rule. Line 137 describes retention coordination.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1643.md) · [app/intake/src/conversation.rs#L864](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/conversation.rs#L864) · security · priority 126

### L-1916 · Missing conversation-to-job ownership check in show_card

**Answer needed** — Does the same association rule govern preview storage and display?

**Review notes** — app/intake/NOTES.md:184–187 documents the gated preview. Lines 430–431 establish job resolution for text delivery.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1916.md) · [app/intake/src/summary_step.rs#L170](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/summary_step.rs#L170) · security · priority 132

### L-1917 · Missing conversation-to-job ownership check in answer_card

**Answer needed** — Which documented gate verifies that the acting conversation owns the current preview?

**Review notes** — app/intake/NOTES.md:187,287,441–443 describes job-keyed shown state, EDIT and SEND handling, and timer behavior.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1917.md) · [app/intake/src/summary_step.rs#L233](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/summary_step.rs#L233) · security · priority 133

### L-1935 · Code-guess limit is per session, not per number, so new sessions can multiply guesses

**Answer needed** — Does the approved subject span sessions for one phone?

**Review notes** — docs/spec/security.md:18,59 separates send limits and five checks per purpose-and-subject challenge. app/intake/NOTES.md:531–533 documents session challenges and resend accounting.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1935.md) · [app/intake/src/web_chat.rs#L641](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/web_chat.rs#L641) · security · priority 134

### L-1967 · Unclear rows are never validated, so a typo silently keeps the grant

**Answer needed** — What disposition should a stale catalog reference receive, and who approves retaining an existing grant?

**Review notes** — docs/spec/licensing.md:47 and licensing/NOTES.md:75,116 require excluding unclear entries. No policy for stale catalog references.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1967.md) · [app/licensing/src/class_map.rs#L140](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/licensing/src/class_map.rs#L140) · security · priority 135

### L-1968 · STRUCTURAL_JOB_TYPES is never checked against the catalog, so a rename fails open for R-62

**Answer needed** — Synchronization on catalog revision — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions-current.md:197 and docs/spec/licensing.md:49 exclude structural R-62 coverage. licensing/NOTES.md:56,116 documents the list. Synchronization on catalog revision unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1968.md) · [app/licensing/src/class_map.rs#L29](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/licensing/src/class_map.rs#L29) · security · priority 136

### L-1996 · Permit check on request text misses common phrasings and water heater replacement

**Answer needed** — Does a water heater replacement require an independent text-based permit check or only classification-based handling?

**Review notes** — D-7416 docs/decisions.md:3853 resolves wall and roofing phrases. D-898 at :861 excludes water heater replacement by job type. D-2637 at :1589 also requires wording coverage. Classification does not establish independent text coverage for water heater replacement.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1996.md) · [app/licensing/src/handyman.rs#L48](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/licensing/src/handyman.rs#L48) · security · priority 137

### L-1999 · Hyphenated compounds and unfolded accents bypass the gas, smoke-alarm and sprinkler block

**Answer needed** — Accent handling in the licensing workflow — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-7416 docs/decisions.md:3853 documents hyphen and dash handling and explicitly leaves the gas list unchanged. D-2637 at :1589 requires any wording. Accent handling in the licensing workflow remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1999.md) · [app/licensing/src/handyman.rs#L117](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/licensing/src/handyman.rs#L117) · security · priority 138

### L-2094 · Live quote-page bearer token stored in plaintext in outbox html/plain columns

**Answer needed** — Rendered copy lifetime — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — messaging/NOTES.md:173 covers queued mail. docs/spec/security.md:41 addresses issuance. Rendered copy lifetime unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2094.md) · [app/messaging/src/checkin_email.rs#L227](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/checkin_email.rs#L227) · security · priority 140

### L-2226 · Only a lower time bound: a later or concurrent holder's events under the same phone digest are exported

**Answer needed** — End of ownership after reassignment — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — messaging/NOTES.md:320 and portals/NOTES.md:460 describe export from contact creation. End of ownership after reassignment unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2226.md) · [app/messaging/src/optout_records.rs#L53](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/optout_records.rs#L53) · security · priority 145

### L-2237 · Under-13 purge cannot revive a dead-lettered body-delete task

**Answer needed** — Child deletion recovery — What must persist, be reported or be retried in this case?

**Review notes** — messaging/NOTES.md:85 prescribes a High alert after exhaustion and no requeue. Line 321 covers under_13_purge_complete.rs. Child deletion recovery remains unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2237.md) · [app/messaging/src/purge.rs#L105](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/purge.rs#L105) · security · priority 146

### L-2373 · Key rotation can split the per-phone advisory lock

**Answer needed** — Cross-version coordination — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — calls/NOTES.md:117 documents serialized LINK decisions. privacy/NOTES.md:145,149 covers rotation. Cross-version coordination unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2373.md) · [app/calls/src/link_reply.rs#L105](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/link_reply.rs#L105) · security · priority 149

### L-2398 · Daily PIN-try cap is judged on an unlocked snapshot, so concurrent turns test more than 6 PINs

**Answer needed** — Concurrent admission — Which operation takes precedence and what final state is required?

**Review notes** — docs/spec/calls.md:29 sets limits. calls/NOTES.md:36 covers wrong attempts and duplicate callbacks. Concurrent admission unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2398.md) · [app/calls/src/pins.rs#L339](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/pins.rs#L339) · security · priority 151

### L-2400 · Business ownership is not revalidated under the parent-call lock

**Answer needed** — Mid-call membership changes — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — calls/NOTES.md:156 documents locking and line checks. docs/spec/calls.md:16 defines staff authority. Mid-call membership changes unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2400.md) · [app/calls/src/pins.rs#L582](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/pins.rs#L582) · security · priority 152

### L-2514 · Unbounded vendor response body allocation

**Answer needed** — Vendor budgets — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — adapters/NOTES.md:22,63 caps untrusted fetches. Line 40 describes a separate provider client. Vendor budgets unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2514.md) · [app/adapters/src/base.rs#L341](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/base.rs#L341) · security · priority 156

### L-2515 · Remote HTTP endpoints are permitted for authenticated vendor requests

**Answer needed** — Remote transport enforcement — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/threat-model.md:176 requires vendor TLS. adapters/NOTES.md:24,54 allows HTTP stand-ins. Remote transport enforcement is unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2515.md) · [app/adapters/src/base.rs#L375](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/base.rs#L375) · security · priority 157

### L-2520 · IPv6 special-purpose address ranges incorrectly pass the public-address check

**Answer needed** — Which maintained address registry and version define the required public IPv6 classification?

**Review notes** — docs/spec/security.md:45 and adapters/NOTES.md:22 require public pinned addresses. No maintained IPv6 classification source identified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2520.md) · [app/adapters/src/base.rs#L692](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/base.rs#L692) · security · priority 158

### L-2521 · Deprecated IPv4 6to4 relay range is incorrectly accepted as public

**Answer needed** — Treatment of retired assignments — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions-current.md:669 and adapters/NOTES.md:22 require public destinations. Treatment of retired assignments is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2521.md) · [app/adapters/src/base.rs#L684](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/base.rs#L684) · security · priority 159

### L-2535 · HTTP license responses have no maximum body size

**Answer needed** — Resource ceilings for configured feeds — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — adapters/NOTES.md:11,62–63 distinguishes configured license sources from supplied URLs. Resource ceilings for configured feeds remain unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2535.md) · [app/adapters/src/license_sources.rs#L88](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/license_sources.rs#L88) · security · priority 162

### L-2537 · Non-live stand_in mode accepts the real Resend API as base URL

**Answer needed** — Stand-in host requirements for explicit overrides — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions-current.md:602 restricts live Resend mode. adapters/NOTES.md:87 covers defaults. Stand-in host requirements for explicit overrides are unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2537.md) · [app/adapters/src/resend_config.rs#L69](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/resend_config.rs#L69) · security · priority 163

### L-2540 · Twilio body fully parsed and sorted before any authentication, with no pair-count limit

**Answer needed** — Does an approved processing budget apply to field count independently of body size?

**Review notes** — docs/reviews/2026-11-09-fourth-audit-dispositions.md:14 records body and time limits. adapters/NOTES.md:34 describes sorted fields. No separate field processing budget identified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2540.md) · [app/adapters/src/signatures.rs#L239](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/signatures.rs#L239) · security · priority 164

### L-2541 · check_mac accepts an empty HMAC key, so an empty or bare whsec_ secret disables authentication

**Answer needed** — Provider-specific configuration readiness — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/security.md:6,43,55 and adapters/NOTES.md:34 require startup validation and signed deliveries. Provider-specific configuration readiness remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2541.md) · [app/adapters/src/signatures.rs#L334](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/signatures.rs#L334) · security · priority 165

### L-2547 · Orphaned temporary files keep purged photo bytes and are invisible to the purge sweep

**Answer needed** — Abandoned staging cleanup — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions-current.md:471,476 specifies private staging and orphan deletion. adapters/NOTES.md:37 excludes temporary files from ordinary listing. Abandoned staging cleanup remains undocumented.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2547.md) · [app/adapters/src/storage.rs#L145](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/storage.rs#L145) · security · priority 166

### L-2588 · Unicode-normalized email signs bypass contact detection

**Answer needed** — Ordering across output paths — Which operation takes precedence and what final state is required?

**Review notes** — core/NOTES.md:129 and ai/NOTES.md:25,55,69 specify normalization and marker rejection. Ordering across output paths is unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2588.md) · [app/ai/src/output_checks.rs#L380](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/ai/src/output_checks.rs#L380) · security · priority 168

### L-2640 · clear_frame_vars is never applied to raw_stacktrace, so frame vars there still reach Sentry

**Answer needed** — Approved stack fields — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/privacy.md:21 and core/NOTES.md:49 require PII minimization. docs/decisions-current.md:450 prohibits personal telemetry. Approved stack fields remain unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2640.md) · [app/core/src/logging.rs#L338](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/logging.rs#L338) · security · priority 174

### L-2647 · Backslash authority parsing can bypass live local-host rejection

**Answer needed** — Coverage of the entire configured authority — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — core/NOTES.md:131 documents L-2649 host agreement. Coverage of the entire configured authority remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2647.md) · [app/core/src/settings.rs#L883](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/settings.rs#L883) · security · priority 175

### L-2653 · Dev and CI can bypass live-account isolation when the live allow-list is absent

**Answer needed** — What does the approved isolation policy require when the live account list is absent in development or CI?

**Review notes** — docs/spec/security.md:40 and docs/decisions-current.md:665 name environment account allow-lists. core/NOTES.md:41 does not specify missing-list handling for development and CI.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2653.md) · [app/core/src/settings.rs#L1025](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/settings.rs#L1025) · security · priority 177

### L-2716 · Capability offer can become stale before authorization of saved ticks

**Answer needed** — Initial acceptance revision — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — businesses/NOTES.md:35,62,73,257–258 distinguishes signup and later edits. docs/decisions-current.md:209–210 describes eligibility changes. Initial acceptance revision remains unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2716.md) · [app/businesses/src/capability.rs#L285](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/capability.rs#L285) · security · priority 182

### L-2757 · Email-check conflict updates lack business ownership guards

**Answer needed** — Attribution of repeated results after changes — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — businesses/NOTES.md:234–235 distinguishes member checks and backup requests. Line 141 cites deliverability_check.rs. Attribution of repeated results after changes remains unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2757.md) · [app/businesses/src/deliverability_check.rs#L179](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/deliverability_check.rs#L179) · security · priority 185

### L-1133 · No integrity link between business_session.business_id and login_link or membership

**Answer needed** — Which documented membership and business association rules apply when ordinary and Confirm sessions are used?

**Review notes** — docs/architecture.md:181 forbids cross-schema foreign keys. docs/spec/security.md:8 and portals/NOTES.md:112,432–433 allow ordinary and Confirm sessions of different lifetimes. A universal link reference is unwarranted. No authoritative assurance found for business association and membership at use across both paths.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1133.md) · [migrations/0123_portals_business_signin.sql#L26](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0123_portals_business_signin.sql#L26) · bug · priority 270

### L-1289 · Opt-out events for numbers with no messaging history are never purged

**Answer needed** — For a web opt-out with no message history, what starts the retention clock, how long does it run, and what happens if it never starts?

**Review notes** — docs/brains/sms-compliance.md:101 and docs/spec/consent.md:26,39–40 define only a last-message clock. intake/NOTES.md:328,387 allows no-text web opt-outs. messaging/NOTES.md:242–243,309 ties TD-CON-30 to message history. No expiry origin specified for never-messaged numbers.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1289.md) · [migrations/0195_messaging_consent_purge.sql#L49](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0195_messaging_consent_purge.sql#L49) · bug · priority 277

### L-1510 · SETTLE is measured from the transaction start time, so rows from long transactions link past a still-uncommitted lower ID and later cause a false break

**Answer needed** — What bounds total writer lifetime across statements, or what reconciliation rule covers a commit after the verifier passes?

**Review notes** — app/ops/NOTES.md:35–39 permits linking after two minutes and nightly verification after one hour. docs/decisions-current.md:742,745 sets statement, lock and idle limits without proving total transaction duration. offdb_stream.rs:331–339 concerns rolled-back gaps. Missing evidence is the maximum outstanding writer lifetime or late-commit reconciliation rule.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1510.md) · [app/server/src/offdb_stream.rs#L168](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/offdb_stream.rs#L168) · bug · priority 280

### L-1557 · Photo seal and vault read VAULT_KEY differently (first-and-trimmed vs last-and-untrimmed)

**Answer needed** — Can supported configuration sources repeat a version setting, and which value governs simultaneous version readability?

**Review notes** — privacy/NOTES.md:73,191 and docs/spec/privacy.md:28 require simultaneous version readability. server/NOTES.md:326 identifies rotation tests. Whether supported configuration sources can supply repeated effective settings remains unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1557.md) · [app/server/src/rotate_keys.rs#L137](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/rotate_keys.rs#L137) · bug · priority 281

### L-2189 · find_sender LIMIT 1 without ORDER BY is nondeterministic across index versions

**Answer needed** — What reconciliation rule keeps staff directory entries associated with the right phone across version rotation?

**Review notes** — businesses/NOTES.md:82,148,154 requires transactional phone changes and names sender_directory_sync.rs. docs/architecture/08-contact-vault.md:50–54 describes attribution. privacy/NOTES.md:145,149 and messaging/NOTES.md:264,312 describe homeowner and suppression rotation. Staff directory reconciliation across versions is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2189.md) · [app/messaging/src/models.rs#L583](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/models.rs#L583) · bug · priority 315

### L-0157 · Relying-party setup failure also drops sign-out and 'Sign out everywhere'

**Answer needed** — Is serving existing sessions after failed sign-in initialization a supported deployment state, and which logout modes must remain available?

**Review notes** — server/NOTES.md:233–234 describes always merged owner routes under D-3962. docs/spec/security.md:47 and portals/NOTES.md:142 require both logout modes. Missing evidence is whether supported startup can serve existing sessions after sign-in initialization fails.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0157.md) · [app/server/src/owner_signin.rs#L134](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/owner_signin.rs#L134) · reliability · priority 337

### L-0144 · Delivery work runs on the request future, so a client disconnect can cancel it mid-transaction or skip count_emergency

**Answer needed** — Does the provider redeliver a disconnected precommit request?

**Review notes** — server/lib.rs:805–808 applies request_timeout.rs:5–8,50–55, intentionally dropping stalled handlers with 503. inbound_text.rs:348–365,375–380 makes only best-effort counting postcommit. request_timeout.rs tests:2,74 and inbound_text_retry.rs:427 cover timeout and handled failure separately.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0144.md) · [app/server/src/inbound_text.rs#L277](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/inbound_text.rs#L277) · reliability · priority 367

### L-0233 · Send reuses a live but try-exhausted Confirm challenge and still reports success

**Answer needed** — Does exhausted-challenge messaging imply immediate usability?

**Review notes** — docs/spec/security.md:59 explicitly requires reuse without resetting tries. app/portals/NOTES.md:480–481,499 covers both Confirm purposes.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0233.md) · [app/portals/src/code_challenge.rs#L197](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/code_challenge.rs#L197) · reliability · priority 386

### L-0369 · Unbounded security-event writes from unauthenticated sign-in attempts

**Answer needed** — Is homeowner sign-in covered by these guarantees?

**Review notes** — docs/decisions-current.md:715 defines per-address and aggregate caps. app/portals/NOTES.md:82–83 specifies admission before connection acquisition and aggregate reporting.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0369.md) · [app/portals/src/homeowner_portal.rs#L193](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/homeowner_portal.rs#L193) · reliability · priority 393

### L-0549 · Confirm CSP omits Stripe's 3-D Secure frame host

**Answer needed** — Does the approved browser integration complete bank authentication?

**Review notes** — docs/spec/fees.md:24 requires in-page bank approval. docs/decisions-current.md:415 specifies Stripe.js next-action handling. app/portals/NOTES.md:77–78 provides a Confirm-only exception.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0549.md) · [app/portals/src/security.rs#L64](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/security.rs#L64) · reliability · priority 396

### L-0550 · Alert failure rolls back the security event row, so an alert outage erases the audit trail at the threshold

**Answer needed** — Which log and database records must persist when the hourly alert cannot be delivered?

**Review notes** — app/portals/NOTES.md:80–81 specifies distinct log and database records plus one hourly threshold alert. docs/spec/security.md:52 requires event logging. Which records survive alert-delivery failure remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0550.md) · [app/portals/src/security.rs#L539](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/security.rs#L539) · reliability · priority 397

### L-0818 · Failure to open the held ciphertext is silently treated as a different address

**Answer needed** — Capture on an unreadable prior address — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — privacy/NOTES.md:170–172 specifies replacement and identical-address no-op. docs/decisions.md:3860 D-7422 covers migration. Capture on an unreadable prior address is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0818.md) · [app/privacy/src/conversation_email.rs#L222](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/conversation_email.rs#L222) · reliability · priority 419

### L-0922 · One unopenable row permanently blocks key rotation (poison pill)

**Answer needed** — D-7422 migration coverage leaves progress for unrelated rows — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/runbook.md:211–223 requires zero moved, zero skipped and no refusal. docs/architecture/08-contact-vault.md:67 explicitly fails incomplete batches. D-7422 migration coverage leaves progress for unrelated rows unsettled.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0922.md) · [app/privacy/src/vault.rs#L791](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/vault.rs#L791) · reliability · priority 424

### L-0972 · check_code is not read-only: VerificationCheck consumes state, but the module treats check_ as read-only

**Answer needed** — Provider consumption and retry guarantees — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions-current.md:780 explicitly exempts check_ methods from the adapter key convention. docs/spec/security.md:22,59 requires idempotent outside actions and reserved attempts. Provider consumption and retry guarantees remain unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0972.md) · [app/adapters/src/verify.rs#L86](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/verify.rs#L86) · reliability · priority 428

### L-1493 · Owner row is committed before the one-time secrets are written, so a failed write locks the owner out

**Answer needed** — What documented recovery procedure applies when provisioning commits but initial credentials never reach the owner?

**Review notes** — docs/spec/security.md:11,48 requires one-time bootstrap and offline recovery. docs/decisions-current.md:689 restricts creation to migration-role provisioning. Neither describes recovery before initial credentials are received.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1493.md) · [app/server/src/main.rs#L240](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/main.rs#L240) · reliability · priority 452

### L-2711 · Recipient list built from three reads that may see different team states

**Answer needed** — The required membership snapshot across immediate dispatch and later retry — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — Policy-only review. businesses/NOTES.md:83–84,364 describes verified backup pairing and business_notices.rs::t994_notice_mailboxes_* tests. server/NOTES.md:399,415 specifies current purpose eligibility in the drain and member-bound pick links. The required membership snapshot across immediate dispatch and later retry remains unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2711.md) · [app/businesses/src/backup_address.rs#L320](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L320) · reliability · priority 511

### L-2780 · Verify failures consume limited code attempts

**Answer needed** — Does a definitive non-submission count identically to an uncertain provider result?

**Review notes** — docs/decisions-current.md:198 describes five wrong codes. app/businesses/NOTES.md:122 requires reservation before checking. app/adapters/NOTES.md:32 distinguishes definitive NotSent.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2780.md) · [app/businesses/src/identity.rs#L273](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/identity.rs#L273) · reliability · priority 512

### L-0940 · Concurrent new message can invalidate the retention check before deletion

**Answer needed** — Concurrent ingestion coordination and final eligibility time — Which operation takes precedence and what final state is required?

**Review notes** — messaging/NOTES.md:242–243,253 documents consent_sweep transactions and consent_purge.rs. Concurrent ingestion coordination and final eligibility time unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-0940.md) · [app/messaging/src/consent_purge.rs#L155](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/consent_purge.rs#L155) · bug · priority 887

### L-1609 · English school matching ignores clause boundaries

**Answer needed** — Which punctuation ends the English school-matching clause, and which marks preserve adjacency?

**Review notes** — T912.md:9 requires an immediately preceding own-school lead. docs/decisions.md:3180,3184 defines clause flags, yet age_stop_school.rs:181–191 explicitly accepts hyphenated forms across a flag. age_school.rs:107,265–280 joins English keys. Which sentence marks invalidate an otherwise adjacent lead remains unsettled.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1609.md) · [app/intake/src/age_school.rs#L245](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/age_school.rs#L245) · bug · priority 898

### L-2706 · Concurrent requests leave two pending rows, and confirm picks an arbitrary one

**Answer needed** — Concurrent pending replacement order — Which operation takes precedence and what final state is required?

**Review notes** — businesses/NOTES.md:83–84,141,162 and backup_address_confirm.rs cover verified mailbox conflicts. Concurrent pending replacement order unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2706.md) · [app/businesses/src/backup_address.rs#L245](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L245) · bug · priority 958

### L-2050 · Overlay 458 missing from America/Denver although its parent 541 spans Mountain

**Answer needed** — Which 458 exchanges, if any, currently observe Mountain time? Provide dated allocation evidence independent of the 541 footprint.

**Review notes** — D-765 docs/decisions.md:794 lists 541 in two zones. app/messaging/area_codes.json:4,6 lists 458 only in Pacific. libphonenumber map_data.txt:946,984–987 likewise distinguishes 458 and 541. Current numbering authority evidence is needed to decide whether 458 also spans Mountain.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2050.md) · [app/messaging/area_codes.json#L6](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/area_codes.json#L6) · bug · priority 983

### L-2041 · Area code 334 is missing from the Eastern timezone

**Answer needed** — Does QH-003 count unofficial Eastern observance for 334? Cite the controlling rule and current coverage record.

**Review notes** — D-765 requires applicable zones. area_codes.json:3 and libphonenumber map_data.txt:704 agree on Chicago for 334. Neither resolves whether local unofficial Eastern observance counts under QH-003.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2041.md) · [app/messaging/area_codes.json#L3](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/area_codes.json#L3) · bug · priority 1239

### L-2922 · Concurrent quote creation can escape business withdrawal

**Answer needed** — Outer serialization — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-3044 docs/decisions-current.md:217 requires withdrawal. portals/business_left.rs:177–194 and quotes/business_left.rs:30–54 enumerate before locks. action_links.rs:1455–1481 and intake.rs:653–666 submit separately. business_leave_route.rs:486 covers departure. Outer serialization unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-2922.md) · [app/quotes/src/business_left.rs#L30](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/quotes/src/business_left.rs#L30) · reliability · priority 1508

### L-1578 · Status step failure relies on a callback repeat that Twilio does not send

**Answer needed** — Deployment redelivery after failed callbacks — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — server/voice_status.rs:9–19,76–85 distinguishes action failures from status callbacks. voice_call_plan.rs:320 checks repeated decisions. Deployment redelivery after failed callbacks unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/medium/L-1578.md) · [app/server/src/voice_status.rs#L84](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/voice_status.rs#L84) · reliability · priority 2066

## Low

### L-2737 · Pause count counts raw rows: repeat complaints on one job (or unrelated jobs) can pause any business

**Answer needed** — Does the pause threshold count complaints or distinct associated jobs, and what relationship to the business is required?

**Review notes** — docs/decisions.md:1235 counts complaints in 90 days. businesses/NOTES.md:74,354 documents per-job deduplication for check-in PROBLEM only. Other sources lack a clear distinct-job rule.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2737.md) · [app/businesses/src/complaints.rs#L261](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/complaints.rs#L261) · security · priority 43

### L-0338 · After-hours tick or untick is audited without the acting member

**Answer needed** — Required individual attribution for business-wide changes — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — docs/spec/businesses.md:11 defines after-hours eligibility. app/portals/NOTES.md:54–56 cites after_hours_cover.rs and emergency_switch_after_hours.spec.ts. Required individual attribution for business-wide changes remains unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0338.md) · [app/portals/src/emergency_switch_page.rs#L252](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/emergency_switch_page.rs#L252) · security · priority 55

### L-0968 · SEC-032 test misses percent-encoded dot segments, which page_url accepts

**Answer needed** — The report’s particular normalization coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/decisions.md:2568–2569 D-4841 and D-4842 and app/adapters/NOTES.md:89–90 document account-scoped pagination and page_url unit tests. The report’s particular normalization coverage is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0968.md) · [app/adapters/src/sms_list.rs#L239](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/sms_list.rs#L239) · security · priority 81

### L-1084 · Free-win claims do not enforce HMAC digest format or supported key kinds

**Answer needed** — Independent claim-level format enforcement — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — app/payments/NOTES.md:19,265–267,416 documents digest-only entity keys, claim uniqueness and approved fingerprint recording. docs/decisions.md:1103 restricts claim writes to insertion. Independent claim-level format enforcement is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1084.md) · [migrations/0095_payments_free_wins.sql#L31](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0095_payments_free_wins.sql#L31) · security · priority 89

### L-2133 · Lease staleness judged by each worker's own clock; skew can retake a fresh lease

**Answer needed** — Clock skew limits — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — messaging/NOTES.md:255,313 protects fresh five-minute leases. Clock skew limits remain unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2133.md) · [app/messaging/src/email_due.rs#L211](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/email_due.rs#L211) · security · priority 141

### L-2503 · Unvalidated operator URL setting rendered into href

**Answer needed** — Approved operator destinations — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — site/NOTES.md:34,61,79 covers Spanish copy and delivery. Approved operator destinations unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2503.md) · [app/site/templates/es_home.html#L59](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/site/templates/es_home.html#L59) · security · priority 153

### L-2670 · Digit-run counter resets on common phone separators, so 928/555/0142 passes

**Answer needed** — Numeric runs across punctuation — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — businesses/NOTES.md:377 covers folded profiles and number words. core/NOTES.md:129 normalizes digits and dashes. Numeric runs across punctuation remain unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2670.md) · [app/businesses/src/about_us.rs#L112](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/about_us.rs#L112) · security · priority 178

### L-2674 · Word lists bypassed by decomposed accents or inner punctuation

**Answer needed** — Which normalization rules cover split terms, punctuation and decomposed accents in credential wording?

**Review notes** — D-7425 docs/decisions.md:3861 includes L-2674 and applies common accent normalization to profile text. D-7426 at :3862 covers punctuation in number words. Neither conclusively extends that rule to split credential terms.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2674.md) · [app/businesses/src/about_us.rs#L122](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/about_us.rs#L122) · security · priority 180

### L-2419 · approved_on read back as DateStyle-dependent text; a parse failure blocks reads and turning the switch off

**Answer needed** — What DateStyle values are supported on pooled connections, and where is that effective setting guaranteed?

**Review notes** — core/db.rs:110–120,158–160 uses parsed options. Cargo.lock pins sqlx-postgres 0.9.0. calls/safety_switch.rs:89–101,159–178 parses session-formatted text. safety_switch.rs:186,388,527 does not establish effective DateStyle for supported pooled connections.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2419.md) · [app/calls/src/safety_switch.rs#L89](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/safety_switch.rs#L89) · reliability · priority 360

### L-2785 · Code checks without an active challenge consume the attempt budget

**Answer needed** — Can a previously sent step lose its destination while another contact remains?

**Review notes** — app/server/NOTES.md:213–215 requires a sent step. app/businesses/NOTES.md:89,101,372 documents missing contacts, changed destinations and guarded completion.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2785.md) · [app/businesses/src/identity.rs#L269](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/identity.rs#L269) · reliability · priority 513

### L-0152 · Attestation accepts malformed A-verstat values

**Answer needed** — Exact qualifying provider classes — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/calls.md:29 requires A-level attestation. server/NOTES.md:58 covers readback. Exact qualifying provider classes unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0152.md) · [app/server/src/inbound_voice.rs#L152](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/inbound_voice.rs#L152) · security · priority 552

### L-0263 · HeldItem Debug exposes the homeowner contact identifier

**Answer needed** — Identifier emission — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — portals/NOTES.md:151 excludes contact values from Debug. docs/spec/privacy.md:20 restricts logs. Identifier emission unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0263.md) · [app/portals/src/data_download.rs#L511](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/data_download.rs#L511) · security · priority 553

### L-0335 · After-hours authorization check is separate from the write (TOCTOU)

**Answer needed** — Concurrent permission ordering — Which operation takes precedence and what final state is required?

**Review notes** — businesses/NOTES.md:242 requires current qualified coverage. Concurrent permission ordering unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0335.md) · [app/portals/src/emergency_switch_page.rs#L249](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/emergency_switch_page.rs#L249) · security · priority 554

### L-0476 · Bridge press ID is client-chosen and never checked against an issued press, so per-press dedupe does not limit queued bridge calls

**Answer needed** — Press identity — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — portals/NOTES.md:367–368 requires one audited bridge task per press. Press identity unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0476.md) · [app/portals/src/owner_portal.rs#L1608](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_portal.rs#L1608) · security · priority 555

### L-0645 · Evidence pack includes data beyond IDs and timestamps

**Answer needed** — Actual field inventory — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/privacy.md:31 and payments/NOTES.md:294 restrict evidence to identifiers and timestamps. Actual field inventory unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0645.md) · [app/payments/src/disputes.rs#L365](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/payments/src/disputes.rs#L365) · security · priority 556

### L-0702 · Refused link and failed code checks log auth_failed without naming the link

**Answer needed** — Failure categories with resolved links — What must persist, be reported or be retried in this case?

**Review notes** — portals/NOTES.md:118 requires link attribution. Failure categories with resolved links unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0702.md) · [app/portals/src/business_auth.rs#L896](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_auth.rs#L896) · security · priority 557

### L-0735 · Minimal refund ID prefix check without character or path-traversal validation

**Answer needed** — Supported provider identifiers — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — payments/NOTES.md:45,228,346 defines reconciliation. Supported provider identifiers unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0735.md) · [app/payments/src/refund_stripe.rs#L72](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/payments/src/refund_stripe.rs#L72) · security · priority 558

### L-1202 · Table-wide UPDATE lets the app role rewrite business_id

**Answer needed** — Ownership changes — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — businesses/NOTES.md:41 defines one row per business. core/NOTES.md:74 requires grants. Ownership changes unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1202.md) · [migrations/0160_businesses_links.sql#L25](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0160_businesses_links.sql#L25) · security · priority 561

### L-1393 · Future-dated verification codes are accepted

**Answer needed** — Issuance clock and permissible skew — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — docs/decisions-current.md:205 defines 30 minutes and five attempts. Issuance clock and permissible skew unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1393.md) · [app/businesses/src/email_verification.rs#L468](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/email_verification.rs#L468) · security · priority 562

### L-2003 · Caller-supplied license number is interpolated verbatim into card text with no validation or escaping

**Answer needed** — Display formats — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — licensing/NOTES.md:23,50,77 covers license_lines.rs and record sources. Display formats unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2003.md) · [app/licensing/src/lines.rs#L181](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/licensing/src/lines.rs#L181) · security · priority 566

### L-2105 · From display name inserted into a quoted header without escaping quotes or CR/LF

**Answer needed** — Allowed characters — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — core/NOTES.md:33–35,53 covers compiled brand data. messaging/NOTES.md:92 requires quoted sender names. Allowed characters unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2105.md) · [app/messaging/src/email.rs#L52](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/email.rs#L52) · security · priority 567

### L-2463 · keeps_number keeps the number on NO_CODES; keyless code step never clears it

**Answer needed** — Served coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — site/NOTES.md:78 requires keyless NO_CODES clearing. Served coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2463.md) · [app/site/src/chat.rs#L391](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/site/src/chat.rs#L391) · security · priority 569

### L-2534 · lookup_record does not restrict `list` to roc/city

**Answer needed** — Approved list selection — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — adapters/NOTES.md:11 and licensing/NOTES.md:59–61 document LicenseRecords workflows. Approved list selection unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2534.md) · [app/adapters/src/license_sources.rs#L105](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/license_sources.rs#L105) · security · priority 570

### L-0015 · Duplicate CSRF fields silently accepted

**Answer needed** — Repeated address fields — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/security.md:14 and server/NOTES.md:320–321 cover typed forms and unknown fields. Repeated address fields unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0015.md) · [app/server/src/address_changes.rs#L325](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/address_changes.rs#L325) · security · priority 571

### L-0029 · Repeated csrf field silently overwrites instead of 422

**Answer needed** — Form coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/spec/security.md:14 requires duplicate rejection in hand parsers. server/NOTES.md:316 specifies 422. Form coverage unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0029.md) · [app/server/src/business_guarded_changes.rs#L206](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/business_guarded_changes.rs#L206) · security · priority 572

### L-0033 · Operator-provided base URL trusted to select stand-in vs real Stripe without host allowlist

**Answer needed** — Leave-specific configuration coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/spec/security.md:36 and core/NOTES.md:58 require approved endpoints. Leave-specific configuration coverage unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0033.md) · [app/server/src/business_leave_routes.rs#L128](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/business_leave_routes.rs#L128) · security · priority 573

### L-0078 · Non-live non-dev/ci environments default to stand-in Stripe base URL

**Answer needed** — What provider endpoint default is approved for each supported environment outside live, development and CI?

**Review notes** — docs/architecture/09-environments.md:9–12 assigns Test sandbox. server/NOTES.md:387 omits detachment defaults.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0078.md) · [app/server/src/business_leave_routes.rs#L127](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/business_leave_routes.rs#L127) · security · priority 574

### L-0099 · Recipient accepted if it fits ANY subject business, not the row's own business

**Answer needed** — Authority for multiple subjects — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — server/NOTES.md:279 requires active business and eligible mailbox. Authority for multiple subjects unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0099.md) · [app/server/src/email_due.rs#L162](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/email_due.rs#L162) · security · priority 575

### L-0104 · Per-number send limit fails open when the contact lookup errors

**Answer needed** — Missing contact identification policy — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/security.md:18 and server/NOTES.md:286–287 require admission. Missing contact identification policy unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0104.md) · [app/server/src/homeowner_portal.rs#L371](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L371) · security · priority 576

### L-0106 · Code check leaks whether a number is on file through response timing

**Answer needed** — Check timing — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — server/NOTES.md:287 covers uniform send timing TD-PICK-36. Check timing unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0106.md) · [app/server/src/homeowner_portal.rs#L416](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L416) · security · priority 577

### L-0118 · Resend texts a code to a number on the suppression list

**Answer needed** — Suppression parity — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/spec/privacy.md:35 requires email for listed numbers. server/NOTES.md:291,366 separates resends. Suppression parity unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0118.md) · [app/server/src/homeowner_portal.rs#L822](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L822) · security · priority 578

### L-0130 · Job existence is distinguishable from 'not hers' by query count and timing

**Answer needed** — Timing standard — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — server/NOTES.md:302 requires bare 404 and cites photo_upload_route.rs. Timing standard unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0130.md) · [app/server/src/homeowner_portal.rs#L1109](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L1109) · security · priority 579

### L-0158 · Cross-site 403 from refuse_cross_site skips no_store (layer order inverted)

**Answer needed** — Early refusal coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — portals/NOTES.md:179 and server/NOTES.md:89 require no-store. Early refusal coverage unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0158.md) · [app/server/src/owner_signin.rs#L140](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/owner_signin.rs#L140) · security · priority 582

### L-0160 · Client-supplied x-request-id is trusted as the audit request ID

**Answer needed** — Which component is authoritative for audit request IDs? Compare L-0242.

**Review notes** — docs/spec/security.md:52 and server/NOTES.md:4 require request IDs without establishing provenance.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0160.md) · [app/server/src/owner_signin.rs#L171](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/owner_signin.rs#L171) · security · priority 583

### L-0162 · authz_denied for an expired or ended owner session never names its session row

**Answer needed** — Expired-session handling — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:80 and docs/spec/security.md:52 require actor references. Expired-session handling unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0162.md) · [app/server/src/owner_signin.rs#L201](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/owner_signin.rs#L201) · security · priority 584

### L-0168 · Texting switch ignores the configured business number and fails closed with a 500 instead of off

**Answer needed** — Equivalent availability — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — server/NOTES.md:299–300,385 separates notice readiness and consent page. Equivalent availability unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0168.md) · [app/server/src/text_consent.rs#L82](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/text_consent.rs#L82) · security · priority 585

### L-0171 · Request ID recorded in the security event is taken verbatim from a sender-controlled header

**Answer needed** — Origin — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — server/NOTES.md:63–64 and docs/spec/security.md:52 address webhook records and request IDs. Origin unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0171.md) · [app/server/src/webhook_refusals.rs#L63](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/webhook_refusals.rs#L63) · security · priority 586

### L-0177 · Check-then-insert race lets a link minted during member removal survive end_member

**Answer needed** — Concurrent issuance ordering — Which operation takes precedence and what final state is required?

**Review notes** — docs/spec/security.md:28 and portals/NOTES.md:224 end links with membership. Concurrent issuance ordering unresolved.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0177.md) · [app/portals/src/action_links.rs#L375](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/action_links.rs#L375) · security · priority 588

### L-0181 · minted() always writes a vault mailbox, and the confirm path calls it with no step-up

**Answer needed** — Confirmation freshness — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/security.md:42 and portals/NOTES.md:410 require verification and reminting. Confirmation freshness unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0181.md) · [app/portals/src/address_changes.rs#L131](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/address_changes.rs#L131) · security · priority 590

### L-0189 · Service-area audit rows name the business, not the member who made the change

**Answer needed** — Member versus business attribution — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — portals/NOTES.md:127,185 names service_area.rs and audited fields. Member versus business attribution unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0189.md) · [app/portals/src/business_actions.rs#L1415](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_actions.rs#L1415) · security · priority 591

### L-0204 · Member check runs outside the locks that guard the capped insert

**Answer needed** — Removal ordering — Which operation takes precedence and what final state is required?

**Review notes** — portals/NOTES.md:238–241 describes atomic admission and signin_admission.rs. Removal ordering unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0204.md) · [app/portals/src/business_auth.rs#L782](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_auth.rs#L782) · security · priority 592

### L-0205 · Exhausted code attempts lose the link identity in security events

**Answer needed** — Pre-sign-in attribution — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — docs/spec/security.md:52 and portals/NOTES.md:80,240 require actor references. Pre-sign-in attribution unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0205.md) · [app/portals/src/business_auth.rs#L1023](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_auth.rs#L1023) · security · priority 593

### L-0264 · A domain joined to text by a comma, semicolon or dash is not masked

**Answer needed** — Prose boundaries — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:309–310,509 documents domain masking. Prose boundaries unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0264.md) · [app/portals/src/data_download.rs#L599](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/data_download.rs#L599) · security · priority 594

### L-0405 · Passkey update is last-writer-wins and can roll back the signature counter

**Answer needed** — Concurrent credential update policy — Which operation takes precedence and what final state is required?

**Review notes** — portals/NOTES.md:45–46,498 describes passkey admission. Concurrent credential update policy unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0405.md) · [app/portals/src/models.rs#L508](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/models.rs#L508) · security · priority 597

### L-0481 · Unvalidated phone suffix can expose the entire phone number

**Answer needed** — Producer validation — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions.md:1758 and portals/NOTES.md:492 cover last-four storage and display. Producer validation unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0481.md) · [app/portals/src/phone_approval.rs#L80](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/phone_approval.rs#L80) · security · priority 599

### L-0503 · One shared HelpForm lets reply and close accept each other's fields

**Answer needed** — Action-specific enforcement — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:409 and docs/spec/security.md:14 require distinct fields and unknown-field rejection. Action-specific enforcement unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0503.md) · [app/portals/src/owner_help.rs#L322](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_help.rs#L322) · security · priority 600

### L-0613 · Unfiltered brand display name in download filename attribute

**Answer needed** — Filename restrictions — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:74,173 describes branding and contact card encoding. Filename restrictions unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0613.md) · [app/portals/templates/pick_review.html#L22](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/templates/pick_review.html#L22) · security · priority 601

### L-0734 · PaymentIntent from Stripe is not validated as pi_ and the fetch path checks it against nothing

**Answer needed** — Provider association verification — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — payments/NOTES.md:119–120,346 ties accounting to intent and amount. Provider association verification unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0734.md) · [app/payments/src/refund_stripe.rs#L76](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/payments/src/refund_stripe.rs#L76) · security · priority 603

### L-0869 · A single comma after the town leaks town, state and ZIP through the comma branch

**Answer needed** — CALL-005 ambiguity — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — privacy/NOTES.md:41 documents first-comma parsing and possible town retention. CALL-005 ambiguity unresolved.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0869.md) · [app/privacy/src/readback_reader.rs#L171](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/readback_reader.rs#L171) · security · priority 605

### L-0885 · Removing Cf characters after NFKC lets a format character split a name from its combining accent, so the vault or remembered name passes unscrubbed

**Answer needed** — Combined normalization coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/decisions.md:3856,3861 documents canonical matching. Combined normalization coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0885.md) · [app/privacy/src/scrub.rs#L597](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/scrub.rs#L597) · security · priority 606

### L-0893 · Bare domains with ports, queries, or fragments bypass scrubbing

**Answer needed** — Required full-address components — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — privacy/NOTES.md:44–45,204 covers bare domains. Required full-address components unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0893.md) · [app/privacy/src/scrub.rs#L908](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/scrub.rs#L908) · security · priority 607

### L-0895 · A code cue joined to its digits by punctuation hides the gate code

**Answer needed** — Cue punctuation — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — privacy/NOTES.md:45–46 documents code cues and numeric exceptions. Cue punctuation unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0895.md) · [app/privacy/src/scrub.rs#L1254](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/scrub.rs#L1254) · security · priority 608

### L-0897 · Dotted back-walk stops at a lone '@' or '.', leaking the start of the local part

**Answer needed** — Dotted address boundaries — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — privacy/NOTES.md:44–45 covers email and handle removal. Dotted address boundaries unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0897.md) · [app/privacy/src/scrub.rs#L1056](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/scrub.rs#L1056) · security · priority 609

### L-0912 · Duplicate key material is permitted across versions

**Answer needed** — Independent-material requirements — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — privacy/NOTES.md:35,73 describes staged rotation. Independent-material requirements unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0912.md) · [app/privacy/src/vault.rs#L93](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/vault.rs#L93) · security · priority 610

### L-1014 · outbox_body_check allows non-null body on blocked or sent messages

**Answer needed** — Storage enforcement — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — messaging/NOTES.md:16,18,55 requires cleared bodies on send or block. Storage enforcement unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1014.md) · [migrations/0044_messaging_optout.sql#L42](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0044_messaging_optout.sql#L42) · security · priority 611

### L-1428 · Business notice recipients frozen at enqueue time for future-dated reminders

**Answer needed** — Recipient refresh timing — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — picks/NOTES.md:103–105 and messaging/NOTES.md:109–110 describe deferral. Recipient refresh timing unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1428.md) · [app/picks/src/unreachable_refund.rs#L270](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/picks/src/unreachable_refund.rs#L270) · security · priority 614

### L-1586 · Pick is never checked to belong to the job in the payload

**Answer needed** — Binding to originating request — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — picks/NOTES.md:79 and intake/NOTES.md:52 document pick waits. Binding to originating request unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1586.md) · [app/intake/src/address_wait.rs#L81](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/address_wait.rs#L81) · security · priority 615

### L-1857 · Session ownership is checked only after the victim's quote token is revoked and reissued inside the tx

**Answer needed** — Rollback on session refusal — What must persist, be reported or be retried in this case?

**Review notes** — intake/NOTES.md:160,256 scopes issuance to open requests. Rollback on session refusal unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1857.md) · [app/intake/src/replies.rs#L752](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/replies.rs#L752) · security · priority 616

### L-1863 · Count/SPLIT path never checks that `job` belongs to the request

**Answer needed** — Initial count ownership — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — intake/NOTES.md:266,510 documents linked jobs and unreachable SPLIT offers. Initial count ownership remains unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1863.md) · [app/intake/src/routing.rs#L439](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/routing.rs#L439) · security · priority 617

### L-2382 · Stores line PINs in plaintext

**Answer needed** — Storage protections — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions-current.md:462 and calls/NOTES.md:33,47 require retrievable PINs. Storage protections unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2382.md) · [app/calls/src/models.rs#L141](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/models.rs#L141) · security · priority 623

### L-2394 · Caller contact lookup occurs before parent-call locking and binding checks

**Answer needed** — Initial routing scope — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — calls/NOTES.md:156 covers locking before connection reads. Initial routing scope unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2394.md) · [app/calls/src/pins.rs#L280](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/pins.rs#L280) · security · priority 624

### L-2508 · Chat history round-trips through an unsigned hidden field, so a user can forge lines attributed to the brand

**Answer needed** — Brand attribution guarantee — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — site/NOTES.md:95–97 separates display history from admission. Brand attribution guarantee unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2508.md) · [app/site/templates/request.html#L57](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/site/templates/request.html#L57) · security · priority 626

### L-2516 · Dot and empty segments from callers silently change the vendor URL path

**Answer needed** — Broader path contract — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — adapters/NOTES.md:62,90 documents encoded segments and pagination. Broader path contract unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2516.md) · [app/adapters/src/base.rs#L392](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/base.rs#L392) · security · priority 627

### L-2582 · Phone numbers spelled with tens words are not caught

**Answer needed** — Compound vocabulary — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — ai/NOTES.md:55,69 specifies consecutive number words. Compound vocabulary unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2582.md) · [app/ai/src/output_checks.rs#L133](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/ai/src/output_checks.rs#L133) · security · priority 628

### L-2592 · Mixed digit/number-word phone numbers evade both run counters

**Answer needed** — Mixed accounting — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — ai/NOTES.md:55,69 describes separate digit and word thresholds. Mixed accounting unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2592.md) · [app/ai/src/output_checks.rs#L371](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/ai/src/output_checks.rs#L371) · security · priority 629

### L-2635 · Client-controlled request IDs can leak personal information into logs

**Answer needed** — Other identifying text — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — core/NOTES.md:122 and docs/spec/privacy.md:20 restrict request IDs. Other identifying text unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2635.md) · [app/core/src/logging.rs#L214](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/logging.rs#L214) · security · priority 630

### L-2700 · Refusal audit rows written for unvalidated, possibly cross-tenant member ids, without any limit

**Answer needed** — Prevalidation targets — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — businesses/NOTES.md:83 requires member attribution for refusals. Prevalidation targets unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2700.md) · [app/businesses/src/backup_address.rs#L102](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L102) · security · priority 631

### L-2705 · Re-requesting resets the try counter, so the 6-digit code can be brute-forced and the target mailbox spammed

**Answer needed** — Attempt scope across resends — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — server/NOTES.md:320 and docs/spec/security.md:59 require caps and reuse. Attempt scope across resends unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2705.md) · [app/businesses/src/backup_address.rs#L166](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L166) · security · priority 632

### L-2709 · Main-address policy refusals bypass audit logging

**Answer needed** — Separate refusal record — What must persist, be reported or be retried in this case?

**Review notes** — businesses/NOTES.md:83 requires refusal audits. server/NOTES.md:321 describes missing request log. Separate refusal record unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2709.md) · [app/businesses/src/backup_address.rs#L164](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L164) · security · priority 633

### L-2739 · Team-member-controlled name interpolated unescaped into owner security email

**Answer needed** — Treatment as text in both formats — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — businesses/NOTES.md:119,326 covers names and link email. Treatment as text in both formats unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2739.md) · [app/businesses/src/complaints.rs#L579](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/complaints.rs#L579) · security · priority 634

### L-2758 · Current-membership checks are vulnerable to concurrent removal

**Answer needed** — Inbox change authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — businesses/NOTES.md:235,376 covers inbox checks and separate membership locking. Inbox change authority unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2758.md) · [app/businesses/src/deliverability_check.rs#L308](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/deliverability_check.rs#L308) · security · priority 635

### L-2767 · Audit entry attributes member actions to the business

**Answer needed** — Actor attribution — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — businesses/NOTES.md:240–244 covers individual switches. Actor attribution unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2767.md) · [app/businesses/src/emergency_switch.rs#L111](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/emergency_switch.rs#L111) · security · priority 636

### L-2788 · approve checks email verification outside its transaction, so activation can follow an unverified email change

**Answer needed** — Concurrent activation ordering — Which operation takes precedence and what final state is required?

**Review notes** — docs/spec/businesses.md:44 and businesses/NOTES.md:110,159 require verification. Concurrent activation ordering unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2788.md) · [app/businesses/src/identity.rs#L413](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/identity.rs#L413) · security · priority 637

### L-2805 · Google shorteners plus the all-of-google.com redirect allowlist get around the Search/Sites/Docs refusal

**Answer needed** — Final destination policy — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — businesses/NOTES.md:97–99 permits provider redirects and restricts submitted links. Final destination policy unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2805.md) · [app/businesses/src/links.rs#L35](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/links.rs#L35) · security · priority 638

### L-2938 · Homeowner free text can forge the fixed system lines businesses rely on

**Answer needed** — Attribution — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — quotes/NOTES.md:58 permits approved descriptions alongside fixed fields. Attribution unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2938.md) · [app/quotes/src/cards.rs#L217](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/quotes/src/cards.rs#L217) · security · priority 640

### L-0013 · Cross-site rejection bypasses no-store middleware

**Answer needed** — Early refusals — What must persist, be reported or be retried in this case?

**Review notes** — server/NOTES.md:320–321 covers address changes and no-store. Early refusals unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0013.md) · [app/server/src/address_changes.rs#L175](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/address_changes.rs#L175) · security · priority 641

### L-0017 · Code email sent after persisting change; send failure leaves minted code and half-applied state

**Answer needed** — Undelivered challenge recovery — What must persist, be reported or be retried in this case?

**Review notes** — businesses/NOTES.md:112,220 and server/NOTES.md:321 retain old addresses until confirmation. Undelivered challenge recovery unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0017.md) · [app/server/src/address_changes.rs#L413](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/address_changes.rs#L413) · security · priority 642

### L-0102 · Photo POST reads the whole multipart body before any CSRF or session check

**Answer needed** — Upload budget before admission — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — server/NOTES.md:302 requires ownership and form checks. Upload budget before admission unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0102.md) · [app/server/src/homeowner_portal.rs#L46](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L46) · security · priority 645

### L-0183 · Notice confirm ignores the member that may_act authorized

**Answer needed** — Target continuity — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:410 and businesses/NOTES.md:112 cover authorization. Target continuity unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0183.md) · [app/portals/src/address_changes.rs#L187](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/address_changes.rs#L187) · security · priority 646

### L-0190 · ask_about_charge enqueues caller-supplied charge/job IDs without checking they belong to the business

**Answer needed** — Association authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — portals/NOTES.md:279–280 specifies business, charge and job IDs. Association authority unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0190.md) · [app/portals/src/business_actions.rs#L1150](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_actions.rs#L1150) · security · priority 647

### L-0364 · Home address unwraps from SecretString into plain String

**Answer needed** — Plaintext lifetime — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — docs/spec/security.md:50 and portals/NOTES.md:387 require proof-bound reads. Plaintext lifetime unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0364.md) · [app/portals/src/homeowner_portal.rs#L301](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/homeowner_portal.rs#L301) · security · priority 648

### L-0397 · touch_owner_session extends any session without realm or liveness guard

**Answer needed** — Renewal authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — portals/NOTES.md:79,268,271,443 covers owner expiry and idle tests. Renewal authority unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0397.md) · [app/portals/src/models.rs#L604](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/models.rs#L604) · security · priority 649

### L-0703 · Role refusal on billing changes is not recorded as a security event

**Answer needed** — Event parity — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — server/NOTES.md:316–317 logs monthly-limit denials. portals/NOTES.md:136 names saved cards. Event parity unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0703.md) · [app/portals/src/business_portal.rs#L669](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_portal.rs#L669) · security · priority 651

### L-0822 · Public write of the pick-code address trusts a bare contact UUID with no session binding

**Answer needed** — Contact attribution — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — privacy/NOTES.md:171,200 restricts homeowner capture and update choices. Contact attribution unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0822.md) · [app/privacy/src/conversation_email.rs#L189](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/conversation_email.rs#L189) · security · priority 652

### L-1941 · Emergency replay bypasses the underage restriction

**Answer needed** — Replay precedence — Which operation takes precedence and what final state is required?

**Review notes** — intake/NOTES.md:518–519,522 requires age stops every turn and separate emergency handling. Replay precedence unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1941.md) · [app/intake/src/web_dispatch.rs#L805](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/web_dispatch.rs#L805) · security · priority 654

### L-2025 · Permissive CSV parsing accepts malformed quoted fields as valid identity records

**Answer needed** — CSV refusal boundaries — What must persist, be reported or be retried in this case?

**Review notes** — licensing/NOTES.md:58 requires one match and known phone kind. CSV refusal boundaries unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2025.md) · [app/licensing/src/own_record.rs#L175](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/licensing/src/own_record.rs#L175) · security · priority 655

### L-2129 · Unsure provider outcome backed off without recording first_unsure_at; retries can outlive the idempotency key window

**Answer needed** — Applicable outcomes — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — messaging/NOTES.md:256–257 requires first uncertainty at lease start under D-4327. Applicable outcomes unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2129.md) · [app/messaging/src/email_due.rs#L300](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/email_due.rs#L300) · security · priority 657

### L-2152 · Untrusted asker message interpolated verbatim into the owner alert email

**Answer needed** — Owner delivery transformations — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — messaging/NOTES.md:245 restricts HELP content under PRIV-030. Owner delivery transformations unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2152.md) · [app/messaging/src/help_requests.rs#L132](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/help_requests.rs#L132) · security · priority 658

### L-2174 · verified() flips to SMS without any proof of provider verification

**Answer needed** — Certification authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — messaging/NOTES.md:168 requires recorded refusal and approval under D-1806. Certification authority unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2174.md) · [app/messaging/src/mode.rs#L456](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/mode.rs#L456) · security · priority 659

### L-2193 · block silently no-ops when the row has left queued/sending, keeping the body and not blocking

**Answer needed** — Late status handling — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — messaging/NOTES.md:74,274,306 covers carrier blocks and replay exclusions. Late status handling unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2193.md) · [app/messaging/src/models.rs#L731](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/models.rs#L731) · security · priority 660

### L-2275 · give_up re-binds only the recipient ID; the caller's portal link and language go into the email unchecked

**Answer needed** — TXT-014 language and destination authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — messaging/NOTES.md:89 requires recipient-kind agreement. TXT-014 language and destination authority unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2275.md) · [app/messaging/src/retries.rs#L177](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/retries.rs#L177) · security · priority 661

### L-2312 · sender_remove racing an uncommitted sender_add leaves the removed phone's number linked to the business

**Answer needed** — Concurrent lifecycle precedence — Which operation takes precedence and what final state is required?

**Review notes** — messaging/NOTES.md:68 and businesses/NOTES.md:82 require transactional directory replacement. Concurrent lifecycle precedence unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2312.md) · [app/messaging/src/service.rs#L493](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/service.rs#L493) · security · priority 662

### L-2561 · Status callback may be plain http and is only prefix-checked

**Answer needed** — Callback transport rule — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — adapters/NOTES.md:15 and docs/spec/security.md:36 separate callbacks from stand-ins. Callback transport rule unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2561.md) · [app/adapters/src/voice.rs#L60](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/voice.rs#L60) · security · priority 663

### L-2634 · Sentry scrubber does not redact names or ordinary addresses

**Answer needed** — Name and address coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/decisions-current.md:450 prohibits personal telemetry. core/NOTES.md:49 documents default suppression. Name and address coverage unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2634.md) · [app/core/src/logging.rs#L115](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/logging.rs#L115) · security · priority 665

### L-2638 · Phone redaction misses numbers written with common separators outside the fixed ASCII set

**Answer needed** — Telemetry parity — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — D-689 docs/decisions-current.md:450 requires private telemetry. core/NOTES.md:129–130 covers general normalization. Telemetry parity unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2638.md) · [app/core/src/logging.rs#L312](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/logging.rs#L312) · security · priority 666

### L-2741 · No binding check between pick, business and person before the insert

**Answer needed** — Person, business and pick association — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — businesses/NOTES.md:271–274 specifies transaction-bound TERMS-033. Person, business and pick association unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2741.md) · [app/businesses/src/confirm_terms.rs#L46](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/confirm_terms.rs#L46) · security · priority 667

### L-2756 · send_sample_pick has no role check or offer check

**Answer needed** — Delivery eligibility after offer — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — businesses/NOTES.md:86,235 restricts sample offers. Delivery eligibility after offer unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2756.md) · [app/businesses/src/deliverability_check.rs#L290](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/deliverability_check.rs#L290) · security · priority 668

### L-0202 · Notice POST also reveals send failure, and both loops abort partway through

**Answer needed** — Partial failure policy — What must persist, be reported or be retried in this case?

**Review notes** — portals/NOTES.md:121 requires sign-in notices for current memberships. Partial failure policy unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0202.md) · [app/portals/src/business_auth.rs#L672](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_auth.rs#L672) · security · priority 670

### L-0362 · IPv4-mapped IPv6 clients all fall into one rate-limit bucket; test doesn't cover it

**Answer needed** — Address grouping — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/security.md:44 and core/NOTES.md:47 define trusted attribution. Address grouping unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0362.md) · [app/portals/src/help.rs#L581](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/help.rs#L581) · security · priority 674

### L-0366 · send_sign_in_code reveals whether a phone is on file through Verify errors and timing

**Answer needed** — Provider failure coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — portals/NOTES.md:145–146 D-1934 requires identical responses. Provider failure coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0366.md) · [app/portals/src/homeowner_portal.rs#L158](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/homeowner_portal.rs#L158) · security · priority 675

### L-0368 · Refusal for an already-used challenge writes no auth_failed event

**Answer needed** — Event persistence — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions.md:1865 D-3295 specifies auth_failed and concurrent refusal separately. Event persistence unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0368.md) · [app/portals/src/homeowner_portal.rs#L217](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/homeowner_portal.rs#L217) · security · priority 676

### L-0377 · Released PII is copied out of SecretString into plain Strings

**Answer needed** — Rendered lifetime — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — portals/NOTES.md:43 and docs/spec/privacy.md:32 restrict contact handling. Rendered lifetime unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0377.md) · [app/portals/src/job_release.rs#L97](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/job_release.rs#L97) · security · priority 677

### L-0422 · Permissive https URL check allows fragments, credentials, and malformed hosts

**Answer needed** — Which URL components does AI-008 permit in a terms link, and does the same decision apply to L-0413?

**Review notes** — AI-008 and portals/NOTES.md:359 leave permitted terms URL components unsettled. Related L-0413.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0422.md) · [app/portals/src/owner_ai_switch.rs#L151](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_ai_switch.rs#L151) · security · priority 678

### L-0428 · SecondFactor derives Debug and prints raw TOTP and recovery codes

**Answer needed** — Diagnostic redaction — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — portals/NOTES.md:45 and docs/spec/security.md:9–11 cover authentication. Diagnostic redaction unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0428.md) · [app/portals/src/owner_auth.rs#L151](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_auth.rs#L151) · security · priority 679

### L-0434 · Timing oracle reveals a correct owner password without the second factor

**Answer needed** — Timing requirements — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — docs/decisions.md:1353 D-1921 specifies generic refusal. SEC-040 covers throttling. Timing requirements unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0434.md) · [app/portals/src/owner_auth.rs#L484](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_auth.rs#L484) · security · priority 682

### L-0437 · New TOTP factor is active before the owner proves they enrolled it

**Answer needed** — Later confirmation — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions.md:1350 D-1918 covers initial enrollment. SEC-007 requires multiple recovery factors. Later confirmation unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0437.md) · [app/portals/src/owner_auth.rs#L761](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_auth.rs#L761) · security · priority 683

### L-0508 · One shared HelpForm lets each route accept the other form's fields, contrary to SEC-010; the test cannot catch it

**Answer needed** — Separate test coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — portals/NOTES.md:409 lists action-specific HelpForm fields. Separate test coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0508.md) · [app/portals/src/owner_help.rs#L558](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_help.rs#L558) · security · priority 685

### L-0518 · Cross-site refusals bypass noindex/no-store

**Answer needed** — Early quote-page response coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — SEC-042 and D-6851 docs/decisions.md:3624 require refusal controls. Early quote-page response coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0518.md) · [app/portals/src/quote_page.rs#L469](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/quote_page.rs#L469) · security · priority 686

### L-0556 · Pre-session cookie check accepts empty cookie values as valid

**Answer needed** — Invalid cookie handling — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/security.md:13,46 requires pre-session binding and rotation. Invalid cookie handling unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0556.md) · [app/portals/src/session.rs#L321](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/session.rs#L321) · security · priority 687

### L-0599 · Homeowner email placed raw into mailto: URI without RFC 6068 percent-encoding

**Answer needed** — Mailbox URI rules — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:43 identifies released email view. Mailbox URI rules unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0599.md) · [app/portals/templates/job_release.html#L10](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/templates/job_release.html#L10) · security · priority 688

### L-0628 · book_success does not validate charge ID format before persisting evidence and ledger entry

**Answer needed** — Charge identity assurance — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — payments/NOTES.md:76,263 separates test helper and book_success. Charge identity assurance unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0628.md) · [app/payments/src/charge.rs#L706](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/payments/src/charge.rs#L706) · security · priority 689

### L-0754 · Webhook source allowlist trusts a client-supplied edge header

**Answer needed** — Deployed provenance — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — core/NOTES.md:47 and payments/NOTES.md:279 define edge trust. Deployed provenance unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0754.md) · [app/payments/src/routes.rs#L169](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/payments/src/routes.rs#L169) · security · priority 691

### L-0805 · read_business_mailbox allows BusinessPurpose::BusinessText despite spec prohibiting mailbox reads under BusinessText

**Answer needed** — Mailbox refusal coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — privacy/NOTES.md:151,195 limits BusinessText to phone. Mailbox refusal coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0805.md) · [app/privacy/src/business_contacts.rs#L398](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/business_contacts.rs#L398) · security · priority 692

### L-0817 · keep_conversation_address accepts non-ASCII, invisible and display-name addresses that capture refuses

**Answer needed** — Shared character rules — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — docs/decisions.md:3269,3429 distinguishes whole-message and explicit address capture. Shared character rules unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0817.md) · [app/privacy/src/conversation_email.rs#L153](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/conversation_email.rs#L153) · security · priority 694

### L-0852 · Decoded VAULT_KEY copied into an unzeroized Key on the stack

**Answer needed** — Temporary key lifetime — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — privacy/NOTES.md:77,191 covers vault settings and rotation. Temporary key lifetime unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0852.md) · [app/privacy/src/photos.rs#L280](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/photos.rs#L280) · security · priority 697

### L-0867 · first_word reads back the surname for 'Last, First' names

**Answer needed** — Supported name order — Which operation takes precedence and what final state is required?

**Review notes** — docs/decisions-current.md:463 specifies first-word readback. CALL-005 requires first name. Supported name order unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0867.md) · [app/privacy/src/readback_reader.rs#L44](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/readback_reader.rs#L44) · security · priority 700

### L-0877 · SignedDelivery derives Debug and exposes the raw email body and signature

**Answer needed** — Diagnostic forms — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — PRIV-016, PRIV-026 and privacy/NOTES.md:10 govern inbound handling. Diagnostic forms unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0877.md) · [app/privacy/src/reader.rs#L101](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/reader.rs#L101) · security · priority 702

### L-0891 · Incomplete TLD allowlist lets valid bare domains bypass scrubbing

**Answer needed** — Shared core/NOTES.md:130 coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — AI-002 and privacy/NOTES.md:45,204 require domain removal. Shared core/NOTES.md:130 coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0891.md) · [app/privacy/src/scrub.rs#L916](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/scrub.rs#L916) · security · priority 703

### L-0914 · Seal key bytes copied into un-zeroized temporaries when building ciphers

**Answer needed** — Transient buffer lifetime — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — PRIV-024 and privacy/NOTES.md:34–35 address rotation. Transient buffer lifetime unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0914.md) · [app/privacy/src/vault.rs#L100](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/vault.rs#L100) · security · priority 705

### L-0917 · Plaintext contact copies are not zeroized

**Answer needed** — Explicit clearing requirement — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — privacy/NOTES.md:33,36–37 specifies audited reads. D-753 covers access. Explicit clearing requirement unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0917.md) · [app/privacy/src/vault.rs#L404](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/vault.rs#L404) · security · priority 707

### L-0920 · An unregistered read attempted inside a transaction is refused without any alert

**Answer needed** — Classification — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — SEC-047 and D-750 require purpose alerts. privacy/NOTES.md:43 addresses precondition refusals. Classification unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0920.md) · [app/privacy/src/vault.rs#L604](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/vault.rs#L604) · security · priority 708

### L-0950 · Link inserted into HTML without escaping

**Answer needed** — HTML representation — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — messaging/NOTES.md:227 D-3217 inserts links at provider time. HTML representation unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0950.md) · [app/messaging/src/signin_mail.rs#L120](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/signin_mail.rs#L120) · security · priority 709

### L-0952 · set_up_card puts the customer ID into the Stripe form without is_vendor_id (SEC-030)

**Answer needed** — Customer ID coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — adapters/NOTES.md:31 D-728 requires vendor ID validation. Customer ID coverage unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0952.md) · [app/adapters/src/payments.rs#L738](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/payments.rs#L738) · security · priority 710

### L-0964 · Raw answer holding the text body lives in plain, unzeroized buffers

**Answer needed** — How long does TXT-020 permit transient provider response copies to exist, and what disposal is required?

**Review notes** — adapters/NOTES.md:14,39–40 protects parsed SMS. Raw provider buffer lifetime unclear under TXT-020.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0964.md) · [app/adapters/src/sms.rs#L402](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/sms.rs#L402) · security · priority 711

### L-1065 · App role keeps full UPDATE, so pause history and identity columns are mutable

**Answer needed** — Identity-field policy — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — intake/NOTES.md:15 keeps UPDATE for pause closure under CON-029 and D-1229. Identity-field policy unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1065.md) · [migrations/0076_intake_optout_jobs.sql#L17](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0076_intake_optout_jobs.sql#L17) · security · priority 720

### L-1082 · App role can clear or rewrite removed_at, un-removing a detached card

**Answer needed** — Storage finality — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — payments/NOTES.md:58,287 permits removed_at updates per TD-SEC-33. Storage finality unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1082.md) · [migrations/0093_payments_customers_cards.sql#L50](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0093_payments_customers_cards.sql#L50) · security · priority 723

### L-1091 · stripe_intent_id check is far looser than the sibling Stripe ID checks

**Answer needed** — Persistence format — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — adapters/NOTES.md:31 requires validation before use. payments/NOTES.md:22 specifies pick association. Persistence format unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1091.md) · [migrations/0096_payments_charge.sql#L17](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0096_payments_charge.sql#L17) · security · priority 724

### L-1114 · Column UPDATE grant lets the app reopen or re-date closed lines

**Answer needed** — Subsequent corrections — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — calls/NOTES.md:45,63,91 allows audited closure updates. Subsequent corrections unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1114.md) · [migrations/0114_calls_pool.sql#L38](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0114_calls_pool.sql#L38) · security · priority 725

### L-1139 · Short-lived links have no upper bound on lifetime

**Answer needed** — Storage lifetime enforcement — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — privacy/NOTES.md:56,87 specifies ten minutes and TD-PRIV-04. Storage lifetime enforcement unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1139.md) · [migrations/0125_privacy_photos.sql#L24](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0125_privacy_photos.sql#L24) · security · priority 727

### L-1143 · Direct DELETE on privacy.photo_link is broader than the cascade needs

**Answer needed** — Independent deletion need — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — privacy/NOTES.md:20,116 grants photo and link deletion under T092. Independent deletion need unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1143.md) · [migrations/0127_privacy_retention_purge.sql#L20](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0127_privacy_retention_purge.sql#L20) · security · priority 728

### L-1157 · Member FKs do not tie the member to the row's business

**Answer needed** — Association after membership changes — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — businesses/NOTES.md:218–220 requires current membership under SEC-024. Association after membership changes unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1157.md) · [migrations/0142_businesses_email_verification.sql#L18](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0142_businesses_email_verification.sql#L18) · security · priority 729

### L-1169 · Unrestricted UPDATE lets the app rewrite ownership and history of an append-only log

**Answer needed** — Identity update authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — messaging/NOTES.md:182–183 allows mutable delivery timestamps. Identity update authority unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1169.md) · [migrations/0146_messaging_notice_log.sql#L25](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0146_messaging_notice_log.sql#L25) · security · priority 731

### L-1236 · Unbounded body_purged_at timestamp permitted by trigger and column grant

**Answer needed** — Timestamp authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — jobs/NOTES.md:74,115 requires irreversible purge per TD-PRIV-22. Timestamp authority unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1236.md) · [migrations/0175_jobs_feedback_purge.sql#L18](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0175_jobs_feedback_purge.sql#L18) · security · priority 734

### L-1259 · Per-phone refusal digests have no retention path for the app role

**Answer needed** — What retention period and cleanup authority apply to daily phone refusal digests?

**Review notes** — calls/NOTES.md:113,117 sets daily accounting without specifying retention.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1259.md) · [migrations/0185_calls_link_request.sql#L40](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0185_calls_link_request.sql#L40) · security · priority 736

### L-1263 · No foreign key or composite tenant constraint linking line_id and business_id

**Answer needed** — Transfer association — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — docs/architecture.md:181 prohibits cross-schema keys. messaging/NOTES.md:226 covers phone_approval.rs. Transfer association unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1263.md) · [migrations/0187_messaging_sender_held.sql#L13](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0187_messaging_sender_held.sql#L13) · security · priority 737

### L-1272 · Stated one-digest-per-mailbox-per-version invariant is not enforced

**Answer needed** — Version cardinality — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — privacy/NOTES.md:139–140 defines transactional reindexing. Version cardinality unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1272.md) · [migrations/0188_privacy_business_contacts.sql#L29](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0188_privacy_business_contacts.sql#L29) · security · priority 738

### L-1274 · Table-wide UPDATE grants let the app rewrite identity and timing columns, not just the moving ones

**Answer needed** — Other field updates — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — ops/NOTES.md:66 defines opening and reminder through digest_rows.rs. Other field updates unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1274.md) · [migrations/0193_ops_owner_digest.sql#L34](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0193_ops_owner_digest.sql#L34) · security · priority 739

### L-1284 · Table-wide UPDATE grant allows mutating immutable session identity and key_digest columns

**Answer needed** — Session identity authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — intake/NOTES.md:306,531 covers mutable language and verification. Session identity authority unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1284.md) · [migrations/0191_intake_request_source.sql#L27](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0191_intake_request_source.sql#L27) · security · priority 741

### L-1291 · Table-wide UPDATE grant on help_keyword includes the primary key

**Answer needed** — Identity mutation — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — ops/NOTES.md:67,80 names sole help-keyword writer. Identity mutation unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1291.md) · [migrations/0194_help_requests.sql#L40](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0194_help_requests.sql#L40) · security · priority 742

### L-1301 · subject CHECK does not enforce the IDs-only rule from the header

**Answer needed** — Storage-level subject enforcement — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — recovery/NOTES.md:12–14 requires append-only replay IDs. Storage-level subject enforcement unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1301.md) · [migrations/0199_recovery_replay.sql#L28](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0199_recovery_replay.sql#L28) · security · priority 743

### L-1333 · Broad DELETE privilege granted to askhava_app without visible RLS or tenant scoping

**Answer needed** — Separate database authority — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — intake/NOTES.md:485,518–519 documents scoped INT-038 deletion. Separate database authority unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1333.md) · [migrations/0211_intake_web_chat_language.sql#L7](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0211_intake_web_chat_language.sql#L7) · security · priority 744

### L-1345 · Column UPDATE grant lets the app clear or rewrite used_at, so single use is not enforced in the database

**Answer needed** — Storage immutability — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:456–457 D-5750 requires guarded single use and audited act_once. Storage immutability unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1345.md) · [migrations/0217_portals_data_request_link.sql#L21](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0217_portals_data_request_link.sql#L21) · security · priority 746

### L-1346 · Table-wide UPDATE grant lets the app rewrite a sealed address in place without rotating id or confirm_salt

**Answer needed** — Independent enforcement — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — privacy/NOTES.md:157 D-5421 requires new identity and cleared state on replacement. Independent enforcement unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1346.md) · [migrations/0215_update_email_choice.sql#L25](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0215_update_email_choice.sql#L25) · security · priority 747

### L-1356 · No sealed-length CHECK on email, unlike every other vault field

**Answer needed** — Storage length rules — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/privacy.md:6 and privacy/NOTES.md:170–172 require encryption. Storage length rules unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1356.md) · [migrations/0218_privacy_conversation_email.sql#L18](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0218_privacy_conversation_email.sql#L18) · security · priority 748

### L-1382 · Recruiting subject accepts CR/LF and other control characters

**Answer needed** — Single-line validation — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/businesses.md:52 and businesses/NOTES.md:106 require honest subjects. Single-line validation unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1382.md) · [app/businesses/src/consent.rs#L576](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/consent.rs#L576) · security · priority 750

### L-1383 · Stop link only checked for the site prefix, not that it is a working opt-out link

**Answer needed** — Destination verification — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — BIZ-048 docs/spec/businesses.md:52 and businesses/NOTES.md:106 require functioning opt-out. Destination verification unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1383.md) · [app/businesses/src/consent.rs#L580](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/consent.rs#L580) · security · priority 751

### L-1384 · Resending within CODE_LIFE resets failed-attempt counter when check was closed

**Answer needed** — Episode end — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — businesses/NOTES.md:221 sets carryover and SEC-055 addresses active challenges. Episode end unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1384.md) · [app/businesses/src/email_verification.rs#L117](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/email_verification.rs#L117) · security · priority 752

### L-1385 · Same-second resend does not invalidate the previous mailbox code

**Answer needed** — Same-second replacement — Which operation takes precedence and what final state is required?

**Review notes** — businesses/NOTES.md:111–112 closes earlier requests. SEC-055 permits reuse. Same-second replacement unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1385.md) · [app/businesses/src/email_verification.rs#L83](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/email_verification.rs#L83) · security · priority 753

### L-1389 · MailboxTaken refusals bypass required audit logging

**Answer needed** — Separate audit — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — businesses/NOTES.md:111 requires refusal audit. Line 353 D-5301 rejects occupied addresses before request opening. Separate audit unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1389.md) · [app/businesses/src/email_verification.rs#L411](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/email_verification.rs#L411) · security · priority 754

### L-1435 · CRATE_NOTES regex '$' accepts a trailing newline, widening the shared-notes exemption

**Answer needed** — Canonical filename exceptions — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — AGENTS.md:13,36 distinguishes notes and machinery. Canonical filename exceptions unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1435.md) · [runner/verify.py#L27](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/runner/verify.py#L27) · security · priority 756

### L-1438 · Required checks are matched by name only, not by the producing app or workflow

**Answer needed** — Required producer provenance — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — AGENTS.md:68–69 lists Ci, Twin and Ally. Required producer provenance unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1438.md) · [runner/verify.py#L97](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/runner/verify.py#L97) · security · priority 757

### L-1447 · Malformed percent-encoded job IDs bypass the uniform refusal and audit path

**Answer needed** — SEC-048 classification of malformed routes — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — server/NOTES.md:354,424 requires uniform rejection. SEC-048 classification of malformed routes unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1447.md) · [app/server/src/job_page_route.rs#L264](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/job_page_route.rs#L264) · security · priority 758

### L-1457 · Unfiltered underlying error string logged on startup refusal

**Answer needed** — Startup diagnostics — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — SEC-001 and PRIV-016 restrict logs. core/NOTES.md:45 covers structured logging. Startup diagnostics unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1457.md) · [app/server/src/lib.rs#L1021](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/lib.rs#L1021) · security · priority 759

### L-1491 · Bootstrap owner password held in plain String without zeroization

**Answer needed** — Buffer lifetime — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — docs/spec/security.md:48 and portals/NOTES.md:270 restrict bootstrap. Buffer lifetime unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1491.md) · [app/server/src/main.rs#L220](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/main.rs#L220) · security · priority 760

### L-1494 · TOTP secret and recovery codes printed to stdout without checking it is a terminal

**Answer needed** — Handoff channel — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — SEC-001 and SEC-044 prohibit logging and restrict bootstrap. Handoff channel unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1494.md) · [app/server/src/main.rs#L232](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/main.rs#L232) · security · priority 761

### L-1511 · The first break permanently halts verification of every later audit row

**Answer needed** — Segment handling after discontinuity — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — PRIV-029 and server/NOTES.md:129,363,429 cover alerts and retries. Segment handling after discontinuity unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1511.md) · [app/server/src/offdb_stream.rs#L275](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/offdb_stream.rs#L275) · security · priority 762

### L-1513 · Request-log purge silently treats filesystem errors as an absent directory

**Answer needed** — Inaccessible stores — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/privacy.md:33 and server/NOTES.md:129 specify 30-day retention and nightly cleanup. Inaccessible stores unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1513.md) · [app/server/src/offdb_stream.rs#L307](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/offdb_stream.rs#L307) · security · priority 763

### L-1525 · Malformed evidence forms bypass CSRF rejection auditing

**Answer needed** — Parser classification — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — server/NOTES.md:319 D-5410 covers EvidenceBody. SEC-048 requires CSRF refusal events. Parser classification unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1525.md) · [app/server/src/owner_tools.rs#L151](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/owner_tools.rs#L151) · security · priority 766

### L-1548 · Configuration secrets are unnecessarily duplicated in ordinary Strings

**Answer needed** — Transient copies — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — server/NOTES.md:11–13,161 and docs/spec/privacy.md:32 cover release and redaction. Transient copies unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1548.md) · [app/server/src/release_sink.rs#L489](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/release_sink.rs#L489) · security · priority 767

### L-1549 · Stripe base URL is not tied to the adapter mode; outside live it may be plaintext http to any host

**Answer needed** — Non-live release transport limits — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/security.md:36,40 permits development stand-ins. Non-live release transport limits unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1549.md) · [app/server/src/release_sink.rs#L569](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/release_sink.rs#L569) · security · priority 768

### L-1804 · Photo link minted and audited before knowing the text can be sent

**Answer needed** — Issuance versus eligibility timing — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — intake/NOTES.md:425,452 requires request consent. docs/decisions.md:3150 describes photo links. Issuance versus eligibility timing unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1804.md) · [app/intake/src/photos.rs#L559](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/photos.rs#L559) · security · priority 770

### L-1819 · Missing inbox record is silently accepted when legacy flag is true

**Answer needed** — Legacy absence policy — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-6563 docs/decisions.md:3379 requires inbox rechecks. intake/NOTES.md:426–427 covers rebind. Legacy absence policy unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1819.md) · [app/intake/src/picture_text.rs#L290](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/picture_text.rs#L290) · security · priority 771

### L-1932 · Any typed number is stored permanently in the vault before it is verified

**Answer needed** — Unverified contact retention — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — docs/decisions.md:3844 and intake/NOTES.md:533 cover normalization and admission. Unverified contact retention unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1932.md) · [app/intake/src/web_chat.rs#L637](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/web_chat.rs#L637) · security · priority 772

### L-1934 · Verification SMS can be sent after an under-13 session is deleted

**Answer needed** — Pending cancellation — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-7175 docs/decisions.md:3766 covers send reservation. intake/NOTES.md:485 covers age stops. Pending cancellation unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1934.md) · [app/intake/src/web_chat.rs#L647](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/web_chat.rs#L647) · security · priority 773

### L-1962 · Unclear rows are never validated, so a typo silently leaves coverage in place

**Answer needed** — Unknown label handling — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/licensing.md:39,47 and licensing/NOTES.md:54,75 exclude unclear coverage. Unknown label handling unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1962.md) · [app/licensing/src/class_map.rs#L269](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/licensing/src/class_map.rs#L269) · security · priority 774

### L-2023 · Empty or blank license number is not rejected before the vendor call and row match

**Answer needed** — Blank input admission — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — licensing/NOTES.md:58,81 requires one match and cites signup_own_record.rs. Blank input admission unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2023.md) · [app/licensing/src/own_record.rs#L152](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/licensing/src/own_record.rs#L152) · security · priority 775

### L-2037 · Random UUID tie-breaker can misorder simultaneous license checks

**Answer needed** — Exact tie ordering — Which operation takes precedence and what final state is required?

**Review notes** — D-7027 docs/decisions.md:3719 addresses test timestamps in license_lookup_failures.rs:264. Exact tie ordering unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2037.md) · [app/licensing/src/service.rs#L382](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/licensing/src/service.rs#L382) · security · priority 776

### L-2079 · held_until fails open: a time-zone lookup error means 'send now' instead of 'hold'

**Answer needed** — Zone lookup failure — What must persist, be reported or be retried in this case?

**Review notes** — messaging/NOTES.md:51,112 and docs/decisions.md:2709 cover quiet hours. Zone lookup failure unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2079.md) · [app/messaging/src/business_notices.rs#L179](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/business_notices.rs#L179) · security · priority 779

### L-2102 · PostalAddress accepts ordinary residential addresses

**Answer needed** — What redacted approval record establishes that the shared footer mailbox is registered for this use? Separate registration from PO box syntax.

**Review notes** — D-1380 and D-3095 docs/decisions.md:1064,1761 define one checked PostalAddress for all senders under SEC-028. Syntax can establish format but cannot prove private mailbox registration. Actual approved mailbox evidence remains external. L-2104 concerns the specific PO box grammar.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2102.md) · [app/messaging/src/email.rs#L129](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/email.rs#L129) · security · priority 781

### L-2107 · Debug derive exposes single-use tokens and text bodies held in Notice and NewEmail

**Answer needed** — Diagnostic content — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — docs/spec/privacy.md:20,32 and messaging/NOTES.md:21,227–228 restrict tracing. Diagnostic content unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2107.md) · [app/messaging/src/email.rs#L155](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/email.rs#L155) · security · priority 783

### L-2191 · Unsupported digest versions are silently discarded

**Answer needed** — Unsupported versions — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — messaging/NOTES.md:312 and docs/runbook.md:214–223 require version continuity. Unsupported versions unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2191.md) · [app/messaging/src/models.rs#L744](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/models.rs#L744) · security · priority 784

### L-2212 · Rerun of a purged message re-creates its inbox_contact row after consent_purge

**Answer needed** — Late events beyond retention — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — docs/spec/security.md:21 requires idempotence. messaging/NOTES.md:242–243,309 covers purge. Late events beyond retention unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2212.md) · [app/messaging/src/optout.rs#L225](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/optout.rs#L225) · security · priority 786

### L-2289 · Normalized homeowner phone loses secret-memory protection

**Answer needed** — Temporary lifetime — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — messaging/NOTES.md:51,126 and docs/spec/privacy.md:20,32 restrict phone handling. Temporary lifetime unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2289.md) · [app/messaging/src/send_window.rs#L82](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/send_window.rs#L82) · security · priority 787

### L-2390 · caller_digest accepts invalid E.164 numbers beginning with zero

**Answer needed** — Leading zeros — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-2092 docs/decisions.md:1435 assigns nonstandard callers shared accounting. docs/spec/calls.md:29 sets limits. Leading zeros unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2390.md) · [app/calls/src/pins.rs#L139](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/pins.rs#L139) · security · priority 788

### L-2408 · Read-back PII copied into non-zeroizing temporary strings

**Answer needed** — Speech buffer lifetime — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — docs/spec/calls.md:29 and docs/spec/privacy.md:20,32 cover readback and logs. Speech buffer lifetime unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2408.md) · [app/calls/src/routing.rs#L324](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/routing.rs#L324) · security · priority 789

### L-2451 · WebP metadata check misses the real EXIF chunk and binary GPS data

**Answer needed** — Independent asset verification — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — site/NOTES.md:44 prohibits EXIF and XMP. Independent asset verification unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2451.md) · [app/site/src/assets.rs#L268](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/site/src/assets.rs#L268) · security · priority 790

### L-2452 · SVG no-script guard bypassable by event handler after newline or tab

**Answer needed** — Permitted markup policy — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — site/NOTES.md:44 describes embedded SVG. Permitted markup policy unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2452.md) · [app/site/src/assets.rs#L287](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/site/src/assets.rs#L287) · security · priority 791

### L-2467 · Failed AI-switch read hides the AI-026 disclosure while AI may still be on

**Answer needed** — Switch uncertainty — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/ai.md:30 requires disclosure when enabled. site/NOTES.md:32,37 covers fallback. Switch uncertainty unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2467.md) · [app/site/src/chat.rs#L657](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/site/src/chat.rs#L657) · security · priority 792

### L-2517 · VendorHttp accepts plain http and userinfo in base URL for credentialed vendors

**Answer needed** — Credentialed transport policy — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/security.md:36 and adapters/NOTES.md:21,24,87 distinguish stand-ins. Credentialed transport policy unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2517.md) · [app/adapters/src/base.rs#L375](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/base.rs#L375) · security · priority 793

### L-2549 · Photo purge unlink is never made durable (no parent directory fsync)

**Answer needed** — Interruption durability — What must persist, be reported or be retried in this case?

**Review notes** — docs/decisions-current.md:476 and adapters/NOTES.md:37 require repeatable deletion. Interruption durability unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2549.md) · [app/adapters/src/storage.rs#L266](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/storage.rs#L266) · security · priority 795

### L-2554 · Directory symlink exclusion is vulnerable to a replacement race

**Answer needed** — Concurrent namespace ownership — Which operation takes precedence and what final state is required?

**Review notes** — adapters/NOTES.md:37 specifies isolation. Concurrent namespace ownership unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2554.md) · [app/adapters/src/storage.rs#L327](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/storage.rs#L327) · security · priority 796

### L-2583 · Business-name check only matches the exact full folded name

**Answer needed** — Required aliases — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/ai.md:23 and docs/decisions-current.md:616 assign business names to callers. Required aliases unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2583.md) · [app/ai/src/output_checks.rs#L191](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/ai/src/output_checks.rs#L191) · security · priority 800

### L-2594 · Added-name check only fires when the first character is uppercase

**Answer needed** — Additional coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/decisions-current.md:616,623 covers capitals. docs/spec/ai.md:23 prohibits invented facts. Additional coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2594.md) · [app/ai/src/output_checks.rs#L309](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/ai/src/output_checks.rs#L309) · security · priority 801

### L-2613 · Written derives Debug and prints the homeowner's words or AI text

**Answer needed** — Emission — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — docs/spec/ai.md:8 and docs/decisions-current.md:450 require scrubbed inputs and safe diagnostics. Emission unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2613.md) · [app/ai/src/writer.rs#L40](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/ai/src/writer.rs#L40) · security · priority 802

### L-2614 · WriteSources derives Debug over her answers and photo notes

**Answer needed** — Source emission — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — ai/NOTES.md:53 identifies WriteSources. core/NOTES.md:45 requires redaction. Source emission unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2614.md) · [app/ai/src/writer.rs#L18](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/ai/src/writer.rs#L18) · security · priority 803

### L-2619 · email_from_name accepts CR/LF and quote characters

**Answer needed** — Allowed characters — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — core/NOTES.md:33–35,53 and messaging/NOTES.md:92 describe compiled names. Allowed characters unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2619.md) · [app/core/src/brand.rs#L189](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/brand.rs#L189) · security · priority 804

### L-2621 · Sender local part accepts header and address metacharacters and control characters

**Answer needed** — Mailbox grammar — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — core/NOTES.md:53 and messaging/NOTES.md:92 specify alignment. Mailbox grammar unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2621.md) · [app/core/src/brand.rs#L384](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/brand.rs#L384) · security · priority 805

### L-2633 · Redacted deserialization errors can echo the contact value

**Answer needed** — Parser error coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/spec/privacy.md:32 and core/NOTES.md:45 require masking. Parser error coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2633.md) · [app/core/src/logging.rs#L77](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/logging.rs#L77) · security · priority 807

### L-2636 · scrub_text misses percent-encoded emails and phones

**Answer needed** — Encoded contact coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/decisions-current.md:450 and core/NOTES.md:49 prohibit personal telemetry. Encoded contact coverage unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2636.md) · [app/core/src/logging.rs#L285](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/logging.rs#L285) · security · priority 808

### L-2637 · Request span logs the HTTP method verbatim, unvalidated

**Answer needed** — Additional metadata — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — core/NOTES.md:45,122 specifies templates and safe IDs. Additional metadata unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2637.md) · [app/core/src/logging.rs#L206](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/logging.rs#L206) · security · priority 809

### L-2651 · Untrimmed license base URL, and tab or newline inside any base URL host, bypass the live local-host guard

**Answer needed** — License preprocessing coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — core/NOTES.md:131 documents L-2649 host agreement. License preprocessing coverage unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2651.md) · [app/core/src/settings.rs#L919](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/settings.rs#L919) · security · priority 810

### L-2676 · Unsupported domain endings allow external links

**Answer needed** — Profile coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — BIZ-022 and PICK-007 exclude links. core/NOTES.md:130 defines multilingual labels. Profile coverage unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2676.md) · [app/businesses/src/about_us.rs#L41](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/about_us.rs#L41) · security · priority 813

### L-2678 · Contact wording list covers only first-person singular, so "call us" passes

**Answer needed** — Plurals — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — PICK-007 names singular invitations. BIZ-022 excludes channel directions. Plurals unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2678.md) · [app/businesses/src/about_us.rs#L23](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/about_us.rs#L23) · security · priority 815

### L-2679 · Channel list omits common directories and social platforms

**Answer needed** — List exhaustiveness — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — BIZ-022 lists channels. D-1703 specifies whole words. List exhaustiveness unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2679.md) · [app/businesses/src/about_us.rs#L37](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/about_us.rs#L37) · security · priority 816

### L-2685 · Link screen bypassed by spelled-out, spaced or Unicode dots and at-signs

**Answer needed** — Which spoken and typographic punctuation forms are explicitly in scope for BIZ-022?

**Review notes** — businesses/NOTES.md:377 and core/NOTES.md:129 cover normalization. BIZ-022 omits spoken punctuation.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2685.md) · [app/businesses/src/about_us.rs#L168](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/about_us.rs#L168) · security · priority 817

### L-2701 · Future-dated verification requests bypass code expiry

**Answer needed** — Clock skew — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — SEC-038 and businesses/NOTES.md:234 distinguish freshness and request timing. Clock skew unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2701.md) · [app/businesses/src/backup_address.rs#L258](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L258) · security · priority 820

### L-2703 · Removing a pending backup bypasses required audit logging

**Answer needed** — Pending cancellation classification — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — SEC-024 and businesses/NOTES.md:83,236 cover change and removal. Pending cancellation classification unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2703.md) · [app/businesses/src/backup_address.rs#L295](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L295) · security · priority 821

### L-2810 · Protocol-relative nested links bypass the link screen

**Answer needed** — Relative references — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-3037 and businesses/NOTES.md:97–98 prohibit embedded links. Relative references unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2810.md) · [app/businesses/src/links.rs#L328](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/links.rs#L328) · security · priority 826

### L-2815 · Nested-link screen misses double-encoded and scheme-less links

**Answer needed** — Interpretation depth — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — businesses/NOTES.md:98 and D-3037 require decoded screening. Interpretation depth unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2815.md) · [app/businesses/src/links.rs#L328](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/links.rs#L328) · security · priority 829

### L-2817 · Phone screen counts only ASCII digits, so a number in non-ASCII digits gets through

**Answer needed** — Review-link parity — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — businesses/NOTES.md:98 defines digit rule. core/NOTES.md:129 normalizes scripts. Review-link parity unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2817.md) · [app/businesses/src/links.rs#L363](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/links.rs#L363) · security · priority 830

### L-2937 · Timing Debug exposes homeowner-provided text

**Answer needed** — Standalone diagnostics — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — quotes/NOTES.md:36,58 documents screened timing fields. Standalone diagnostics unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2937.md) · [app/quotes/src/cards.rs#L39](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/quotes/src/cards.rs#L39) · security · priority 834

### L-0055 · Malformed cross-site requests bypass CSRF security-event recording

**Answer needed** — Malformed form order — Which operation takes precedence and what final state is required?

**Review notes** — SEC-042 and SEC-048 require refusal and event logging. server/NOTES.md:204,338 covers signup. Malformed form order unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0055.md) · [app/server/src/business_signup.rs#L1211](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/business_signup.rs#L1211) · security · priority 835

### L-0432 · Early return in TOTP loop on consumed step skips remaining factors

**Answer needed** — Multiple matching enrolled factors — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:141,268–269 and owner_auth.rs tests:169–181 document replay rules. Multiple matching enrolled factors remain unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0432.md) · [app/portals/src/owner_auth.rs#L389](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_auth.rs#L389) · bug · priority 871

### L-0477 · Out-of-range or future Stripe answer dates accepted; negative-year dates become a Database error instead of Refused

**Answer needed** — Allowed year range — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/spec/quotes-pick.md:52 and docs/decisions.md:2458 require newest dated filing. owner_portal.rs:1759–1770 parses civil dates. owner_tools.rs:533–555 covers ordinary dates. Allowed year range unconfirmed.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0477.md) · [app/portals/src/owner_portal.rs#L1733](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_portal.rs#L1733) · bug · priority 874

### L-0716 · Unchecked i64 addition of Stripe-supplied amounts in the match totals

**Answer needed** — What provider limits and supported aggregation window bound the total in cents?

**Review notes** — payments/models.rs:679–695,805–810 validates individual amounts without a sum bound. reconcile.rs:365–375,397–413 accumulates pages. D-2304 docs/decisions.md:1494 uncaps catch-up. reconcile_catch_up.rs:329 tests 250 charges. No supported provider volume reaching i64 totals established.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0716.md) · [app/payments/src/reconcile.rs#L406](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/payments/src/reconcile.rs#L406) · bug · priority 881

### L-1622 · mark_card_sent result ignored; cards sent while the card stays unsent

**Answer needed** — Can a supported worker clock precede recorded_at on first send?

**Review notes** — order.rs:267–271 records the card before dispatch. cards_out.rs:268–278,357–368 recognizes approved cards and emergency reruns. quotes/job_text.rs:296–306 conflates ineligible timestamps with previous sends. cards_out.rs integration:438–492 covers changed, missing and repeated cards.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1622.md) · [app/intake/src/cards_out.rs#L401](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/cards_out.rs#L401) · bug · priority 900

### L-1735 · Issuing a new text token invalidates links in previously queued messages

**Answer needed** — When a new token is issued, must distinct pending notices be cancelled, refreshed or delivered as queued?

**Review notes** — Documented controls only. jobs/NOTES.md:15 specifies replacement revokes the previous live link. intake/NOTES.md:90–91,146 requires version eligibility and a working link, citing homeowner_job_texts.rs. Whether distinct pending notices are superseded before dispatch remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1735.md) · [app/intake/src/job_texts.rs#L763](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/job_texts.rs#L763) · bug · priority 905

### L-1861 · Coverage replies do not verify job ownership

**Answer needed** — Does the approved request association apply to both count and split workflows, including the case in L-1863?

**Review notes** — Documented controls only. intake/NOTES.md:85–86,275 describes count and split workflows, while :430–431,501 documents unique request resolution and job_request_resolution.rs. Whether each coverage caller guarantees the same association remains unverified. Related L-1863.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1861.md) · [app/intake/src/routing.rs#L445](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/routing.rs#L445) · bug · priority 918

### L-1936 · New-request limit is consumed or refused even when no new request is opened

**Answer needed** — Does a committed attachment count under SEC-014?

**Review notes** — Documented controls only. T103.md:9 requires admission before creating a new request. intake/NOTES.md:109–110 specifies transactional accounting, :412,509 distinguishes fresh opening from attachment and cites web_dispatch_zip.rs.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1936.md) · [app/intake/src/web_chat.rs#L962](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/web_chat.rs#L962) · bug · priority 924

### L-2298 · LIMIT 1 without ORDER BY makes the matched line nondeterministic across key versions

**Answer needed** — Same-line agreement throughout version rotation — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-3566 requires rollback on directory conflict. messaging/NOTES.md:224 describes pending links. Same-line agreement throughout version rotation unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2298.md) · [app/messaging/src/sender_pending.rs#L36](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/sender_pending.rs#L36) · bug · priority 988

### L-2368 · Conflict path ignores `line`: dialed SID joined to, and start returned from, another line's row

**Answer needed** — Serialization with concurrent first start — Which operation takes precedence and what final state is required?

**Review notes** — D-6364 and call_turn_binding.rs cover concurrent connects. calls/NOTES.md:127–128,156 describes fallback and parent locking. Serialization with concurrent first start unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2368.md) · [app/calls/src/handlers.rs#L206](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/handlers.rs#L206) · bug · priority 992

### L-2787 · Letter-code contract is stale in NOTES.md and the attempt is not handed to the mailer

**Answer needed** — What approved integration record establishes the required association between the printed letter and its issuance?

**Review notes** — D-1699 deferred Lob composition. D-1849 and email_verification.rs:214 distinguish letter episodes. Printed code association requires integration evidence.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2787.md) · [app/businesses/src/identity.rs#L162](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/identity.rs#L162) · bug · priority 993

### L-0404 · update_passkey silently ignores zero affected rows

**Answer needed** — Removal during issuance — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:141,474,498 and D-6248 cover passkeys and limits. Removal during issuance is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0404.md) · [app/portals/src/models.rs#L507](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/models.rs#L507) · bug · priority 1009

### L-0526 · Signed abs() on cents can overflow for i64::MIN

**Answer needed** — What is the minimum supported signed amount, including historic adjustments, and where is that bound enforced?

**Review notes** — scorecard.rs:269–273,349–352 gets averages. payments/scorecard_inputs.rs:41–53,69–79 requires exactly one paid introduction and net loss of 2^63 cents. No supported amount history established.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0526.md) · [app/portals/src/scorecard.rs#L272](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/scorecard.rs#L272) · bug · priority 1027

### L-0802 · Length limit counts chars, not octets, and the only shape check is that an @ is present

**Answer needed** — Accepted mailbox encoding and delivery provider byte ceiling — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — business_contacts.rs:30–31,134–146 documents characters while citing octets. Accepted mailbox encoding and delivery provider byte ceiling unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0802.md) · [app/privacy/src/business_contacts.rs#L143](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/business_contacts.rs#L143) · bug · priority 1062

### L-1375 · IPv4-mapped IPv6 edge address never matches Cloudflare's IPv4 ranges

**Answer needed** — Production mapped IPv6 representation and equivalent IPv4 requirements — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — SEC-040 and core/NOTES.md:47 define trust. docs/architecture/02-server.md:7 covers attribution. Production mapped IPv6 representation and equivalent IPv4 requirements remain unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1375.md) · [app/core/src/rate_limit.rs#L171](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/rate_limit.rs#L171) · bug · priority 1136

### L-1467 · Partial vault key pair silently succeeds in Dev/Ci in register_inbound_retry

**Answer needed** — Worker startup parity — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — server/NOTES.md:8,53,117 rejects partial job_text_keys and allows optional retry in Dev/CI under D-3173. Worker startup parity unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1467.md) · [app/server/src/lib.rs#L2489](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/lib.rs#L2489) · bug · priority 1148

### L-1480 · Short-circuit skips vault configuration validation

**Answer needed** — Partial settings policy with email off — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — server/NOTES.md:259,280 distinguishes vault checks and conditional email scheduling. D-3750 allows inactive drain. Partial settings policy with email off unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1480.md) · [app/server/src/lib.rs#L2848](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/lib.rs#L2848) · bug · priority 1149

### L-1581 · Accepted-pick validation has a check-then-queue race

**Answer needed** — accepted_quote_email.rs:302,385 leaves concurrent ending — Which operation takes precedence and what final state is required?

**Review notes** — PICK-042 docs/spec/quotes-pick.md:46 requires accepted copy. intake/NOTES.md:31–32 and accepted_quote.rs:4–11 require current accepted pick. accepted_quote_email.rs:302,385 leaves concurrent ending unresolved.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1581.md) · [app/intake/src/accepted_quote.rs#L56](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/accepted_quote.rs#L56) · bug · priority 1158

### L-2044 · British Columbia overlay codes are missing from the Mountain timezone

**Answer needed** — Which of the reported British Columbia overlays have assigned exchanges observing Dawson Creek time? Give a dated allocation source for each.

**Review notes** — D-765 requires geographic completeness. libphonenumber map_data.txt:469,476–477,504,1223,1526 distinguishes 250 from the listed overlays and does not substantiate Dawson Creek coverage for each. area_codes.json:20,24 and tests/area_codes.rs:33–39 do not settle this.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2044.md) · [app/messaging/area_codes.json#L24](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/area_codes.json#L24) · bug · priority 1242

### L-2045 · Newfoundland and Labrador overlay code 879 is missing from the Labrador timezone

**Answer needed** — Which Labrador clocks, including seasonal changes, apply to assigned 879 exchanges?

**Review notes** — area_codes.json:14,25 uses St Johns alone for 879. libphonenumber map_data.txt:1376,1825 lists a second offset but not the same zone as 709. This is insufficient for Labrador seasonal rules. Phoenix and Newfoundland already bound ordinary sends.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2045.md) · [app/messaging/area_codes.json#L25](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/area_codes.json#L25) · bug · priority 1243

### L-2046 · Saskatchewan area codes are missing from the Mountain timezone

**Answer needed** — Which area codes in the report have assigned exchanges following Lloydminster time, and what clocks must be displayed?

**Review notes** — area_codes.json:18–19 uses Regina. libphonenumber map_data.txt:650,954,1202 does not establish the proposed Lloydminster assignment. rules.rs:214–223 already covers ordinary Edmonton hours via Phoenix and Regina. Display completeness remains open.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2046.md) · [app/messaging/area_codes.json#L19](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/area_codes.json#L19) · bug · priority 1244

### L-2047 · Overlay 448 missing from America/Chicago although its parent 850 spans Central

**Answer needed** — Does the current 448 assignment cover Central time as well as Eastern? Distinguish the overlay footprint from allocated exchanges.

**Review notes** — area_codes.json:2–3 gives 850 two zones and 448 one. libphonenumber map_data.txt:944 assigns 448 Eastern only. Florida overlay area coverage remains unresolved. Phoenix and Eastern already constrain ordinary sends.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2047.md) · [app/messaging/area_codes.json#L3](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/area_codes.json#L3) · bug · priority 1245

### L-2104 · PO box check is an unanchored substring and accepts street names ending in 'po' followed by 'box'

**Answer needed** — What mailbox format and registration evidence are required, separately from the shared registration question in L-2102?

**Review notes** — SEC-028 requires an approved mailbox. server/NOTES.md:31,239 documents configuration without prescribing syntax or registration evidence.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2104.md) · [app/messaging/src/email.rs#L131](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/email.rs#L131) · bug · priority 1253

### L-2186 · stale_sending puts rows with no claim time last despite 'oldest first'

**Answer needed** — Legacy priority between creation and claim — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — models.rs:263,372–381 timestamps claims. Migration 0182:17 permits missing times. outbox_sender.rs:289 bounds recovery. Legacy priority between creation and claim is unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2186.md) · [app/messaging/src/models.rs#L381](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/models.rs#L381) · bug · priority 1265

### L-2320 · Twilio partially_delivered status silently dropped, text stays at Sent

**Answer needed** — Partial delivery support — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — TXT-013 docs/spec/messaging.md:17 and status.rs:29–40 cover ordinary results. handlers.rs:88 and outbox_end_states.rs:202–205 cover internal states. Partial delivery support unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2320.md) · [app/messaging/src/status.rs#L40](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/status.rs#L40) · bug · priority 1285

### L-2334 · Segment count ignores that 2-unit characters cannot be split across segments, so it undercounts

**Answer needed** — How does the provider count a two-unit character at a segment boundary under TXT-044?

**Review notes** — templates.rs:310–335 totals units. template_registry.rs:189–194 tests boundaries. TXT-044 docs/spec/messaging.md:48 omits multi-unit splitting.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2334.md) · [app/messaging/src/templates.rs#L335](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/templates.rs#L335) · bug · priority 1287

### L-2745 · Backup removed_at overrides the removed member's cut-off

**Answer needed** — Later removal extension — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — businesses/NOTES.md:295 D-3552 lists both cutoffs. contact_ids.rs:28–35,67–72 recognizes either for business_contacts.rs:87. Integration :158–196 covers backups. Later removal extension unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2745.md) · [app/businesses/src/contact_ids.rs#L71](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/contact_ids.rs#L71) · bug · priority 1323

### L-2885 · No-op town and job-type saves generate false field_changed audit events

**Answer needed** — Unchanged normalization audit semantics — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — capability.rs:406–407 calls service.rs:478–505,514–543 logging replacements. business_edit_lock.rs:30–49 covers concurrency. Unchanged normalization audit semantics unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2885.md) · [app/businesses/src/service.rs#L496](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/service.rs#L496) · bug · priority 1337

### L-2928 · Fee-free determination ignores stored trade/job-type pairs

**Answer needed** — Conflicting free pairs — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — card_pool.rs:207–225,278–297 resolves pairs separately from fee lookup. cards_out.rs:621 consumes it. categories.yaml:270,702 lists distinct free names. card_lines.rs:241–269 tests categories. Conflicting free pairs unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2928.md) · [app/quotes/src/card_pool.rs#L225](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/quotes/src/card_pool.rs#L225) · bug · priority 1347

### L-0028 · Duplicate CSRF fields bypass duplicate-field validation

**Answer needed** — Repeated-token parity — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — SEC-010 docs/spec/security.md:14 and server/NOTES.md:316 D-5246 require 422 on invalid changes. Repeated-token parity unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0028.md) · [app/server/src/business_guarded_changes.rs#L207](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/business_guarded_changes.rs#L207) · bug · priority 1351

### L-0119 · Copy request is consumed before the file is built; a build failure loses it

**Answer needed** — Fulfillment timing for PRIV-031 — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — D-1936–1939 and server/NOTES.md:291,406 define single-use confirmation and independent GET with 500 on failure. Fulfillment timing for PRIV-031 unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0119.md) · [app/server/src/homeowner_portal.rs#L856](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L856) · reliability · priority 1399

### L-0120 · Verify outage on code check is shown as a wrong code and not logged here

**Answer needed** — Outage guidance — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:153–154 and server/NOTES.md:291,344 cover reservations and homeowner_portal_route.rs. Outage guidance unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0120.md) · [app/server/src/homeowner_portal.rs#L864](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L864) · reliability · priority 1400

### L-0121 · Try-limit database error is silently shown as a wrong code

**Answer needed** — Internal counting policy — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:146 requires uniform feedback. server/NOTES.md:291 omits separate check storage failures. Internal counting policy unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0121.md) · [app/server/src/homeowner_portal.rs#L851](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L851) · reliability · priority 1401

### L-0164 · Sign out everywhere returns 500 and keeps the cookie after it has already succeeded

**Answer needed** — Cleanup after successful revocation — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — SEC-043 and portals/NOTES.md:142,443 require session termination. server/NOTES.md:233–234 names owner_signin_route.rs. Cleanup after successful revocation unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0164.md) · [app/server/src/owner_signin.rs#L478](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/owner_signin.rs#L478) · reliability · priority 1412

### L-0170 · Security event write is cancellable by client disconnect and delays the 403

**Answer needed** — SEC-048 interrupted response durability — What must persist, be reported or be retried in this case?

**Review notes** — server/NOTES.md:63–65,249 and D-1870 cover bounded webhook logging. SEC-048 interrupted response durability unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0170.md) · [app/server/src/webhook_refusals.rs#L80](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/webhook_refusals.rs#L80) · reliability · priority 1415

### L-1282 · No DELETE privilege or retention/expiry mechanism for web chat sessions

**Answer needed** — What starts the inactive chat retention period, when must records expire, and which role is assigned cleanup?

**Review notes** — intake/NOTES.md:243,485,518–519,531 covers age markers and expiry. PRIV-007 and PRIV-008 do not specify inactive session retention.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1282.md) · [migrations/0191_intake_request_source.sql#L26](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0191_intake_request_source.sql#L26) · reliability · priority 1440

### L-1527 · Health flags 'parsed' and 'env_matched' are copies of 'present', not checks

**Answer needed** — Intended distinction between acceptance and matching — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — OPS-008 docs/spec/ops-recovery.md:12 requires separate indicators. server/NOTES.md:312–313 D-5128 acknowledges limited validation. Intended distinction between acceptance and matching unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1527.md) · [app/server/src/owner_tools.rs#L103](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/owner_tools.rs#L103) · reliability · priority 1446

### L-2538 · Stripe IP list parse failure is silently swallowed

**Answer needed** — Invalid representation handling — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — D-1288 docs/decisions-current.md:679 and adapters/NOTES.md:18,48,68 define nightly comparison. Invalid representation handling unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2538.md) · [app/adapters/src/signatures.rs#L41](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/signatures.rs#L41) · reliability · priority 1477

### L-0125 · Multipart stream errors silently end parsing and still report the form as well-formed

**Answer needed** — Interrupted multipart handling — What must persist, be reported or be retried in this case?

**Review notes** — server/NOTES.md:302,319 D-5410 and photo_upload_route.rs cover repeated parts. Interrupted multipart handling unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0125.md) · [app/server/src/homeowner_portal.rs#L1185](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L1185) · reliability · priority 1490

### L-0251 · Save-box database error aborts a paid press after the Confirm move is committed

**Answer needed** — Paid continuation — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — confirm_moves.rs:185–188 commits before confirm_pay.rs:2002–2006,2033–2034,2165–2178 reads optional state. portals/NOTES.md:380–382 covers zero-dollar fallback. saved_card.rs:707,770 covers read errors. Paid continuation unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0251.md) · [app/portals/src/confirm_pay.rs#L1987](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/confirm_pay.rs#L1987) · reliability · priority 1522

### L-0388 · Refused admission drops the transaction instead of rolling back, so the advisory lock may stay held

**Answer needed** — Which transaction completion guarantee applies on refusal, and what existing lifecycle evidence establishes when the lock is released?

**Review notes** — portals/NOTES.md:118–119 requires short transactions. signin_admission.rs:345,549 covers waits. Whether refusal has another network await before connection reuse remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0388.md) · [app/portals/src/models.rs#L87](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/models.rs#L87) · reliability · priority 1528

### L-0394 · Sign-in challenge cap is vulnerable to concurrent admission races

**Answer needed** — Which concurrent issuance limit applies independently of the table ceiling and expiry under D-4519?

**Review notes** — D-4519 section 3 docs/decisions.md:2442 supersedes D-1919. The table ceiling is separate from address admission and expiry. Concurrent issuance within the approved limits remains unverified. L-0395 covers the earlier global admission design.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0394.md) · [app/portals/src/models.rs#L714](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/models.rs#L714) · reliability · priority 1530

### L-0433 · Recovery code can be consumed before session creation succeeds

**Answer needed** — Code consumption if session creation fails — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — SEC-007 and portals/NOTES.md:141,268 specify one-time recovery. Code consumption if session creation fails remains unsettled.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0433.md) · [app/portals/src/owner_auth.rs#L485](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_auth.rs#L485) · reliability · priority 1533

### L-0436 · Malformed stored passkeys are silently discarded

**Answer needed** — Readiness for unreadable stored records — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:45–47,141 and SEC-007 require registered factors. Readiness for unreadable stored records unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0436.md) · [app/portals/src/owner_auth.rs#L780](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_auth.rs#L780) · reliability · priority 1535

### L-0491 · Every final Pick POST appends two unbounded rows before any code check

**Answer needed** — Abandoned retention — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — D-3032 portals/NOTES.md:94–99 separates provisional and binding choices under PICK-049. Abandoned retention unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0491.md) · [app/portals/src/pick_flow.rs#L742](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/pick_flow.rs#L742) · reliability · priority 1538

### L-0578 · Concurrent ceremonies can pair one challenge row ID with another assertion

**Answer needed** — Overlapping ceremony ownership — Which operation takes precedence and what final state is required?

**Review notes** — D-1919 portals/NOTES.md:46,141 requires single use. Overlapping ceremony ownership unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0578.md) · [app/portals/static/passkey.ts#L92](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/static/passkey.ts#L92) · reliability · priority 1545

### L-0581 · Null WebAuthn credential result silently abandons sign-in

**Answer needed** — Empty browser result support — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:180 and A11Y-030 address server refusal. Empty browser result support unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0581.md) · [app/portals/static/passkey.ts#L79](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/static/passkey.ts#L79) · reliability · priority 1546

### L-0873 · Required `text`/`from` fields reject HTML-only or null-text emails, dropping opt-outs

**Answer needed** — Plain-text representation guarantee — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — CON-035 and privacy/NOTES.md:67,79,190 D-802 assume provider envelope. Plain-text representation guarantee unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0873.md) · [app/privacy/src/reader.rs#L196](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/reader.rs#L196) · reliability · priority 1589

### L-0874 · Misconfigured webhook secret is indistinguishable from a forged signature

**Answer needed** — Operator distinction between bad configuration and refusal — What must persist, be reported or be retried in this case?

**Review notes** — SEC-002 SEC-051 and privacy/NOTES.md:67,190 require validation and refusal. Operator distinction between bad configuration and refusal unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0874.md) · [app/privacy/src/reader.rs#L290](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/reader.rs#L290) · reliability · priority 1590

### L-0880 · TOCTOU race between cleared check and vault read

**Answer needed** — Concurrent cutoff — Which operation takes precedence and what final state is required?

**Review notes** — privacy/NOTES.md:39–40 and picks/NOTES.md:84–85 require Removed after purge. Concurrent cutoff unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0880.md) · [app/privacy/src/released_reader.rs#L48](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/released_reader.rs#L48) · reliability · priority 1591

### L-0913 · Nonce generation panics on RNG failure in a Result-returning seal path

**Answer needed** — Failure handling contract — What must persist, be reported or be retried in this case?

**Review notes** — PRIV-024 and privacy/NOTES.md:34 require OS randomness. Failure handling contract unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0913.md) · [app/privacy/src/vault.rs#L148](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/vault.rs#L148) · reliability · priority 1595

### L-0978 · Each sent-log page is read into memory with no size cap

**Answer needed** — What is the largest supported sent-log page in bytes and what memory budget applies per reader?

**Review notes** — adapters/NOTES.md:89–90 documents 1000 requested messages per page and 200 pages. recovery/NOTES.md:11 covers aggregation. OPS-017 sets no byte budget.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0978.md) · [app/adapters/src/sms_list.rs#L121](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/sms_list.rs#L121) · reliability · priority 1604

### L-1387 · Step-up record ignores zero affected rows

**Answer needed** — Concurrent membership outcome — Which operation takes precedence and what final state is required?

**Review notes** — D-5699 docs/decisions.md:2916 and businesses/NOTES.md:358–359 require session-bound freshness. business_step_up_route.rs:213,261 covers subsequent freshness. Concurrent membership outcome remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1387.md) · [app/businesses/src/email_verification.rs#L229](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/email_verification.rs#L229) · reliability · priority 1653

### L-2024 · Line-based parse breaks valid records whose quoted field contains a newline

**Answer needed** — Embedded newline support — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-2954 docs/decisions.md:1670 specifies one fixed-format row. licensing/own_record.rs:169–178 and imports.rs:198–204 parse physical lines. signup_own_record.rs:232–277 covers quoted fields. Embedded newline support unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2024.md) · [app/licensing/src/own_record.rs#L171](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/licensing/src/own_record.rs#L171) · reliability · priority 1707

### L-2072 · Date read back through session-DateStyle-dependent ::text cast

**Answer needed** — Supported non-ISO sessions — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — messaging/business_eligibility.rs:123–136 parses date text. core/db.rs:158–160 delegates options to SQLx. business_eligibility.rs:96–118 covers normal round trip. Supported non-ISO sessions unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2072.md) · [app/messaging/src/business_eligibility.rs#L123](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/business_eligibility.rs#L123) · reliability · priority 1711

### L-2251 · Sender filter uses current config numbers, so a rotated or unset number fails open to Unmatched

**Answer needed** — Historical number continuity across backups — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-4005 docs/decisions.md:2281 requires supplied sender numbers. recovery/replay.rs:253–278 uses only those. replay_ids.rs:230–257 covers ambiguous entries. Historical number continuity across backups unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2251.md) · [app/messaging/src/replay_sent.rs#L244](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/replay_sent.rs#L244) · reliability · priority 1733

### L-2325 · Vault accepts index versions that PostgreSQL cannot represent

**Answer needed** — Configured version maximum relative to database format — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — D-4513 and D-5013 cover startup and retirement. Configured version maximum relative to database format unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2325.md) · [app/messaging/src/suppression_rekey.rs#L81](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/suppression_rekey.rs#L81) · reliability · priority 1741

### L-2395 · PIN-abuse alert is lost permanently if pin_alert fails after the try was recorded

**Answer needed** — Alert failure recovery — What must persist, be reported or be retried in this case?

**Review notes** — calls/NOTES.md:36,74 and pin_routing.rs:323 require one High alert. D-6365 covers counting. Alert failure recovery unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2395.md) · [app/calls/src/pins.rs#L297](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/pins.rs#L297) · reliability · priority 1747

### L-2539 · Malformed Svix secret is reported as a forged delivery

**Answer needed** — Configuration failure diagnostics — What must persist, be reported or be retried in this case?

**Review notes** — adapters/NOTES.md:34–35,58,66 covers value-free refusals and webhook_forgery.rs. Configuration failure diagnostics unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2539.md) · [app/adapters/src/signatures.rs#L287](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/signatures.rs#L287) · reliability · priority 1758

### L-2645 · Stripe secret key checked and stored untrimmed, unlike neighbouring values

**Answer needed** — Secret whitespace handling — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-688 and D-690 cover environment checks and account trimming. Secret whitespace handling unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2645.md) · [app/core/src/settings.rs#L526](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/settings.rs#L526) · reliability · priority 1777

### L-2648 · Live accepts a vendor base URL with an empty or unparseable host

**Answer needed** — Full host parsing at startup — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — SEC-032 and core/NOTES.md:131 cover destination restrictions and url_host tests. Full host parsing at startup unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2648.md) · [app/core/src/settings.rs#L874](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/settings.rs#L874) · reliability · priority 1778

### L-2650 · Export recipient validation does not validate age key encoding

**Answer needed** — Consumer parser agreement — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — core/NOTES.md:112 and D-4707 require validated export recipients. Consumer parser agreement unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2650.md) · [app/core/src/settings.rs#L956](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/settings.rs#L956) · reliability · priority 1779

### L-0192 · VerifyAdapter send errors are collapsed to boolean without error propagation or logging

**Answer needed** — Required diagnostic categories — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — D-3040 records failed sends. D-3039 distinguishes abandoned checks and wrong codes. Required diagnostic categories unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0192.md) · [app/portals/src/business_auth.rs#L200](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_auth.rs#L200) · reliability · priority 1818

### L-0278 · Approved code is consumed when recording the try fails, stranding the link

**Answer needed** — Provider recovery after approved but unrecorded outcomes — What must persist, be reported or be retried in this case?

**Review notes** — D-3039 counts pending checks. D-3040 permits retry for failures and stale reservations. Provider recovery after approved but unrecorded outcomes unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0278.md) · [app/portals/src/business_auth.rs#L1036](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_auth.rs#L1036) · reliability · priority 1834

### L-0282 · Hardcoded None for request_id drops correlation ID on step-up denial

**Answer needed** — Served request correlation — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — SEC-048 requires request ID, route and actor. portals/NOTES.md:450 and step_up.rs identify the denial. Served request correlation unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0282.md) · [app/portals/src/business_portal.rs#L136](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_portal.rs#L136) · reliability · priority 1838

### L-0302 · Fingerprint association can survive a failed card save

**Answer needed** — Failed save retention — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — portals/NOTES.md:475 D-6265 records fingerprint before saving. payments/NOTES.md:416 covers association. Failed save retention unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0302.md) · [app/portals/src/confirm_pay.rs#L2193](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/confirm_pay.rs#L2193) · reliability · priority 1852

### L-0389 · finish_code_send silently ignores a lost reservation

**Answer needed** — Separate diagnostic rule — Which events and fields are required, and which existing record establishes coverage?

**Review notes** — portals/NOTES.md:239–241 covers stale reservation recovery under TD-SEC-38. Separate diagnostic rule unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0389.md) · [app/portals/src/models.rs#L144](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/models.rs#L144) · reliability · priority 1871

### L-0697 · Directory walk skips any directory named target and follows symlinks without a cycle guard

**Answer needed** — Which generated directories and symbolic links are in scope for the directory inventory?

**Review notes** — payments/NOTES.md:215–216 covers TD-INT-39. docs/architecture.md:181 omits generated-tree and link policies.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0697.md) · [app/payments/src/reclear.rs#L316](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/payments/src/reclear.rs#L316) · reliability · priority 1909

### L-0854 · Nonce generation can panic on RNG failure while the rest of the module returns an error

**Answer needed** — Library failure contract — What must persist, be reported or be retried in this case?

**Review notes** — privacy/NOTES.md:87,108–112 covers rotation. rust-production.md:280 forbids explicit unwrap outside startup. Library failure contract unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0854.md) · [app/privacy/src/photos.rs#L314](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/photos.rs#L314) · reliability · priority 1926

### L-0973 · Expired, used, or exhausted verifications surface as vendor errors, not Ok(false)

**Answer needed** — Which documented provider outcomes represent ordinary refusal versus service errors for expired, used or exhausted verification?

**Review notes** — portals/NOTES.md:107 handles provider 4xx as terminal in Confirm. adapters/NOTES.md:16,32,51 does not establish universal semantics.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0973.md) · [app/adapters/src/verify.rs#L90](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/verify.rs#L90) · reliability · priority 1949

### L-1241 · No delete path or retention for challenge rows, including rows for data_delete subjects

**Answer needed** — Deletion deadline — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — SEC-055 and portals/NOTES.md:48,305–306 describe challenge metadata and lifetime. Deletion deadline unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1241.md) · [migrations/0176_portals_code_challenge.sql#L26](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0176_portals_code_challenge.sql#L26) · reliability · priority 1990

### L-1298 · Inbound message racing the sweep can still lose consent

**Answer needed** — Which event wins if inbound activity overlaps consent cleanup, and at which instant is eligibility measured?

**Review notes** — messaging/optout.rs:223–226,721–751 and intake/consent_purge.rs:115–123 serialize keyed writes. A keyless sweep can purge. Whether active contacts lack complete keys during rotation is unclear. See consent_purge.rs:290,652.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1298.md) · [migrations/0196_intake_consent_purge.sql#L35](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0196_intake_consent_purge.sql#L35) · reliability · priority 2004

### L-1394 · Failed-attempt counter continues increasing after lockout

**Answer needed** — Does lockout stop verification only or also submission accounting, and which records must continue?

**Review notes** — businesses/NOTES.md:112,221–222 requires five checks and 30-minute carryover. email_verification.rs:381 covers resends. Whether recorded submissions must also stop is unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1394.md) · [app/businesses/src/email_verification.rs#L472](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/email_verification.rs#L472) · reliability · priority 2025

### L-1441 · Malformed lease data fails open in auto-merge check

**Answer needed** — Malformed versus vacant policy — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/architecture/harness-runner.md:11,18,25 covers leases and expiry. test_runner_lanes.py:150–169 covers ordinary structures. Malformed versus vacant policy unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1441.md) · [runner/verify.py#L235](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/runner/verify.py#L235) · reliability · priority 2033

### L-1443 · Non-dict review_lease or task entry raises AttributeError instead of returning a reason

**Answer needed** — Malformed review-record validation responsibility — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/architecture/harness-runner.md:11 and test_runner_lanes.py:150–169 describe supported task records. Malformed review-record validation responsibility unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1443.md) · [runner/verify.py#L229](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/runner/verify.py#L229) · reliability · priority 2034

### L-1641 · Ask marker timestamped with the inbound message time, not the ask time

**Answer needed** — A delayed re-ask predating an answer — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — intake/NOTES.md:52,418,564 describes D-7424 suppression and D-7405 latest-ask ordering. A delayed re-ask predating an answer remains unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1641.md) · [app/intake/src/conversation.rs#L700](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/intake/src/conversation.rs#L700) · reliability · priority 2077

### L-2274 · Email-on-file decision made outside the row lock can queue an email with no address and skip the call-back

**Answer needed** — Callback eligibility after removal — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — messaging/NOTES.md:89–93 requires early read and address-free queue. privacy/NOTES.md:59 permits removal. Callback eligibility after removal unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2274.md) · [app/messaging/src/retries.rs#L165](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/retries.rs#L165) · reliability · priority 2212

### L-2327 · Concurrent opt-out can escape the retirement completeness check

**Answer needed** — Commit-time guarantee — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/architecture/08-contact-vault.md:65–66 requires active counterpart before retirement. privacy/NOTES.md:149 covers subsequent writes. Commit-time guarantee unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2327.md) · [app/messaging/src/suppression_rekey.rs#L242](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/suppression_rekey.rs#L242) · reliability · priority 2223

### L-2397 · Dialed-line recovery uses business-first caller classification instead of vault-only lookup

**Answer needed** — Dual-role recovery — What must persist, be reported or be retried in this case?

**Review notes** — calls/NOTES.md:127–129 requires vault-only recovery. docs/spec/calls.md:12 mandates finished-call logging. Dual-role recovery ambiguous.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2397.md) · [app/calls/src/pins.rs#L200](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/pins.rs#L200) · reliability · priority 2238

### L-2403 · Every vault refusal or missing contact is reported as a database failure

**Answer needed** — Open line surviving contact removal — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — server/NOTES.md:58–59 reserves 500 for database errors. privacy/NOTES.md:122 covers erasure. docs/spec/calls.md:13 sets closure conditions. Open line surviving contact removal unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2403.md) · [app/calls/src/pins.rs#L640](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/pins.rs#L640) · reliability · priority 2239

### L-2407 · XML escaping preserves XML-forbidden control characters

**Answer needed** — Accepted XML character inventory — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — calls/routing.rs:320–326,341–344 escapes markup. twiml_escape.rs:58–82 covers URLs and markup. Accepted XML character inventory unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2407.md) · [app/calls/src/routing.rs#L344](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/routing.rs#L344) · reliability · priority 2241

### L-2556 · Concurrent delete during listing aborts the whole listing

**Answer needed** — Supported filesystem metadata behavior — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — adapters/storage.rs:311–324 propagates type errors to privacy/purge.rs:286–289. tests/storage.rs:247–265 covers missing prefixes. Supported filesystem metadata behavior unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2556.md) · [app/adapters/src/storage.rs#L324](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/storage.rs#L324) · reliability · priority 2275

### L-2562 · Idempotency key gives no dedupe on Twilio call create

**Answer needed** — What delivery guarantee does the provider contract give for an uncertain call creation outcome?

**Review notes** — calls/owner_calls.rs:101–126 assumes one call per alert. adapters/voice.rs:151–161 forwards the key. test_twilio_voice_contract.py does not establish provider deduplication on uncertain creation.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2562.md) · [app/adapters/src/voice.rs#L124](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/voice.rs#L124) · reliability · priority 2277

### L-2665 · Handler panics and aborts are discarded with no tracing event

**Answer needed** — Task-specific panic event requirement — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — core/tasks.rs:486,615,629,668–675,700–701 drops join results and logs returned outcomes. core/NOTES.md:71,108 covers reclaim. Task-specific panic event requirement unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2665.md) · [app/core/src/tasks.rs#L554](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/tasks.rs#L554) · reliability · priority 2294

### L-2702 · Main-mailbox check races with concurrent member addition

**Answer needed** — Address addition before delivery — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-5301 covers rejection at request and confirmation. D-1988 requires membership. Address addition before delivery unsettled.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2702.md) · [app/businesses/src/backup_address.rs#L163](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L163) · reliability · priority 2300

### L-2704 · Failed verification attempts continue incrementing after the attempt limit

**Answer needed** — Submission counting after exhaustion — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-1988 sets five checks in 30 minutes. businesses/NOTES.md:236 sets separate freshness. Submission counting after exhaustion unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2704.md) · [app/businesses/src/backup_address.rs#L198](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L198) · reliability · priority 2301

### L-2707 · Removal notice dedupe key uses the member id, so it can suppress a later SEC-024 notice

**Answer needed** — Separate removal after re-addition — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — BIZ-043 D-1987 requires one notice per change. Separate removal after re-addition not documented.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2707.md) · [app/businesses/src/backup_address.rs#L299](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L299) · reliability · priority 2302

### L-2772 · Membership revocation can race with emergency-switch updates

**Answer needed** — Removal ordering against emergency preferences — Which operation takes precedence and what final state is required?

**Review notes** — businesses/NOTES.md:373 documents after_hours_cover.rs serialization. D-4072 covers inbox membership. Removal ordering against emergency preferences unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2772.md) · [app/businesses/src/emergency_switch.rs#L284](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/emergency_switch.rs#L284) · reliability · priority 2314

### L-2784 · Right-code path is not atomic; a settle failure can strand an approved Verify code

**Answer needed** — Provider recovery after failed settlement — What must persist, be reported or be retried in this case?

**Review notes** — D-4072 makes confirmation and settlement atomic. businesses/NOTES.md:372 covers guarded completion. Provider recovery after failed settlement unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2784.md) · [app/businesses/src/identity.rs#L281](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/identity.rs#L281) · reliability · priority 2316

### L-2834 · Payload-listed mailboxes skip the returned-mailbox filter

**Answer needed** — Suppression precedence — Which operation takes precedence and what final state is required?

**Review notes** — D-4072 specifies returned-address filtering. D-6345 preserves membership checks. BIZ-040 requires old-address notification. Suppression precedence unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2834.md) · [app/businesses/src/notice_emails.rs#L556](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/notice_emails.rs#L556) · reliability · priority 2324

### L-0258 · Unbounded verification-code parsing allocation

**Answer needed** — Field-specific resource budget — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — picks/NOTES.md:50 defines six normalized digits. server/NOTES.md:291 covers admission. Fourth-audit dispositions:14 identifies body limit. Field-specific resource budget unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0258.md) · [app/portals/src/data_download.rs#L333](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/data_download.rs#L333) · performance · priority 2357

### L-0195 · business_principal loads the whole team on every authenticated business request

**Answer needed** — Team size and query cost — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — D-1726 portals/NOTES.md:112,246 requires membership each request. Team size and query cost unavailable.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0195.md) · [app/portals/src/business_auth.rs#L326](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_auth.rs#L326) · performance · priority 2371

### L-0427 · Repeated per-line lowercasing of input password against BREACHED list

**Answer needed** — Approved list size and attributable cost — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — SEC-043 portals/NOTES.md:269,443 requires offline screening and owner_auth.rs cases. Approved list size and attributable cost unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0427.md) · [app/portals/src/owner_auth.rs#L233](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_auth.rs#L233) · performance · priority 2373

### L-1057 · No index on session (realm, actor_id) for revoking an actor's sessions

**Answer needed** — Active volume — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — portals/NOTES.md:10–11,476 describes bounded sweeps and session_sweep.rs. SEC-043 omits lookup budgets. Active volume unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1057.md) · [migrations/0058_portals_base_security.sql#L24](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0058_portals_base_security.sql#L24) · performance · priority 2388

### L-2812 · URL length limit is enforced after unbounded allocations

**Answer needed** — Earlier allocation budget — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — businesses/NOTES.md:97–99 specifies 500 characters and separate retrieval limits. BIZ-052 and business_links.rs at :262–263 cover validation. Earlier allocation budget unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2812.md) · [app/businesses/src/links.rs#L327](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/links.rs#L327) · performance · priority 2436

### L-0277 · Quadratic processing of attacker-controlled duplicate query parameters

**Answer needed** — Processing cost at supported limits — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — SEC-010 permits dedicated parser. portals/NOTES.md:33 requires repeated fields count as absent. Processing cost at supported limits unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0277.md) · [app/portals/src/business_auth.rs#L530](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_auth.rs#L530) · performance · priority 2448

### L-0361 · Unbounded anonymous message fed to quadratic-ish opt-out detection and scrubbing

**Answer needed** — Effective size and total processing budget — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — portals/NOTES.md:351,466 identifies served caller. messaging/NOTES.md:325 describes linear matching. Effective size and total processing budget unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0361.md) · [app/portals/src/help.rs#L370](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/help.rs#L370) · performance · priority 2456

### L-2281 · Per-character Vec allocation and per-call phrase refolding in the opt-out detector hot path

**Answer needed** — Allocation impact — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — messaging/NOTES.md:325 D-5384 documents linear pass per phrase and optout_words coverage. Allocation impact unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2281.md) · [app/messaging/src/rules.rs#L532](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/rules.rs#L532) · performance · priority 2556

### L-2323 · Every batch call re-scans and re-reads the vault for all unmatched listings from the start of the keyset

**Answer needed** — Repeated skipped-row workload — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — messaging/NOTES.md:264,284 and server/NOTES.md:326 cover capped passes and suppression_rekey.rs. Repeated skipped-row workload unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2323.md) · [app/messaging/src/suppression_rekey.rs#L84](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/suppression_rekey.rs#L84) · performance · priority 2558

### L-2399 · Quadratic PIN lookup across open lines

**Answer needed** — Cost — What supported limit and measured workload establish whether the budget is exceeded?

**Review notes** — calls/NOTES.md:33,157 specifies exact-match routing. CALL-017 fixes pool size without bounding active lines. call_turn_binding.rs covers retries. Cost unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2399.md) · [app/calls/src/pins.rs#L510](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/pins.rs#L510) · performance · priority 2560

### L-0172 · Pool acquire error is discarded, so the log loses the cause

**Answer needed** — Database-error categorization — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — R5 requires sanitized diagnostics. server/NOTES.md:63–65,249 specifies capped refusal logging and security_event_cap.rs. Database-error categorization unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0172.md) · [app/server/src/webhook_refusals.rs#L84](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/webhook_refusals.rs#L84) · quality · priority 2594

### L-1577 · Digits validated only after the side-effecting key step and queue

**Answer needed** — Absent-response semantics — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — CALL-022 docs/spec/calls.md:26 requires logging key presses. calls/NOTES.md:60 and server/NOTES.md:238 specify processing. Absent-response semantics unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1577.md) · [app/server/src/voice_status.rs#L102](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/voice_status.rs#L102) · quality · priority 2602

### L-1177 · pin_call and pin_try have no time column for pruning, and DELETE is never granted

**Answer needed** — Retention — Which event starts the clock, what limit applies and what ends the obligation?

**Review notes** — calls/NOTES.md:17,36,68 D-2092 and pin_routing.rs describe daily counters and append-only deduplication. Retention unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1177.md) · [migrations/0151_calls_pins_attempts.sql#L33](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/migrations/0151_calls_pins_attempts.sql#L33) · quality · priority 2652

### L-1373 · Database errors are discarded without being logged

**Answer needed** — Shared storage-failure telemetry — What must persist, be reported or be retried in this case?

**Review notes** — core/NOTES.md:85–88 D-1953 and portals/NOTES.md:189 cover alerts. PRIV-016 limits logs. Shared storage-failure telemetry unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-1373.md) · [app/core/src/rate_limit.rs#L253](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/rate_limit.rs#L253) · quality · priority 2655

### L-2522 · debug_holds_no_key test is vacuous: it searches for a string the fixture key never contains

**Answer needed** — Fixture alignment — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — adapters/NOTES.md:94 D-5670 requires key-free Debug and names card_detach tests and business_leave_route.rs. Fixture alignment unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2522.md) · [app/adapters/src/card_detach.rs#L90](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/card_detach.rs#L90) · quality · priority 2664

### L-2652 · Public base URL accepts userinfo

**Answer needed** — Settings coverage of origin restrictions — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — core/NOTES.md:5,69,77 D-1309 requires HTTP(S) origin. Settings coverage of origin restrictions unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2652.md) · [app/core/src/settings.rs#L936](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/settings.rs#L936) · quality · priority 2668

### L-2697 · Database failures are recorded as authorization refusals

**Answer needed** — Storage versus actor denial classification — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — businesses/NOTES.md:83,236 D-329 and SEC-048 require refusal auditing. Storage versus actor denial classification unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2697.md) · [app/businesses/src/backup_address.rs#L99](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/backup_address.rs#L99) · quality · priority 2669

### L-0308 · Download tests cover four sections; masking of jobs, answers and feedback is untested

**Answer needed** — Individual assertion coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — portals/NOTES.md:460 D-5806 requires five masked sections. server/NOTES.md:376 names data_download_contents.rs. Individual assertion coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0308.md) · [app/portals/src/data_download.rs#L956](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/data_download.rs#L956) · quality · priority 2686

### L-0309 · No test that a code-path confirm acts on nothing for a link-only (no-challenge) request

**Answer needed** — No-action case — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — portals/NOTES.md:187,305–307,456–457 D-5750 requires email-only confirmation for listed numbers. TD-SEC-60 and data_request_opted cover separate flows. No-action case unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0309.md) · [app/portals/src/data_download.rs#L1058](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/data_download.rs#L1058) · quality · priority 2687

### L-0600 · Unescaped or un-sanitized trade category interpolated into HTML id attribute

**Answer needed** — Unique HTML ID guarantee — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — catalog/NOTES.md:48 and server/NOTES.md:275–276 D-4644 cover category codes and job_types_route.rs. Unique HTML ID guarantee unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0600.md) · [app/portals/templates/job_types.html#L17](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/templates/job_types.html#L17) · quality · priority 2709

### L-0797 · a_release_never_opens_the_phone does not assert on read result or phone refusal

**Answer needed** — Exact assertions — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — privacy/NOTES.md:37,83,174,202 documents phone exclusion and realm_tests. Exact assertions unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0797.md) · [app/privacy/src/api.rs#L450](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/api.rs#L450) · quality · priority 2719

### L-0812 · Cross-contact seal test has no positive control

**Answer needed** — Fixture equivalence — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — privacy/NOTES.md:24–27 specifies contact and column binding under TD-PRIV-30. L-0815 documents reads elsewhere. Fixture equivalence unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0812.md) · [app/privacy/src/contact_fields.rs#L211](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/contact_fields.rs#L211) · quality · priority 2722

### L-0813 · Column binding of the seal (PRIV-002 own column) is untested

**Answer needed** — Which existing assertion independently covers the column requirement in PRIV-002, if any?

**Review notes** — privacy/NOTES.md:24–27 requires column binding. TD-PRIV-30 does not enumerate independent column coverage.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0813.md) · [app/privacy/src/contact_fields.rs#L194](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/contact_fields.rs#L194) · quality · priority 2723

### L-0925 · Plaintext-absence check is tied to a hard-coded substring, not the stored email

**Answer needed** — Synthetic fixture and assertion correspondence — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — privacy/NOTES.md:28–33 identifies shared_email_tests TD-PICK-52. Synthetic fixture and assertion correspondence unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0925.md) · [app/privacy/src/vault.rs#L1115](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/privacy/src/vault.rs#L1115) · quality · priority 2726

### L-0949 · One-row-per-link check cannot catch a key that ignores the link

**Answer needed** — business_signin_route.rs distinct issuance coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — messaging/NOTES.md:227 D-3217 requires one row per link. business_signin_route.rs distinct issuance coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0949.md) · [app/messaging/src/signin_mail.rs#L194](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/signin_mail.rs#L194) · quality · priority 2728

### L-0962 · Successful stand-in fetch result unchecked under test-control

**Answer needed** — Lower-level byte assertion — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — adapters/NOTES.md:95–96 covers configured retrieval. server/NOTES.md:391 names picture_media tests. Lower-level byte assertion unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0962.md) · [app/adapters/src/sms.rs#L575](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/sms.rs#L575) · quality · priority 2730

### L-0966 · 302 case likely does not exercise redirect-following, so 'never followed' is not verified

**Answer needed** — Distinction from later retrieval error — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — adapters/NOTES.md:95–96 documents redirect refusal and sms::tests. Distinction from later retrieval error unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-0966.md) · [app/adapters/src/sms.rs#L615](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/adapters/src/sms.rs#L615) · quality · priority 2731

### L-2396 · Key version silently saturated to i16::MAX

**Answer needed** — Maximum version versus storage capacity — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — CALL-025 and calls/NOTES.md:17 define versioned daily records. Maximum version versus storage capacity unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2396.md) · [app/calls/src/pins.rs#L166](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/pins.rs#L166) · quality · priority 2792

### L-2871 · Audit row for a member's link does not record which member acted

**Answer needed** — Member action actor — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — BIZ-033 and businesses/NOTES.md:296,337 distinguish owner and member links. Member action actor unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/low/L-2871.md) · [app/businesses/src/reply_link.rs#L85](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/reply_link.rs#L85) · quality · priority 2822

## Informational

### L-0462 · Refund routes put the pick ID in the URL path, contrary to the module's own D-3890 rule

**Answer needed** — Exception — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — docs/decisions-current.md:651 D-3890 prescribes fixed owner paths. docs/architecture.md:418–420 lists parameterized refund routes. Exception unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-0462.md) · [app/portals/src/owner_portal.rs#L114](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/owner_portal.rs#L114) · security · priority 2825

### L-0695 · code_of drops real code after any '//' including inside string literals

**Answer needed** — Literal handling — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — payments/NOTES.md:33,215 specifies caller scan. docs/architecture.md:181 sets lexer precedent. Literal handling unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-0695.md) · [app/payments/src/reclear.rs#L328](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/payments/src/reclear.rs#L328) · security · priority 2827

### L-1450 · Raw string interpolation of notice into HTML status element

**Answer needed** — Notice provenance — Which actor or record is authoritative, at what point, and under which approved rule?

**Review notes** — server/NOTES.md:367 documents withdrawal results. docs/spec/security.md:15 requires escaping. Notice provenance unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-1450.md) · [app/server/src/job_page_route.rs#L417](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/job_page_route.rs#L417) · security · priority 2829

### L-0075 · ID secret selected by first match with non-empty trim, ambiguous duplicate keys

**Answer needed** — Duplicate-source precedence — Which operation takes precedence and what final state is required?

**Review notes** — docs/spec/security.md:6 and core/NOTES.md:31 require validated settings. Duplicate-source precedence unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-0075.md) · [app/server/src/address_changes.rs#L125](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/address_changes.rs#L125) · security · priority 2830

### L-0076 · Code compared after trim but address tuple re-checked from form; unvalidated `code` length bound unclear

**Answer needed** — Input limits — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — server/NOTES.md:320–321 and businesses/NOTES.md:220 require authorized pending changes. Input limits unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-0076.md) · [app/server/src/address_changes.rs#L452](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/address_changes.rs#L452) · security · priority 2831

### L-0169 · Phone ownership checked outside the locked consent transaction

**Answer needed** — Concurrent transfer — Which operation takes precedence and what final state is required?

**Review notes** — portals/NOTES.md:468 and server/NOTES.md:385 require current line and version in text_consent_route.rs. Concurrent transfer unsettled.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-0169.md) · [app/server/src/text_consent.rs#L174](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/text_consent.rs#L174) · security · priority 2832

### L-0242 · Client-supplied x-request-id is trusted into security events

**Answer needed** — What provenance must security event request IDs have, and is it the same rule as L-0160?

**Review notes** — docs/spec/security.md:52 and docs/architecture.md:198 require request IDs without provenance.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-0242.md) · [app/portals/src/confirm_pay.rs#L1165](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/confirm_pay.rs#L1165) · security · priority 2834

### L-1409 · Record-contact keys use secret-prefix SHA-256 instead of HMAC

**Answer needed** — Historical compatibility approval — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — businesses/NOTES.md:100 specifies keyed digests under BIZ-026. Historical compatibility approval unknown.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-1409.md) · [app/businesses/src/signup.rs#L574](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/businesses/src/signup.rs#L574) · security · priority 2835

### L-0040 · Duplicate CSRF form fields are silently accepted

**Answer needed** — Route coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — docs/spec/security.md:14 requires repeated-key rejection for manual forms. portals/NOTES.md:165,191 covers CsrfForm and cookies_csrf.rs. Route coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-0040.md) · [app/server/src/business_portal.rs#L468](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/business_portal.rs#L468) · security · priority 2836

### L-0123 · Request is persisted before its code send; a Verify failure leaves an orphan open request

**Answer needed** — Resuming the same receipt after failure — What must persist, be reported or be retried in this case?

**Review notes** — PRIV-031 D-1936–1939 and portals/NOTES.md:147–148,307 require receipt tracking and resend. Resuming the same receipt after failure unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-0123.md) · [app/server/src/homeowner_portal.rs#L800](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/homeowner_portal.rs#L800) · reliability · priority 2844

### L-2393 · Unparseable stored PINs silently dropped from the used set

**Answer needed** — Incompatible stored assignments — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — CALL-003 requires four digits. calls/NOTES.md:17,33 documents uniqueness and serialized allocation. Incompatible stored assignments unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-2393.md) · [app/calls/src/pins.rs#L106](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/calls/src/pins.rs#L106) · reliability · priority 2846

### L-0221 · Complaint reply test never tries another business's complaint id

**Answer needed** — Which existing complaint reply fixture uses distinct businesses and what outcome does it assert?

**Review notes** — D-1914 restricts complaint replies to the member business. portals/NOTES.md:137,354 lists business_portal coverage without confirming a distinct-business fixture.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-0221.md) · [app/portals/src/business_portal.rs#L1175](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/business_portal.rs#L1175) · quality · priority 2878

### L-1531 · Shared form-strictness helper checks JSON, not the urlencoded wire format

**Answer needed** — Submitted form encoding coverage — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — SEC-010 server/NOTES.md:319 D-5410 and D-5444 require strict parsing. Submitted form encoding coverage unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-1531.md) · [app/server/src/owner_tools.rs#L497](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/owner_tools.rs#L497) · quality · priority 2885

### L-1537 · Auth assertion lowercases the case-sensitive Basic credential

**Answer needed** — Exact opaque value comparison — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-6232 server/NOTES.md:391 names authenticated fixture fetch and deletion. Exact opaque value comparison unverified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-1537.md) · [app/server/src/picture_media.rs#L153](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/server/src/picture_media.rs#L153) · quality · priority 2886

### L-2329 · Unconvertible versions are silently dropped instead of refusing the start (unreachable under current schema)

**Answer needed** — Supported storage domain — What does the governing contract require here, and what evidence establishes the supported behavior?

**Review notes** — D-4418 messaging/NOTES.md:249,310 requires refusal on unavailable versions. Hermes describes a hypothetical conversion. Supported storage domain unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-2329.md) · [app/messaging/src/suppression_versions.rs#L52](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/messaging/src/suppression_versions.rs#L52) · quality · priority 2889

### L-0231 · POST test skips CSRF and cross-site checks, so it cannot catch a regression in them

**Answer needed** — Served assertion mapping — Which existing specification, assertion or recorded result covers this exact case, and what does it establish?

**Review notes** — portals/NOTES.md:202,219 assigns refusal and no-store coverage to checkin tests, checkin.spec.ts and auth_matrix.rs. Served assertion mapping unclear.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-0231.md) · [app/portals/src/checkin.rs#L361](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/portals/src/checkin.rs#L361) · quality · priority 2890

### L-2622 · is_host_name accepts all-numeric labels, including IPv4 literals

**Answer needed** — Numeric labels and address literals — Which forms are accepted, rejected or normalized under the governing contract?

**Review notes** — T291.md:9 and core/NOTES.md:53 require lowercase hostname and sender alignment. Numeric labels and address literals unspecified.

[Report](https://github.com/casey451/askhava/blob/9fbdef3d84ef3bb2a235ca1427970a17289788e5/docs/verified-issues/info/L-2622.md) · [app/core/src/brand.rs#L367](https://github.com/casey451/askhava/blob/c689622aa5174f7c5047997243ecd85ce1d98c15/app/core/src/brand.rs#L367) · quality · priority 2944
