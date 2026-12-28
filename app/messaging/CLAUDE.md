# laftly-messaging: texts and emails

## Purpose
Sends and receives every text, and sends every email. Layer 3 (`docs/architecture.md` section 3). Incoming email and the provider's delivery events are not connected yet (`docs/status.md`).

## Never break
- A recovery hold keeps a doubtful text out of the sender queue and blocks direct claims until the owner confirms it was not sent. See `held_messages_do_not_consume_sender_slots`.
- Every text begins `<short_name>:` from the brand file in both languages: `tests::template_registry::every_kind_has_both_languages_and_begins_laftly`. More: `(never 1)` in NOTES.md.
- Spanish never reaches a person while the setting is off, except `spanish_stays_on` texts: `tests::template_registry::spanish_only_*`. More: `(never 2)` in NOTES.md.
- Both consent texts stay GSM-7 and 2 segments: `tests::template_registry::recorded_segments_hold_and_the_consent_texts_are_gsm7`.
- No emoji, shortener, off-domain link, promotion wording or "reply CANCEL": `tests/docs/test_template_scan.py`.
- A new any-hour message kind goes only in `rules::night_exception` after QH-004 lists it: `tests::quiet_hours::td_qh_02_*`. More: `(never 5)` in NOTES.md.
- An area code outside the table is refused: `tests::quiet_hours::td_qh_01_unknown_area_code_never_texted`. More: `(never 6)` in NOTES.md.
- Window edges and daylight saving: `tests::quiet_hours::td_qh_01_*`, `tests::prop_quiet_hours_props`.
- A killed worker's row is never resent blind: `tests/integration/tests/outbox.rs::td_txt_04_*`. More: `(never 8)` in NOTES.md.
- No text to a past customer who has not written first: `td_txt_03_no_text_to_a_past_customer_who_has_not_written_first`.
- No plaintext phone in the sender directory: `the_sender_directory_matches_linked_phones_only`.
- A homeowner is re-checked at send, texted at the number in the vault, and a sent row keeps no body: `td_txt_03_a_homeowner_is_rechecked_and_texted_at_her_vault_number`.
- A row goes only to its recipient kind; subject order does not change the key: `a_row_goes_only_to_its_recipient_kind_and_subject_order_is_one_text`.
- One inbound MessageSid three times is one inbox row: `tests/integration/tests/inbox.rs::td_txt_04_*`. More: `(never 13)` in NOTES.md.
- Each status is recorded once and never moves a text back: `td_txt_04_delivery_statuses_are_recorded`.
- The app's word lists equal the provider's settings file: `tests::optout_words::td_con_20_*`. More: `(never 15)` in NOTES.md.
- An opt-out word in another sense is not an opt-out: `tests::optout_words::td_con_04_*`. More: `(never 16)` in NOTES.md.
- Nothing but the confirmation within 5 minutes reaches a listed number: `tests/integration/tests/optout_flow.rs`. More: `(never 17)` in NOTES.md.
- A 21610 refusal is never retried: `optout_flow.rs::td_con_05_a_21610_refusal_is_never_retried`.
- Two opt-outs at once queue one confirmation, and only the current listing's goes: `optout_flow.rs::td_con_05_*`. More: `(never 19)` in NOTES.md.
- No outbound text from any number but the audience's configured one: `web_email_mode.rs::td_txt_08_*`, `td_txt_17_*`. More: `(never 20)` in NOTES.md.
- No number in the message log and no body left at 30 days (a claim under 5 minutes old waits for the next cut): `tests/integration/tests/message_log_retention.rs`. More: `(never 21)` in NOTES.md.
- The HELP reply's contents: `tests/integration/tests/help_start.rs`. More: `(never 22)` in NOTES.md.
- A mailbox code email's stored row never holds the code: `tests/integration/tests/signup_mail_paths.rs`. More: `(never 23)` in NOTES.md.
- A repeat `check_webhook_silence` raises no second alert: `tests/integration/tests/alert_dedupe.rs`. More: `(never 24)` in NOTES.md.
- `mark_replayed_sent` sends nothing and marks a row once: `tests/integration/tests/replay_helpers.rs`. More: `(never 25)` in NOTES.md.
- CON-024's opt-out counts and alert: `tests/integration/tests/consent_records_alerts.rs`. More: `(never 26)` in NOTES.md.
- `Notice::PickLapsed` names only the lapsed business and the homeowner's quote page (PICK-046): `tests/integration/tests/pick_lapsed_email.rs`. More: `(never 27)` in NOTES.md.
- CON-022: no referenced or newest opt-out event is purged: `tests/integration/tests/consent_purge.rs`. More: `(never 28)` in NOTES.md.
- No index key version is retired while a suppression row is held under it: `tests/integration/tests/suppression_key_versions.rs`. More: `(never 29)` in NOTES.md.
- An opt-out and the consent sweep's re-check wait for each other: `tests/integration/tests/optout_number_lock.rs`. More: `(never 30)` in NOTES.md.
- Rekeying removes only re-indexed rows and logs no phone or digest: `tests/integration/tests/suppression_rekey.rs`. More: `(never 31)` in NOTES.md.
- A queued email gets one provider call per lease: `tests/integration/tests/email_due.rs`. More: `(never 32)` in NOTES.md.
- A business row is sent only from the business number after `may_text`: `tests/integration/tests/outbox_business_rows.rs`. More: `(never 33)` in NOTES.md.
- CON-001, CON-005: no homeowner text but the 911 text and keyword replies is claimed while their consent text queued with or before it is unsent: `tests/integration/tests/text_rules_review.rs` (`tr_06_*`, `tr_07_*`).
- QH-006, QH-001: no row is claimed before its `not_before` on any path, an exemption is re-read at each row's send and a zone fault holds, never expires: `tests/integration/tests/text_send_path_review.rs` (`tr_10_*`, `tr_11_*`, `tr_12_*`).
- `suppress_indexed` lists only by the digests given, in the caller's transaction: `app/server/tests/web_chat_stops.rs`. More: `(never 34)` in NOTES.md.
- Only `UPDATE_TEMPLATES` rows are emailed as updates, only to the update address: `tests/integration/tests/update_email_sends.rs`. More: `(never 35)` in NOTES.md.
- PICK-037, BIZ-043: a pick email goes only with the recipient's own Confirm link from `SendChecks::pick_email` (none: no email) and never logs it: `tests/integration/tests/business_notices.rs` (`t994_*`).
- PICK-030: a `CONVERSATION_TEMPLATES` email goes only to the homeowner's conversation address; with none it is dropped, never sent to the contact email; other homeowner emails keep the contact email: `tests/integration/tests/conversation_email_send.rs`.

## Detail
`app/messaging/NOTES.md`: one entry per line, `- [REQUIREMENT-IDS] (section) text`; grep it by ID, file or word (`grep -n 'FEE-039' app/messaging/NOTES.md`), never read it whole; append yours, one line each (`docs/code-docs.md` section 2).
