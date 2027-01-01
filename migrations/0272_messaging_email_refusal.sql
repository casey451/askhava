-- messaging (T1024): why an email row was dropped, when the provider refused it (D-4327, D-7494; Hermes L-2117).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- The refusal is stored before its alert, so a failed alert never puts the email back in the queue
-- (D-7494), but nothing could then find the refused row again: a row is `dropped` for a missing
-- address, an expiry, a marked body or a give-up too. `refusal` is `alert_due` from the statement
-- that drops a refused row until the transaction that raises its High alert makes it `alerted`; NULL
-- on every other row. The email drain raises what is still due. Rows dropped before this migration
-- keep NULL: which of them were refused was never stored. No new grant: the app role already
-- updates the table, and like 0245's column this one falls under that grant. No contact data.
SET LOCAL lock_timeout = '2s';
ALTER TABLE messaging.email_outbox ADD COLUMN refusal text
  CONSTRAINT email_outbox_refusal_check
    CHECK (refusal IS NULL OR (status = 'dropped' AND refusal IN ('alert_due', 'alerted')));

CREATE INDEX email_outbox_refusal_due_idx ON messaging.email_outbox (queued_at, id)
 WHERE refusal = 'alert_due';
