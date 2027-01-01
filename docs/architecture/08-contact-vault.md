# Architecture section 8

How Laftly keeps contact details, who can read them and when they are deleted. Everything here is built and tested against fake vendors unless a line says otherwise.

## 8. Contact vault data flow

**The idea.** Contact details live in one database schema, `privacy`, and every other table holds only an ID. Each value is encrypted on its own. Only the crate `app/privacy` can open one, and it writes an audit row each time it hands one to another part of the app.

### What is in it

| Table in `privacy` | Holds |
|---|---|
| `contact` | A homeowner's name, phone, email, job address and on-site contact, each sealed separately |
| `contact_index` | A keyed fingerprint of the phone, so a number can be found without storing it in clear |
| `conversation_email`, `update_email` | The email a homeowner typed while asking for quotes, and the one chosen for updates. They stay separate from the contact email, so neither is ever given to a business |
| `stated_name` | Names a homeowner wrote in a message, kept so they can be removed from the next one |
| `typed_contact` | A mark on a contact made from a phone number typed on the site and not yet proven |
| `photo`, `photo_link` | Which photos exist, and short-lived links to them. The photo itself is encrypted in file storage |
| `message_body` | The words of a problem report, help request or reply, with contact details already removed |
| `business_mailbox`, `staff_phone` | A business member's sign-in address and texting phone |
| `retention_hold`, `read_count` | Reasons not to delete yet, and hourly counts of reads |

The raw text of a homeowner's message is not stored here. It is read once, contact details are removed, and only the cleaned text goes on. The texting provider keeps its own copy until the app deletes it after 31 days.

### Keys

| Key | Protects |
|---|---|
| `VAULT_KEY` | Contact fields, business contacts and photos: AES-256-GCM with a new random nonce for each value |
| `VAULT_INDEX_KEY` | The fingerprints: HMAC-SHA-256, with a separate key derived for each use |

- Both are settings of the running programs. Neither may match the other or appear in the database address, or the vault refuses to start.
- Each sealed value is tied to its table, column, row and key version. Copied anywhere else, it does not open.
- Each key setting can hold several versions. `server rotate-keys` moves everything to the newest, and `server retire-index-version` drops an old index version. The start check refuses a key set that would leave a number unreadable. The [runbook](../runbook.md) has the steps.
- The running app holds the keys, so encryption protects a stolen database or backup, not a takeover of the app itself. A separate key service is not built.

### Who can read it

These are the only ways to open a homeowner's details. The list is `GRANTS` in `app/privacy/src/models.rs`, and a test keeps this table equal to it.

| Read (audit name) | Fields it may open | Why |
|---|---|---|
| `messaging.send` | name, phone, email, address, on-site contact | Send the homeowner a text or email. In practice it opens the phone or the email |
| `messaging.conversation_send` | email | Send to the email typed in the conversation |
| `messaging.inbound` | name, phone | Remove the homeowner's own name from a message just received. Nothing readable leaves `privacy` |
| `calls.bridge_call` | phone | Connect a masked call |
| `calls.call_readback` | name, address | Read the first name and street to the paid business's own linked phone |
| `picks.release` | name, email, address | Hand over details after a paid or free pick. It needs a proof that only `payments` can create |
| `picks.pick_code` | phone | Send the code that confirms a pick |
| `picks.released_view` | name, address, email | Show the same details again to that business, signed in |
| `portals_homeowner.own_record` | name, phone, email, address, on-site contact | A signed-in homeowner's own record |
| `portals_owner.callback_alert` | name, phone, email | The owner opens an alert that asks for a call back |
| `portals_owner.help_request` | name, phone, email | The owner opens a help request |
| `privacy.rotation` | name, phone, email, address, on-site contact | Encrypt again under a new key |

- **The homeowner's phone is never given to a business.** No grant used by the business pages includes it.
- **Business contacts** are opened only by `app/server`, for seven listed purposes such as a sign-in code or a job email (`BusinessPurpose` in `app/privacy/src/business_contacts.rs`).
- **Photos** open only through a signed link that lasts 10 minutes, and each opening is logged.
- **Unusual reading raises an alert.** Reads are counted each hour. More than three times the 14-day average raises a High alert. So does a read under a purpose that is not on the list.

### Flow of one request

1. **A message comes in.** The app checks the provider's signature. `privacy` reads the raw text, notes an emergency, opt-out or HELP word, and returns a cleaned text. The type `ScrubbedText` can be made only there.
2. **Questions.** `intake` works from the cleaned text. The one answer that holds the name and job address goes straight into the vault.
3. **AI.** It accepts only `ScrubbedText`. In live it stays off until the provider's terms are on record. Photos are not sent to it.
4. **Job card.** Businesses see the town, the kind of job and the cleaned description. A last check on each card removes anything that still looks like a contact detail.
5. **Pick.** After the business pays, or the job is free by rule, `picks` shows it the first name and job address in its signed-in portal. It shows an email only if the homeowner chose email contact. The email that announces the pick holds a job number and a sign-in link, and no homeowner detail.
6. **Deletion.** Timed jobs remove the data, as below.

### How long it is kept

| Data | Deleted |
|---|---|
| Photos | 30 days after the job closes |
| Name, email, address, on-site contact | 180 days after the last job closes, unless a dispute or complaint is open |
| Phone | Kept sealed with the texting-permission records until 5 years after the last message |
| Words in `message_body` | 30 days after they were stored |
| The texting provider's copy of a text | 31 days, deleted through its interface |
| Unused number typed in web chat | Eligible for daily deletion 48 hours after entry or the latest successful web chat verification. Active chats, holds and linked records protect it. |
| Cleaned job text | 3 years after the job closes |

- **"Delete my data"** in the homeowner's portal removes contact details, photos, job text and feedback at once. It leaves the answers and property records until the timed clean-up. [Status](../status.md) lists this as work to finish before launch.
- Deletions and new requests for the same person take locks in a fixed order, so one never undoes the other. The order is written at the top of `app/intake/src/purge.rs`.
- Deleted data stays in backups until they expire, 30 days by design.

### Not built yet

- Real file storage. Photos and backups go to a local folder today (T134).
- Incoming email. The code that reads it exists, but nothing receives any (T133, T742).
- Automatic checks of photos for faces, house numbers or license plates. The homeowner confirms that there are none.

### Where to look

| Question | File |
|---|---|
| Sealing, reading and rotating | `app/privacy/src/vault.rs` and `app/privacy/src/vault/` |
| Removing contact details from text | `app/privacy/src/scrub.rs` and `app/privacy/src/scrub/` |
| Tests | `tests/integration/tests/vault.rs`, `tests/security/tests/vault_readers.rs`, `tests/security/tests/vault_unaudited_opens.rs`, `tests/security/tests/sentinel_db_logs.rs` |
| Details by requirement | `app/privacy/NOTES.md`, by searching for its ID |
| Build notes, for history | [contact-vault-history.md](../archive/contact-vault-history.md) |

When a fact on this page changes, change the page. Put notes about one task in `app/privacy/NOTES.md`, not here.
