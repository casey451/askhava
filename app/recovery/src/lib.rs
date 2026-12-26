//! Backups, and getting back from one (`laftly-recovery`, layer 8).
//!
//! `backup` makes the nightly encrypted export. `restore` restores a fresh dump into a throwaway
//! database once a month, to prove that it works. After a real restore, `replay` rebuilds the texts
//! and charges the backup missed from Twilio's and Stripe's own records, and sends and charges
//! nothing. `service` is the drill that does a restore and a replay together. Other crates use only
//! [`api`].
//! Requirements: OPS-013, OPS-015, OPS-016, OPS-017, OPS-018, OPS-019, OPS-051, PRIV-018, PRIV-024,
//! PRIV-029.

pub mod api;
mod backup;
mod models;
mod replay;
mod restore;
mod service;
#[cfg(test)]
mod tests;
