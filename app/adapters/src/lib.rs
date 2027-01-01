//! Everything that talks to an outside vendor (`laftly-adapters`, layer 1).
//!
//! One trait per vendor, each with one HTTP client whose base URL comes from settings, so the
//! stand-in, the sandbox and the live service run the same code (`docs/architecture.md` section 7).
//! Every call that acts outside takes an [`api::IdempotencyKey`]. A link that a person or vendor
//! supplied is fetched only through [`api::fetch_untrusted`]. Other crates use only [`api`].
//! Requirements: CALL-017, SEC-018, SEC-032, SEC-041.

mod ai;
pub mod api;
mod base;
mod card_detach;
mod config;
mod email;
mod intent_list;
mod letters;
mod license_sources;
mod payments;
mod refusal;
mod resend_config;
mod signatures;
mod sms;
mod sms_list;
mod storage;
#[cfg(test)]
mod tests;
mod verify;
mod voice;
mod web_link;
