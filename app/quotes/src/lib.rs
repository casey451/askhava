//! Quotes (`laftly-quotes`, layer 5): who receives each job card, the cards and the quotes
//! (`docs/architecture.md` section 3).
//!
//! T044 added the matching: a card goes to every active, verified business serving one of the
//! job's Arizona offer towns whose licenses cover every candidate job type as the license map says
//! and which ticked one of them, with no cap (CARD-001 to CARD-003, LIC-035), in `models`, `rules`
//! and `service`.
//!
//! T045 added the anonymous card and the final plain-code gate (CARD-005 to CARD-009, PRIV-006)
//! in `cards` and `gate`.
//!
//! T046 added quote intake: the 24-hour window, the checked quote and its bounces, the stored
//! record (PICK-001, PICK-002, PICK-007) in `intake`, and the every-window-ended check that hands
//! the counts to `jobs` (TXT-042, JOB-025) in `handlers`.
//!
//! T186 added the quote card in `quote_card`: the business's name, license lines, the quote facts
//! in order, its own words beside any checked summary, the after-hours line, the same for the
//! homeowner and the business's preview (PICK-003 to PICK-005, PICK-040, PICK-041, PICK-044).
//!
//! T047 added the homeowner quote texts in `notify`: the first-quote text, the 3-hour update gap, the
//! LIST text and the cards-out text (TXT-016, TXT-017, TXT-031 to TXT-033, WORD-011).
//!
//! T213 added the business job page's data in `job_page` (the approved card, every answer, later
//! details, the sent and quote counts, CARD-023) and the TXT-040 short-text check on the homeowner
//! update templates in `update_texts`.
//!
//! T091 added card photos in `photos`: a card photo is a screened copy of a cleaned photo the
//! homeowner confirmed, AI-screened twice only after zero retention (AI-016, CARD-013, CARD-014).
//!
//! T164 added one quote format per job type and the form's price fields in `formats`, the notes
//! check in `notes`, and the locked edit and withdrawal in `edit_withdraw` (PICK-051 to PICK-053,
//! REC-010).
//!
//! T406 added `quote_facts`: a quote's PICK-040 facts stored with it (`quotes.quote_facts`), read
//! back for its card and for the quote form's "Same as last time" pre-fill (PICK-040, PICK-051).
//!
//! Other crates reach it only through [`api`].

pub mod api;
mod auto_confirm_box;
mod business_left;
mod business_numbers;
mod capability_match;
mod card_notices;
mod card_pool;
mod carded_job;
mod cards;
mod count_update;
mod edit_withdraw;
mod emergency_card_notice;
mod flag_inputs;
mod formats;
mod gate;
mod handlers;
mod health_figures;
mod home_numbers;
mod intake;
mod intake_report;
mod job_page;
mod job_text;
mod late_cards;
mod models;
mod month_cards;
mod notes;
mod notify;
mod open_cards;
mod photos;
mod quote_card;
mod quote_facts;
mod quote_rules;
mod rules;
mod scorecard_inputs;
mod service;
mod split_domain;
mod update_texts;
mod withdrawn_quotes;

#[cfg(test)]
mod tests;
