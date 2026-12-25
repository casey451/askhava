-- intake (T1024): the five-year clock with consent, opt-out and request dates (CON-022, CON-036; D-7672; Hermes L-1289).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- intake.consent_last_event_at(contact) is the newest date intake holds for a number: its newest
-- consent record, the opening of its newest request (a conversation, or a later job in one: a
-- conversation can stay open for years, 0213) and the start of its newest web chat still kept (7
-- days, 0267). Each is a date like any other, never a flag, so a conversation nobody closed does not
-- keep a number's records for good. NULL when it holds none.
-- intake.consent_number_due(contact, digests) is the consent sweep's one decision, read before any
-- delete: yes when the newest of the number's last message, that date and its newest opt-out event
-- (0269) is strictly older than 1,827 days on the database clock; a number with none of them is due
-- only while it waits in intake.consent_phone_wait (its log went in an earlier run, 0196).
-- intake.purge_expired_consent keeps its argument and the row-age floor of 0196, and refuses on its
-- own a recent message and a recent date of intake's. The opt-out events are found by digest, so the
-- sweep asks consent_number_due first, in the same transaction.
-- The app role may call consent_last_event_at: the sweep's list leaves out the numbers it keeps.
-- intake.consent_phone_due (0196) stays for the release that still runs while this one deploys;
-- nothing in the app calls it any more. The only other module named is messaging, by the two calls
-- listed for this file in CROSS_SCHEMA_CALLS (tests/integration/tests/architecture_migrations.rs);
-- 0269 makes the second function, so it runs first.
-- Static SQL only.
SET LOCAL lock_timeout = '2s';
CREATE FUNCTION intake.consent_last_event_at(contact uuid) RETURNS timestamptz
  LANGUAGE sql STABLE SECURITY DEFINER SET search_path = intake, pg_temp AS $$
  SELECT greatest(
    (SELECT max(r.consented_at) FROM intake.consent_record r
      JOIN intake.homeowner h ON h.id = r.homeowner_id WHERE h.contact_id = $1),
    (SELECT max(greatest(c.opened_at, j.opened_at)) FROM intake.conversation c
      JOIN intake.homeowner h ON h.id = c.homeowner_id
      LEFT JOIN intake.request_job j ON j.conversation_id = c.id WHERE h.contact_id = $1),
    (SELECT max(w.started_at) FROM intake.web_chat_session w WHERE w.contact_id = $1))
$$;
REVOKE ALL ON FUNCTION intake.consent_last_event_at(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION intake.consent_last_event_at(uuid) TO laftly_app;

CREATE FUNCTION intake.consent_number_due(contact uuid, digests bytea[]) RETURNS boolean
  LANGUAGE sql STABLE SECURITY DEFINER SET search_path = intake, pg_temp AS $$
  SELECT coalesce(
    greatest(messaging.last_message_at($1), messaging.last_optout_event_at($2),
      intake.consent_last_event_at($1)) < now() - interval '1827 days',
    EXISTS (SELECT 1 FROM intake.consent_phone_wait w WHERE w.contact_id = $1)
  )
$$;
REVOKE ALL ON FUNCTION intake.consent_number_due(uuid, bytea[]) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION intake.consent_number_due(uuid, bytea[]) TO laftly_app;

CREATE OR REPLACE FUNCTION intake.purge_expired_consent(contact uuid) RETURNS SETOF uuid
  LANGUAGE sql VOLATILE SECURITY DEFINER SET search_path = intake, pg_temp AS $$
  DELETE FROM intake.consent_record r
  USING intake.homeowner h
  WHERE h.contact_id = $1
    AND r.homeowner_id = h.id
    AND r.consented_at < now() - interval '1827 days'
    AND greatest(messaging.last_message_at($1), intake.consent_last_event_at($1))
      < now() - interval '1827 days'
  RETURNING r.id
$$;
