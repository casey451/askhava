-- intake (T975): the web chat's one-time code challenge (SEC-055, CON-025, D-2348, D-6342, D-6930,
-- D-7071). One challenge per session at a time: its purpose, its generation (bumped whenever a new
-- challenge replaces the old one, so a stale send or check completion is fenced out), the contact
-- it was sent to (`contact_id`), the first successful send (`code_sent_at`), its expiry ten
-- minutes after that send, the Verify SID the send returned, and when a right code used it.
-- `wrong_tries` stays the reserved-try count (D-7071): each check reserves one before Verify.
-- Old rows fail closed: no row has an expiry, so no unverified legacy challenge can be checked
-- and its next send opens a new generation; verified rows stay verified (D-7071 (3)).
-- IDs, a SID, a counter and times only (PRIV-001).
ALTER TABLE intake.web_chat_session
  ADD COLUMN code_purpose text NOT NULL DEFAULT 'web_chat_verify'
    CHECK (code_purpose = 'web_chat_verify'),
  ADD COLUMN code_generation integer NOT NULL DEFAULT 0 CHECK (code_generation >= 0),
  ADD COLUMN code_expires_at timestamptz,
  ADD COLUMN code_sid text CHECK (code_sid IS NULL OR length(code_sid) <= 64),
  ADD COLUMN code_used_at timestamptz;
