# Account checklist

The accounts Laftly needs, for the owner to open. None is open yet as far as this repository
records. The owner's hands only: nothing here is signed up for, bought, sent or registered
without the owner's go (`BUILD_BRIEF.md:61`), and Claude, the AI that wrote the code, never
creates an account or accepts terms. The settings a start needs are explained in
`docs/deploy.md`. "Gate C" is the go-live step. "T" and a number is a build task in
`kit/tasks.json`. Brand: Laftly, Laftly LLC, laftly.com (D-3347); the company is not formed
yet. Each item says where its key goes: a **network secret** (with the host it is locked to)
or a **test-project variable** on the app host (`BUILD_BRIEF.md:184`). No key, password or
recovery code is ever written in this file, a chat, a commit or a plain env var. Every secret
below is in the key inventory.

> **Known missing.** This list is not complete. Finishing it does not make the app start.
>
> - **File storage.** The real storage client is not built (T134), so no key for it has a
>   place to go and the live worker can't start.
> - **Incoming email** at Resend, and its webhook signing secret: not built (T133, T659). The
>   app has no setting for the secret yet.
> - **Cloudflare DNS and the domain registrar:** the records are in `docs/dns-records.md`. The
>   accounts have no steps here.

## Part 1: test accounts

Needed for Phase 1 and Phase 2. Test keys only; no live key, live number or live Railway
project before Gate C (`BUILD_BRIEF.md:68`).

### Railway test project

- Create the test project. The plan is GitHub autodeploy from `main` with "Wait for CI". Leave
  autodeploy off for now: the full tests run on `claude/**` branches and not on `main`, so
  there is nothing on `main` for the host to wait for. Deploy by hand after checking that the
  commit's pull request passed every check.
- Add PostgreSQL 16. `LAFTLY_DATABASE_URL` and `LAFTLY_MIGRATION_DATABASE_URL` are
  test-project variables (sealed).
- For each Railway project (test now, live at Gate C): add a throwaway PostgreSQL 16 service
  for the monthly test restore (T648); its admin URL is `LAFTLY_RESTORE_ADMIN_URL`, a sealed
  variable on `worker` only.
- For each Railway project: run the bootstrap (`scripts/bootstrap_roles.sql`) with all three
  passwords set. `LAFTLY_MIGRATOR_PASSWORD` and `LAFTLY_APP_PASSWORD` let the tables be made
  and the app sign in. `LAFTLY_BACKUP_PASSWORD` gives
  the `laftly_backup` role its login (T109); `LAFTLY_BACKUP_DATABASE_URL` is a sealed
  variable on `worker` only. Set the three passwords only in the terminal for that one
  command. As host variables they stop the app from starting.

### GitHub

- The `protect-main` ruleset with no bypass actors. Hardware-key second factor.

### Twilio (test number)

- A Twilio sub-account for the test project. The app signs in with the Account SID and auth
  token. No setting takes a restricted API key yet, so don't make one for the app. The Account
  SID, auth token and Verify service SID are test-project variables.
- Casey chooses the trial or paid account before any purchase. Check whether the account
  supports the homeowner text number, main call-back number and safety and owner calls.
  CALL-017 and CALL-026 start the masked pool with one number. Set `LAFTLY_MASKED_POOL_SIZE=1`
  and put exactly one number in `LAFTLY_MASKED_NUMBERS`. Leaving the size unset defaults to
  10 and a one-number pool then fails startup. The current app still opens masked calls for picks.
  T1064 must disable those calls before using this pool under the new plan.
- `LAFTLY_PUBLIC_BASE_URL` must be the exact address Twilio calls, or every text and call is
  refused. On the test project it is the host's own address for `web`.
- On the homeowner number, set its incoming-message webhook to `/webhooks/twilio/sms` with a
  connection-override fragment asking for the most retries Twilio allows on 5xx responses,
  connection failures and read timeouts, in the syntax of Twilio's "Webhooks connection
  overrides" page (https://twilio.com/docs/usage/webhooks/webhooks-connection-overrides), or
  set the same through the Webhooks configuration API that page recommends. Twilio retries
  by default only on a connection failure, once, never on a 500 or a read timeout, so the
  inbound routes' "roll back so Twilio sends it again" (D-1307, D-1751) holds only with
  this override (D-2763).
- Set the Fallback URL to the same route. The fragment is not signed, so nothing in the app
  changes. No console status-callback URL is needed: each text asks for its own (T377).
- The same for the voice webhook on each masked number: `/webhooks/twilio/voice` with the
  same override and the same route as its Fallback URL.

### SendGrid for Twilio Verify email (test)

Twilio Verify's email channel needs a Twilio SendGrid email integration on the Verify
service (https://twilio.com/docs/verify/email) (D-2769). Set before T131 checks the email
channel:

- a SendGrid account;
- domain authentication for the sending domain;
- an API key kept as a secret (entered only in the Verify service, never in the app);
- the code email template;
- the Verify service's email integration.

### Stripe (test mode)

- Test-mode restricted key: `LAFTLY_STRIPE_SECRET_KEY` and `LAFTLY_STRIPE_PUBLISHABLE_KEY`
  are test-project variables.
- Webhook endpoint `/webhooks/stripe`; signing secret `LAFTLY_STRIPE_WEBHOOK_SECRET`. Enabled
  events: `payment_intent.succeeded`, `charge.updated`, `charge.refund.updated`,
  `charge.dispute.created`, `charge.dispute.updated`, `charge.dispute.funds_withdrawn` and
  `charge.dispute.closed` (T381, D-2771).

### Resend, Sentry, storage, AI provider (test)

- Resend: API key `LAFTLY_RESEND_API_KEY`, a test-project variable. Its webhook signing secret
  has no setting yet (T659): don't add a variable for it, or the app won't start. Make this key
  for the test project only and never put the live project's key here: the app can't tell the
  two apart (D-7668).
- Resend, for the build's own contract tests (T133): a second key, sending-only and limited to
  the test sending domain, as a network secret on the Claude Code cloud environment, locked to
  `api.resend.com` (`BUILD_BRIEF.md:63`). Never the app's key, never live's, and never in a
  plain environment variable. The owner enters it at the account checkpoint, after step 1 below.
- Stripe, for the build's own contract tests (T132): a second restricted test-mode key, as a
  network secret on the Claude Code cloud environment, locked to `api.stripe.com`. Never the
  app's key, never live's, and never in a plain environment variable. The owner enters it at
  the account checkpoint.
- Twilio, for the build's own contract tests (T131): the test credentials, as a network secret
  of the "Username and password" type on the Claude Code cloud environment, locked to
  `api.twilio.com` and `verify.twilio.com`. Never the app's credentials, never live's, and
  never in a plain environment variable. The owner enters them at the account checkpoint.
- Lob, for the build's own contract tests (T133): a test key, as a network secret on the Claude
  Code cloud environment, locked to `api.lob.com`. Never live's, and never in a plain
  environment variable. The owner enters it at the account checkpoint.
- Resend, real email from the test project (D-7668). Steps 1 and 2 belong to the account
  checkpoint. Steps 3 and 4 wait until T1030 is done; Claude sends one issue when it is time.
  No email arrives from the test site before step 4.
  1. At the account checkpoint: in Resend, add a sending domain used only for testing, never
     live's, and verify it with the DNS records Resend shows. The owner does this step in
     person; Claude never does it for them.
  2. At the account checkpoint: set the test-project variable `LAFTLY_RESEND_DOMAIN` to that
     domain, and put the same domain in the `resend:` entry of `LAFTLY_ALLOW_LIST_TEST`. The
     app won't start without both.
  3. Only after T1030 is done: set the test-project variable `LAFTLY_RESEND_TEST_RECIPIENTS`
     to the only addresses the test project may email, separated by commas: the owner's own,
     Resend's documented test addresses, and the addresses in `LAFTLY_ALERT_EMAIL` and
     `LAFTLY_OWNER_INBOX_EMAIL`, or the owner's alerts and digests from the test site are
     dropped.
     Set earlier, it stops the app from starting.
  4. Only after T1030 is done, and after step 3: set the test-project variable
     `LAFTLY_ADAPTER_MODE_RESEND=test_allow_list`. Set earlier, it stops the app from starting.
- Sentry: `LAFTLY_SENTRY_DSN`, test-project variable; PII off.
- Storage: a write-only key for one bucket, a network secret locked to the host. Not usable
  yet: the app has no setting for it until T134 is built.
- AI provider: `LAFTLY_AI_API_KEY`, test-project variable on `web`, with
  `LAFTLY_ADAPTER_MODE_AI=api`; fake data only (AI-008).

### Test host checks before the first start

Use the service and sealing columns in [the deployment guide](deploy.md) section 3.
Check names on the host. Keep values out of the walkthrough.

- On migrate, web and worker, check `LAFTLY_APP_ENV=test` and `LAFTLY_ALLOW_LIST_TEST`.
  Match `LAFTLY_TWILIO_ACCOUNT_SID`, `LAFTLY_STRIPE_ACCOUNT_ID` and `LAFTLY_RESEND_DOMAIN`
  to the test list. Check the database roles and backup settings above.
- On web and worker, check `VAULT_KEY`, `VAULT_INDEX_KEY`, `LAFTLY_ID_SECRET`,
  `LAFTLY_TWILIO_AUTH_TOKEN`, `LAFTLY_TWILIO_VERIFY_SERVICE_SID`, `LAFTLY_PUBLIC_BASE_URL`,
  `LAFTLY_HOMEOWNER_NUMBER`, `LAFTLY_POSTAL_ADDRESS` and `LAFTLY_LICENSE_BASE_URL`.
  For sandbox checks set `LAFTLY_ADAPTER_MODE_TWILIO=sandbox` and
  `LAFTLY_ADAPTER_MODE_STRIPE=sandbox`. Follow the separate Resend steps above.
- Check `LAFTLY_LAUNCH_DATE` on web. On worker verify `LAFTLY_MAIN_NUMBER`,
  `LAFTLY_OWNER_PHONE`, `LAFTLY_ALERT_EMAIL`, `LAFTLY_OWNER_INBOX_EMAIL`,
  `LAFTLY_DB_VOLUME_BYTES`, `LAFTLY_STORAGE_BASE_URL` and `LAFTLY_EXPORT_RECIPIENT`.
  The export recipient is the public key. Keep the recovery key offline.

### Services for the test project

- Lob. Casey opens a test project for the letter checks and supplies the test key as
  described under T133 above. Wait for the adapter before checking delivery with fake data.
- Claude Console. Casey sets the project spend limit before enabling the AI adapter above.
  Keep the app key separate from the build account. Check usage after a fake request.
- UptimeRobot. Once the test host is reachable, monitor its `/healthz` every five minutes
  from outside the host. Configure a phone alert for failures or any response other than
  200. Arrange a test with Casey before sending any alert (deployment guide section 7).

## Part 2: business accounts

Needed only for Gate C (`BUILD_BRIEF.md:182`): LLC with a Maricopa County registered agent,
EIN, Google Workspace, insurance, Twilio brand and campaign registration and Stripe
activation. A zero-retention agreement is not needed for Gate C (D-412, D-414).

### Before any live key (OPS-042)

Every item is done and ticked before any live key is entered:

- [ ] Hardware-key second factor on the host, GitHub, Cloudflare, the registrar, Stripe,
  Twilio, Resend, the AI provider, Sentry and the storage account.
- [ ] Registrar lock on laftly.com.
- [ ] A dedicated recovery email account used for nothing else.
- [ ] Recovery codes and the key escrow on paper, apart from the password manager.
- [ ] The owner's "Sign-in methods" page (`/owner/security`) shows two or more methods (D-7675).
- [ ] Twilio sub-accounts with restricted keys, geo permissions, Verify Fraud Guard and a
  spend cap. Today the app takes only the account's auth token, so a restricted key can't be
  used for it yet.
- [ ] Stripe restricted keys.
- [ ] A usage email alert on the Railway workspace at twice the projected monthly bill and
  no hard usage limit, since a hard limit takes every workload offline.
- [ ] A rehearsed break-glass procedure (below).

### Break-glass

Rehearsed once before Gate C, date written here:

- Loss of every owner factor: the paper recovery codes and the recovery email account.
- Forgotten owner password: `server reset-owner-password`, with an authenticator code or one
  unused paper recovery code.
- Loss of host access: the host's account recovery, then a restore from the export.
- Loss of `VAULT_KEY`: the paper escrow is the only recovery copy.

### Release record (OPS-043)

- [ ] The live service deploys only a commit SHA named in a release record that the owner signs
  off after an independent Opus security review of the release diff.
- [ ] A protected `release` branch that only the owner moves to that SHA, since the host's
  manual deploy takes the branch's latest commit. The branch does not exist yet.
- [ ] The live project's automatic source connection stays off.
- [ ] The `protect-main` ruleset has no bypass actors, including administrators.
- [ ] The review record is linked from the handover pack.

### Stripe activation (OPS-044)

- Activate with Laftly LLC and the EIN; live restricted key and webhook secret are sealed
  live-project variables.
- Public business details before the first live charge: legal name, support address, support
  email and privacy URL; the support address is the LLC's mailing address, never a home
  address.
- Live webhook endpoint `/webhooks/stripe` with the same enabled events as Part 1, including
  `charge.dispute.updated` and `charge.dispute.funds_withdrawn`.

### Twilio (live number) and SendGrid (live)

- Live sub-account; its SID and auth token are sealed live-project variables. See Part 1 on
  restricted keys, which the app can't use yet.
- Confirm the homeowner number, main number and one safety and owner pool number as in
  Part 1. Set `LAFTLY_MASKED_POOL_SIZE=1` and check `LAFTLY_MASKED_NUMBERS`. Set
  `LAFTLY_PUBLIC_BASE_URL` to exactly `https://hooks.laftly.com`, and use that address in
  every webhook below.
- The live number's incoming-message webhook is `/webhooks/twilio/sms` with the same
  connection-override fragment (or the Webhooks configuration API), the Fallback URL set to
  the same route, no console status-callback URL, and the same for the voice webhook.
- SendGrid: the account, domain authentication for the sending domain, an API key kept as a
  secret, the code email template and the Verify service's email integration, set before
  Gate C.

### Texting campaign registration (TERMS-014, TERMS-032)

- [ ] The owner sends the written eligibility question (`docs/handoff/Twilio_question.md`) to
  Twilio, and only if its answer is unclear to one alternative provider, and files the
  written answer before any registration.
- [ ] Registered only once the full site is live, including the request page, privacy
  policy and SMS terms, and only after laftly.com and the SMS terms show the Laftly LLC
  mailing address (a P.O. box or registered private mailbox).
- [ ] Check `docs/legal/twilio-campaign.md`'s description and samples against Twilio's
  December 9, 2026 rejection codes 30977, 30984, 30988, 30965, 30987, 30966 and 30978.
- [ ] Use a public screenshot or evidence link of the call-to-action page as it will be at
  launch (no number is public before Gate C, WEB-017); confirm no placeholder is left
  unfilled.
- [ ] The homeowner campaign is registered even if the business answer is no, except after a
  30951 refusal (CON-033). A 30951 answer or refusal means no registration and web-and-email
  mode, back to the owner (D-5278).
- [ ] Business texting stays off unless the filed answer is yes (TXT-035).

### ADOR ruling request (OPS-048)

The private taxpayer ruling request (A.R.S. 42-2101); no TPT license is taken on assumption.

- [ ] Made in writing in Laftly LLC's name and signed.
- [ ] Describes the introduction fee in the TERMS-027 words: payment for the introduction
  service.
- [ ] Attaches the business terms and a Confirm-page screenshot.
- [ ] States that the question is under no audit, protest or appeal and filed with no other
  taxing authority.
- [ ] The FEE-046 set-aside stays until the request is filed.

### State license list (LIC-007)

- [ ] ROC list imported: the live database's `licensing.list_import` holds a row with source
  `roc`, before the business sign-up opens. Until it does, every sign-up in a licensed trade
  stops at "try again later" (D-7682).

### Reviews by a lawyer, the state and a Spanish reader

None of these is done. The entries are in `docs/for-casey-review.md`: search for the number.
That file writes to the owner, and its older parts use the old name and older rules.

**A lawyer reads,** first the drafts in `docs/legal/`, then these open questions:

- [ ] The homeowner terms, business terms, privacy policy, texting terms, email notice terms and
  accessibility statement, with the bracketed blanks filled in (D-390).
- [ ] Whether to turn on the optional arbitration section in the homeowner terms (D-390).
- [ ] How long small technical records are kept, which the privacy policy doesn't say (D-7658).
- [ ] How long texting permissions and opt-outs are kept when the last text is not the last
  event, or no text was ever sent (D-7672).
- [ ] Check that the privacy policy covers the 48-hour waiting period for unused web chat numbers, including verified numbers (D-7708).
- [ ] Splitting one project between handyman jobs under the $1,000 limit (D-2407, D-2408).
- [ ] Whether an alarm business with only a BTR certificate may sign up (D-7615).
- [ ] Texting Canadian numbers (D-100).
- [ ] The automatic safety voice call, before anyone turns it on. It is off, and its switch asks
  for a lawyer's written approval (D-4721).
- [ ] The laws that apply, the breach notice steps, texting consent and the deadlines for data
  requests (`docs/compliance/owner-actions.md` items 11 to 14).

**The Arizona Registrar of Contractors is asked, in writing:**

- [ ] Which residential license class covers garage doors, springs and openers. The rule in the
  app rests on what seven companies showed on their public profiles, not on state records. The
  exact question is under D-7629, and the rule is in `docs/catalog/license_map.yaml`.

**A native Spanish speaker reads** (TERMS-018, TXT-039). The spec asks for a check of the first
group by two separate AI translations back to English, and a paid professional review of the
rest before Spanish conversations are switched on. A person reading the first group too is safer:

- [ ] First, the Spanish texts that are on at launch: the 911 texts, among them the one for
  someone hurt or trapped (D-7690) and the "is everyone safe" texts (D-7635), the reply to
  AYUDA, the opt-out confirmation and the "we answer in English for now" line.
- [ ] The request page’s Spanish 911 reminder and the updated home page warning about someone hurt or trapped.
- [ ] The Spanish texting consent line on the home page (D-5402) and on the request page (D-7048).
- [ ] The Spanish pages: home, how it works, business and sign-up (D-4126, D-4561, D-6312,
  D-7682) and the two data pages (D-4027).
- [ ] The Spanish pick code page (D-7646).
- [ ] Every text marked `"draft": true` in `app/messaging/templates/es.json`, which is where all
  the Spanish texts are.
- [ ] The Spanish summary of the business terms, `docs/legal/business-terms-summary-es.md`.

### Email, AI and consent records

- [ ] Google Postmaster Tools: laftly.com registered before the first real business email
  (SEC-050).
- [ ] AI provider (AI-008), recorded before the AI switch first goes on: the current
  commercial API terms URL, date checked, that API inputs are not used for training, the
  retention period, the flagged-content retention period (how long the provider may keep text
  its safety systems flag), and a Console spend limit of no more than 3 times the expected
  monthly AI cost.
- [ ] Consent-revocation check (CON-032): the rule's text and effective date re-checked and
  logged in `docs/decisions.md` (last re-checked November 21, 2026, D-5238). Each row's
  test-design entry passing in the latest run on `main` is confirmed from the nightly before
  Gate C.

| CON-032 item | Proved by |
| --- | --- |
| The seven words are conclusive (CON-008) | TD-CON-04 |
| Any reasonable revocation is honored (CON-010, CON-035) | TD-CON-32 |
| An opt-out is processed at once | TD-CON-20 |
| One opt-out covers every text and automated call (CON-013, TXT-024) | TD-CON-05 |
| One confirmation within 5 minutes that merely confirms (CON-009) | TD-CON-05 |
| Every channel feeds one suppression list (CON-035) | TD-CON-20 |
| Texts disclose at least STOP (CON-002) | TD-CON-01 |

## Key inventory (PRIV-024)

The owner holds every row; escrow is sealed on paper, apart from the password manager. The
runbook's inventory (`docs/runbook.md` section 9) says which service holds each secret, how to
rotate it, and which ones a buyer makes new.

| Secret | Storage | Escrow | Rotation trigger |
| --- | --- | --- | --- |
| `VAULT_KEY` | sealed host variable | paper | exposure; yearly |
| `VAULT_INDEX_KEY` | sealed host variable | paper | with `VAULT_KEY` |
| `ID_SECRET` | sealed host variable | paper | exposure |
| the photo-link key | under `VAULT_KEY` | paper | with `VAULT_KEY` |
| the export key | private half off the host | paper | exposure; yearly |
| `LAFTLY_RESTORE_ADMIN_URL` | sealed on `worker` only | paper | exposure |
| `LAFTLY_BACKUP_PASSWORD` | bootstrap run only | paper | exposure |
| `LAFTLY_APP_PASSWORD`, `LAFTLY_MIGRATOR_PASSWORD` | bootstrap run only | paper | exposure |
| `LAFTLY_DATABASE_URL` | sealed on `web`, `worker` and `migrate` | paper | exposure |
| `LAFTLY_MIGRATION_DATABASE_URL` | sealed on `migrate` only | paper | exposure |
| `LAFTLY_OWNER_BOOTSTRAP_TOKEN` | sealed on `migrate`, first run only | none; removed after use | used once |
| `LAFTLY_BACKUP_DATABASE_URL` | sealed on `worker` only | paper | exposure |
| vendor keys: Twilio, Stripe, Resend, SendGrid, AI provider, Sentry, storage | sealed host variable or vendor console | paper | exposure; staff change |

## Providers that receive personal data

For the privacy notice's provider list. The privacy policy draft also names Lob (business
name and address on a letter), Sentry (error reports), Cloudflare (DNS) and Backblaze
(storage). Lob and Backblaze are not in use, because their parts are not connected or built.
Railway (host), Twilio (phone numbers, texts),
SendGrid (email addresses, for Verify email codes), Resend (email addresses), Stripe
(business billing), the AI provider (scrubbed text only) and the storage provider
(encrypted export).
