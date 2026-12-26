//! What every other crate needs and none of them owns (`laftly-core`, layer 0).
//!
//! Settings, the database, the clock, derived IDs, the task queue, rate limits and the one way to
//! read text. Any crate may call it, and it calls no other crate (`docs/architecture.md` section
//! 5). Other crates use only [`api`].
//! Requirements: SEC-029.

pub mod api;
mod brand;
mod clock;
mod db;
mod db_metrics;
mod homeowner_terms;
mod ids;
mod logging;
mod money;
mod queue_health;
mod rate_limit;
mod settings;
mod spoken_numbers;
mod task_queries;
mod tasks;
mod test_control;
#[cfg(test)]
mod tests;
mod text_fold;
mod web_host;
mod webhooks;
