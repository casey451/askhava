-- privacy (T1024): find the addresses still under an old vault key (D-7670; L-3311, PRIV-024).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- Each batch of `rotate_emails` (app/privacy/src/vault/rotation.rs) looks for rows below the active
-- key version. 0232 added key_version to both address tables with no index, so every batch walked
-- again over the rows already moved. privacy.contact, business_mailbox and staff_phone have such an
-- index (0036, 0188); here the ID follows the version, the batch's own order, so a batch reads its
-- own rows only and sorts nothing. Indexes only: no row, column or grant changes.
-- Built without CONCURRENTLY, as in 0275: the tables are small before launch.
SET LOCAL lock_timeout = '2s';
CREATE INDEX conversation_email_key_version_idx ON privacy.conversation_email (key_version, id);
CREATE INDEX update_email_key_version_idx ON privacy.update_email (key_version, id);
