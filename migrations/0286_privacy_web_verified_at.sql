-- privacy: start the unused web contact's 48 hours at its last successful verification (PRIV-032).
-- The chat can end before a request is opened, including when a request limit is full.
-- Existing marked numbers with no verification keep their creation clock. Earlier proofs
-- removed the mark entirely, so no verification date can safely be inferred for those contacts.
ALTER TABLE privacy.typed_contact ADD COLUMN web_verified_at timestamptz;
GRANT UPDATE (web_verified_at) ON privacy.typed_contact TO laftly_app;
