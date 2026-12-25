-- intake (T1024): find a web chat session by its request or its contact (D-7670; L-1277, SEC-019, PRIV-007).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- `originating_photo_session` (app/intake/src/web_dispatch.rs) looks for another session on the same
-- request at each photo turn, and the under-18 purge (app/intake/src/age_purge.rs) deletes a
-- contact's sessions. 0191 indexed the ID and the key digest only, so both read every chat kept.
-- The 7-day purge (0267, D-7658) keeps each session a consent record names, so the table still
-- grows. A chat with no request or no number yet is left out of the index. Indexes only: no row,
-- column or grant changes.
-- Built without CONCURRENTLY, as in 0275: the table is small before launch.
SET LOCAL lock_timeout = '2s';
CREATE INDEX web_chat_session_conversation_idx ON intake.web_chat_session (conversation_id)
  WHERE conversation_id IS NOT NULL;
CREATE INDEX web_chat_session_contact_idx ON intake.web_chat_session (contact_id)
  WHERE contact_id IS NOT NULL;
