//! Holds each business's account: sign-up, license standing, team, settings and complaints.
//! A business signs up (`signup`), proves who it is with a code sent to a public record
//! (`identity`), and ticks the work it does (`capability`). Its `status` then decides whether it
//! gets job cards. `license_standing` and `complaints` can pause it.
//! This crate stores IDs, codes, times and the business's own public name. It never stores a
//! homeowner's details, or a member's address or phone: those are in `privacy`.
//! Other crates call [`api`] only. `MAP.md` says what each file holds, and `docs/architecture.md`
//! section 3 which layer this is.
//! Requirements: BIZ-001, BIZ-002, BIZ-003, BIZ-004, BIZ-005, BIZ-006, BIZ-007, BIZ-008, BIZ-009,
//! BIZ-011, BIZ-012, BIZ-016, BIZ-017, BIZ-019 to BIZ-021, BIZ-022, BIZ-023, BIZ-029, BIZ-032,
//! BIZ-033, BIZ-042, BIZ-043, BIZ-048, BIZ-049, BIZ-050, BIZ-053, CALL-012, CARD-001, CON-019,
//! CON-020, FEE-011, LIC-019, LIC-043, PICK-041, TERMS-033.

mod about_us;
mod account_emails;
mod active_count;
pub mod api;
mod away_busy;
mod backup_address;
mod call_back_lines;
mod capability;
mod channel_preference;
mod complaint_holds;
mod complaints;
mod confirm_terms;
mod consent;
mod contact_ids;
mod contact_shapes;
mod coverage_notice;
mod current_member;
mod deliverability_check;
mod digest_counts;
mod email_verification;
mod emergency_switch;
mod holding;
mod identity;
mod job_type_offer;
mod join_date;
mod leaving;
mod license_reapply;
mod license_standing;
mod links;
mod missed_cards_switch;
mod models;
mod notice_emails;
mod open_cards_times;
mod pest_identity;
mod phone_approval;
mod problem_complaint;
mod public_name;
mod record_resume;
mod reply_link;
mod retest_run;
mod review_queue;
mod rules;
mod scorecard_inputs;
mod service;
mod service_area;
mod sign_in_lines;
mod signup;
mod signup_record;
mod signup_view;
mod status;
mod team;
mod text_lines;
mod texting_switch;

#[cfg(test)]
mod tests;
