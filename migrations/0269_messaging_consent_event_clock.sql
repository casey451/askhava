-- messaging (T1024): the five-year clock's opt-out half (CON-022, CON-036, PRIV-024; D-7672; Hermes L-1289).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- 0195 compared only messaging.last_message_at(contact), NULL for a number with no message, so the
-- opt-out events of a number that never got or sent a text stayed for good. They now count from the
-- number's newest event.
-- messaging.optout_event_digest files an opt-out or START event under a newer index key version too.
-- An event keeps the digest it was logged under, and once that version is dropped nothing else says
-- whose it was. `server rotate-keys` adds a row, while both versions are configured, for every event
-- whose phone a contact holds (messaging::link_optout_events_batch). The app role adds and reads
-- rows; only the purge below removes one, with its event.
-- messaging.optout_events_of(digests) is every event of the number with those digests: logged under
-- one, filed under one, or pointed to by a listing under one (D-4748). An event it finds for no
-- contact concerns no record we hold, and holds back no other number.
-- messaging.last_optout_event_at(digests) is the newest effective_at among them, NULL when none.
-- messaging.purge_expired_optout_events keeps its arguments and every other guard of 0195. It finds
-- the number's events the same way, and its clock falls back to the newest of them when the number
-- has no message. It cannot see consent records or requests, so the sweep first asks
-- intake.consent_number_due (migration 0270) in the same transaction.
-- Only the definer functions call the first two. 1827 days on the database clock is 5 years, never
-- short by a leap day. Static SQL only.
SET LOCAL lock_timeout = '2s';
CREATE TABLE messaging.optout_event_digest (
  event_id uuid NOT NULL REFERENCES messaging.optout_event (id) ON DELETE CASCADE,
  index_version smallint NOT NULL CHECK (index_version > 0),
  digest bytea NOT NULL CHECK (octet_length(digest) = 32),
  PRIMARY KEY (event_id, index_version)
);
CREATE INDEX optout_event_digest_number_idx ON messaging.optout_event_digest (digest);
REVOKE UPDATE, DELETE, TRUNCATE ON messaging.optout_event_digest FROM laftly_app;

CREATE FUNCTION messaging.optout_events_of(digests bytea[]) RETURNS SETOF uuid
  LANGUAGE sql STABLE SECURITY DEFINER SET search_path = messaging, pg_temp AS $$
  SELECT e.id FROM messaging.optout_event e WHERE e.digest = ANY ($1)
  UNION SELECT l.event_id FROM messaging.optout_event_digest l WHERE l.digest = ANY ($1)
  UNION SELECT s.event_id FROM messaging.suppression s WHERE s.digest = ANY ($1)
$$;
REVOKE ALL ON FUNCTION messaging.optout_events_of(bytea[]) FROM PUBLIC;

CREATE FUNCTION messaging.last_optout_event_at(digests bytea[]) RETURNS timestamptz
  LANGUAGE sql STABLE SECURITY DEFINER SET search_path = messaging, pg_temp AS $$
  SELECT max(e.effective_at) FROM messaging.optout_event e
  WHERE e.id IN (SELECT messaging.optout_events_of($1))
$$;
REVOKE ALL ON FUNCTION messaging.last_optout_event_at(bytea[]) FROM PUBLIC;

CREATE OR REPLACE FUNCTION messaging.purge_expired_optout_events(contact uuid, digests bytea[])
  RETURNS SETOF uuid
  LANGUAGE sql VOLATILE SECURITY DEFINER SET search_path = messaging, pg_temp AS $$
  WITH due AS (
    SELECT now() - interval '1827 days' AS cutoff
    WHERE coalesce(messaging.last_message_at($1), messaging.last_optout_event_at($2))
      < now() - interval '1827 days'
  ), hers AS (
    SELECT e.id, e.effective_at FROM messaging.optout_event e
    WHERE e.id IN (SELECT messaging.optout_events_of($2))
  ), newest AS (
    SELECT h.id FROM hers h
    ORDER BY h.effective_at DESC, h.id DESC
    LIMIT 1
  )
  DELETE FROM messaging.optout_event e
  USING due d, hers h
  WHERE e.id = h.id
    AND e.effective_at < d.cutoff
    AND NOT EXISTS (SELECT 1 FROM newest n WHERE n.id = e.id)
    AND NOT EXISTS (SELECT 1 FROM messaging.suppression s WHERE s.event_id = e.id)
  RETURNING e.id
$$;
