//! Holds every text and email the product sends, and the rules on when one may go.
//!
//! A text starts from a fixed template (`templates`), is stored once in the outbox (`service`) and
//! goes out through `outbox_sender`, which checks quiet hours (`rules`) and the suppression list
//! (`optout`) again at that moment. Failed texts are retried, then emailed (`retries`). Every email
//! goes through `email`.
//! Never send to a number on the suppression list, and never call a provider from another crate.
//! Other crates call [`api`] only. `MAP.md` says what each file holds, and `docs/architecture.md`
//! section 3 which layer this is.
//! Requirements: BIZ-018, BIZ-019, CON-008 to CON-017, CON-018, CON-030, CON-035, FEE-031, OPS-038,
//! QH-001 to QH-005, QH-006 to QH-009, SEC-028, TXT-001 to TXT-009, TXT-010, TXT-011, TXT-012,
//! TXT-013, TXT-014, TXT-015, TXT-019, TXT-020, TXT-025, TXT-035 to TXT-037, TXT-039, WORD-008.

mod accepted_quote_email;
mod alert_contact;
mod alert_emails;
pub mod api;
mod business_eligibility;
mod business_notices;
mod checkin_email;
mod consent_alerts;
mod consent_purge;
mod contact_records;
mod coverage_email;
mod email;
mod email_due;
mod email_timing;
mod handlers;
mod health_figures;
mod held_messages;
mod help_answers;
mod help_requests;
mod keywords;
mod mailbox_code_mail;
mod missed_cards;
mod mode;
mod mode_state;
mod models;
mod open_cards_digest;
mod optout;
mod optout_email;
mod optout_link;
mod optout_records;
mod outbox_sender;
mod purge;
mod quote_text_sent;
mod receipt_email;
mod replay_sent;
mod retention;
mod retries;
mod rules;
mod safety_timing;
mod scorecard_inputs;
mod send_cleanup;
mod send_window;
mod sender_held;
mod sender_pending;
mod service;
mod signin_mail;
mod spanish_switch;
mod status;
mod suppression_backlog;
mod suppression_recovery;
mod suppression_rekey;
mod suppression_versions;
mod templates;
mod update_emails;

#[cfg(test)]
mod tests;
