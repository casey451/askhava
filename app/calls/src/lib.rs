//! Masked numbers and masked calls (`laftly-calls`, layer 5).
//!
//! After a pick is paid, both sides talk through a number from a fixed pool, so neither sees the
//! other's. The app never buys a number. When no free number is left, two jobs share one and a PIN
//! tells them apart. Calls are never recorded; each finished call is logged with who called, who
//! answered and how long it took. Lines close on a cancel, a no-show, a complaint or after 30 days.
//! The safety call and the calls to the owner are here too. Other crates use only [`api`].
//! Requirements: CALL-001, CALL-002, CALL-006, CALL-007, CALL-008, CALL-009, CALL-010, CALL-011,
//! CALL-012, CALL-013, CALL-014, CALL-015, CALL-016, CALL-017, CALL-018, CALL-019, CALL-020,
//! CALL-021, CALL-022, CALL-023, CON-035, OPS-028, QH-004, TXT-027.

pub mod api;
mod call_back;
mod close_tasks;
mod contact_records;
mod count_purge;
mod handlers;
mod lifecycle;
mod link_reply;
mod link_request;
mod models;
mod owner_calls;
mod pick_line;
mod pins;
mod routing;
mod rules;
mod safety_key_retry;
mod safety_switch;
mod scorecard_inputs;
mod service;
#[cfg(test)]
mod tests;
mod voice;
mod whos_calling;
