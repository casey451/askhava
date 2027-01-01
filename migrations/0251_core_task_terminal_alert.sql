-- core (T297): OPS-004, JOB-006, L-2241 and L-2415. A dead task with no
-- specific alert mark is its own durable retry record, including a final
-- expired lease. Recording the mark and alert together prevents replay.
-- The app already has UPDATE on core.task. No task payload is copied.
ALTER TABLE core.task ADD COLUMN terminal_alerted boolean NOT NULL DEFAULT false;

-- Earlier handlers stored no mark. Preserve historical acknowledgments unless
-- the body-delete handler explicitly recorded a failed alert write. Historical
-- safety-key failures cannot distinguish a delivered alert from a failed one.
UPDATE core.task SET terminal_alerted = true
WHERE dead_at IS NOT NULL AND kind IN ('messaging.body_delete', 'calls.safety_key_retry')
  AND last_error IS DISTINCT FROM 'message body delete failed and its alert was not stored';

CREATE INDEX task_pending_alert_idx ON core.task (kind, dead_at, id)
  WHERE dead_at IS NOT NULL AND NOT terminal_alerted;
