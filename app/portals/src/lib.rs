//! The homeowner, business and owner portals, and the web security every page shares.
//!
//! `MAP.md` lists the files; `server` serves the pages. Never break: other crates reach this one
//! only through [`api`], and every page extends `app/site/templates/base.html` (see `askama.toml`).
//! Requirements: SEC-004, SEC-005, SEC-007, SEC-008, SEC-009, SEC-011, SEC-012, SEC-013, SEC-014,
//! SEC-019, SEC-020, SEC-025, SEC-026, SEC-034, SEC-040, SEC-042, SEC-043, SEC-044, SEC-046,
//! SEC-048, PICK-006, PICK-008, PICK-012, PICK-016, PICK-017, PICK-018, PICK-021, PICK-039,
//! PICK-040, PICK-045, PICK-054, PICK-055, WORD-005, A11Y-010, A11Y-014, A11Y-016, A11Y-023,
//! A11Y-033, FEE-014, FEE-031, FEE-045, FEE-053, CON-029, BIZ-024, BIZ-026, BIZ-028, BIZ-030,
//! BIZ-031, BIZ-032, BIZ-038, BIZ-042, LIC-047, WEB-024, JOB-017, PRIV-012, PRIV-021, PRIV-031.

mod action_links;
mod address_changes;
pub mod api;
mod business_actions;
mod business_auth;
mod business_left;
mod business_portal;
mod business_signup;
mod challenge_purge;
mod checkin;
mod code_challenge;
mod confirm_moves;
mod confirm_pay;
mod confirm_waiver;
mod contact_records;
mod data_download;
mod data_request_link;
mod digest_flags;
mod email_check;
mod emergency_switch_page;
mod feedback;
mod guarded_changes;
mod health_page;
mod help;
mod homeowner_portal;
mod intake_report;
mod job_release;
mod job_types_page;
mod limits;
mod models;
mod money_view;
mod moved_link;
mod not_a_fit;
mod notice_log;
mod notice_query;
mod notice_settings;
mod owner_ai_switch;
mod owner_auth;
mod owner_complaint;
mod owner_digest_page;
mod owner_factors;
mod owner_help;
mod owner_password;
mod owner_portal;
mod owner_recovery;
mod owner_release;
mod owner_reset;
mod owner_step_up_page;
mod owner_totp;
mod phone_approval;
mod photo_upload;
mod pick_code_words;
mod pick_flow;
mod quote_cards;
mod quote_page;
mod receipts_page;
mod refused_page;
mod scorecard;
mod scorecard_lines;
mod scorecard_panels;
mod security;
mod session;
mod signin_refusal;
mod status;
mod step_up_page;
mod team_page;
#[cfg(test)]
mod tests;
mod text_consent_page;
mod update_channel;
