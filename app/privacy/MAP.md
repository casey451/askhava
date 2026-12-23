# `laftly-privacy` file map

Generated on 2026-12-15 from each file's first `//!` sentence at `main` 77b0d43. Files added since may be missing: `ls src/` is the truth.

- `src/api.rs`: The public face of `laftly-privacy`: the contact vault and the capabilities that open it.
- `src/business_contacts.rs`: Business members' sign-in addresses and texting phones, sealed apart from the homeowner vault.
- `src/consent_phone.rs`: The consent sweep's vault phone clear.
- `src/contact_fields.rs`: The homeowner's own contact gets her first name and street address.
- `src/conversation_email.rs`: Her conversation address: the email she typed in her own text or web-chat conversation.
- `src/handlers.rs`: The retention purge's `core.task` handlers.
- `src/lib.rs`: Privacy (`laftly-privacy`, layer 2): the contact vault, the inbound reader and the scrubber.
- `src/media_fetch.rs`: Photos into storage from a picture text or the upload page, and the concept image.
- `src/message_body.rs`: `privacy.message_body`: the scrubbed words of an inbound text kept for a reason, today a day-3 check-in PROBLEM.
- `src/models.rs`: The vault's vocabulary: contact fields, readers, purposes and the read grants.
- `src/photos.rs`: Homeowner photos.
- `src/purge.rs`: The retention purge's vault side: holds, the photo purge, the contact purge and "Delete my data".
- `src/readback_reader.rs`: The CALL-005 read-back: the homeowner's first name and street, and nothing else, for `calls`.
- `src/reader.rs`: The inbound reader: the only code that sees raw homeowner text.
- `src/released_reader.rs`: The released view's read: a released pick's name, address and (when she chose email contact) email, again, for the signed-in business, through `picks` only.
- `src/rotation_backlog.rs`: How many rows each key rotation batch still has to move.
- `src/scrub.rs`: The plain-code scrubber and `ScrubbedText`: the order of the passes, the tokens and the output.
- `src/scrub/ages.rs`: Marks a stated age or school year, so the number, street and code passes leave it.
- `src/scrub/names.rs`: Cuts names: the ones a text states or signs, the vault's, and those stated earlier.
- `src/scrub/numbers.rs`: Cuts phone-shaped numbers, emails, handles, links, domains and gate codes.
- `src/scrub/streets.rs`: Cuts street numbers with their street names, and a house number with no street word.
- `src/scrub/words.rs`: The scrubber's word lists: common words, name cues, age words, number words and street words.
- `src/scrub_context.rs`: The contact-aware inbound read: a homeowner's text scrubbed with her vault name and every name she stated in an earlier text.
- `src/suppression_phone.rs`: The kept vault phone behind one opt-out listing, for the suppression re-keying run.
- `src/update_email.rs`: The homeowner's update address, from her quote page or the web chat.
- `src/vault.rs`: The contact vault: the keys, sealing and opening, and storing a contact.
- `src/vault/index.rs`: The blind index of homeowner phones: storing and finding a digest, and the index key versions.
- `src/vault/reads.rs`: The audited plaintext reads of a contact: the grant, the audit rows and the hourly read-rate check.
- `src/vault/rotation.rs`: Key rotation: moves sealed rows and digests to the active key versions, one batch at a time.
- `src/tests/`: in-crate tests (12 files).
