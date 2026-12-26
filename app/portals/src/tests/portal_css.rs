//! Checks that both stylesheets use only the colours of the design spec.
//!
//! Borders are `field-edge`, a ticked box is filled with `ink`, and `surface` is behind.
//! Requirements: WEB-027.

use super::{FEEDBACK_CSS, FORMS_CSS};

/// `field-edge`, `ink` and `surface`.
const TOKENS: [&str; 3] = ["#6e8077", "#1e2926", "#fff"];
/// The properties these stylesheets use that can hold no colour; any other is read as one that can.
const COLOURLESS: [&str; 10] = [
    "appearance",
    "border-radius",
    "box-sizing",
    "display",
    "height",
    "margin",
    "max-width",
    "min-height",
    "vertical-align",
    "width",
];

/// Every declaration of `css` that could hold a colour and has a word that is not a design token,
/// a length, or a line or shadow style: a named colour, `rgb()`, `hsl()` or another hex.
fn off_token(css: &str) -> Vec<&str> {
    let blocks = css
        .split('}')
        .filter_map(|b| b.rsplit_once('{').map(|(_, d)| d));
    let coloured = blocks.flat_map(|b| b.split(';')).filter(|d| {
        let property = d.split(':').next().unwrap_or_default().trim();
        !property.is_empty() && !COLOURLESS.contains(&property)
    });
    let allowed = |word: &str| {
        TOKENS.contains(&word)
            || word.starts_with(|c: char| c.is_ascii_digit())
            || ["solid", "inset"].contains(&word)
    };
    let off = |d: &&str| {
        let value = d.split_once(':').map_or("", |(_, value)| value);
        let mut words = value.split([' ', ',']).filter(|w| !w.is_empty());
        value.trim().is_empty() || !words.all(allowed)
    };
    coloured.filter(off).collect()
}

/// TD-WEB-11: with the three tokens and the `#feedback-` ids taken out, no `#` is left, and no
/// declaration names a colour another way.
#[test]
fn td_web_11_portal_stylesheets_use_only_design_tokens() {
    for css in [FEEDBACK_CSS, FORMS_CSS] {
        let left = TOKENS
            .iter()
            .fold(css.replace("#feedback-", ""), |c, t| c.replace(t, ""));
        assert!(!left.contains('#'), "{css}");
        assert_eq!(off_token(css), [""; 0], "{css}");
        for planted in [
            "color:red",
            "background:RebeccaPurple",
            "border:2px solid rgb(1, 2, 3)",
            "box-shadow:inset 0 0 0 4px hsl(9 9% 9%)",
            "outline:1px solid #abc123",
        ] {
            let broken = css.replacen('}', &format!(";{planted}}}"), 1);
            assert_eq!(off_token(&broken), [planted]);
        }
    }
}

/// D-4252 (A11Y-007): each stylesheet keeps D-3700's drawn box and hands it back to the native
/// control under forced colours, after the drawn rule so it wins there.
#[test]
fn portal_stylesheets_hand_boxes_back_under_forced_colours() {
    for css in [FEEDBACK_CSS, FORMS_CSS] {
        let drawn = css.find("appearance:none").expect("drawn box");
        let native = css
            .find("@media (forced-colors:active)")
            .expect("forced-colours block");
        assert!(drawn < native, "{css}");
        assert!(css[native..].contains("appearance:auto"), "{css}");
    }
}
