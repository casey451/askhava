//! Keeps a package choice with the review and code forms that displayed it.
//!
//! Requirements: PICK-053, PICK-017, SEC-009.

use crate::confirm_pay::money;
use axum_extra::extract::cookie::{Cookie, CookieJar};
use laftly_picks::api::ChosenTier;
use sha2::{Digest, Sha256};

/// The same label and value as the quote card.
pub(super) struct Package {
    pub(super) label: String,
    pub(super) value: String,
}

impl From<&ChosenTier> for Package {
    fn from(tier: &ChosenTier) -> Self {
        Self {
            label: format!("{}, {}", tier.name, money(tier.cents)),
            value: tier_value(tier.index, &tier.name, tier.cents),
        }
    }
}

/// Use the browser-wide choice only for older forms. A malformed choice must
/// go through normal validation, never silently select a different package.
pub(super) fn posted_tier(
    jar: &CookieJar,
    raw: &str,
    quote: usize,
    field: &str,
) -> Option<ChosenTier> {
    if field.is_empty() {
        cookie_tier(jar, raw, quote)
    } else {
        read_tier(field)
    }
}

/// Validate the code form's own selection before redisplay or delivery. Only older
/// forms without the field may use a cookie, checked again on Finish (PICK-053).
pub(super) async fn code_package<V>(
    flow: &super::PickFlow<V>,
    source: (super::Uuid, usize, &[super::Numbered]),
    (jar, raw): (&CookieJar, &str),
    reviewed: Option<&str>,
    finishing: bool,
) -> Result<Option<ChosenTier>, super::NoTier> {
    use super::{NoTier, tier_or_again};
    let Some(value) = reviewed else {
        let given = cookie_tier(jar, raw, source.1);
        return if finishing {
            tier_or_again(flow, source, given).await
        } else {
            Ok(given)
        };
    };
    match tier_or_again(flow, source, read_tier(value)).await {
        Ok(None) => Err(NoTier::Again),
        result => result,
    }
}

/// The cookie that keeps the package she chose on the card for the final Pick and the code step:
/// `__Host-` attributes, an hour long, its value bound to this link (a SHA256 prefix of `raw`)
/// and to quote `quote` (PICK-053, SEC-009). It holds no contact detail.
pub(super) fn tier_cookie(raw: &str, quote: usize, tier: &ChosenTier) -> Cookie<'static> {
    let value = tier_value(tier.index, &tier.name, tier.cents);
    let tag = link_tag(raw);
    Cookie::parse(format!(
        "{TIER_COOKIE}={tag}.{quote}.{value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=3600"
    ))
    .unwrap_or_else(|_| unreachable!("hex, digits and dots always make a valid cookie"))
}

/// The package cookie's name.
const TIER_COOKIE: &str = "__Host-laftly-tier";

/// The first 8 bytes of the SHA256 of link `raw`, in hex: the cookie names the link without
/// holding it.
fn link_tag(raw: &str) -> String {
    Sha256::digest(raw.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The package the cookie holds for quote `quote` behind link `raw`, if any (PICK-053).
fn cookie_tier(jar: &CookieJar, raw: &str, quote: usize) -> Option<ChosenTier> {
    let value = jar.get(TIER_COOKIE)?.value();
    read_tier(value.strip_prefix(&format!("{}.{quote}.", link_tag(raw)))?)
}

/// A package as the card's radio posts it: `<place>.<cents>.<hex of the name>` (PICK-053).
pub(crate) fn tier_value(index: usize, name: &str, cents: u64) -> String {
    let hex: String = name.bytes().map(|b| format!("{b:02x}")).collect();
    format!("{index}.{cents}.{hex}")
}

/// The package [`tier_value`] wrote, or `None` for anything else (an empty or forged value).
pub(super) fn read_tier(value: &str) -> Option<ChosenTier> {
    let mut parts = value.splitn(3, '.');
    let index = parts.next()?.parse().ok()?;
    let cents = parts.next()?.parse().ok()?;
    let hex = parts.next()?;
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    let name = String::from_utf8(bytes).ok()?;
    Some(ChosenTier { index, name, cents })
}

#[cfg(test)]
mod tests {
    use super::super::{CodeView, ReviewView};
    use super::{ChosenTier, CookieJar, Package, posted_tier, tier_cookie};
    use askama::Template;

    /// PICK-053: choosing a second package in a different tab cannot change the first one.
    #[test]
    fn each_review_and_code_form_carries_its_own_choice() {
        let basic = ChosenTier {
            index: 0,
            name: "Basic".to_owned(),
            cents: 10000,
        };
        let plus = ChosenTier {
            index: 1,
            name: "Plus".to_owned(),
            cents: 80000,
        };
        let mut review = ReviewView::review(1042, 1, "link".into(), "csrf".into());
        review.package = Some(Package::from(&basic));
        let value = Package::from(&basic).value;
        let field = format!("name=\"tier\" value=\"{value}\"");
        assert!(review.render().expect("review").contains(&field));
        let jar = CookieJar::new().add(tier_cookie("link", 1, &plus));
        let given = posted_tier(&jar, "link", 1, &value).expect("review choice");
        assert_eq!(given, basic);
        let mut code = CodeView::arrival(1042, 1, "link".into(), "csrf".into());
        code.package = Some(Package::from(&given));
        code.call_offer = true;
        let html = code.render().expect("code");
        let field = format!("name=\"reviewed_package\" value=\"{value}\"");
        assert_eq!(html.matches(&field).count(), 2);
        assert!(html.contains("Basic, $100.00"));
        assert_eq!(posted_tier(&jar, "link", 1, &value), Some(basic));
        assert_eq!(posted_tier(&jar, "link", 1, "invalid"), None);
        assert_eq!(posted_tier(&jar, "link", 1, ""), Some(plus));
    }
}
