-- privacy (T862): her conversation address, the email she typed in her own text or web-chat conversation, sealed like a vault field and kept apart from her contact's email (PICK-029, INT-012, PRIV-001, PRIV-002, PRIV-007; D-5848, D-5972, D-5995, D-5997).
-- privacy.conversation_email holds at most one address per contact: one she typed after INT-012's
-- cue in a message of her own conversation ("my email is ..."), taken where her raw words are
-- scrubbed with her contact in hand (privacy::api::read_inbound_for), or one she typed at the web
-- chat's update choice (privacy::api::keep_conversation_address). An address from the quote page
-- (privacy.update_email) or shared at the page pick (privacy.contact.email) is never written here.
-- It is the only email the pick code may go to (PICK-029, D-050, D-5995) and is read only by picks
-- under the (Picks, PickCode) grant and by her own-record read under (PortalsHomeowner,
-- OwnRecord). The address is sealed with AES-256-GCM under VAULT_KEY, its associated data naming
-- the row ID, so a ciphertext copied to another row fails to open. A new address replaces the row
-- with a new ID. The contact purge deletes the row (it nulls the contact's fields, so a cascade
-- never fires then); the cascade covers a contact row deleted outright. The table is new and
-- empty, so nothing blocks.

CREATE TABLE privacy.conversation_email (
  id uuid PRIMARY KEY,
  contact_id uuid NOT NULL UNIQUE REFERENCES privacy.contact (id) ON DELETE CASCADE,
  email bytea NOT NULL,
  stored_at timestamptz NOT NULL
);

GRANT SELECT, INSERT, UPDATE, DELETE ON privacy.conversation_email TO askhava_app;
