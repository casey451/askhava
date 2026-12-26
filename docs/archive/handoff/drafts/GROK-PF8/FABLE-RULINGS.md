# Fable's rulings on GROK-PF8 (December 6, 2026, about 23:45Z)

T579-1 is already applied (D-6764, in #1889).

Fable spot-checked each BLOCKER on main:
- **T942-1, verified.** One addition: `seeded` runs before the quote submit (`confirm_press_moves.rs:601-603`), so the Inactive seed also breaks at submit.
- **T578-1, verified.** One addition: T685 and T537 also own `app/messaging/src/email.rs`, and neither is ordered against T578.
- **T575-1 and T575-2, verified.**

## Rulings

1. **T942 Pending accounts: (a).** Replace the D-6753 clause with: "refuse only on stored contrary evidence: account row Paused, Removed, Needs review or Waitlist; paused attestation; removed class or holder. A Pending or missing row and the latest stored check are not refused at submit or selection; Confirm keeps `account_confirms` and D-4897, and the live lookup is T943's." No new files.
2. **Auto-confirm fixture: a new harness task, T631, not T942.** T942 is a build task, and the file belongs to T343, T209, T352 and T813.
   - T631 owns `tests/integration/tests/auto_confirm.rs` (1 file, 80 lines); deps T126 and T813.
   - Goal: "the `signed_in` business gets an Active account and one fresh Active `roc` `licensing.license_check` row; no assertion changes; passes on main."
   - T942's deps gain T631.
3. **T578's address: (b), a new build task, T632.** T578 is already at its 600-line cap.
   - T632 owns `app/privacy/src/conversation_email.rs`, `app/privacy/src/models.rs`, `app/messaging/src/email.rs` and a new `tests/integration/tests/conversation_email_send.rs` (4 files, 300 lines).
   - Deps: T126, T862, T924, T816, T685, T537.
   - Goal: "a send-time reader of `privacy.conversation_email` under a new `(Messaging, Send)` grant, and an `EmailTo` arm routing to it; no address drops the email with an IDs-only audit row; never `privacy.contact.email`."
   - T578's and T947's deps each gain T632.
   - In T578's goal, "as `optout_email.rs` does" becomes "through T632's reader (`privacy.conversation_email`), never `privacy.contact.email`".
4. **The no-source rule: (b).** Paste into D-6753, T943, T575 and T576: "No source composed means no lookup; the stored-only rules apply. Unknown comes only from a failed lookup; without a fresh daily Active the pick waits: no pick, fee, notice or charge stored."
   - T943's acceptance adds: "the production builder always composes the source from `settings.license_base_url()`; one test drives the production-composed app and sees the lookup."
   - **Retire T574** and remove it from T237's deps. Confirm's stored-only D-4897 check stays the backstop, so no charge can follow an unchecked pick.
5. **T575's transaction: (a), without a static.** T575 also owns `app/server/src/inbound_text.rs` (6 files, 600 lines).
   - Goal: "`inbound` reads the candidate pick on its own connection, makes the one lookup before `in_transaction`, and passes the outcome value into intake. The source arrives as an optional request extension layered in `lib.rs`: no new `Webhooks` field, no process-wide static. Intake never names `LicenseSource`."
   - Keep "no lookup runs inside a transaction". Drop the "PLAN GAP: before claim" fixture sentence.
6. **Text-pick fixtures:** moot under ruling 4. Neither file changes.
7. **Wrote-again: (b), made concrete.** T578 also owns `app/messaging/src/optout_email.rs` (8 files).
   - Goal: "the wrote-again task is queued exactly as today. Its handler skips, with an IDs-only audit row, when a pick-email task exists for the same inbox row and she has a conversation address; with no address it runs as today and the pick-email task sends nothing."
   - Replace "With no conversation address nothing is sent" to match. `opted_out_pick_route` stays unchanged.
8. **T576's Inactive vector: (a).** "Inactive: the promoted pick ends ineligible (PICK-020), with no charge and no pick email after the end. The committed fee row and `pick_made` task are expected; the goal wins over the draft." Also add: "Unknown without a fresh daily Active, no source, a mode needing no ROC, or no bound ROC number keeps the pick."
9. **T943's order:** moot, since T574 is retired.
10. **Template files:** add T578 to T577's deps.

## MINORs

- **Apply as Grok proposes:** T942-3, T943-2, T943-4, T575-4, T576-3, T577-2, T577-3, T577-4, T578-4.
- **T578-3:** use the table-free signed token.
- **T577-1:** take the first option (one `{brand_short}:` key per link, `{link}` only).
- **T575-6:** no reply (the existing `None`).
- **Skip:** T574-1 to T574-3 (retired); T575-3 (superseded by ruling 5); T943-3, T575-5, T576-2 and T576-4 (covered by rulings 4 and 8).

Run `validate_tasks.py` after filing; T632's deps and T577's new dep on T578 were not cycle-checked.
