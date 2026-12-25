//! Messaging (`laftly-messaging`, layer 3): the text templates, quiet hours and the outbox, so far
//! (TXT-001 to TXT-013, TXT-039, BIZ-018, WORD-008, QH-001 to QH-009, TXT-025).
//!
//! `messaging` builds every text from a fixed English or Spanish template chosen by ID and language.
//! Other crates reach it only through [`api`]. Quiet hours (`rules`) decide when a text or business email may go.
//! Every text goes through the outbox (`service`, `models`) under a derived idempotency key, never
//! to a past customer who has not written first (TXT-009, TXT-011); the sender directory maps
//! business phones to their business (D-492). Twilio's inbound and status webhooks are recorded
//! once per message ID (`handlers`, TXT-012) and every text's delivery status is kept (TXT-013).
//! Opt-outs (`optout`, CON-008 to CON-017, CON-030, CON-035): the rules' detector, the one
//! suppression list every revocation channel feeds, and the checked send every text goes through.
//! The HELP, INFO and AYUDA reply (`keywords`, CON-018) is queued for any number, listed or not.
//! Failed texts are retried and then emailed, shown in the portal or turned into a call-back
//! (`retries`, TXT-014, TXT-015); every email goes once through the email outbox inside the
//! SEC-028 layout, and bulk email waits above the daily limit's share (`email`, OPS-038). Every charge's receipt email (`receipt_email`, FEE-031) goes through
//! that same outbox. Every business notice goes by the business's chosen channels
//! (`business_notices`, BIZ-019, TXT-035 to TXT-037, QH-005). The outbox is the message log, and a
//! daily task cuts any body still kept 30 days on (`retention`, TXT-019, TXT-020).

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
