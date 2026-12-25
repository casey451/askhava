-- businesses (T1024): keep the ROC number typed before any ROC list exists (BIZ-001, LIC-007; Hermes L-3452).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- typed_roc_number is the number the sign-up form posted while no ROC list had been imported, stored
-- with the sign-up and in the form licensing compares numbers in (no spaces, upper case). It is not a
-- checked license and opens nothing. The browser holding the sign-up's cookie binds it at its next
-- step once a list exists: licensing.license_check then holds the number and this column is null again.
SET LOCAL lock_timeout = '2s';
ALTER TABLE businesses.signup
  ADD COLUMN typed_roc_number text
  CHECK (btrim(typed_roc_number) <> '' AND length(typed_roc_number) <= 64);
-- The second statement is an index only, for `wrong_tries` (app/businesses/src/backup_address.rs;
-- SEC-048, BIZ-040, D-7645): it adds up the tries on every request a business sent to one mailbox
-- lately, removed ones too. backup_address_business leaves removed rows out, so the whole table was
-- read under the mailbox's lock (D-7670). Built without CONCURRENTLY: the table is small before launch.
CREATE INDEX backup_address_mailbox_idx
  ON businesses.backup_address (business_id, mailbox_id, sent_at);
