# Security overview

December 26, 2026. One page for a buyer: what data Laftly holds, what protects it, and what has not been done.

**In short.** Laftly has never been live. It holds no real person's data and no live key. The main protections are built and tested, but only against fake vendors on one computer. No outside person has tested its security. A few follow-ups are tracked privately with the owner.

## What data it holds

| Data | Where |
|---|---|
| Homeowner's name, phone, email, job address | Encrypted one by one in [the contact vault](architecture/08-contact-vault.md) |
| Job photos | Encrypted, with location and camera data removed. In a local folder today, because real storage is not built |
| Job description | In the database, after contact details are taken out |
| Business members' sign-in address and texting phone | Encrypted in the vault's own tables |
| Business name, license, quotes, team roles | In the database, readable by the app |
| Permission to text, and opt-outs | In the database, tied to the encrypted phone |
| Charges, refunds, audit log | In the database, as IDs and amounts |
| Card numbers | Never held. The card form is Stripe's own |

The [vendor list](compliance/asset-data-vendor-inventory.md) says which company would receive what.

## What protects it

"Built" means the code runs in the app and the named test passes against fakes. Tests marked S are in `tests/security/tests/`, and those marked I are in `tests/integration/tests/`.

| Control | Code | Test | Status |
|---|---|---|---|
| **Contact details** are encrypted, and every read is limited and logged | `app/privacy/src/vault.rs`, `GRANTS` in `app/privacy/src/models.rs` | S `vault_readers.rs`, I `vault.rs` | Built |
| Contact details are removed from messages before anything else sees them | `app/privacy/src/scrub.rs` | S `scrubbed_text_compile_fail.rs`, `app/privacy/src/tests/scrub.rs` | Built. Rules can miss an unusual spelling |
| A business gets a name and address only after a paid or free pick | `app/picks/src/release.rs` | S `release_proof_compile_fail.rs` | Built |
| A business never gets the homeowner's phone number | `app/calls/`, `app/picks/src/release.rs` | S `no_phone_released.rs` | Built |
| Photos: metadata removed, encrypted, opened by a 10-minute link | `app/privacy/src/photos.rs` | I `photo_links.rs` | Built |
| Photos: automatic check for faces, house numbers or plates | `app/quotes/src/photos.rs` holds the rule only | none | Not built yet. The homeowner confirms there are none |
| Timed deletion | `app/intake/src/purge.rs`, `app/privacy/src/purge.rs` | I `retention_deletes.rs` | Built |
| "Delete my data" | `app/portals/src/data_download.rs` | I `delete_message_bodies.rs` | Partly built. [Status](status.md) says what it leaves |
| **Homeowner sign-in**: a code to their phone, used once and for one purpose | `app/portals/src/homeowner_portal.rs`, `app/portals/src/code_challenge.rs` | S `code_purpose.rs` | Built |
| **Business sign-in**: a 15-minute link by email, plus a code on a new device | `app/portals/src/business_auth.rs` | S `business_signin.rs` | Built |
| **Owner sign-in**: a password of 15 characters or more, plus a passkey or an authenticator code. Ends after 30 idle minutes or 12 hours | `app/portals/src/owner_auth.rs` | S `owner_auth.rs` | Built |
| A fresh code before the owner refunds, changes settings or exports data, and before a business changes its notice address, team roles, saved card or monthly limit | `app/portals/src/owner_auth.rs`, `app/portals/src/business_portal.rs` | S `owner_auth.rs`, S `step_up.rs` | Built |
| One person can't open another's pages | each route | S `auth_matrix.rs`, S `quote_token.rs` | Built |
| **Browser safety**: strict security headers, locked cookies, protection against forged forms, no outside scripts but Stripe's on the payment page | `app/portals/src/security.rs`, `app/portals/src/session.rs` | S `headers.rs`, S `cookies_csrf.rs`, S `no_third_party.rs` | Built |
| Limits on requests, codes and sign-ins | `app/core/src/rate_limit.rs`, `app/portals/src/limits.rs` | S `rate_limits.rs` | Built |
| **Start-up refuses** a test key in live, a live key in test, another environment's account, or a fake vendor in live | `app/core/src/settings/parse.rs` | S `startup_and_supply.rs` | Built |
| Logs and error reports carry no contact details | `app/core/src/logging.rs` | S `sentinel_db_logs.rs` | Built |
| The app can't edit or delete the audit log or the money ledger | `migrations/0021_ops_audit.sql`, `migrations/0090_payments_ledger.sql` | I `schema_grants.rs`, I `payments_grants.rs` | Built. The copy kept outside the database goes to a local folder today |
| AI gets only cleaned text, has no tools, and is off in live until the provider's terms are on record | `app/ai/src/switch.rs` | I `ai_zero_retention.rs`, `app/ai/src/tests/no_tools.rs` | Built |
| Nightly backup, encrypted to a key kept offline | `app/recovery/src/backup.rs` | `tests/recovery/tests/export_restores.rs` | Built. Off-site storage is not built yet |
| **Libraries and secrets**: each change is scanned for leaked keys and personal data, and each code change for libraries with known faults or the wrong license. `main`'s libraries are checked again every 4 hours | `.github/workflows/ci.yml`, `.github/workflows/advisory-watch.yml` | S `startup_and_supply.rs`, S `image_pinned.rs` | Running |

## Who can read contact details

- **The homeowner** sees their own record after signing in.
- **The business they picked** sees the first name and job address, and the email only if the homeowner chose email contact. Nothing shows before the pick is paid or free by rule.
- **The owner** sees a contact only from a call-back alert or a help request.
- **The app itself** reads a phone or email to send a message or connect a call.

Every one of these reads is logged. The [full table](architecture/08-contact-vault.md) names each reader, field and reason. Whoever holds both the server's settings and the database could read everything. That will be the owner, once a server exists.

## Payments and webhooks

A webhook is a message a vendor sends to the app, such as "this card was charged".

- **Stripe and Twilio webhooks** are checked for a genuine signature before the app acts on them. A forged one gets a 403 and a log line, and a repeated one changes nothing. Code: `app/adapters/src/signatures.rs`. Tests: S `webhook_forgery.rs`, S `replay.rs`, I `stripe_webhook_dispatch.rs`.
- **Stripe's also** must come from an address on Stripe's published list and be no more than 5 minutes old. Before giving out contact details, the app asks Stripe again whether the charge succeeded. Code: `app/payments/src/routes.rs`.
- **The fee is worked out on the server.** The browser can't change it. A repeated press charges once. Tests: I `confirm_and_pay.rs`, S `idempotency_keys.rs`.
- **Only businesses are charged.** Test: S `no_homeowner_charge.rs`.
- **Resend and Lob webhooks are not connected yet.** The signature check is written, but no address in the app receives them (T133, T659). Incoming email is not received either (T742).

## What hasn't been done

| Item | State |
|---|---|
| Penetration test by an outside company | Not done yet |
| Review by a lawyer: privacy policy, terms, texting consent, breach steps | Not done yet. All are drafts |
| Data agreements with vendors | Not done yet. No vendor account is on record |
| Requirement-by-requirement check against OWASP ASVS, a public security checklist | Not done yet. It was used as a guide, and [the threat model](threat-model.md) maps it by chapter only |
| Security scan of a running site (OWASP ZAP) | Not done yet. It needs a test site (T138) |
| Final security review of the finished product | Not done yet (T140) |
| Server, network, domain and email-sending protection | Not done yet. No server exists |
| Real file storage with deletion locks | Not done yet (T134) |
| A private way to report a problem | Being set up. See [SECURITY.md](../SECURITY.md) |
| Backup person for the owner | None |

T numbers are queued tasks in `kit/tasks.json`.

**Off from December 19 to 31, 2026.** The nightly run on `main` was switched off with the automated build and comes back with it (D-7733). While it was off, nothing compared the stored list of Stripe's addresses with the one Stripe publishes, and nothing repeated the full set of deliberate faults that prove the tests notice a broken rule. The checks on each change, and the 4-hourly library check, kept running.

## More detail

- [Threat model](threat-model.md): each threat, its answer, and the risks that stay.
- [Security rules](spec/security.md) and [privacy rules](spec/privacy.md): what the product must do.
- [Test evidence](test-evidence.md): results and weak spots.
- [Risk register](risk-register.md): open risks.
