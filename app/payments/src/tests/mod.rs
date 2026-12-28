//! In-crate tests for `laftly-payments`.

mod authorization_floor;
mod charge;
mod coverage_margin;
mod dispute_before_evidence;
mod ended_open;
mod fee_at_pick;
mod fee_tiers;
mod held_release;
mod ledger_append;
mod money_view;
mod prop_fee_props;
mod prop_ledger_matches_stripe;
mod prop_no_homeowner_charge;
mod prop_one_refund;
mod recurring;
mod refund_reread_state;
mod refund_rules;
mod release_money_back;
mod tier_edge_flag;
mod worked_examples;
