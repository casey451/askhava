//! Turns a homeowner's text or web chat into a request that businesses can quote.
//!
//! It owns the request, the questions, the homeowner's consent and the job card's approval (layer
//! 7, `docs/architecture.md` section 3). Other crates reach it only through [`api`].
//! Start with `order.rs` for the order of the steps, `order_dispatch.rs` for what walks it, and
//! `service.rs` for the first reply and the 911 screen.
//! Requirements: CON-001 to CON-004, CON-026, CON-027, CON-028, CON-031, INT-004, INT-010, INT-019,
//! INT-021, INT-023, INT-032, INT-033, INT-037, JOB-010 to JOB-012, JOB-018 to JOB-023, SEC-014,
//! SEC-015, SEC-040, TXT-042.

mod accepted_quote;
mod address_wait;
mod age;
mod age_purge;
mod age_school;
mod ai_on;
mod ai_turn;
pub mod api;
mod bank_answers;
mod cards_out;
mod chat_purge;
mod check_in_replies;
mod closing;
mod consent_guard;
mod consent_purge;
mod contact_records;
mod conversation;
mod danger_line;
mod design;
mod emergency;
mod emergency_count;
mod flag_inputs;
mod golden_run;
mod handlers;
mod job_answers;
mod job_consent;
mod job_language;
mod job_texts;
mod limits;
mod link_shutoff;
mod matching;
mod models;
mod no_quotes;
mod not_covered_counts;
mod opted_out_live;
mod order;
mod order_dispatch;
mod photos;
mod picture_text;
mod purge;
mod question_bank;
mod quote_callback;
mod quote_updates;
mod refusal_inputs;
mod replies;
mod reply_disclosure;
mod reply_words;
mod request_wait;
mod resubscribe;
mod routing;
mod routing_confidence;
mod rules;
mod safe_again;
mod safety_callback;
mod safety_text;
mod scorecard_inputs;
mod service;
mod status;
mod street_words;
mod summary_step;
mod text_failed_urgency;
mod text_pick_reply;
mod trade_opinion;
mod trade_reply;
mod trade_rules;
mod trade_rules_garage;
mod web_chat;
mod web_dispatch;
mod web_update_choice;
mod web_update_store;
mod zip_step;

#[cfg(test)]
mod tests;
