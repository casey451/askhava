//! Holds the introduction fee, every Stripe charge and refund, and the money ledger.
//!
//! A business pays only when it confirms a pick. `rules` works out the fee, `charge` takes it, and
//! `release_proof` makes the proof that lets `picks` show the homeowner's details. `refunds`,
//! `disputes` and the nightly `reconcile` keep the ledger equal to Stripe.
//! Money moves only through this crate, and only businesses are ever charged. Other crates call
//! [`api`] only. `MAP.md` says what each file holds, and `docs/architecture.md` section 3 which
//! layer this is.
//! Requirements: FEE-001 to FEE-004, FEE-008, FEE-009, FEE-010 to FEE-013, FEE-014, FEE-015,
//! FEE-016 to FEE-020, FEE-021, FEE-026, FEE-027, FEE-028, FEE-029, FEE-030, FEE-031, FEE-032,
//! FEE-033, FEE-036, FEE-037, FEE-038, FEE-041, FEE-042, FEE-043, FEE-045, FEE-047, FEE-048,
//! FEE-050, FEE-051, FEE-053, PICK-022, PRIV-027, SEC-030, SEC-039, SEC-049.

pub mod api;
mod card_list;
mod charge;
mod charge_rebuild;
mod charge_time;
mod dispute_http;
mod disputes;
mod fee_facts;
mod flags;
mod free_wins;
mod handlers;
mod health_figures;
mod intent_http;
mod intent_open;
mod late;
mod ledger;
mod models;
mod money_view;
mod off_session;
mod payment_hold;
mod pick_fee;
mod purge;
mod receipts;
mod reclear;
mod reconcile;
mod reconcile_http;
mod refund_rules;
mod refund_state;
mod refund_stripe;
mod refunds;
mod release_proof;
mod routes;
mod rules;
mod scorecard_inputs;
mod service;
mod status;
mod stripe_errors;
mod three_ds;

#[cfg(test)]
mod tests;
