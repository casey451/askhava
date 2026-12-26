//! Which business may receive a card on its licenses (`laftly-licensing`, layer 3).
//!
//! Three kinds of rule meet here: state contractor licenses, other agencies' licenses, and work
//! that needs none. The licenses come from public lists fetched every day. Start with `rules` for
//! the decision, `class_map` for what each license covers, `handyman` for the handyman limits and
//! `daily_lists` for the daily run. Other crates use only [`api`].
//! Requirements: AI-012, BIZ-002, BIZ-016, BIZ-050, CARD-015, LIC-006, LIC-007, LIC-008, LIC-009,
//! LIC-010, LIC-011, LIC-012, LIC-013, LIC-014, LIC-015, LIC-016, LIC-019, LIC-020, LIC-021,
//! LIC-022, LIC-023, LIC-024, LIC-025, LIC-026, LIC-027, LIC-028, LIC-029, LIC-030, LIC-031,
//! LIC-032, LIC-034, LIC-035, LIC-036, LIC-037, LIC-038, LIC-039, LIC-043, LIC-044, LIC-045,
//! LIC-046, LIC-047, LIC-048, WORD-016.

pub mod api;
mod card_facts;
mod city_list;
mod class_changes;
mod class_map;
mod daily_lists;
mod garage_door;
mod handlers;
mod handyman;
mod holder;
mod imports;
mod lines;
mod models;
mod own_record;
mod pest_report;
mod rules;
mod service;

#[cfg(test)]
mod tests;
