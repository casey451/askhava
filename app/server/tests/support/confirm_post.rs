//! Include the business terms shown on the Confirm page in fake form submissions.
//!
//! Requirements: TERMS-033. Use the document directly so a digest of the assent
//! sentence or the card authorization cannot satisfy the fixture.

pub(super) fn with_terms(mut fields: String) -> String {
    let text = include_str!("../../../../docs/legal/business-terms.md");
    let hash = askhava_core::api::sha256_hex(text);
    fields.push_str("&terms_hash=");
    fields.push_str(&hash);
    fields
}
