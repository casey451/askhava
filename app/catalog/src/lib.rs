//! What the service offers (`laftly-catalog`, layer 2): trades, license rules, fee rules and switches.
//!
//! It loads the reviewed file `docs/catalog/categories.yaml` into its own tables and answers which
//! categories are on. Other crates use only [`api`].
//! Requirements: AI-017, CARD-010, LIC-001, LIC-002, LIC-003, LIC-004, LIC-005.

pub mod api;
mod category_list;
mod loader;
mod markets;
mod models;
mod photo_asks;
mod question_bank;
mod restricted_words;
mod service;

#[cfg(test)]
mod tests;
