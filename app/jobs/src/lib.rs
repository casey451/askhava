//! A job's life from request to finish (`laftly-jobs`, layer 4).
//!
//! Every job has one of twelve statuses and moves only along the arrows in `docs/architecture.md`
//! section 6. Each move writes its history row, its audit row and the next timer in one
//! transaction. Other crates use only [`api`].
//! Requirements: JOB-001, JOB-002, JOB-003, JOB-005, JOB-006.

pub mod api;
mod business_numbers;
mod emergency_mark;
mod feedback_of_job;
mod feedback_purge;
mod final_event;
mod flag_inputs;
mod followups;
mod handlers;
mod job_facts;
mod job_lookup;
mod line_close;
mod models;
mod payment_wait;
mod purge_events;
mod quote_token;
mod report_facts;
mod request_counts;
mod rules;
mod scorecard_inputs;
mod service;
mod status;
mod timer_backstop;

#[cfg(test)]
mod tests;
