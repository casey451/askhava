# askhava-privacy: the contact vault

## Purpose
The layer-2 crate that holds every homeowner contact detail (name, phone, email, street address, on-site contact), each sealed on its own under `VAULT_KEY`, and the only code that opens one (PRIV-001, PRIV-002). Every other record refers to a contact by its ID. Plaintext leaves only through `api`, each read audit-logged with its reader and purpose (PRIV-003, PRIV-004);

## Never break
- A sealed value copied to another row or column never opens: `tests/integration/tests/vault.rs::a_sealed_value_opens_only_in_its_own_place`.
- No contact-field column outside `privacy`: `no_column_outside_privacy_holds_a_contact_field`.
- Every plaintext read is audited with reader, purpose and field: `every_plaintext_read_is_audited_with_reader_and_purpose`.
- The vault keys are separate from each other and from the database credential: `the_vault_keys_are_separate_from_the_database_credential`.
- Only the readers of `docs/architecture.md` section 8 name a read function: `tests/security/tests/vault_readers.rs`.
- A homeowner session reads only its own record; a release never opens the phone: `src/api.rs` `realm_tests`.
- No `Debug` on `Vault`; every plaintext is a `SecretString`; `VaultError` carries no value (PRIV-016).
- Only `realm_tests::the_session_mint_is_taken_once` calls `session_mint()` here (D-751). More: `(never 8)` in NOTES.md.
- A photo's bytes leave `open_link` only after its open audit committed: `tests/integration/tests/photo_open_audit.rs`. More: `(never 9)` in NOTES.md.
- `open_link` refuses a purged or deleted photo's link: `tests/integration/tests/vault_scrub_photo_review.rs`. More: `(never 10)` in NOTES.md.
- A sealed photo opens only under its own job and photo ID: `tests/integration/tests/photo_links.rs`. More: `(never 11)` in NOTES.md.
- No crate but `privacy` builds `ScrubbedText`: `tests/security/tests/scrubbed_text_compile_fail.rs`.
- An opt-out phrase after a stated name survives the scrub: `tests/integration/tests/optout_after_name.rs`. More: `(never 13)` in NOTES.md.
- The corpus keeps at least 200 cases and 99% recall: `src/tests/scrub.rs::the_corpus_scores_at_least_99_percent_recall`.
- "I'm having a leak" keeps every word; short commands survive: `src/tests/scrub.rs`.
- A stated age keeps every word: `src/tests/scrub_age_words.rs`. More: `(never 16)` in NOTES.md.
- No scan takes a guarded own-age form: `src/tests/scrub_sentence_end.rs`. More: `(never 17)` in NOTES.md.
- An age guard never keeps a 7-digit phone run's digit: `src/tests/scrub_review_vectors.rs`. More: `(never 18)` in NOTES.md.
- The all-caps street rule never takes a reply word: `tests/integration/tests/scrub_reply_words.rs`. More: `(never 19)` in NOTES.md.
- An inbound email failing SPF, DKIM or DMARC may only opt out: `tests/integration/tests/read_inbound.rs`. More: `(never 20)` in NOTES.md.
- Dropping an old `VAULT_KEY` version never makes a photo unreadable: `tests/integration/tests/photo_key_rotation.rs`. More: `(never 21)` in NOTES.md.
- A purged photo's object goes after its rows: `tests/integration/tests/retention_deletes.rs`. More: `(never 22)` in NOTES.md.
- Retention locks keep their order: `tests/integration/tests/retention_purge_races.rs`. More: `(never 23)` in NOTES.md.
- `privacy.message_body` stores only a `ScrubbedText`: `tests/integration/tests/check_in_replies.rs`. More: `(never 24)` in NOTES.md.
- Only `privacy` and `server` name the business contact reads: `tests/security/tests/business_contact_readers.rs`. More: `(never 25)` in NOTES.md.
- A homeowner-phone digest is kept under every index key version: `tests/integration/tests/suppression_key_versions.rs`. More: `(never 26)` in NOTES.md.
- `clear_consent_phone` never waits on a held contact row: `tests/integration/tests/consent_purge.rs`. More: `(never 27)` in NOTES.md.
- An update address lives only in `privacy.update_email`: `tests/integration/tests/update_email_choice.rs`. More: `(never 28)` in NOTES.md.
- Her conversation address lives only in `privacy.conversation_email`, opened only by its three readers: `tests/integration/tests/conversation_email.rs`, `conversation_email_send.rs`. More: `(never 29)` in NOTES.md.
- The `(Picks, Release)` grant never covers `OnsiteContact`: `tests/integration/tests/vault_phone_grant_review.rs`. More: `(never 30)` in NOTES.md.

- INT-044, PRIV-014: carrier media preparation does not attach; intake commits before carrier deletion: `picture_text_fetch_boundary.rs` (T993).
## Detail
Everything else about this crate (what it owns, the code behind each requirement ID, change recipes, the tests that guard it, decisions and history) is in `app/privacy/NOTES.md`, one entry per line, each starting with its requirement IDs. Grep it by requirement ID, file or word (`grep -n 'FEE-039' app/privacy/NOTES.md`); never read it whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).
