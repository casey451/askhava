-- messaging: hold doubtful deliveries through a restart (OPS-017).
-- No change to status, retry times or the carrier's own delivery record.
ALTER TABLE messaging.outbox ADD COLUMN recovery_hold boolean NOT NULL DEFAULT false;
