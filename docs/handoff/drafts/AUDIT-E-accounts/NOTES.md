# AUDIT-E: account checkpoint (T127) vs what stage 6 consumes

Read-only audit of `origin/main` at 215005f (worktree `/tmp/claude-0/wt-auditE`). Inputs:
`docs/account-checklist.md` (owned by T122, updated by T141), `kit/tasks.json` T127 to T139,
T298, T234/T235/T237, T392, T659, T958; `BUILD_BRIEF.md:174-199`, `:540-552`;
`docs/PREBUILD.md:225-260`; `docs/dns-records.md`; `runner/github_env.py`, `runner/outbox.py`;
app settings code. No `kit/prompts/T127.md` or `T128.md` exist (gates have `prompt: null`); no
outbox/inbox text for them is on `main` (the outbox lives on `claude/kit-state`, not read).
Fact from handoff, not memory: Casey has **no Twilio legacy test credentials**
(`docs/handoff/2026-12-09-1405.md:5`, `:35`; D-6848 open item).

## 1. What stage 6 consumes

| Task | Setting / item | Vendor | Mode / tier | Where read |
|---|---|---|---|---|
| T129 | `TWILIO_TEST_ACCOUNT_SID`, `TWILIO_TEST_AUTH_TOKEN` (build network secret, "Username and password", `BUILD_BRIEF.md:189`); `CONTRACT_SANDBOX=twilio`, `CONTRACT_BASE_URL` | Twilio | **legacy test credentials** | T129 goal (1); `tests/contract/conftest.py` not yet on main |
| T129/T131/T135 app | `ASKHAVA_ADAPTER_MODE_TWILIO` (`stand_in`/`sandbox`/`live`) | Twilio | sandbox | `app/adapters/src/config.rs:17`, `:194-206` |
| app | `ASKHAVA_TWILIO_ACCOUNT_SID` (also the Basic-auth **username**) | Twilio | | `app/core/src/settings.rs:381`; `app/adapters/src/base.rs:195`, `sms.rs:389` |
| app | `ASKHAVA_TWILIO_AUTH_TOKEN` | Twilio | | `app/adapters/src/config.rs:20`, `:134-137` |
| app | `ASKHAVA_TWILIO_VERIFY_SERVICE_SID` (must start `VA`) | Twilio Verify | | `config.rs:21`, `:222-229` |
| app | `ASKHAVA_MASKED_NUMBERS` (exactly pool-size distinct E.164), `ASKHAVA_MASKED_POOL_SIZE` (default 10) | Twilio numbers | | `config.rs:22-23`, `:231-255` |
| app | `ASKHAVA_HOMEOWNER_NUMBER` (required in test and live), `ASKHAVA_BUSINESS_NUMBER`, `ASKHAVA_MAIN_NUMBER` | Twilio numbers | | `app/server/src/lib.rs:2555-2560`; `settings.rs:33-34`, `:548-549` |
| T131 | Verify service with SendGrid email integration; Calls create | Twilio Verify/Voice, SendGrid | real Verify (Verify has no test creds) | T131 goal (1), (2) |
| T132 | `ASKHAVA_STRIPE_SECRET_KEY`, `ASKHAVA_STRIPE_PUBLISHABLE_KEY`, `ASKHAVA_STRIPE_WEBHOOK_SECRET`, `ASKHAVA_ADAPTER_MODE_STRIPE`, **`ASKHAVA_STRIPE_ACCOUNT_ID`** | Stripe | test mode | `settings.rs:24`, `:35`, `:155-156`, `:382`; `app/server/src/release_sink.rs:69-71` |
| T132 | sandbox key for the build-side contract run (name undefined) | Stripe | test | T132 goal ("in sandbox mode `tests/contract/test_sandbox_t132.py`") |
| T133 | `ASKHAVA_RESEND_API_KEY`, `ASKHAVA_ADAPTER_MODE_RESEND`, **`ASKHAVA_RESEND_DOMAIN`** (verified sending domain) | Resend | (Resend has no test mode; domain needs DNS) | `app/adapters/src/resend_config.rs:22-25`; `settings.rs:383` |
| T133/T659 | **`ASKHAVA_RESEND_WEBHOOK_SECRET`** (Svix `whsec_`); inbound-email receiving | Resend | | T659 goal; not in code yet |
| T133 | Lob test key; Lob webhook secret (names undefined; no Lob setting in code) | Lob | test key | `app/adapters/src/letters.rs:54` takes a key; T133 goal (3) |
| T134 | **`ASKHAVA_STORAGE_BUCKET`**, `ASKHAVA_STORAGE_BASE_URL`; write-only prefix-scoped token (audit/export); separate `photos/` key with read, list, delete; bucket versioning + object lock | object storage (provider still "chosen then", D-094) | | `settings.rs:384`, `:149`; T134 goal |
| T134 | ROC / city license sources | public | none | T134 goal |
| T135 | `ASKHAVA_APP_ENV=test`; **`ASKHAVA_ALLOW_LIST_TEST`** (`twilio:<AC…>,stripe:<acct_…>,resend:<domain>,storage:<bucket>`, required in test) | Railway | test project | `settings.rs:25`, `:1010-1045` |
| T135 | `ASKHAVA_DATABASE_URL`, `ASKHAVA_MIGRATION_DATABASE_URL`, `ASKHAVA_BACKUP_DATABASE_URL`, `ASKHAVA_RESTORE_ADMIN_URL`, `ASKHAVA_BACKUP_PASSWORD` | Railway Postgres 16 | | `settings.rs:19-20`, `:49-50`; `app/recovery/src/backup.rs:651` |
| T135 | separate `migrate` service; `ASKHAVA_OWNER_BOOTSTRAP_TOKEN`; `ASKHAVA_CLIENT_IP_HEADER` (required in sandbox/live) ; `ASKHAVA_PUBLIC_BASE_URL` | Railway | | `settings.rs:27`, `:177`; `app/core/src/rate_limit.rs:41`; T135 goal |
| app | `VAULT_KEY`, `VAULT_INDEX_KEY`, `ASKHAVA_ID_SECRET`, `ASKHAVA_EXPORT_RECIPIENT`, `ASKHAVA_ALERT_EMAIL`, `ASKHAVA_OWNER_INBOX_EMAIL`, `ASKHAVA_POSTAL_ADDRESS` | Casey-generated | | `app/server/src/lib.rs:871-873`; `settings.rs:48`, `:150`, `:138`, `:141`, `:29` |
| T298/T137 | `ASKHAVA_ADAPTER_MODE_AI=api` (default is `stand_in` in test), `ASKHAVA_AI_API_KEY`, `ASKHAVA_AI_BASE_URL`, `ASKHAVA_AI_MODEL`, `ASKHAVA_AI_DAILY_CAP` (600 on test, T234) | Anthropic Console | API, spend limit | T298 goal; `settings.rs:159-161` |
| T137 | concept-image provider key ("chosen at the account checkpoint") | TBD | optional | T137 goal; `docs/PREBUILD.md:248` |
| T234-T239 | Console spend limit "Casey set at the account checkpoint"; AI-008 switch on; Twilio "test credentials and magic numbers only" | Anthropic, Twilio | | T234/T235/T237 goals |
| T392 | read access to Sentry events, Twilio message records, Resend logs, bucket, Railway logs | several | read-only tokens | T392 goal (hands-on stop otherwise) |
| various | `ASKHAVA_SENTRY_DSN` | Sentry | | `settings.rs:23`, `:539` |
| monitoring | UptimeRobot on test `/healthz` | UptimeRobot | free | `BUILD_BRIEF.md:181`; `docs/PREBUILD.md:246` |

## 2. Gaps

### A. Assumes Twilio legacy test credentials (Casey has none)
1. T129 vendor suite reads only `TWILIO_TEST_*` and forbids "a trial or live account or a real phone number" (T129 goal (6)); with none, the vendor run is `BLOCKED: no Twilio test credentials` by design, so Twilio gets **zero** vendor proof in stage 6.
2. T234, T235, T237 (and T238/T239): "outbound texts use Twilio's test credentials and magic numbers only". Impossible. Even with test creds the deployed app could not send from a magic From: it sends from `ASKHAVA_HOMEOWNER_NUMBER`/`ASKHAVA_BUSINESS_NUMBER` and a 10-number pool (`config.rs:231-255`).
3. T131 "Verify codes pass their contract tests against the sandbox": Verify has no test-credential sandbox; measuring real Verify (resend within 10 min, email channel) needs a real account, a real Verify service and a real destination, which is a live message before Gate C unless T130 is "yes". D-4762 removed T131's dependency on T130.
4. T130 gate text: `runner/github_env.py:2431-2432` tells Casey "Answering 'no' ... the build then uses Twilio's test credentials and magic numbers only" — false for him. And no task consumes a "yes": only T136 depends on T130, and it only records journeys.
5. `BUILD_BRIEF.md:181` lists "Twilio trial" for Part 1 and `:190` allows real texts only to Casey's verified phone; T129 forbids a trial account. The checklist (`docs/account-checklist.md:33-35`) asks for a sub-account and to "Buy one test number", i.e. a real paid number before Gate C (`BUILD_BRIEF.md:68`). Three sources, three answers.

### B. Names that disagree with code
6. Checklist `:33` "restricted API key": the code authenticates with the Account SID as the Basic-auth username and `ASKHAVA_TWILIO_AUTH_TOKEN` as the password (`app/adapters/src/base.rs:195`, `sms.rs:389`); an `SK…` key SID plus secret has no setting. Either the checklist says "auth token" or a task adds `ASKHAVA_TWILIO_API_KEY_SID`.
7. Checklist `:62` "restricted key" for Stripe is fine, but it omits `ASKHAVA_STRIPE_ACCOUNT_ID` (`settings.rs:382`), which the allow-list check needs.
8. Checklist `:71` "its webhook signing secret" — the setting is `ASKHAVA_RESEND_WEBHOOK_SECRET` (T659); `ASKHAVA_RESEND_DOMAIN` (`resend_config.rs:25`) is missing.
9. Checklist `:74` "a write-only key for one bucket, a network secret": T134 needs two keys (write-only prefix-scoped for audit/export; read/list/delete for `photos/`), versioning and object lock, plus `ASKHAVA_STORAGE_BUCKET` and `ASKHAVA_STORAGE_BASE_URL` as **app** variables, not only a network secret. The provider is still undecided (D-094, PREBUILD:249).
10. Twilio, Stripe, Resend, AI items are "test-project variables" only; the build-side sandbox suites (T129 to T134, T137) need **network secrets** locked to each host (PREBUILD:241-247). Only T129 names its variables; T131 to T134 and T137 names are undefined, so Casey cannot enter them once.

### C. Items the checklist misses
11. Lob entirely (test key, webhook secret) — `BUILD_BRIEF.md:181`, PREBUILD:244, T133.
12. UptimeRobot — `BUILD_BRIEF.md:181`, PREBUILD:246.
13. Claude Console workspace as such, `ASKHAVA_ADAPTER_MODE_AI=api` (test default is `stand_in`, T298), `ASKHAVA_AI_DAILY_CAP=600`, Console spend limit ($40 campaign cap, T234), zero-retention / terms record (PREBUILD:251).
14. Concept-image provider choice (T137 says "chosen at the account checkpoint").
15. App variables the test deploy refuses to start without: `ASKHAVA_APP_ENV=test`, `ASKHAVA_ALLOW_LIST_TEST`, `ASKHAVA_PUBLIC_BASE_URL`, `ASKHAVA_CLIENT_IP_HEADER`, `ASKHAVA_HOMEOWNER_NUMBER`, `ASKHAVA_MASKED_NUMBERS`/`_POOL_SIZE`, `ASKHAVA_TWILIO_VERIFY_SERVICE_SID`, `ASKHAVA_OWNER_BOOTSTRAP_TOKEN`, `VAULT_KEY`, `VAULT_INDEX_KEY`, `ASKHAVA_ID_SECRET`, `ASKHAVA_EXPORT_RECIPIENT` (key inventory lists vault keys, Part 1 never says generate and set them).
16. Railway services: `migrate`, `web`, `worker` (T135, SEC-052); checklist `:17` only says "create the test project".
17. Read-only tokens for T392's vendor-side leak check (Sentry, Resend logs, bucket list, Railway logs); otherwise another hands-on stop.
18. **The checklist never reaches Casey**: `runner/github_env.py:2425-2434` builds the gate issue from title, `steps` (one Console line) and resume only; `runner/outbox.py:30-39` writes that body. Nothing inserts `docs/account-checklist.md` or puts it atop STATUS.md, against `BUILD_BRIEF.md:176-178` and T127's goal ("sends docs/account-checklist.md").
19. The checklist has no "exact clicks" (`BUILD_BRIEF.md:184`).

### D. Order problems
20. AI-008 terms record and Console spend limit sit in Part 2 "before the AI switch first goes on" (`account-checklist.md:170-175`), but the switch goes on in stage 6 (T234/T235/T237) and T234 says the limit was "set at the account checkpoint". Move to Part 1.
21. SendGrid domain authentication (`:55`) and Resend's sending domain/inbound MX need DNS on laftly.com, but `docs/dns-records.md` is the go-live list (T116). T131/T133 run before that; the checklist must include the test DNS records (e.g. a `test.` or `notify.` subdomain) at the checkpoint.
22. `docs/deploy.md`'s settings table (T135) is written after the checkpoint, and `ASKHAVA_CLIENT_IP_HEADER` is measured there, so Casey gets a second hands-on pass. Unavoidable for the header value; everything else should be in the checklist now.
23. T131's "once Casey has set it up (T122's item)" SendGrid case runs before any Twilio account that has Verify exists, if the account is test-only.

## 3. Proposed corrected Part 1 (for a plan change; no secrets)

Before writing: decide Twilio path (needs a decision, see A). Recommended: **Twilio trial-free path = no Twilio account at the checkpoint.** Twilio stays on stand-ins through stage 6; T129/T131 vendor cases are reported `BLOCKED`, war-games text steps use the stand-in lane; T130 is asked and, on "yes", real texts go only to Casey's verified phone from a trial account. Fix T130's gate text and T234/T235/T237 wording by plan change. Alternative: a Twilio trial account with Casey's phone as the only verified caller ID (matches `BUILD_BRIEF.md:181`, `:190`), which needs T129 goal (6) relaxed.

Part 1, in order:

1. **Generate locally (password manager, paper escrow):** `VAULT_KEY`, `VAULT_INDEX_KEY`, `ASKHAVA_ID_SECRET`, `ASKHAVA_OWNER_BOOTSTRAP_TOKEN`, `ASKHAVA_BACKUP_PASSWORD`, and an `age` key pair (public half is `ASKHAVA_EXPORT_RECIPIENT`; private half off the host).
2. **Railway test project:** create; add PostgreSQL 16 (app) and a second throwaway PostgreSQL 16 (restore); create services `migrate`, `web`, `worker`; autodeploy from `main` with "Wait for CI" on web and worker; copy the public domain (this is `ASKHAVA_PUBLIC_BASE_URL`). Turn on the usage email alert.
3. **DNS (Cloudflare, test subdomain only):** add the Resend sending/receiving records and the SendGrid domain-authentication records for a test subdomain; nothing on the root.
4. **Stripe (test mode):** restricted test key, publishable key, account ID, webhook to `<public URL>/webhooks/stripe` with the seven events. Railway: `ASKHAVA_STRIPE_SECRET_KEY`, `ASKHAVA_STRIPE_PUBLISHABLE_KEY`, `ASKHAVA_STRIPE_WEBHOOK_SECRET`, `ASKHAVA_STRIPE_ACCOUNT_ID`, `ASKHAVA_ADAPTER_MODE_STRIPE=sandbox`. Network secret locked to `api.stripe.com` (name per T132).
5. **Resend:** verify the test subdomain; API key; webhook (Svix) to `<public URL>/<route per T659>`; inbound on the subdomain. Railway: `ASKHAVA_RESEND_API_KEY`, `ASKHAVA_RESEND_DOMAIN`, `ASKHAVA_RESEND_WEBHOOK_SECRET`, `ASKHAVA_ADAPTER_MODE_RESEND=sandbox`. Network secret locked to `api.resend.com`. A read-only key for T392 if Resend offers one.
6. **Lob (test key):** test API key and webhook secret; Railway variables and network secret locked to `api.lob.com` (names per T133).
7. **Twilio:** per the decision above. If an account is used: Account SID + auth token (not an `SK` key), a Verify service (`VA…`), its SendGrid email integration, one number with SMS and voice webhooks plus the connection-override fragment and Fallback URL; Railway: `ASKHAVA_TWILIO_ACCOUNT_SID`, `ASKHAVA_TWILIO_AUTH_TOKEN`, `ASKHAVA_TWILIO_VERIFY_SERVICE_SID`, `ASKHAVA_HOMEOWNER_NUMBER`, `ASKHAVA_BUSINESS_NUMBER`, `ASKHAVA_MASKED_POOL_SIZE=1`, `ASKHAVA_MASKED_NUMBERS`, `ASKHAVA_ADAPTER_MODE_TWILIO=sandbox`. If none: `ASKHAVA_ADAPTER_MODE_TWILIO=stand_in` points at `http://127.0.0.1:4010/twilio` (`config.rs:38`), which no Railway service serves (not verified whether `check_base_url` refuses it in test), so the plan must say how the test deploy handles Twilio.
8. **Storage (pick the provider, record it in D-094's follow-up):** one bucket with versioning and object lock; key A write-only scoped to the audit and export prefixes; key B read/list/delete scoped to `photos/`; a read-only list key for T392. Railway: `ASKHAVA_STORAGE_BUCKET`, `ASKHAVA_STORAGE_BASE_URL`, key names per T134.
9. **Claude Console workspace** under the subscription's Anthropic account: API key, spend limit (campaign $40), record terms URL, date, training and retention answers (AI-008). Railway: `ASKHAVA_AI_API_KEY`, `ASKHAVA_ADAPTER_MODE_AI=api`, `ASKHAVA_AI_DAILY_CAP=600`. Network secret locked to `api.anthropic.com`. Choose the concept-image provider or say "none".
10. **Sentry:** project with PII off; `ASKHAVA_SENTRY_DSN`; a read-only auth token for T392.
11. **UptimeRobot:** monitor on `<public URL>/healthz`, alerts to Casey.
12. **Railway app variables (all services unless noted):** `ASKHAVA_APP_ENV=test`, `ASKHAVA_ALLOW_LIST_TEST=twilio:<AC…>,stripe:<acct_…>,resend:<domain>,storage:<bucket>`, `ASKHAVA_PUBLIC_BASE_URL`, `ASKHAVA_DATABASE_URL`, the step-1 values, `ASKHAVA_ALERT_EMAIL`, `ASKHAVA_OWNER_INBOX_EMAIL`, `ASKHAVA_POSTAL_ADDRESS` (fake), `ASKHAVA_MIGRATION_DATABASE_URL` and the bootstrap token on `migrate` only; `ASKHAVA_BACKUP_DATABASE_URL` and `ASKHAVA_RESTORE_ADMIN_URL` on `worker` only. `ASKHAVA_CLIENT_IP_HEADER` is set after T135's probe (second pass, expected).
13. **GitHub:** `protect-main` ruleset, no bypass actors; hardware key.
14. Comment "accounts done".
