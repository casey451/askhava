//! Intake (`laftly-intake`, layer 7): inbound requests, conversation state and homeowner consent
//! (docs/architecture.md section 3).
//!
//! T038 built the first reply: the consent text first on every path, after the 911 text on a
//! 911-list match, never asking for a reply and never sent twice for one request (CON-001 to
//! CON-004, CON-026, CON-027, CON-031), and the `intake` tables later tasks fill (D-492, D-493).
//! T152 added the one INT-004 911 text's words, quiet-hours kind and 5-minute check (D-436).
//! T039 added the 911-list stem matcher on every message, the SAFE hold, the INT-037 question,
//! "How soon?", the INT-033 night count and the emergency-or-regular choice and release.
//! T042 added the keyword second opinion, the trade question and its word answers, the INT-010
//! after-window word share and INT-032's two-trade detection (`matching`).
//! T048 added the no-reply reminder and close, the LIST reply and the call-back clock
//! (INT-019, INT-021, INT-023, `handlers`).
//! T049 added closing at the homeowner's word: CLOSE, the close button, cancel intent and "Close
//! which?" (JOB-018 to JOB-023, `closing`).
//! T156 added the question set one question at a time, routing confidence and the golden run
//! (`question_bank`, `routing_confidence`, `golden_run`).
//! T208 added the card approval step: the card shown, EDIT or SEND, the auto-send (`summary_step`).
//! T240 added the sender of `jobs`' homeowner job texts (JOB-010 to JOB-012, TXT-042, `job_texts`).
//! T241 added the dispatcher of a reply inside an open request: LIST, then `hear` and
//! `receive_text` (`replies`, D-999).
//! T089 added the rate limits on new requests and the shared limit check (`limits`, SEC-014,
//! SEC-015, SEC-040).
//! T330 added the opt-out event's handler: a CANCEL's waiting picks withdrawn and the CON-028
//! "still open" email (`opted_out_live`).
//! Other crates reach it only through [`api`].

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
mod not_covered_counts;
mod opted_out_live;
mod order;
mod order_dispatch;
mod photos;
mod picture_text;
mod purge;
mod question_bank;
mod quote_updates;
mod refusal_inputs;
mod replies;
mod reply_words;
mod request_wait;
mod resubscribe;
mod routing;
mod routing_confidence;
mod rules;
mod safe_again;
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
