-- businesses (T1024): find an address's backup codes in a business (D-7670; SEC-048, BIZ-040, D-7645).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- `wrong_tries` (app/businesses/src/backup_address.rs) adds up the tries on every request a business
-- sent to one mailbox lately, replaced and removed ones too. backup_address_business leaves removed
-- rows out, so it cannot serve that and the whole table was read under the mailbox's lock. An index
-- only: no row, column or grant changes.
SET LOCAL lock_timeout = '2s';
CREATE INDEX backup_address_mailbox_idx
  ON businesses.backup_address (business_id, mailbox_id, sent_at);
