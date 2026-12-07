# askhava-picks: the homeowner's pick and what follows it

## Purpose
The layer-6 crate that takes the homeowner's pick and carries it to the business's Confirm, the charge and the release (`docs/architecture.md` section 3).

## Never break
- PICK-029, D-6325: the stored attempt channel and keyed destination must match before a try or Verify check; replacement requires a fresh email send: `tests/integration/tests/pick_code_by_email.rs::td_pick_13_replaced_address_does_not_retarget_check`.
- Refused at exactly 10:00, cooldown after the fifth wrong try, paste reads: `src/tests/pick_code_rules.rs`, `tests/security/tests/pick_code.rs::td_pick_06_*`.
- Voice only on the tap and never at night from another session; every cap holds; one alert a day; no number stored: `pick_code.rs::pick_055_*`.
- No pick before the Terms line; one acceptance per text pick: `tests/integration/tests/text_pick.rs::td_pick_40_*`.
- Another phone gets nothing; two jobs ask which: `text_pick.rs::td_pick_07_*`.
- A second YES replaces and tells the first business, but never after the business confirmed; confirmed and status replies: `text_pick.rs::td_pick_14_*`.
- CANCEL withdraws the waiting pick, keeps the status, blocks new picks: `text_pick.rs::td_con_12_*`.
- A withdrawn pick tells its owner and "Confirm and billing" members once, never a cards-only member: `withdrawn_optout_safety.rs::td_pick_55_*`.
- Every new pick stores exactly one fee in its own transaction, and a pick whose fee can't be fixed stores nothing: `tests/integration/tests/fee_fixed_at_pick.rs` (TD-FEE-48).
- A page re-pick replaces the waiting one with its notice and no charge; the waiting quote again stores nothing; Guarded by `tests/integration/tests/page_pick.rs`. More: `(never 9)` in NOTES.md.
- The window, its stale-timer fence, a repeated send restarting nothing, a held notice expiring a dead pick and the license checks: `tests/integration/tests/confirm_window.rs::td_pick_09_*`; More: `(never 10)` in NOTES.md.
- Each other quoter told once, never an amount or a name; Guarded by `tests/integration/tests/pick_aftermath.rs`. More: `(never 11)` in NOTES.md.
- The released view's refusal rule: `src/tests/released_view.rs`; More: `(never 12)` in NOTES.md.
- PICK-018, PRIV-001, D-3457: `picks.contact_choice` holds the choice word and IDs only, never an email; a pick with no row releases as a masked call: `tests/integration/tests/pick_contact_choice.rs`.
- Details only on a proof, once, never the phone, no detail in the notice: `src/tests/prop_release_only_paid.rs`, `tests/security/tests/no_phone_released.rs`. More: `(never 14)` in NOTES.md.
- An emailed code keeps the limits, a quote-page address never gets one, an opted-out YES queues no text and picks only after the Terms line: `tests/integration/tests/email_pick_code.rs`.
- Refund and close once, never on a failed or blocked refund, a half-finished run finished; email YES stops them; Guarded by `tests/integration/tests/unreachable_refund.rs`. More: `(never 16)` in NOTES.md.
- Unreachable-business steps queued once per release; Guarded by `tests/integration/tests/unreachable_steps.rs`. More: `(never 17)` in NOTES.md.
- A lapse, refusal or payments end moves to a backup once; Guarded by `tests/integration/tests/backup_choice.rs`. More: `(never 18)` in NOTES.md.
- PICK-022, FEE-052, D-2627: the release claim and the fraud end lock the pick row first; Guarded by `tests/integration/tests/release_fraud_race.rs`. More: `(never 19)` in NOTES.md.
- FEE-050, D-2204: `picks.dispute_opened` marks a dispute only with its proofs, once: `tests/integration/tests/dispute_submit.rs` (TD-FEE-51). More: `(never 21)` in NOTES.md.
- FEE-045, D-2331: the fee's facts come from the job's latest `job_facts` row, never the defaults: `tests/integration/tests/fee_facts_at_pick.rs` (TD-FEE-62). More: `(never 22)` in NOTES.md.
- PICK-053: `tier_and_visit_pick`
- BIZ-025, D-3790: `pick_numbers` counts one business's own picks only: `tests/integration/tests/business_numbers.rs`. More: `(never 23)` in NOTES.md.
- PICK-008, D-2912: `place` ends the waiting pick, then locks the job; a withdrawn quote rolls back: `tests/integration/tests/pick_bound_business.rs`. More: `(never 24)` in NOTES.md.
- PICK-008, D-3999: a pick is bound to its business by `business_id`: `pick_bound_business.rs::td_pick_60_*`. More: `(never 25)` in NOTES.md.
- PICK-019, PICK-044, D-3750: a Confirm window's end lapses once: `tests/integration/tests/confirm_window_lapse.rs`. More: `(never 26)` in NOTES.md.
- PICK-047, PICK-046, D-3750: one moved or lapsed event per ended pick: `tests/integration/tests/pick_moved_text.rs`. More: `(never 27)` in NOTES.md.
- JOB-014, D-4349: `settle` connects before the release's claim; a held pick never ends: `tests/integration/tests/connect_moves.rs` (TD-JOB-18). More: `(never 28)` in NOTES.md.
- FEE-052, D-5888: an unreleased fraud refund ends a waiting or `paid` pick once: `tests/integration/tests/fraud_end_real_states.rs`. More: `(never 29)` in NOTES.md.
- PICK-022, CALL-009, D-6335: one lock order (pick first): `tests/integration/tests/vault_release_races.rs`. More: `(never 20)` in NOTES.md.
- PICK-045, D-6737: one Done notice per new served non-emergency page pick, only while still waiting: `app/server/tests/page_pick_done_text.rs`.

## Detail
Everything else about this crate (what it owns, the code behind each requirement ID, change recipes, the tests that guard it, decisions and history) is in `app/picks/NOTES.md`, one entry per line, each starting with its requirement IDs. Grep it by requirement ID, file or word (`grep -n 'FEE-039' app/picks/NOTES.md`); never read it whole. Add your own entries at its end, one line each (`docs/code-docs.md` section 2).
