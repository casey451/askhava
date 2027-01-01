//! Holds the homeowner's pick and everything after it, up to the release and its follow-up.
//!
//! A homeowner picks on the quote page with a code, or by texting "<number> YES". The business then
//! has a Confirm window. On payment, or a $0 decision, `release` shows it the homeowner's details,
//! once. A pick that ends any other way moves to the homeowner's backup or back to Quotes ready.
//! Other crates call [`api`] only. `MAP.md` says what each file holds.
//! Never show a homeowner's details without a `ReleaseProof`, which only `payments` can make.
//! Requirements: BIZ-014, BIZ-033, BIZ-034, BIZ-044, CALL-001, CARD-022, CON-029, FEE-020, FEE-022,
//! FEE-050, FEE-052, JOB-013, JOB-027, PICK-013 to PICK-016, PICK-019, PICK-020, PICK-022 to
//! PICK-024, PICK-026, PICK-027, PICK-029, PICK-030, PICK-031, PICK-032, PICK-033 to PICK-035,
//! PICK-036, PICK-037, PICK-038, PICK-043, PICK-044, PICK-046, PICK-047, PICK-048, PICK-049,
//! PICK-050, PICK-055, PICK-056, PRIV-005, PRIV-020, TXT-026, TXT-030.

mod address_wait_check;
mod aftermath;
pub mod api;
mod auto_confirm;
mod backup_choice;
mod business_left;
mod business_numbers;
mod cancel_refund;
mod cant_take;
mod confirm;
mod confirm_refused;
mod confirm_reminders;
mod connect;
mod contact_choice;
mod contact_records;
mod digest_counts;
mod dispute_steps;
mod email_code;
mod emergency_emails;
mod fee_review;
mod fee_shown;
mod final_status_end;
mod flag_inputs;
mod handlers;
mod missed_cards_run;
mod models;
mod money_notices;
mod open_cards_email;
mod open_cards_run;
mod pick_ended;
mod pick_withdrawn;
mod portal_picks;
mod press_end;
mod release;
mod release_resend;
mod released_view;
mod reminder_run;
mod rules;
mod scorecard_inputs;
mod service;
mod settle;
mod settled_pick;
mod share_consent;
mod status;
mod unreachable_refund;
mod unreachable_steps;

#[cfg(test)]
mod tests;
