//! The vault for contact details, and the scrubber that removes them from text (`laftly-privacy`).
//!
//! Every homeowner contact field is kept here only, each sealed on its own, and every other record
//! refers to it by ID. This is layer 2. Other crates use only [`api`], and reading a detail leaves
//! an audit row. Only `reader` sees a homeowner's raw words, and only `scrub` makes `ScrubbedText`,
//! the one kind of text the AI crate accepts (`docs/architecture.md` section 4, rule 4).
//! Requirements: AI-002, AI-003, AI-004, AI-020, PRIV-001, PRIV-002, PRIV-003, PRIV-004, PRIV-024,
//! PRIV-026, SEC-030, SEC-046, SEC-047.

pub mod api;
mod business_contacts;
mod consent_phone;
mod contact_fields;
mod conversation_email;
mod handlers;
mod media_fetch;
mod message_body;
mod models;
mod photo_generation;
mod photos;
mod purge;
mod readback_reader;
mod reader;
mod released_reader;
mod rotation_backlog;
mod scrub;
mod scrub_context;
mod suppression_phone;
mod typed_contact;
mod update_email;
mod vault;

#[cfg(test)]
mod tests;
