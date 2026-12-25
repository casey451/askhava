-- intake (T1024): an old web chat session can lose its key (PRIV-010, CON-022; D-7658; Hermes L-1282).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- A session's binding ends at most a day after its code (0227), yet its row stayed for good. The
-- daily purge (intake::purge_chat_sessions) deletes a session 7 days after it started. One that an
-- intake.consent_record names stays with it, since that ID is part of the consent evidence, and
-- loses its key digest and browser digest instead, so `key_digest` may now be empty (0191's UNIQUE
-- and length checks still hold for one that is there). The index serves that look-up by session.
-- The app role already holds DELETE (0211) and UPDATE (0191).
SET LOCAL lock_timeout = '2s';
ALTER TABLE intake.web_chat_session ALTER COLUMN key_digest DROP NOT NULL;
CREATE INDEX consent_record_web_chat_session_idx ON intake.consent_record (web_chat_session)
  WHERE web_chat_session IS NOT NULL;
