//! The audit log, the owner's alerts and the pause switches (`laftly-ops`, layer 1).
//!
//! It only records: its rows hold IDs and code names, never a contact detail, and it never sends
//! anything or reads outside its own tables. Other crates use only [`api`].
//! Requirements: JOB-005, OPS-003, OPS-010, OPS-011, PRIV-028.

mod alerts;
pub mod api;
mod audit_attempts;
mod audit_subjects;
mod contact_records;
mod delete_alert;
mod digest_rows;
mod help_keyword_of;
mod help_request_keys;
mod help_requests;
mod latest_audit;
mod models;
mod owner_alerts;
mod safe_mode;
mod scorecard_inputs;
mod service;
mod status_banner;
mod volume_check;
