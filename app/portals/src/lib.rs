//! Portals (`laftly-portals`, layer 8): the homeowner, business and owner portals and the shared
//! web security every browser-facing page uses (docs/architecture.md section 3).
//!
//! T051 built the shared web security: sessions and their `__Host-` cookies, CSRF tokens, the
//! cross-site refusal, the SEC-012 headers, `no-store` for contact and photo pages and the
//! SEC-048 security events (SEC-009, SEC-011 to SEC-013, SEC-034, SEC-042, SEC-046, SEC-048).
//! T052 built the homeowner's quote page (`quote_page`, PICK-008 to PICK-012, WORD-005, A11Y-033).
//! T055 built the pick review step and the pick result page (`pick_flow`, PICK-016, PICK-017,
//! PICK-045, PICK-054, A11Y-014); T187 its code-and-contact step (PICK-018, A11Y-010 to A11Y-016).
//! T224 built the business's Confirm review step (`confirm_pay`, PICK-021, FEE-014, FEE-045,
//! CON-029).
//! T068 built the business's "Why was I charged?" page (`receipts_page`, FEE-031, FEE-053).
//! T193 built the business sign-up screens (`business_signup`, BIZ-024, BIZ-026, BIZ-030,
//! BIZ-031, LIC-047, WEB-024).
//! T084 built business sign-in by a single-use 15-minute emailed link, the 30-day business session
//! and the signed-in business principal routes are scoped by (`business_auth`, SEC-004, SEC-019).
//! T230 built the homeowner's private feedback page after Done (`feedback`, JOB-017).
//! T086 built owner sign-in: argon2id password plus a passkey, TOTP or recovery code, 12-hour
//! sessions ending after 30 minutes idle, the 5-minute step-up, the one-time bootstrap and the
//! owner-only powers (`owner_auth`, SEC-005 to SEC-007, SEC-043, SEC-044).
//! T087 built the homeowner portal: sign-in by phone and texted code, her own record through her
//! session proof, the texts-off switch and "Download my data" with the code-checked delete or copy
//! request (`homeowner_portal`, `data_download`, SEC-008, PRIV-012, PRIV-021, PRIV-031).
//! T089 added the rate limits on sign-in links, code sends and tries, owner password tries,
//! sign-ups and quotes (`limits`, SEC-014, SEC-020, SEC-040, PICK-055).
//! T148 added the email action links for every former text keyword (`action_links`, BIZ-038,
//! SEC-025, SEC-026) and the action pages and quote form they open (`business_actions`, BIZ-028,
//! BIZ-032, PICK-006, PICK-039, PICK-040, A11Y-023).
//! T149 added the sign-up inbox check and the sample pick step screens (`email_check`, BIZ-042),
//! the steps read from `docs/copy/mail-app-steps.md`, and `business_actions::sample_pick_on_open`.
//! Portal pages extend the shared layout `app/site/templates/base.html` through `askama.toml`.
//! Other crates reach it only through [`api`].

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
