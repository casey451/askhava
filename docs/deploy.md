# Deploy and restore

**These steps have never been run on a real host, and a live start is blocked until real file storage is built (T134).** On December 26, 2026 the start-up settings, the database steps, the first owner login and the restore command below were run by hand on one computer, with fake accounts. The same day the image's two build stages ran on one computer, and its programs were started there with the test settings below: `migrate`, `web` with `/healthz`, and `worker`. The last stage, which adds system packages, could not be tried there. The `image` job on GitHub builds it. Section 10 lists what has been proven: nothing on a host yet.

For the person who puts Laftly on a server. Day-to-day work is in the [owner guide](owner-guide.md), trouble is in the [runbook](runbook.md), and opening the accounts is in the [account checklist](account-checklist.md).

## 1. What runs

One image, built from the [`Dockerfile`](../Dockerfile), runs in three ways. PostgreSQL 16 holds all the data.

| Service | Start command | Restart rule | What it does |
|---|---|---|---|
| `migrate` | `laftly-server migrate` | Never | Creates or updates the tables, then stops. Runs before the other two |
| `web` | `laftly-server` | On failure, at least 10 tries | Serves the pages and the vendors' webhooks on `PORT` |
| `worker` | `worker` (it replaces the image's entrypoint) | On failure, at least 10 tries | Texts, emails, timers, charges, checks and backups. It has no web address |
| PostgreSQL 16 | the host's own | the host's own | The one database |
| Throwaway PostgreSQL 16 | the host's own | the host's own | The monthly restore test copies the full app database here. In live, protect it like the primary database |

`web` and `worker` stop themselves when the database has not answered for 3 minutes, so the restart rule matters. Start with one copy of each. Give `worker` at least 30 seconds to stop, because it finishes its running jobs first. Set the host's health check on `web` to `/healthz`. The names above are the image's. A local build calls the first program `server`, and older pages say `server migrate` for the same thing.

The planned host is Railway, or Render ([runbook](runbook.md) section 1). No host configuration file is in the repository, on purpose (OPS-050): these settings are typed into the host's dashboard. Test and live are two separate projects that share nothing.

## 2. What is missing before a live start

- **File storage.** The only storage client writes to a local folder. Live refuses a local folder, and nothing accepts a web address yet. So **no value of `LAFTLY_STORAGE_BASE_URL` lets the live worker start.** On a test host, a `file://` folder works, but photos, backups and the audit copy sit on that container's own disk and are lost with it. `web` and `worker` don't share that disk.
- **License lists.** The code asks one address for `roc`, `city` and single records. No such address exists for the real state and city lists (T134). Until a list is loaded, no business in a licensed trade can finish signing up.
- **Incoming email.** Nothing receives it (T133, T659, T742). See runbook section 11.
- **Email from a test host.** Outside live, the email client talks only to a fake email service on the same machine, so a test site sends no email (T1030).
- **Checks for the release.** The [nightly workflow](../.github/workflows/nightly-main.yml) schedules tests on `main`. It can skip commits between runs. Before deploying, check the pull request results and confirm which commit each green run covered. You can also run the nightly workflow manually on `main` and verify that its commit matches the release.

## 3. Settings

Set these as variables on each service, sealed where the host offers it. An unknown name that starts with `LAFTLY_`, a missing one or a bad value stops the start, and the message names the setting, never its value. A blank `LAFTLY_RESTORE_ADMIN_URL` counts as missing at worker startup.

**M** = `migrate`, **W** = `web`, **K** = `worker`. A letter means that service will not start without it. A letter in brackets means it is used there but does not stop the start. "Secret" also covers private contact details.

### Needed to start

| Setting | Where | Secret | What it is |
|---|---|---|---|
| `LAFTLY_APP_ENV` | M W K | no | `test` or `live` on a host (`dev` and `ci` are for a computer) |
| `LAFTLY_DATABASE_URL` | M W K | yes | The database as the `laftly_app` role |
| `LAFTLY_MIGRATION_DATABASE_URL` | M | yes | The database as `laftly_migrator`. Never on `web` or `worker` |
| `LAFTLY_ALLOW_LIST_TEST` | M W K | no | The test accounts this app may use, as `twilio:<SID>,stripe:<account>,resend:<domain>,bucket:<name>` |
| `LAFTLY_ALLOW_LIST_LIVE` | M W K, live only | no | The same list for live. Live needs both lists, so a test account can't slip in |
| `LAFTLY_TWILIO_ACCOUNT_SID` | W K, in live also M | no | The Twilio account. Must be on this environment's list |
| `LAFTLY_STRIPE_ACCOUNT_ID` | W K, in live also M | no | The Stripe account (`acct_...`). Must be on the list |
| `LAFTLY_RESEND_DOMAIN` | W K, in live also M | no | The sending domain, `notify.laftly.com` in live. Must be on the list |
| `LAFTLY_STORAGE_BUCKET` | M W K, live only | no | The storage bucket's name. Must be on the list |
| `LAFTLY_PUBLIC_BASE_URL` | W K | no | The exact address Twilio calls. See section 5 |
| `PORT` | W | no | The port to listen on. Most hosts set it |
| `VAULT_KEY` | W K | yes | Locks contact details, photos and the owner's sign-in secret. Form: `1:<base64 of 32 bytes>` |
| `VAULT_INDEX_KEY` | W K | yes | Finds a phone number without storing it in the open. Same form, a different key |
| `LAFTLY_ID_SECRET` | W K | yes | Makes private links and codes. At least 32 characters |
| `LAFTLY_TWILIO_AUTH_TOKEN` | W K | yes | Signs in to Twilio and proves that a webhook came from it |
| `LAFTLY_TWILIO_VERIFY_SERVICE_SID` | W K | no | The Verify service that sends codes (`VA...`) |
| `LAFTLY_MASKED_NUMBERS` | W K | no | One safety and owner number for the test setup (CALL-017, CALL-026). Set `LAFTLY_MASKED_POOL_SIZE=1` on both services. If unset, the default is 10. Supply exactly the configured number of distinct `+1...` numbers, separated by commas |
| `LAFTLY_HOMEOWNER_NUMBER` | W K | no | The number homeowners text |
| `LAFTLY_MAIN_NUMBER` | K (W) | no | The number calls read out as "call us back". At least one masked number must differ from it |
| `LAFTLY_STRIPE_SECRET_KEY` | W K | yes | Stripe's secret or restricted key. Live accepts only a live key, and test only a test key |
| `LAFTLY_STRIPE_PUBLISHABLE_KEY` | W | no | Stripe's public key for the card form |
| `LAFTLY_STRIPE_WEBHOOK_SECRET` | W K | yes | Proves that a webhook came from Stripe |
| `LAFTLY_RESEND_API_KEY` | W K | yes | Sends email |
| `LAFTLY_POSTAL_ADDRESS` | W K | no | The P.O. box or private mailbox shown under business emails |
| `LAFTLY_LICENSE_BASE_URL` | W K | no | Where the license lists are read. See section 2 |
| `LAFTLY_LAUNCH_DATE` | W (K) | no | The go-live moment, as `2027-01-15T07:00:00Z`. The texting number stays off the home page before it |
| `LAFTLY_STORAGE_BASE_URL` | K (W) | no | Where files go. **No value works in live yet.** Without it `web` starts with photo upload off |
| `LAFTLY_ALERT_EMAIL` | K | yes | The address that gets alerts |
| `LAFTLY_OWNER_INBOX_EMAIL` | K | yes | The address that gets the weekly digest and other owner mail |
| `LAFTLY_OWNER_PHONE` | K | yes | The phone the owner's calls ring, as `+1...` |
| `LAFTLY_DB_VOLUME_BYTES` | K | no | The size of the database disk in bytes, for the "disk filling up" alert |
| `LAFTLY_EXPORT_RECIPIENT` | K | no | The public half of the backup key (`age1...`) |
| `LAFTLY_BACKUP_DATABASE_URL` | K | yes | The database as `laftly_backup`, which can only read |
| `LAFTLY_RESTORE_ADMIN_URL` | K | yes | The admin address of the throwaway database |

### Needed for one job, or worth setting

| Setting | Where | Secret | What it is |
|---|---|---|---|
| `LAFTLY_OWNER_BOOTSTRAP_TOKEN` | M | yes | At least 32 random characters. Only `bootstrap-owner` reads it. Remove it afterwards |
| `LAFTLY_ADAPTER_MODE_TWILIO`, `LAFTLY_ADAPTER_MODE_STRIPE` | W K | no | Set `sandbox` on a test host, or they look for a fake vendor on the same machine. Leave unset in live |
| `LAFTLY_ADAPTER_MODE_AI` | W | no | Set `api` on a test host to use the real AI, which then also needs the key. Leave unset in live |
| `LAFTLY_AI_API_KEY` | W | yes | The Claude key. In live, without it, the app starts, works without AI and raises an alert |
| `LAFTLY_BUSINESS_NUMBER` | W K | no | The number that texts businesses. Unset means businesses get no texts |
| `LAFTLY_CLIENT_IP_HEADER` | W | no | The header in which the host passes the visitor's address. Default `x-real-ip`. Check it with the host on the first deploy, before anyone uses the site |
| `LAFTLY_SENTRY_DSN` | W K | yes | Error reports. Unset means off |
| `LAFTLY_EMAIL_DAILY_LIMIT`, `LAFTLY_EMAIL_MONTHLY_LIMIT` | W K | no | The email plan's limits. Defaults 100 and 3,000 |
| `LAFTLY_DB_POOL_MAX` | W K | no | Database connections for each program. Default 10 |

The code accepts more: AI limits, scorecard and review numbers, city license facts and timers. Each has a default, or a page that does without it. The names are in [`keys.rs`](../app/core/src/settings/keys.rs). A full, checked list is not done yet (T1016).

**Never put these on the host.** `LAFTLY_MIGRATOR_PASSWORD`, `LAFTLY_APP_PASSWORD` and `LAFTLY_BACKUP_PASSWORD` belong only to the database step below. As host variables they stop the app as unknown settings.

## 4. First deploy, in order

Work on the test project first. You need Docker, PostgreSQL 16's client tools, `openssl` and `age` on your own computer.

1. **Create two separate PostgreSQL 16 services** for the app and monthly restore tests. The worker creates a temporary database on the second service, loads a fresh dump from the first and tries to drop the database even on failure. After a failed drill, check for leftover `laftly_restore_*` databases and verify cleanup.
2. **Create the database roles.** Invent three long passwords made of letters and numbers only. Run this against the app database as the host's database admin. Run it only where the server doesn't log statements (`SHOW log_statement` says `none` and `SHOW log_min_duration_statement` says `-1`), since the passwords are in them.

   ```
   LAFTLY_MIGRATOR_PASSWORD=... LAFTLY_APP_PASSWORD=... LAFTLY_BACKUP_PASSWORD=... \
     psql "<admin address of the app database>" -q -v ON_ERROR_STOP=1 -f scripts/bootstrap_roles.sql
   ```

   A role with no password can't sign in, so give all three. They then go into the three database addresses in section 3.
3. **Make the keys.** Write each on paper before you use it ([runbook](runbook.md) section 9).

   ```
   openssl rand -base64 32          # VAULT_KEY: put 1: in front of the result
   openssl rand -base64 32          # VAULT_INDEX_KEY: the same, a second run
   openssl rand -hex 32             # LAFTLY_ID_SECRET
   openssl rand -hex 32             # LAFTLY_OWNER_BOOTSTRAP_TOKEN
   age-keygen -o export-key.txt     # prints the public key for LAFTLY_EXPORT_RECIPIENT
   ```

   `export-key.txt` is the private half. Print it, then delete the file. It never goes on the host.
4. **Enter the settings** from section 3 on `migrate`, `web` and `worker`.
5. **Run `migrate`.** It ends without an error. A second run changes nothing.
6. **Create the owner login.** Run `laftly-server bootstrap-owner` once, in a terminal, with the settings `migrate` has plus `VAULT_KEY`, `VAULT_INDEX_KEY` and the bootstrap token. Use the host's own shell for `migrate` if it has one. Otherwise run the same image on your computer with a settings file, and delete that file afterwards:

   ```
   docker build -t laftly .
   docker run --rm -it --env-file owner.env laftly bootstrap-owner
   ```

   It asks for a password of at least 15 characters. It then shows an authenticator secret and 10 recovery codes **once**. Put the secret in an authenticator app and the codes on paper. A second run is refused. Remove the bootstrap token from the host.
7. **Start `web`,** then open `/healthz`. It answers 200 when the database is well. It turns to 503 when the database fails, or when due work has waited 10 minutes because no `worker` takes it.
8. **Start `worker`.** Its log shows the first jobs as "task run".
9. **Sign in** at `/owner/sign-in`. Add a second sign-in method at `/owner/security`, because the recovery codes don't work until you do. Passkeys work only at `https://laftly.com`, so on a test host, or before the live DNS is set, add a second authenticator app.
10. **Check that the license lists loaded.** The database table `licensing.list_import` has a row with source `roc`.
11. **Set up DNS and the webhooks** (section 5), then **the outside monitor** (section 7).
12. **Write the result in section 10.**

## 5. The public address and the webhooks

`LAFTLY_PUBLIC_BASE_URL` must be the exact address Twilio calls, with `https://` and nothing after the host name. Twilio signs the full address, so if the two differ every text and call is refused.

- **Live:** `https://hooks.laftly.com`. Not `https://laftly.com`: [dns-records.md](dns-records.md) sends every vendor webhook to the `hooks` name. Both names point at `web`.
- **Test:** the address the host gave the test `web` service, for example `https://<name>.<host's domain>`.

Links in texts and emails don't use this setting. They always start with `https://laftly.com`, even from a test site.

| Vendor | Where to set it | Address |
|---|---|---|
| Twilio, incoming texts | Each number people text | `<public base>/webhooks/twilio/sms` |
| Twilio, incoming calls | Each masked number | `<public base>/webhooks/twilio/voice` |
| Stripe | One webhook endpoint | `<public base>/webhooks/stripe` |
| Email provider | Not built yet | None |

The app gives Twilio its status addresses by itself. The retry settings and the list of Stripe events are in the [account checklist](account-checklist.md).

## 6. Upgrade and roll back

**Upgrade.** Pick a commit whose pull request passed every check. Read its new files in `migrations/`. Compare the tasks both versions enqueue and handle, including changes to the fields each task carries. The registry test checks one version at a time. A worker can claim a task it does not recognize and exhaust its five default attempts in about 7 minutes and 30 seconds (`app/core/src/tasks.rs`).

Record the commit, migration versions and deployment times so the operator can identify the schema of an earlier export. Run `migrate`, then deploy `worker`. If task formats change, this worker must accept old and new tasks and still produce tasks the old workers understand. Wait for every old worker to stop before enabling new task formats in either program. Split the release if needed. Then deploy `web` and check `/healthz`. Keep support for older tasks until even delayed and retried work has finished. The old version keeps running while `migrate` works, so each migration must leave the old version working. That is a rule for the people who write them. No test runs an old version against a newer database.

**Roll back.** There are no "down" migrations: nothing in the repository undoes a database change. That means:

- Before rolling back, check that the previous worker understands the queued tasks and anything still being produced. If it cannot, keep a compatible worker and fix forward. Otherwise roll back `web` and then `worker` to the previous image. The database stays as it is now.
- Don't run the old version's `migrate`. It stops with an error, because the database holds changes it doesn't know.
- Never edit or delete a migration that has run. `migrate` then refuses to work. Fix a bad one with a new one.
- Never roll back to a version from before a key change. The host may bring the old keys back with it (OPS-054).
- If a migration damaged data, the only way back is a restore (runbook section 8). That loses what came after the backup, apart from the texts and charges the replay finds.

## 7. Watching it

**Set up an outside monitor first.** Laftly's own health check runs inside `worker` and sends its alert by email. If `worker`, the database or the email provider is down, that alert may never arrive. Only something outside can tell you. The plan names UptimeRobot (OPS-007): have it open `<your site>/healthz` every 5 minutes and alert your phone on anything but 200. Not done yet.

| What happens | How you hear | When |
|---|---|---|
| The site or the database is fully down | The outside monitor only | Its next check |
| The worker is down | The outside monitor only | Once due work has waited 10 minutes |
| A critical safety alert | Email, and one automated call to the owner's phone | At once |
| The inside health check keeps failing | Email | After about 15 minutes |
| Twilio suspends a number, or the email limit is near | Email | At once |
| Unusual reading of contact details | Email | At once |
| Someone under 18 with a job already open | Email | At once |
| The owner's password was reset on the server, or a sign-in method was added with a recovery code | Email | At once |
| The money records don't match | Email | On the second night in a row |
| Urgent call-backs, a safety word in a complaint, a license list that keeps failing, a database disk over 85% full | One email | 9 a.m. and 3 p.m. |
| **A nightly backup or the monthly test restore failed** | **Owner home and weekly digest only** | **Up to a week later** |
| Everything else | Owner home and weekly digest | Weekly |

Email goes to one address, `LAFTLY_ALERT_EMAIL`. So look at "last backup" on `/owner/health` each day until backup failures are sent at once. That change is a decision for the owner (OPS-013).

The host keeps the logs. They hold no phone numbers, names or addresses.

## 8. Backups

| | |
|---|---|
| What | A full copy of the database, locked with `age` to a key the host never has |
| When | Every night at 3 a.m. Arizona time |
| Where | `exports/<date>/<number>.age` in the storage of section 2. **Real off-site storage is not built, so today there is no off-site backup** |
| Kept | 30 days is the plan. Nothing in the app deletes old ones, so set that rule on the bucket |
| Checked | Once a month the worker restores a fresh copy into the throwaway database and checks it. **It doesn't open the locked file** |

**Not in the backup:**

- **Photos.** They are separate locked files in the storage, and nothing makes a second copy. A restored database still points at them. If the storage is lost, they are gone.
- **The keys.** Without `VAULT_KEY` and the private backup key on paper, a backup is useless.
- **The database roles and the host's settings.** `scripts/bootstrap_roles.sql` makes the roles again. Keep your own list of the settings.
- **Records at Twilio, Stripe and the email provider.**

**Limits.** One backup must finish within 100 seconds and is held in memory while it runs. That is plenty at the start. Watch the time as the data grows.

**Every three months,** fetch one real backup, open it with the private key and list it with `pg_restore --list`. Nothing automatic proves that the locked file opens.

## 9. Restore

Follow [runbook section 8](runbook.md) for an export and an empty PostgreSQL 16 database. The replay command cannot use a populated point-in-time restore. The runbook lists the settings, database checks and outgoing email review before either program restarts. Steps 4 through the replay command in step 7 were run on one computer on December 26, 2026, with an empty business, fake vendors and a copy made by hand. The manual SQL checks were added later. Moving a live service to a restored database has never been tried.

## 10. Proof log

Add the date, who did it, the commit and how long it took.

| Step | Test host | Live host |
|---|---|---|
| Production image built | not done yet | not done yet |
| Database roles created and `migrate` run | not done yet | not done yet |
| `web` and `worker` started, `/healthz` answers 200 | not done yet | not done yet |
| Owner login created and used | not done yet | not done yet |
| `LAFTLY_CLIENT_IP_HEADER` checked with the host | not done yet | not done yet |
| Real text, call and card webhook received | not done yet | not done yet |
| Real license list loaded | not done yet | not done yet |
| Host's point-in-time recovery seen (runbook section 1) | not done yet | not done yet |
| Upgrade from one version to the next | not done yet | not done yet |
| Roll back `web` and `worker` | not done yet | not done yet |
| Outside monitor tested by stopping `web` | not done yet | not done yet |
| Nightly backup stored off the host | not done yet | not done yet |
| Real backup file opened with the private key | not done yet | not done yet |
| Full restore, switched over, with time taken and data lost | not done yet | not done yet |
