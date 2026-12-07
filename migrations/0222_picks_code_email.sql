-- picks (T863)
-- PICK-029, D-6325: a pick code may go by email; the attempt keeps its channel and, for email
-- only, a keyed digest of the address it went to (HMAC-SHA256, never the address itself), so a
-- check follows the attempt's channel and a replaced address voids the code. Both checks are
-- replaced NOT VALID and then validated, so no write waits on a full scan.
ALTER TABLE picks.code_attempt DROP CONSTRAINT code_attempt_channel_check;
ALTER TABLE picks.code_attempt ADD CONSTRAINT code_attempt_channel_check
  CHECK (channel IN ('sms', 'call', 'email')) NOT VALID;
ALTER TABLE picks.code_attempt ADD COLUMN dest_digest bytea;
ALTER TABLE picks.code_attempt ADD CONSTRAINT code_attempt_dest_digest_check
  CHECK ((channel = 'email') = (dest_digest IS NOT NULL)) NOT VALID;
ALTER TABLE picks.code_attempt VALIDATE CONSTRAINT code_attempt_channel_check;
ALTER TABLE picks.code_attempt VALIDATE CONSTRAINT code_attempt_dest_digest_check;
