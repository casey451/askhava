-- portals (T1024): the owner's authenticator secret is stored sealed (D-7663; SEC-005, SEC-007, PRIV-024; Hermes L-0393).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- portals.owner_factor.totp_secret held the 20-byte secret itself, so a copy of the database gave
-- working codes. It now holds privacy's seal under VAULT_KEY: a 2-byte key version, a 12-byte nonce,
-- the 28-character text of the secret and a 16-byte tag. The check takes only that length, so an
-- unsealed secret is refused. No owner exists before Gate C; on a database that has one, this
-- migration stops, and the owner is set up again. Grants are unchanged: the app role still cannot
-- change a stored secret, so the key rotation re-seals it as the migration role.
SET LOCAL lock_timeout = '2s';
ALTER TABLE portals.owner_factor DROP CONSTRAINT owner_factor_totp_secret_check;
ALTER TABLE portals.owner_factor ADD CONSTRAINT owner_factor_totp_secret_check
  CHECK (octet_length(totp_secret) = 58);
