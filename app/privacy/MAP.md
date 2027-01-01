# `laftly-privacy` file map

One line per source file: the first sentence of its header. If a file is missing here, `src/` is the truth.

- `src/api.rs`: The public face of `laftly-privacy`: the contact vault and the few ways to open it.
- `src/business_contacts.rs`: Keeps business members' sign-in addresses and texting phones, sealed apart from homeowners'.
- `src/business_contacts/tests.rs`: Tests the business contacts module.
- `src/consent_phone.rs`: Clears a phone number from the vault once the records that needed it are gone.
- `src/contact_fields.rs`: Puts the homeowner's name and address on the contact that already holds their phone.
- `src/conversation_email.rs`: Keeps the email address a homeowner typed in their own conversation.
- `src/handlers.rs`: Runs the timed clean-up of a closed job's data, one step at a time.
- `src/lib.rs`: The vault for contact details, and the scrubber that removes them from text (`laftly-privacy`).
- `src/media_fetch.rs`: Takes a homeowner's photo from an upload or a picture text, checks it and stores it.
- `src/message_body.rs`: Keeps the scrubbed words of the few messages the owner must read, and deletes them later.
- `src/models.rs`: The names of the vault's fields, readers and purposes, and the list of allowed reads.
- `src/photo_generation.rs`: Reject photos that were fetched or cleaned before a deletion committed.
- `src/photos.rs`: Checks a homeowner's photo, makes a clean copy, seals it and serves it by a short-lived link.
- `src/purge.rs`: Deletes homeowners' data: the timed clean-up, holds, and "Delete my data".
- `src/readback_reader.rs`: Gives `calls` a homeowner's first name and street, and nothing more, for the read-back.
- `src/reader.rs`: The only code that sees a homeowner's raw words.
- `src/released_reader.rs`: Shows a business the name, address and email of a homeowner whose pick it paid for.
- `src/rotation_backlog.rs`: Counts the rows that each step of a key change still has to move.
- `src/scrub.rs`: Takes names, phones, emails, addresses and codes out of a text before any AI sees it.
- `src/scrub/ages.rs`: Marks a stated age or school year, so the number, street and code passes leave it.
- `src/scrub/names.rs`: Cuts names: the ones a text states or signs, the vault's, and those stated earlier.
- `src/scrub/numbers.rs`: Cuts phone-shaped numbers, emails, handles, links, domains and gate codes.
- `src/scrub/streets.rs`: Cuts street numbers with their street names, and a house number with no street word.
- `src/scrub/words.rs`: The scrubber's word lists: common words, name cues, age words, number words and street words.
- `src/scrub_context.rs`: Scrubs a homeowner's text using the names already known for them.
- `src/suppression_phone.rs`: Opens one opted-out phone number so the opt-out list can move to a new index key.
- `src/typed_contact.rs`: Keeps a contact made from a typed number only as long as someone proves the number.
- `src/update_email.rs`: Keeps the email address a homeowner gave for updates about their request.
- `src/vault.rs`: The vault for contact details: sealing, finding a phone, audited reads and key changes.
- `src/vault/index.rs`: The blind index of homeowner phones: storing and finding a digest, and the index key versions.
- `src/vault/owner_totp.rs`: Seals the secret behind the owner's authenticator app, for `portals`.
- `src/vault/reads.rs`: Opens a contact's fields: checks the grant, writes the audit rows and watches the hourly rate.
- `src/vault/rotation.rs`: Moves sealed rows and digests to the active key versions, one batch at a time.
- `src/tests/`: unit tests (16 files).
