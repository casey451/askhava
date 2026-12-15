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
- Only `realm_tests::the_session_mint_is_taken_once` calls `session_mint()` in this crate's unit tests, and only T192's test calls `release_mint()` (D-751).
- A photo's bytes leave `open_link` only after its open audit committed, never inside a caller's transaction: `tests/integration/tests/photo_open_audit.rs` (TD-PRIV-17).
- `open_link` refuses a purged or deleted photo's link, rechecked under a share lock before the audit, and `ScrubbedText`'s Debug shows no word; a one-letter vault name not on `READ_LETTERS` is removed: `tests/integration/tests/vault_scrub_photo_review.rs` (D-6391, D-6392).
- A sealed photo opens only under its own job and photo ID, the bucket holds no readable photo, and an expired link opens nothing: `src/tests/photo_checks.rs`, `tests/integration/tests/photo_links.rs`.
- No crate but `privacy` builds `ScrubbedText`: `tests/security/tests/scrubbed_text_compile_fail.rs`.
- An opt-out phrase after a stated name survives the scrub, and `NEVER_A_NAME` holds every word of messaging's opt-out, HELP and START lists: `tests/integration/tests/optout_after_name.rs` (TD-CON-32). `privacy` may not depend on `messaging`, so a word added there is added here.
- The corpus keeps at least 200 cases and 99% recall: `src/tests/scrub.rs::the_corpus_scores_at_least_99_percent_recall`.
- "I'm having a leak" keeps every word; short commands survive: `src/tests/scrub.rs`.
- A stated age ("I'm fifteen", "I'm only 12", "soy menor de 13 años") keeps every word whatever the common-words setting, and no vault or remembered name word on `AGE_WORDS` or `READ_WORDS` is removed: `src/tests/scrub_age_words.rs` (TD-AI-33, D-6123).
- No street, house, code or digit-run scan takes a guarded own-age form, and street and house scans never cross a sentence end ("I'm 12. Test St" keeps "I'm 12"): `src/tests/scrub_sentence_end.rs` (TD-AI-34, D-6134).
- An age guard never keeps a digit of a 7-digit phone run it only completes (an age list counts only when its digits with the lead's number are not seven), and every TD-INT-61 form after `calle`, `avenida` or `camino` keeps its lead, number and unit: `src/tests/scrub_review_vectors.rs` (TD-AI-34, D-6176).
- The all-caps street rule never takes a texting reply or command word ("CLOSE 1042 YES"), and `REPLY_WORDS` holds messaging's opt-out and resubscribe words: `src/tests/scrub.rs`, `tests/integration/tests/scrub_reply_words.rs` (TD-AI-31).
- An inbound email failing SPF, DKIM or DMARC, or without an auth block, may only opt out (no HELP or START flag); a bad or stale signature is refused: `tests/integration/tests/read_inbound.rs`.
- Dropping an old `VAULT_KEY` version never makes a photo unreadable: `rotate_photos` moves each row only after its new object is written and deletes the old object only after the move commits; the new object opens only under its row's version and AAD: `tests/integration/tests/photo_key_rotation.rs` (TD-PRIV-24).
- A purged photo's object goes after its rows, an orphan only over a day old, never an object a row names or one outside `photos/`: `tests/integration/tests/retention_deletes.rs` (TD-PRIV-20).
- A hold placement or release always takes the shared retention key first, and nothing in `privacy` takes the exclusive key except `lock_retention_for_purge`; never take it after a homeowner or contact row lock: `tests/integration/tests/retention_purge_races.rs` (TD-PRIV-18).
- `privacy.message_body` stores only a `ScrubbedText`, is read only by `problem_words` with an `OwnerSessionProof` (no business or homeowner read), and loses rows after 30 days and at the job's text stage: `tests/integration/tests/check_in_replies.rs` (TD-JOB-12).
- Only `privacy` and `server` name `read_business_mailbox` or `read_staff_phone`, a phone opens only under `SignInCode` or `BusinessText`, and `business_contacts.rs` seals only through `BusinessTable`: `tests/security/tests/business_contact_readers.rs`, `tests/integration/tests/business_contacts.rs` (TD-PRIV-28).
- A homeowner-phone digest is kept under every configured `VAULT_INDEX_KEY` version, and the start refuses a key set that leaves a phone contact unindexed: `tests/integration/tests/suppression_key_versions.rs` (TD-PRIV-31, D-4418, D-4473).
- `clear_consent_phone` never waits on a held contact row (`NOWAIT`, `Busy`) and clears a phone only while its homeowner-phone digests are the checked ones: `tests/integration/tests/consent_purge.rs` (`td_con_30_a_held_contact_row_is_left_for_the_next_run`, T563).
- A quote-page or web-chat update address lives only in `privacy.update_email`, never `privacy.contact.email`, so no pick-code or release read returns it, and `purge_contact` deletes it: `tests/integration/tests/update_email_choice.rs` (TD-TXT-38, PICK-029); its source is only `quote_page` or `web_chat`, a replacement taking the new one: `tests/integration/tests/update_email_web_chat.rs` (TD-PRIV-33).
- Her conversation address lives only in `privacy.conversation_email`, filled only from her own message when the whole message is D-6292's greeting-cue-address-thanks allowlist or `keep_conversation_address`, never the quote page or page pick; only `read_conversation_for_pick_code`, `read_own_conversation_email` and `read_conversation_for_send` (which audits a miss by contact ID only, D-7277: `conversation_email_send.rs`) open it, audited without the value; `purge_contact` deletes it: `tests/integration/tests/conversation_email.rs` (PICK-029, D-5848).
- The `(Picks, Release)` grant never covers `OnsiteContact` (D-440), and the CALL-005 read-back never speaks a phone-shaped street (`phone_shaped`): `tests/integration/tests/vault_phone_grant_review.rs::v11_onsite_release_refused`, `v03_readback_legacy_address` (T924, D-6385).

- INT-044, PRIV-014: carrier media preparation does not attach; intake commits before carrier deletion: `picture_text_fetch_boundary.rs` (T993).
## Detail
Everything else about this crate (what it owns, the code behind each requirement ID, change recipes, the tests that guard it, decisions and history) is in `app/privacy/NOTES.md`, one entry per line, each starting with its requirement IDs. Grep it by requirement ID, file or word (`grep -n 'FEE-039' app/privacy/NOTES.md`); never read it whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).
