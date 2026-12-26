//! Tests that the maker of release proofs can be taken once per process.
//!
//! `server` takes [`release_mint`] once and hands it to `payments`; a second call panics. This is
//! the only test in this crate that may call it, because another caller in the same process would
//! take it first. `tests/security/ui/forge_release_proof_*.rs` show that no other crate can forge a
//! proof.
//! Test design: TD-SEC-11.
//! Requirements: SEC-030.

use sqlx::types::Uuid;

use crate::api::{ReleaseBasis, release_mint};

/// TD-SEC-11 (SEC-030, D-488): the first take mints a proof naming its pick and contact; a second
/// take in the same process panics with the expected message.
#[test]
fn the_release_mint_is_taken_once() {
    let mint = release_mint();
    let (pick, contact) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let proof = mint.mint(pick, contact, ReleaseBasis::NoFeeDue);
    assert_eq!(
        (proof.pick_id(), proof.contact_id(), proof.basis()),
        (pick, contact, ReleaseBasis::NoFeeDue)
    );
    let second = std::panic::catch_unwind(release_mint).expect_err("a second mint");
    let message = second.downcast_ref::<String>().map(String::as_str);
    let message = message.or_else(|| second.downcast_ref::<&str>().copied());
    assert_eq!(message, Some("the release mint was already taken"));
}
