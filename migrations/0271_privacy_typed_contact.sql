-- privacy (T1024): marks the contacts made from a number someone typed (PRIV-032, PRIV-001; D-7676; Hermes L-1932).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- The web chat stores a typed number's contact before its Verify code proves the number. Nothing
-- stored said how a contact came to be, so privacy.typed_contact holds one row per contact made that
-- way, written in the contact's own transaction by privacy::store_typed_contact and by nothing else.
-- Only a marked contact can be deleted under PRIV-032. Contacts from texts, and every contact made
-- before this migration, have no mark and never match. The mark goes with its contact (cascade), or
-- alone once the contact has a record that keeps it.
-- last_found_at is moved by every look-up of the number (privacy::find_by_phone), so the purge
-- leaves a contact someone may be using alone, and the row lock orders the two. IDs and a time only.
-- The table is new and empty, so nothing blocks; the release before this one never reads it.
CREATE TABLE privacy.typed_contact (
  contact_id uuid PRIMARY KEY REFERENCES privacy.contact (id) ON DELETE CASCADE,
  last_found_at timestamptz NOT NULL DEFAULT now()
);

REVOKE ALL ON privacy.typed_contact FROM laftly_app;
GRANT SELECT, INSERT, DELETE ON privacy.typed_contact TO laftly_app;
GRANT UPDATE (last_found_at) ON privacy.typed_contact TO laftly_app;
