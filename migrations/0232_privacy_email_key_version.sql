-- privacy (T632): the key version of her two typed addresses, so key rotation moves them
-- (PRIV-024; Hermes fix L-1355, D-7422; filed under T632, the conversation-address reader).
-- privacy.conversation_email (migration 0218) and privacy.update_email (migration 0215) seal
-- `email` under VAULT_KEY like every vault field but had no key_version column, so
-- `server rotate-keys` never selected them and retiring an old VAULT_KEY version would leave them
-- unreadable. The column is derived from the ciphertext's own version prefix, as on
-- privacy.contact, privacy.business_mailbox and privacy.staff_phone (migrations 0036, 0188), so
-- no writer changes and existing rows get their version at once. privacy::api::rotate_batch
-- re-seals rows below the active version in place, keeping the row ID the seal names. Neither
-- table checks the sealed length, so a value too short to carry a version prefix gets a NULL
-- version (nothing to rotate) rather than refusing the write.
ALTER TABLE privacy.conversation_email
  ADD COLUMN key_version integer GENERATED ALWAYS AS (
    CASE WHEN octet_length(email) >= 2 THEN privacy.sealed_version(email) END) STORED;
ALTER TABLE privacy.update_email
  ADD COLUMN key_version integer GENERATED ALWAYS AS (
    CASE WHEN octet_length(email) >= 2 THEN privacy.sealed_version(email) END) STORED;
