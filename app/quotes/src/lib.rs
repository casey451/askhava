//! Who gets each job card, the cards themselves, and the quotes (`laftly-quotes`, layer 5).
//!
//! A card goes to every business that serves the town, holds the license the work needs and does
//! that kind of job, with no cap. `rules` decides and `card_pool` reads what it needs. `cards`
//! builds the card and `gate` makes the last check that it tells nobody who the homeowner is.
//! `intake` takes in quotes, and `quote_card` is how both sides see one. Other crates use only
//! [`api`].
//! Requirements: AI-016, CARD-001, CARD-002, CARD-003, CARD-005, CARD-006, CARD-007, CARD-008,
//! CARD-009, CARD-013, CARD-014, CARD-023, JOB-025, LIC-035, PICK-001, PICK-002, PICK-003,
//! PICK-004, PICK-005, PICK-007, PICK-040, PICK-041, PICK-044, PICK-051, PICK-052, PICK-053,
//! PRIV-006, REC-010, TXT-016, TXT-017, TXT-031, TXT-032, TXT-033, TXT-040, TXT-042, WORD-011.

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
mod price_words;
mod quote_card;
mod quote_facts;
mod quote_rules;
mod rules;
mod scorecard_inputs;
mod service;
mod split_domain;
mod stored_prices;
mod update_texts;
mod withdrawn_quotes;

#[cfg(test)]
mod tests;
