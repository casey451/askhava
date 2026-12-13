# askhava-businesses: business accounts and the records matching reads

## Purpose
The layer-4 crate that holds each business account (`docs/architecture.md` section 3). T041 built the account status and its moves, the towns, the job-type checklist within the license, the overflow switch, the Spanish tick, the business-reported insurance answer and the after-hours tick with the night count (D-112).

## Never break
- Every identity code goes to a record contact the caller read from `licensing`, never a typed one, and never by voice: `RecordContacts` has no typed field and `send_code` uses only `CodeChannel::Sms` and `Email` (`tests/integration/tests/identity_chain.rs::td_biz_01_code_and_match_activate_without_approval`). More: `(never 1)` in NOTES.md.
- No Stripe call inside the sign-up transaction (R11); More: `(never 2)` in NOTES.md.
- `businesses.terms_acceptance` is append-only for `askhava_app`: `td_terms_08_business_terms_acceptance_is_stored`. TERMS-033 (T232): a Confirm press stores one `confirm_page` row per pick with the assent line the page shows, in the caller's transaction; More: `(never 3)` in NOTES.md.
- A status moves only through `status::next`: `src/tests/account_status.rs::td_biz_02_each_status_reachable_only_by_its_rules`. Casey's approval alone never activates (BIZ-003): `src/tests/account_status.rs::td_biz_02_owner_approval_alone_never_activates`. More: `(never 4)` in NOTES.md.
- A paused or unticked business never counts at night: `src/tests/account_status.rs::night_count_counts_active_after_hours_businesses`.
- Own quiet times never widen the window, in code and in the table: `src/tests/own_quiet_times.rs::td_qh_03_own_quiet_times_only_narrow_the_window`, `td_qh_03_the_table_refuses_a_wider_window`.
- A business never resumes itself from a pause it did not choose, also after a rule paused it on top of its own pause: `src/tests/own_quiet_times.rs::td_biz_02_business_pauses_and_resumes_itself`, `td_biz_02_a_rule_pause_replaces_a_self_pause`. More: `(never 7)` in NOTES.md.
- A business row is never deleted by the app: `src/tests/account_status.rs::the_app_role_cannot_delete_a_business`. BIZ-054 (T228): the reason is stored once per business (`ON CONFLICT DO NOTHING`), optional, the box only beside "Something else"; More: `(never 8)` in NOTES.md.
- LIC-043 holds only as far as the caller's `allowed` set is right: `checklist` and `set_job_types` refuse anything outside it but cannot check the set against the license (D-954); every caller must build it from the license map plus the no-license job types.
- The owner always holds both roles and is never removed: `src/tests/team.rs::td_biz_34_the_owner_always_holds_both_roles`. More: `(never 10)` in NOTES.md.
- A phone a member other than the owner links or changes is in no sender-directory lookup until the owner approves the number they were shown, and never once declined (BIZ-033, D-3081): `tests/integration/tests/phone_approval.rs` (TD-BIZ-52).
- Known gaps (D-963): a member who loses "Confirm and billing" keeps the phones it linked; audit rows name the business, not the acting member; no task sends BIZ-023's owner email yet.
- A Busy end task resumes only a business still self-paused from that same pause (`status_changed_at` in its payload), never after a Resume, a new pause or a rule's pause (BIZ-028, D-3890): `tests/integration/tests/busy_for.rs`.
- A team member row is never deleted by the app: `src/tests/team.rs::the_app_role_cannot_delete_a_team_member`.
- No contact value in any table, audit row or error (PRIV-001, PRIV-028); contacts live in `privacy`. No customer-visible line here writes the brand (T293, D-1932, D-2392, D-2393): the consent, welcome, STOP, recruiting, waitlist, fee-box, complaint, phone-link, About us and returned-address lines read `core::api::brand()` (a text opens `<short_name>:`, Spanish names from `es`; Guarded by `tests/docs/test_brand_literals.py`. More: `(never 13)` in NOTES.md.
- A changed number gets no text until a box is ticked for it, and a box shown for an earlier number is refused (CON-019, D-4039): `tests/integration/tests/phone_change_consent.rs` (TD-CON-35).
- The consent box is never pre-ticked and no call consent can be stored: `tests/integration/tests/business_consent.rs::td_con_08_box_starts_unticked_and_names_each_channel`, `td_con_08_consent_is_stored_with_version_and_time`.
- A business STOP never pauses the account: `td_con_08_business_stop_stops_texts_only`. A changed notice address gets nothing until verified and the old address is told: `tests/security/tests/notice_addresses.rs`. More: `(never 15)` in NOTES.md.
- Known gap (D-1846): a sign-up with no `mailbox_check` row is not held; the sign-up route must call `start_signup_check` first.
- Backups and the release: `tests/security/tests/backup_address.rs` (TD-BIZ-19, TD-SEC-17); More: `(never 17)` in NOTES.md.
- Known gaps (D-1715, D-3186): the card sender checks `may_get_cards` (T251's `quotes::card_pool`), business text sends do not yet check `may_text`, and without a Resend key the composition registers the welcome and STOP handlers with no mailer, and no phone digits are readable, so those tasks retry and no activated business gets cards until its welcome went (T490). Guarded by `tests/integration/tests/business_consent_wiring.rs`. More: `(never 18)` in NOTES.md.
- `signup_mailbox` answers the mailbox `sign_up` stored and refuses an unknown sign-up: `tests/integration/tests/signup_mail_paths.rs` (T468).
- `signup_progress` writes nothing, takes no lock or code try, and its `SignupProgress` carries only step, `code_done` and `email_verified` (PRIV-016): `tests/integration/tests/signup_progress.rs` (T485).
- `join_facts` joins a business on its sign-up submit time and its sign-up trades only, never activation or a later checklist tick (FEE-010, D-152, D-3779): `tests/integration/tests/join_dates.rs`.
- `link_pending_phone` approves only the owner's phone; a "Confirm and billing" member's waits with the owner's email queued, and anyone else links nothing (CALL-012, BIZ-033, D-3675): `tests/integration/tests/link_by_action.rs`.
- PICK-024, D-6238: `lock_member_seat` share-locks the member row last (lock order pick, payment, job, member) and answers only a current member, so a removal or demotion waits on a released re-view: `tests/integration/tests/vault_release_races.rs` (`v05_*`).
- BIZ-051, D-6346: `may_text` refuses a business that left (`removed`), also for a text queued before it left: `tests/integration/tests/left_business_notice_gates.rs`.
- INT-047, BIZ-053, D-7203: only an active `businesses.source_code` row is ever recorded or echoed as a `g` source; anything else is `web`, and codes are generated, never typed: `tests/integration/tests/webchat_w07_source_code.rs`.

## Detail
Everything else about this crate (what it owns, the code behind each requirement ID, change recipes, the tests that guard it, decisions and history) is in `app/businesses/NOTES.md`, one entry per line, each starting with its requirement IDs. Grep it by requirement ID, file or word (`grep -n 'FEE-039' app/businesses/NOTES.md`); never read it whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).
