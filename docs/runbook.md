# Laftly runbook

> **Not live.** Laftly has never run on a server and has only met fake
> vendors. No step here has been used in a real outage. The restore has
> passed an automatic test, never a rehearsal on a real host.

What the owner does when something goes wrong: outages, safe mode, refunds,
disputes, complaints, STOP issues, the restore, key rotation, and the
incident and breach steps (`BUILD_BRIEF.md:526`). Every step is the owner's,
on their own computer or in the host and vendor dashboards. Claude, the AI
that wrote the code, takes no part: Claude never holds a hosting key, so
Claude never deploys, restores or rotates anything live. The live service
deploys only when the owner presses Deploy at Gate C (OPS-022).

- **Gate C** is the go-live step: every check passed and the owner said yes.
- **Pushes** means the alert email that reaches the owner's phone.
- **The developer** is whoever looks after the code. Nobody is named yet: a
  new owner needs to find one before going live.
- **Commands:** in the production image the program is `laftly-server`.
  Where a step says `server rotate-keys`, type `laftly-server rotate-keys`.
- Deploying, upgrading, rolling back and every setting: `docs/deploy.md`.

Lines stay within 80 characters (`tests/docs/test_runbook.py`).

## 1. Host choice (OPS-012)

The app host is Railway Pro if its Postgres Backups tab shows point-in-time
recovery, otherwise Render (D-024). Check the tab before Gate C and note what
it showed in the proof log of `docs/deploy.md`. Not done yet. Either way a
restore lands in a new database service, and the nightly encrypted export to
separate storage stays, since host backups fail with the host account
(OPS-013). That separate storage is not built yet (section 8).

## 2. Outages

If the whole site is down, only an outside monitor can tell you. Laftly's
own health check runs inside the worker and sends its alert by email, so it
is silent when the worker, the database or the email provider is down. Set
the monitor up before going live (`docs/deploy.md` section 7). Not done yet.

1. The 5-minute health check pushes to the owner after it has failed for 15
   minutes (OPS-029). Open the host dashboard and read the `web` and
   `worker` deploy logs. `/healthz` answers 200 when the database and the
   worker are well and 503 when they are not (OPS-007).
2. A crash at start that names a setting: fix the setting in the host's
   variables and redeploy. A start refused for index keys: section 9.
3. Database down or corrupt: turn on the charging pause first, then follow
   section 8 (restore).
4. A vendor down (Twilio, Stripe, the email provider): nothing to press. The
   worker retries; Stripe charges are never retried by the server (FEE-016).
   Note the outage window for the weekly digest.
5. A bad release: roll back `web` and `worker` only, never the database
   (`docs/deploy.md` section 6). Never roll back to a deployment from
   before a key rotation (section 9).

## 3. Safe mode (OPS-001, OPS-023, OPS-024)

Safe mode starts when a High alert that pushed to the owner's phone is
still unacknowledged 24 hours after its push. It pauses charges and
releases and nothing else: texts keep going, and safety texts, STOP, HELP
and START replies and pick codes are never paused.

- While safe mode is on, a "Confirm and pay" press is refused with a "try
  again later" message and charges nothing, and charges are refused until
  it ends. No charge waits to go ahead (FEE-016).
- A release waits while safe mode is on. When safe mode ends, each paused
  release goes ahead only after the FEE-017 check that the job is still
  waiting for it and the pick is still current (T408, T706, T707).
- To end it: acknowledge each High alert that started it on the owner
  home page, or let it acknowledge itself (OPS-023).

## 4. Refunds (FEE-026, FEE-029, OPS-019)

- Each automatic refund happens exactly once; a failed refund is retried
  hourly with an alert. A refund on a disputed charge is blocked and flagged.
- The nightly reconcile matches each unknown Stripe charge to a job or
  refunds it, always when the job is closed.
- A refund the owner decides: the owner portal's refund page for that pick.
  Read the evidence first; refunds are full, once, never on a disputed
  charge.

## 5. Disputes (FEE-027, FEE-050, OPS-005)

1. A bank dispute alerts the owner with evidence from the audit log; the
   ledger records the amount plus the Stripe dispute fee once.
2. The evidence pack goes to Stripe on its own 2 days before the due date
   only when FEE-050's condition holds; otherwise the owner decides to
   counter or accept in the owner portal before the due date.
3. Evidence carries IDs and timestamps only, no homeowner fields (PRIV-027).

## 6. Complaints (BIZ-011, BIZ-012, BIZ-029, OPS-005, OPS-036)

How a complaint reaches the owner (nothing sent by email arrives yet, see
section 11):

- A homeowner complains by a PROBLEM text, a help-page message, an email to
  the help address or a reply to any Laftly email. Each becomes a help
  request or a complaint record (OPS-036, BIZ-029).
- A business complains through "Get help" or "Ask about a charge" in its
  portal, or by email reply; each opens a help request.
- Every complaint shows in the business portal with a reply box open for 5
  days, then is listed for the owner in the weekly digest with the reply.
- A complaint or PROBLEM reply with a safety word goes in the next 9 a.m. or
  3 p.m. push and needs the owner's decision (OPS-005, OPS-032).

What the owner does with it:

1. Read the complaint and the business's reply in the owner portal.
2. The homeowner already got an apology, the note that the business is
   independent, the business's own phone, the job details and the ROC
   complaint link (BIZ-011). Laftly is not a contractor and does not
   perform, bid on or supervise work, so the owner does not settle the
   work or the price.
3. A decision is needed only when the business has 2 or more complaints in
   90 days or a safety word was used. A business is paused only after 3
   complaints in 90 days (BIZ-012).
4. A safety word: call the homeowner through the owner call bridge and
   record the outcome in the owner portal.

## 7. STOP issues (CON-008 to CON-014, CON-035)

- A text that is only an opt-out word, English or Spanish (including
  "cancel"), opts the number out of all texts. "Cancel" alone never closes a
  job. A natural-language revocation is honored the same way (CON-010).
- After an opt-out nothing is sent to that number until it texts START,
  except the one confirmation (CON-009, CON-013). Error 21610 is never
  retried (CON-014).
- Someone says they opted out but still got a text: find the number's
  entry in the owner audit log; if it is missing, record it with the
  owner-recorded opt-out (`/owner/opt-out`), then turn on the texting pause
  if more than one number is affected and raise it with the developer.
- An opt-out by email, the help-page form or a phone call: every way feeds
  one suppression list, at once and never later than 10 business days
  (CON-035). A call is recorded with `/owner/opt-out`.
- Opt-outs sent by email do not reach the app yet (section 11). Until they
  do, look in the email provider's list of received mail every business day
  and record each one with `/owner/opt-out`.

## 8. Restore (OPS-013 to OPS-015, OPS-051, PRIV-029)

**Not built yet: real file storage (T134).** Today an export goes to a
folder on the worker's own disk, so there is no off-site backup to restore
from, and the live worker refuses to start. The steps below are for when
that is built. On December 26, 2026, the operator ran steps 4 through the
replay command in step 7 on one computer with fake vendors and no customers.
The manual SQL checks below were added later.

**A missing restore setting at worker startup.** In test and live, check
that `LAFTLY_RESTORE_ADMIN_URL` is set on the worker. It points to the
temporary database service for the monthly restore test. A blank value
counts as missing. Startup names the missing setting. In development
and CI, the worker starts and reports the failure when the test runs.
The manual replay below uses `LAFTLY_MIGRATION_DATABASE_URL` instead.

The restore is the operator's, off the app host (D-4932). The host can write
an export but never read it back (PRIV-029) and never holds the private
export key (PRIV-024).

**Before you start, have these on the owner's computer.** Use one with disk
encryption on, since step 4 makes a plain copy of the whole database.

- The release history and the repository for the export and target
  releases. Check which migrations had finished when the dump began.
  Use a replay program compatible with that schema. Replay queries the
  restored tables immediately, without applying later migrations. If
  compatibility is uncertain, have the developer check it before replay.
- The `laftly-server` program: build the image (`docker build -t laftly .`)
  or build it from source (README).
- `age`, and PostgreSQL 16's client tools (`psql`, `pg_restore`). The
  replay refuses any other major version. The image has its own copy.
- The paper copies of the keys, typed into a settings file only you can
  read. Delete the file when you finish.

**Settings the replay needs (step 5).** It checks all of them before it
touches the database, and names the first one missing. Names marked * start
with `LAFTLY_`, left off here.

| Setting | Value |
| --- | --- |
| `APP_ENV` * | `live` (or `test` for a drill) |
| `DATABASE_URL` * | the new database, app role |
| `MIGRATION_DATABASE_URL` * | the new database, migration role |
| `VAULT_KEY`, `VAULT_INDEX_KEY` | the versions the export was made with |
| `ALLOW_LIST_TEST`, `ALLOW_LIST_LIVE` * | as on the host |
| `TWILIO_ACCOUNT_SID`, `TWILIO_AUTH_TOKEN` * | as on the host |
| `TWILIO_VERIFY_SERVICE_SID` * | as on the host |
| `MASKED_NUMBERS`, `HOMEOWNER_NUMBER` * | as on the host |
| `STRIPE_ACCOUNT_ID`, `STRIPE_SECRET_KEY` * | as on the host |
| `STRIPE_WEBHOOK_SECRET` * | as on the host |
| `RESEND_DOMAIN`, `STORAGE_BUCKET` * | as on the host (live only) |

The host never shows a sealed value again, so these come from paper. What
each one is: `docs/deploy.md` section 3.

**Photos are not in the export.** They are separate locked files in the
storage. A restore brings back the records that point to them, not the
photos. Leave the storage as it is. If it is lost, the photos are gone, and
nothing makes a second copy of them yet.

1. Turn on the charging and texting pauses if the owner portal still
   answers, then stop web and worker in the host dashboard and keep web
   stopped during the restore. Note the stop time. While web is stopped no
   opt-out, pick or press lands in the old database after the backup.
2. Create an empty PostgreSQL 16 database on a new service. Do not run
   migrations first. The replay command always loads an export. It cannot
   replay against a populated point-in-time restore. If you only have a
   host snapshot, stop here and ask the developer to plan recovery.
3. On the owner's computer, fetch the export object with the storage read key
   the host never holds (PRIV-029). Kept 30 days (OPS-013).
4. Decrypt it with `age -d` and the escrowed private export key (PRIV-024):
   `age -d -i <escrowed key file> -o <plain dump file> <export object>`.
5. Run `scripts/bootstrap_roles.sql` against the new database with all
   three role passwords (`docs/deploy.md` section 4, step 2), then make
   sure the operator shell's `VAULT_KEY` and `VAULT_INDEX_KEY` match the
   export (step 6). Set `LAFTLY_MIGRATION_DATABASE_URL` and
   `LAFTLY_DATABASE_URL` to the fresh database's addresses, and the rest of
   the settings above.
6. Restoring an export older than a rotation: put v1 back on the host
   lists, on both `VAULT_KEY` and `VAULT_INDEX_KEY`, before starting the
   worker or web, and in the operator shell for the replay. The rows in that
   export are under v1, and without it the start check refuses (section 9).
7. Run
   `laftly-server replay <plain dump file> <export object> <backup time>`.
   The object is the name it had in storage, like
   `exports/2027-02-01/120.age`. The time is when the backup was made, like
   `2027-02-01T10:00:00Z`. With the image, the same command is:

   ```
   docker run --rm --env-file <settings file> -v <folder>:/restore:ro \
     laftly replay /restore/<plain dump file> <export object> <backup time>
   ```

   The image runs as its own user, so that user must be able to read the
   dump file. The command runs
   `pg_restore --single-transaction` into the fresh database and then
   checks Stripe charges first, then Twilio's sent texts. It sends nothing.
   The timeline in OPS-015 to OPS-018 is incomplete. Website actions, calls,
   emails and intervening deadlines are missing. The command ends with one
   line, "Drill recorded", and its counts.

   Check ownership and append-only tables (OPS-051) in `psql` on the
   restored database. These checks follow `check_restored` in
   `app/recovery/src/restore.rs`. Replay skips them. Both counts must be
   zero. On any error or nonzero result, keep both programs stopped and
   ask the developer to investigate.

   ```sql
   SELECT count(*) AS wrong_owner FROM (
     SELECT c.relowner AS owner, n.nspname FROM pg_class c
       JOIN pg_namespace n ON n.oid = c.relnamespace
     UNION ALL SELECT p.proowner, n.nspname FROM pg_proc p
       JOIN pg_namespace n ON n.oid = p.pronamespace
     UNION ALL SELECT t.typowner, n.nspname FROM pg_type t
       JOIN pg_namespace n ON n.oid = t.typnamespace
     UNION ALL SELECT nspowner, nspname FROM pg_namespace
       WHERE nspname <> 'public'
   ) o
   WHERE o.nspname !~ '^(pg_|information_schema$)'
     AND o.owner <> 'laftly_migrator'::regrole;

   SELECT count(*) AS missing_or_mutable FROM (VALUES
     ('ops.audit_log'), ('intake.consent_record'),
     ('messaging.optout_event'), ('quotes.job_card'),
     ('recovery.backup_check')
   ) t(name)
   WHERE to_regclass(t.name) IS NULL
      OR has_table_privilege('laftly_app', to_regclass(t.name), 'UPDATE')
      OR has_table_privilege('laftly_app', to_regclass(t.name), 'DELETE');
   ```
8. Delete the plain dump file, the key file and the settings file from the
   computer.
9. **Check outgoing email before starting either program.** Charging and
   texting pauses leave email running. An email queued at backup time may
   have gone out before the outage. For example, a restored row can still
   be eligible after 25 hours. The sender assumes the provider remembers
   duplicate keys for 24 hours and allows up to 72 hours for queued mail
   with no recorded uncertain attempt (`app/messaging/src/email_due.rs`).

   In `psql` on the restored database, list outstanding rows without bodies
   or addresses.

   ```sql
   SELECT id, template_id, status, queued_at, not_before, claimed_at
   FROM messaging.email_outbox
   WHERE status IN ('queued', 'sending')
   ORDER BY queued_at, id;
   ```

   Compare these rows with the provider's sending records through the
   stop time. Include any attempt still in progress at backup time. Only
   proceed if every outstanding email is confirmed unsent. A missing or
   incomplete log cannot establish that. If any row was sent or is unclear,
   keep both programs stopped and have an engineer reconcile it with the
   owner. There is no automatic email review, hold or release command.
   This check covers existing rows only. Review outstanding tasks that
   could recreate mail sent since the backup too.

   Switch web and worker to the restored database (OPS-014). Set
   `LAFTLY_DATABASE_URL` on web, worker and migrate, and point
   `LAFTLY_MIGRATION_DATABASE_URL` on migrate and
   `LAFTLY_BACKUP_DATABASE_URL` on worker at that same database with
   their own roles. Check pending migrations and queued tasks against
   the target release (deploy guide section 6). Run that release's
   `laftly-server migrate` before starting either program. Stop on error.

   Keep public access and vendor webhooks blocked at the host until
   step 12. Allow operator access only. If the host cannot do this,
   arrange isolation with the developer before starting web. The two
   pauses alone leave intake open. Start web only.
   Check that `/healthz` reports `database` as `up` and the worker
   state is known. A backlog over 10 minutes old can give a 503 with
   `worker` marked `down`. Check the owner portal and turn on both charging
   and texting pauses again. The backup restored their earlier values.
   Confirm both pauses. Keep the worker stopped through the opt-out
   check.
10. Opt-out check before ending the pause: `server replay` rebuilds only from
    Twilio's sent log and Stripe's charges
    (`app/server/src/registry_recovery.rs:91`), never opt-outs (OPS-015,
    `docs/spec/ops-recovery.md:19`; CON-035). Read Twilio's inbound log from
    the backup time to now for opt-out words (CON-008 to CON-011), and the
    email and web opt-outs received in the same window (the email provider's
    inbound log, the help-page messages), and check each number against the
    suppression list. Record any missing one with `/owner/opt-out` before
    texting resumes. If records are incomplete, stop for review.
    Then start the worker. Wait for the queue to catch up and
    `/healthz` to return 200 before continuing.
11. If step 6 put v1 back: redo the rotation (section 9, steps 2 to 5),
    then drop v1.
12. Review the run's entries in `recovery.replay_item` with the owner (OPS-019).
    Match the run ID to the recovery alert. Compare each text marked
    `text_ambiguous` or `text_refused` with the carrier's sent log. The
    subject is the outbox row ID. Recovery cannot match business recipients,
    so those texts also need review. A hold survives a restart and the end of
    the pause. There is no owner screen or command to release it yet. Leave
    uncertain deliveries on hold and do not send replacements.
    Before reopening intake, check for gaps or redactions in the log that
    could hide request numbers. A number mentioned in the message can also
    move the next number higher than necessary. Account for gaps, review
    the list and recheck opt-outs through cutover. Only then end the pauses
    and reopen public access and webhooks. Verify that the next
    nightly export succeeds against the restored database.
    Record the drill or restore in the proof log of `docs/deploy.md`:
    snapshot time, restore time, data-loss window and the no-double-send
    and no-double-charge result.

The 30 days a retired key is kept restart after a restore (section 9).

## 9. Keys (PRIV-024, OPS-054)

### Key inventory

Every secret, with its owner, storage, offline escrow and rotation
trigger. Escrow is sealed on paper, kept apart from the password manager.
Live values are sealed host variables, never shown again by the host, so the
paper copy is the only recovery copy of `VAULT_KEY`.

| Secret | Owner | Storage | Escrow | Rotation trigger |
| --- | --- | --- | --- | --- |
| `VAULT_KEY` | the owner | sealed host var | paper | exposure; yearly |
| `VAULT_INDEX_KEY` | the owner | sealed host var | paper | with `VAULT_KEY` |
| `ID_SECRET` | the owner | sealed host var | paper | exposure |
| the photo-link key | the owner | `VAULT_KEY` | paper | with `VAULT_KEY` |
| the export key | the owner | off the host | paper | exposure; yearly |
| vendor keys | the owner | sealed host var | paper | exposure; staff change |

- `ID_SECRET` is the host variable `LAFTLY_ID_SECRET`.
- The photo-link key has no variable of its own: photos are sealed under
  the `VAULT_KEY` versions and a link is a random token kept only as a hash,
  so it moves with `VAULT_KEY` (the photos batch of `rotate-keys`).
- The export key: the host holds only the public recipient
  (`LAFTLY_EXPORT_RECIPIENT`); the private half never sits on the host.
- `ID_SECRET` has no change-over steps: the app reads one version only.
  There is no safe way to replace it on a populated database yet. Private
  links already sent may stop working. Ask the developer first.
- Vendor keys: Twilio, Stripe, the email provider, the storage write key
  (no setting takes it yet, T134).
- Vault encryption is AES-256-GCM with a random 96-bit nonce from the OS and
  the key version in the associated data. Blind-index keys are derived per
  purpose (`homeowner-phone|v1`, `sender-dir|v1`, `email|v1`).

### Every secret and which service holds it

Names marked * start with `LAFTLY_`, left off here. A secret on a service
that does not need it is a mistake: take it off. When the business is sold,
the new owner makes these new and writes a new paper copy. `ID_SECRET` is the
one that needs care in a database already in use (above).

| Secret | Held by | New one at a sale |
| --- | --- | --- |
| `VAULT_KEY`, `VAULT_INDEX_KEY` | web, worker | rotation steps below |
| `ID_SECRET` * | web, worker | only with an empty database |
| `DATABASE_URL` * | web, worker, migrate | new role password |
| `MIGRATION_DATABASE_URL` * | migrate | new role password |
| `BACKUP_DATABASE_URL` * | worker | new role password |
| `RESTORE_ADMIN_URL` * | worker | new throwaway service |
| `OWNER_BOOTSTRAP_TOKEN` * | migrate, first run only | not kept |
| `TWILIO_AUTH_TOKEN` * | web, worker | make new at Twilio |
| `STRIPE_SECRET_KEY` * | web, worker | make new at Stripe |
| `STRIPE_WEBHOOK_SECRET` * | web, worker | make new at Stripe |
| `RESEND_API_KEY` * | web, worker | make new at Resend |
| `AI_API_KEY` * | web | make new at Anthropic |
| `SENTRY_DSN` * | web, worker | new project at Sentry |
| private export key | paper, off the host | `age-keygen`, new pair |
| host's database admin login | the host | new at the host |
| storage write and read keys | not built yet (T134) | make new |

- The one-off commands `bootstrap-owner`, `reset-owner-password`,
  `new-recovery-codes` and `rotate-keys` also need the migration address,
  and all but `new-recovery-codes` need both vault keys. Run them where
  `migrate` runs or on the owner's computer, never on `web` or `worker`.
  Once photos exist, `rotate-keys` also needs `LAFTLY_STORAGE_BASE_URL` and
  `LAFTLY_ID_SECRET`, and has to reach the photo storage.
  Take the vault keys off `migrate` again afterwards.
- A role password: run `scripts/bootstrap_roles.sql` again with the new
  ones, then change the database addresses and redeploy.
- `LAFTLY_ALERT_EMAIL`, `LAFTLY_OWNER_INBOX_EMAIL` and `LAFTLY_OWNER_PHONE`
  (worker) are private contact details. A new owner puts in their own.
- Keep the old export key and vault keys until the old backups are gone
  (below).

### Key format and the start check

`VAULT_KEY` and `VAULT_INDEX_KEY` are each a comma list of
`<version>:<base64 of 32 bytes>`, the highest version active
(`app/privacy/src/vault.rs:64` to `:66`), for example `2:<v2>,1:<v1>` during
a rotation.

The server and the worker run `check_index_keys` at start
(`app/server/src/main.rs:142`, `app/server/src/bin/worker.rs:48`,
`app/server/src/startup_parts.rs:206`) and refuse to start when contacts
hold phone digests only under a version no longer configured
(`app/privacy/src/vault/index.rs:167`) or opt-outs are held under an
unconfigured version (`app/messaging/src/suppression_versions.rs:39`). Put the
missing version back on the list; never delete rows to get past it.

### Rotation (`app/messaging/src/suppression_rekey.rs:6` to `:8`)

In the production image, type `laftly-server` where a step says `server`.

1. Write the new v2 keys on paper first, then add v2 to both lists,
   `VAULT_KEY` and `VAULT_INDEX_KEY`, and redeploy.
2. Run `server rotate-keys` until every batch is 0, with v1 still on both
   lists. It prints one line per batch: opt-out events, contacts and stated
   names, photos, staff phones and mailboxes, opt-outs, each with rows moved
   and rows skipped, then the owner's authenticator secret. That last one
   also needs `LAFTLY_MIGRATION_DATABASE_URL` set (D-7663).
3. Run `server retire-index-version 1`. It changes nothing and says why when
   the number is no older version it knows, or when step 2 has contacts,
   names, staff phones, mailboxes or opt-out events left to move (an opt-out
   event of a phone no contact holds needs nothing, D-7672). It also refuses
   while a linked business text line, or a `LINK` reply still awaited, is
   known only by the older key: nothing moves those yet, so keep every
   version on `VAULT_INDEX_KEY` and ask the developer (D-7664).
4. If it refuses because v1 opt-outs have no v2 listing (a listing whose
   phone no contact holds, `app/messaging/src/suppression_rekey.rs:220` to
   `:222`): stop. Keep v1 on both lists, so the opt-outs stay honoured under
   it and the start check passes; note the count and ask the developer.
   Never delete those rows by hand.
5. Run `server rotate-keys` once more; it removes the stale v1 phone digests
   (`app/privacy/src/vault/rotation.rs:27` to `:28`).
6. Drop v1 from both lists only after a `rotate-keys` run in which all six
   lines printed 0 moved and 0 skipped and none was refused, and only if
   step 3 was not refused either. Redeploy.

### Keeping retired keys (OPS-013)

Keep a retired key's paper copy, and the old export key, until 30 days after
the last export made under it (OPS-013, `docs/spec/ops-recovery.md:17`): a
kept export still holds rows under that key, and a restore of it needs the
key (section 8, step 6). The 30 days restart after a restore. Without the
key the restore fails, and a replay over a broken restore would resend
texts (OPS-015).

### Fix forward (OPS-054)

After a key rotation the fix goes forward: never roll the service back to a
deployment from before the rotation, since the host's rollback restores
that deployment's variables, and with them the old key list.

## 10. Breach and incident steps (OPS-020, OPS-021)

1. Pause texting and charging first (owner portal pause switches, OPS-003),
   and preserve the logs: export the host log lines now (the host keeps them
   30 days), and keep the audit stream and vendor logs.
2. Secret exposed: rotate it in the vendor, re-enter the sealed variable and
   redeploy. After a key rotation, fix forward and never roll back to a
   deployment from before it (OPS-054). A vault key: section 9.
3. Find what was exposed and whose data, from the audit log.
4. Arizona's 45-day notice (A.R.S. 18-552): notify each affected person
   within 45 days by letter, email or a live phone call, never by text
   alone.
5. Substitute notice where the law allows it: a letter to the Attorney
   General and a notice kept on laftly.com for at least 45 days.
6. Law-enforcement pause: if law enforcement says notice would hamper an
   investigation, wait while it says so, then notify.
7. Tell the Attorney General through the Attorney General's online notice
   form when the law requires it.
8. Each processor (Twilio, Stripe, the email provider, the host, storage)
   tells Laftly of a breach as soon as practicable; when one does, start at
   step 1.

## 11. Inbound mail retention (OPS-045, PRIV-026)

**Not built yet (T133, T659, T740, T742).** The app has no address for the
email provider to send mail to. A reply, a help request, a bounce or an
opt-out sent by email reaches nobody unless the owner reads it in the
provider's own dashboard. The design is this.

All inbound mail is received by the email provider and reaches the app only
through its signed webhook (D-4914). The inbound handler deletes each
received message from the provider after storing it, so no provider
retention period is needed. If that changes, record the provider's written
retention period here; it must be 7 days or less.

## 12. Owner unavailable (OPS-002, R-11)

**Not solved yet. Nobody covers for the owner.** The app allows one owner
login, alerts go to one address, and no second person holds a key. Before
going live, the owner decides who may act and what they may do, or accepts
the gap in writing (`docs/compliance/owner-actions.md`, item 2).

What happens if the owner is ill or out of reach:

- Texts, matching, quotes, picks, reminders and nightly jobs go on.
- After 24 hours with a pushed High alert unanswered, safe mode pauses
  charges and releases (section 3). New introductions then stop.
- Help requests, sign-ups that need a decision, refunds the owner decides
  and safety call-backs wait. A critical safety alert rings a phone nobody
  answers. Nothing passes it to someone else.
- A crash the host cannot fix by restarting stays down.

The quickest way to stop everything is to stop `web` and `worker` in the
host dashboard, which needs access to the host account. The stored data
stays, but nobody gets a reply while they are stopped, and a text or call
that comes in then may never reach the app.
