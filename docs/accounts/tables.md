# Accounts and contact sharing: tables and functions

**Not built yet.** Planned under D-7705 (migrations 0331 and 0332) and D-7706 (0333 to 0339). A task that names this page uses these names, columns and limits. Rules are in `docs/spec/`, reasons in [rulings.md](rulings.md), the task list in [README.md](README.md). When a table is built, `docs/architecture/03-tables.md` and `docs/architecture/08-contact-vault.md` become the record of it, in the same task.

## The idea

- An account never points at a contact in the vault. It holds its own sealed values and a list of request IDs.
- A business never reads the live contact. It reads a sealed copy of what was released at that pick.
- No table outside the `privacy` schema holds a phone, an email, a street address or a name.

## Migrations

| File | Task | What it does |
|---|---|---|
| `0331_privacy_released_copy.sql` | T1031 | `privacy.released_copy` |
| `0332_picks_contact_choice.sql` | T1032 | New choices; `picks.reach_note` |
| `0333_portals_factor.sql` | T1045 | `portals.factor`, `portals.factor_recovery_code`, `portals.factor_challenge` |
| `0334_portals_business_proof.sql` | T1046 | Two columns on `portals.business_session` |
| `0335_privacy_account.sql` | T1047 | `privacy.account_value`, `privacy.account_index` |
| `0337_businesses_sign_in_phone.sql` | T1049 | One column on `businesses.staff_phone` |
| `0338_portals_account.sql` | T1052 | `portals.account`, `portals.account_request`, `portals.account_session`, `portals.account_proof`; the `account` realm; six code purposes |
| `0339_intake_web_chat_account.sql` | T1057 | One column on `intake.web_chat_session` |

One schema per migration. Migrations through 0288 are on disk. Queued tasks hold 0289 through 0353 (D-7732). IDs that point into another schema are plain `uuid` columns with no foreign key. Every table takes back the default rights the schema gives the app role and grants only what is listed here.

## `privacy`

### `privacy.released_copy` (T1031)

| Column | Type | Rule |
|---|---|---|
| `pick_id` | uuid | Primary key: one copy per pick |
| `contact_id` | uuid | Not null |
| `job_id` | uuid | Not null |
| `sealed` | bytea | Not null. One sealed JSON value: first name, job address, and the one chosen contact (phone or email). Bound to table, column and pick |
| `key_version` | integer | Generated from `sealed`, indexed for key rotation |
| `released_at` | timestamptz | Not null |
| `hide_at` | timestamptz | Not null: `released_at` + 12 months; the job's close + 180 days deletes the copy sooner (D-7732) |

Deleted once past `hide_at` unless the job is under `retention_hold`; also on the customer's delete (PRIV-011, PRIV-033).

### `privacy.account_value` (T1047)

| Column | Type | Rule |
|---|---|---|
| `id` | uuid | Primary key |
| `account_id` | uuid | Not null |
| `kind` | text | `first_name`, `phone`, `email`, `place` |
| `state` | text | `live`, `waiting` (a changed contact during its 72-hour wait) |
| `sealed` | bytea | Not null. Bound to table, column, row and account |
| `key_version` | integer | Generated from `sealed`, indexed for key rotation |
| `label` | text | Places only: `home`, `second_home`, `rental`, `family`, `other` |
| `zip` | text | Places only |
| `stored_at` | timestamptz | Not null |
| `proven_at` | timestamptz | When its code passed; null for a name or a place |
| `counts_from` | timestamptz | When a phone or email starts to count for sign-in and a full check |

- Unique on (`account_id`, `kind`, `state`), except places.
- At most 5 places, counted under a lock on the account. The label is a fixed list, because a typed name can hold personal details.

### `privacy.account_index` (T1047)

| Column | Type | Rule |
|---|---|---|
| `purpose` | text | `account-phone`, `account-email` |
| `key_version` | integer | |
| `digest` | bytea | 32 bytes, under its own derived key |
| `value_id` | uuid | References `account_value`, removed with it |

Primary key (`purpose`, `key_version`, `digest`). It holds live values only, so two accounts can't hold one live phone or email. A waiting value is never indexed.

### Functions in `privacy::api`

| Function | Task | What it does |
|---|---|---|
| `freeze_release(tx, vault, ReleaseProof, choice, job, at)` | T1031 | Uses up the proof inside the caller's transaction, seals the copy and answers `Frozen` or `NoAddress`. Never returns plaintext |
| `read_copy` | T1031 | Opens one copy under the `ReleasedView` grant |
| `purge_released_copies(pool, now, most)` | T1031 | Deletes copies past `hide_at`, skipping held jobs |
| `start_fresh(tx, contact, idle)` | T1043 | Clears name, address and shared email; with `idle` true (90 days without request activity) also stated names, update email and conversation email |
| `create_account_values` | T1047 | Stores an account's first proven contact and, if given, the first name |
| `find_account` | T1047 | From a typed phone or email to an account ID. It never returns requests |
| `account_shown` | T1047 | Returns `AccountShown`, already hidden for the page, so `portals` never holds a full value |
| `add_place`, `remove_value` | T1047 | Add a saved place, or remove one value |
| `use_place(tx, vault, &AccountSessionProof, place, contact)` | T1047 | Copies name and address to a request's contact inside `privacy`. The form posts only a place ID |
| `place_matches_contact` | T1047 | Compares street, unit and ZIP inside `privacy` and answers yes or no |
| `account_contact_for_code` | T1047 | Reads one phone or email, only to send a code |
| `delete_account_values` | T1047 | Removes every value of an account |

`AccountSessionProof` has private fields that only `SessionMint::account` fills. The picks `Release` grant still refuses `Field::Phone`, and `tests/security/tests/no_phone_released.rs` stays as it is.

What `AccountShown` prints (PRIV-037):

| Value | Shown as |
|---|---|
| Place | "Home, ZIP 86403, saved December 3" |
| Phone | "number ending in 0142" |
| Email | "email starting with j, at example.com"; the domain shows only for a short list of large mail providers |
| First name | In full |

New read grants. Each plaintext read is audited and counted.

| Reader and purpose | May open | Task |
|---|---|---|
| `portals_account.view` | First name | T1047 |
| `portals_account.code` | Phone, email | T1047 |
| `portals_account.download` | Name, phone, email, address | T1047 |
| `portals_homeowner.save_code` | Phone | T1047 |

## `picks`

### `picks.contact_choice` (changed by T1032)

`choice` also allows `phone` and `email_only`, beside today's `call` and `email`. New picks store only the two new words. `ContactChoice::email_chosen` is true for `Email` and `EmailOnly`. The newest choice made before payment wins.

### `picks.reach_note` (T1032)

| Column | Type | Rule |
|---|---|---|
| `pick_id` | uuid | Not null |
| `member_id` | uuid | The person who pressed; null only for `question_seen` |
| `kind` | text | `talked`, `talked_undone`, `couldnt_reach`, `not_real`, `viewed`, `question_seen` (D-7730); `how` (`called`, `texted`, `emailed`) goes with `couldnt_reach` |
| `at` | timestamptz | Not null: the server's time |

Append-only: the app role can't update or delete a row.

- `viewed` is written by the first "Show contact details" press, under the same row lock as a customer's cancel, and never after a cancel.
- `couldnt_reach` is taken once, within 72 hours of the release, and only after a `viewed` note exists.

### `picks.refund_hold`: not built (D-7730: no refund waits for the owner)

| Column | Type | Rule |
|---|---|---|
| `pick_id` | uuid | Primary key |
| `held_at` | timestamptz | Not null |
| `decided_at` | timestamptz | Null while it waits |
| `decision` | text | Null while it waits; undecided after 7 days, the refund is paid |

### Functions

| Function | Task | What it does |
|---|---|---|
| `picks::api::record_contact_choice` | exists | Stores the choice; T1063 and T1066 use it in older tests |
| `picks::api::log_reach` | T1037 | Writes a reach note and, for `couldnt_reach`, queues TXT-030 |
| `read_released` | exists, changed by T1034 | Opens only the copy; answers `Hidden`, before any vault read, when SEC-056 hides it |

## `payments` (T1036, no table)

`decide_unreachable`, `decide_day3_no` and `decide_after_cancel` are pure functions over reach notes, the customer's answers, whether the details were shown, and times (FEE-054). `released_refunds(business, since)`, `paid_introductions(business, since)` and `hold_needed` serve FEE-055: a hold needs a third or later refund in 90 days **and** refunds above 25% of paid introductions, where refunded ones still count as paid introductions.

## `portals`: sign-in methods

### `portals.factor` (T1045)

| Column | Type | Rule |
|---|---|---|
| `id` | uuid | Primary key |
| `realm` | text | `business`, `account` |
| `subject_id` | uuid | The team member, or the account |
| `kind` | text | `passkey`, `totp` (an authenticator app) |
| `algorithm` | text | A passkey's signature type, from `Passkey::cred_algorithm()` (SEC-063) |
| `passkey` | jsonb | Passkeys only |
| `totp_secret` | bytea | Authenticators only. 58 bytes sealed, bound to factor, realm and subject |
| `totp_last_step` | bigint | So one code works once |
| `created_at` | timestamptz | Not null |
| `usable_from` | timestamptz | Not null: now, or 72 hours later when it was added on the strength of an emailed code |
| `ends_at` | timestamptz | Null while the method works |

At launch only businesses have rows here: customers have no authenticator and no passkey. A person's own mobile is a third kind of second step and lives in `businesses.staff_phone`.

### `portals.factor_recovery_code` (T1045)

| Column | Type | Rule |
|---|---|---|
| `id` | uuid | Primary key |
| `realm`, `subject_id` | text, uuid | As above; accounts use this table at launch |
| `code_sha256` | bytea | Unique, 32 bytes |
| `made_at` | timestamptz | Not null |
| `used_at` | timestamptz | Null until used, once |

Two codes per set, 80 random bits each, format per A11Y-036. New codes end the old ones.

### `portals.factor_challenge` (T1045)

| Column | Type | Rule |
|---|---|---|
| `id` | uuid | Primary key |
| `realm`, `subject_id` | text, uuid | As above |
| `session_ref` | uuid | The session or link it was made for |
| `purpose` | text | `use`, `register` |
| `state` | jsonb | Not null |
| `expires_at` | timestamptz | Not null: 5 minutes, one use |

The app role can't update a stored secret, `usable_from` or a code's digest. Key rotation re-seals a secret through `rotate_keys`.

Functions in `factors.rs` take `Subject{realm, id}`: `start_passkey`, `finish_passkey`, `start_use`, `finish_use`, `make_totp`, `confirm_totp`, `check_totp`, `make_recovery_codes`, `use_recovery_code`, `remove`, `end_all`. At most 5 methods per subject. Removing the last one that counts is refused.

### `portals.business_session` (changed by T1046)

New columns `proved_at` timestamptz and `proved_by` text: `sms`, `email`, `totp`, `passkey`, `recovery`. Both are set in the transaction that starts a session after a code or records a passed step-up.

`contact_proof(db, &BusinessPrincipal, now) -> Option<ContactProof>` gives a proof only for this session, proved within 12 hours, not by `email`, by a method whose `usable_from` has passed. `BusinessPrincipal::session_proof` needs a `&ContactProof`, so no page reaches the vault without one.

### `businesses.staff_phone` (changed by T1049)

New column `sign_in_proved_at` timestamptz: set when a Verify code to that person's own mobile passed. Sign-in codes may go to such a phone without job-text consent. New column `sign_in_counts_from` timestamptz: now when added after a strong check or in the identity-check session, now + 72 hours when added on the strength of an emailed code, and emptied by a trigger in 0337 when `number_version` changes. `sign_in_lines` still returns every phone it returns today, plus proved mobiles, each with `counts`: true when `sign_in_counts_from` has passed, or, when it is empty, 72 hours after the later of `linked_at` and `number_set_at`. A code to a phone that doesn't count is stored as `proved_by = 'email'`, so it opens no details and a method added after it waits 72 hours.

## `portals`: accounts (T1052)

### `portals.account`

| Column | Type | Rule |
|---|---|---|
| `id` | uuid | Primary key |
| `created_at` | timestamptz | Not null |
| `last_used_at` | timestamptz | Not null. Updated at most once a day |
| `two_step` | boolean | Not null, false at first |
| `frozen_until` | timestamptz | Null unless frozen |
| `warned_60_at`, `warned_7_at` | timestamptz | For the 18-month clock, which is postponed |

### `portals.account_request`

| Column | Type | Rule |
|---|---|---|
| `request_id` | uuid | Primary key: a request is in at most one account |
| `account_id` | uuid | Null when the account was closed under PRIV-036; the row stays as a marker |
| `joined_at` | timestamptz | Not null |

A customer's own delete removes the rows. A marker keeps a closed account's requests off `/h`.

### `portals.account_session` and `portals.account_proof`

| Table | Columns |
|---|---|
| `account_session` | `session_id` uuid, primary key, references `portals.session` and is removed with it; `complete` boolean; `device` text from a short list; `last_used_on` date |
| `account_proof` | `session_id` uuid, references `portals.session` and is removed with it; `kind` text: `phone`, `email`, `recovery`; `at` timestamptz. Primary key (`session_id`, `kind`) |

`portals.session.realm` also allows `account`. `portals.code_challenge.purpose` also allows `account_signin`, `account_join`, `save_request`, `account_change`, `account_delete` and `phone_release`. Before this, T939 adds a column with the keyed fingerprint of each code's destination and keeps `subject_id` as the purpose's own subject.

### Functions

| Function | Task | What it does |
|---|---|---|
| Create, touch, `join`, list (`account.rs`) | T1052 | `join` takes a `SaveProof` or a `StartedHere`. No function takes a phone or email and returns requests |
| `account_principal()` | T1053 | Someone only when the session is complete |
| `full_check(db, &AccountPrincipal, now) -> Option<FullCheckProof>` | T1053 | Two different proofs within 10 minutes, each contact past `counts_from`, never while frozen |
| `laftly_core::api::accounts_open()` | T1070 | The off switch, read once at startup; unset reads false (D-7707) |

`SaveProof` is built only by the save code check (`account.rs`). `StartedHere` is built only by `start_account_request` (`app/intake/src/request_of_job.rs`, crate-private constructor).

## `intake`

- `intake.web_chat_session` gains a nullable `account_id` uuid (T1057).
- `intake::api::request_of_job(job)` gives a job's request and contact (T1052).
- `intake::api::start_account_request(account, words, place, message_id)` (T1057) runs the 911 and age checks, then answers:

| Answer | When |
|---|---|
| `Unfinished(number)` | That phone has an unfinished intake |
| `OpenByText(number)` | That phone has an open request started by text |
| A second job on the open request | The open request is in this account and the address matches |
| `OpenElsewhere(number)` | The open request is in this account, at another address |
| `SaveFirst` | The open request is not in this account. No number is given |
| `Started`, with a `StartedHere` | Otherwise |

The same `message_id` always gives the same request.

## Settings

| Setting | At first | What it does |
|---|---|---|
| `share_phone` (T1070), `LAFTLY_SHARE_PHONE` | true | False: the pick page offers email only, and a text pick is answered with the quote-page link (PICK-058) |
| `accounts_open` (T1070), `LAFTLY_ACCOUNTS_OPEN` | false; the test servers and the test site set it true | False: every `/account` route answers 404 except the freeze link, and the offer and header link are gone (SEC-057) |

## Limits

| Limit | Value |
|---|---|
| Account sign-in texts, per phone and per address, a day | 2 each |
| Account code sends, per email or per fingerprint of a typed new email, a day | 5 |
| All account text codes, a day | 200, then stop and alert; warn at 140 |
| New phones per account, a day | 3 |
| Sends and tries per address, an hour (exist today) | 10 and 20 |
| Tries per code (exists today) | 5 |
| Account session | 30 days; on a shared device until the browser closes, and at most 12 hours |
| Freeze link | Valid 7 days; freezes for 72 hours |

"Address" here is the network address the request came from.

## Settled while planning

1. **Newest choice wins (T1032).** Migration 0332 gives `picks.contact_choice` its own ID as the key and an index on (`pick_id`, `id`). It stays append-only: a later choice is a new row, and the newest wins until payment.
2. **Waiting account actions.** Migration 0338 (T1052) adds `portals.account_pending`: `id` PK, `account_id` (cascade), `kind` (`number_release` or `delete`), `phone_digest` (a release only), `asked_at`, `takes_effect_at`, `cancelled_at`, `done_at`. At most one open row per account and kind. T1060 uses it to free a number and T1061 to delete after 72 hours. A changed contact waits in `privacy.account_value` instead.
