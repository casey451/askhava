-- core (T297): task queue monitoring, L-1499 (T366, OPS-004, JOB-006).
-- Retain only outstanding kind/day counts, even if a timer is revived before
-- the next alert check. The app consumes a group in the alert transaction.
CREATE TABLE core.pending_dead_day (
  utc_day bigint NOT NULL,
  kind text NOT NULL,
  deaths bigint NOT NULL,
  PRIMARY KEY (utc_day, kind)
);
GRANT UPDATE (deaths), DELETE ON core.pending_dead_day TO askhava_app;

-- Keep the NO_HANDLER sentinel in sync with app/core/src/tasks.rs. Missing
-- handlers have a separate open-alert policy, independent of the day.
CREATE FUNCTION core.queue_dead_day() RETURNS trigger
  LANGUAGE plpgsql SET search_path = core, pg_temp AS $$
BEGIN
  IF TG_OP = 'UPDATE' AND OLD.dead_at IS NOT DISTINCT FROM NEW.dead_at THEN
    RETURN NEW;
  END IF;
  INSERT INTO core.pending_dead_day (utc_day, kind, deaths)
  VALUES (floor(extract(epoch FROM NEW.dead_at) / 86400)::bigint, NEW.kind, 1)
  ON CONFLICT (utc_day, kind) DO UPDATE SET deaths = pending_dead_day.deaths + 1;
  RETURN NEW;
END
$$;

CREATE TRIGGER queue_dead_day AFTER INSERT OR UPDATE OF dead_at ON core.task
  FOR EACH ROW WHEN (NEW.dead_at IS NOT NULL AND
                     NEW.last_error IS DISTINCT FROM 'no handler registered for this kind')
  EXECUTE FUNCTION core.queue_dead_day();

-- Install the trigger before this one-time seed in the same transaction, so
-- no concurrent death can fall in a gap. Existing audit marks suppress replay.
INSERT INTO core.pending_dead_day (utc_day, kind, deaths)
SELECT floor(extract(epoch FROM dead_at) / 86400)::bigint, kind, count(*)
FROM core.task
WHERE dead_at IS NOT NULL AND last_error IS DISTINCT FROM 'no handler registered for this kind'
GROUP BY 1, 2;
