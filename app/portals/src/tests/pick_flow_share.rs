//! Checks the initial state of the sharing choice in both languages.
//! Requirements: PICK-049, A11Y-011.

use askama::Template;

use super::{PageLanguage, ReviewView};

fn review(language: PageLanguage, refused: bool) -> String {
    let mut view = ReviewView::review(1042, 2, "t".to_owned(), "c".to_owned())
        .in_language(language)
        .for_business("Sample Plumbing");
    view.share_error = refused;
    view.render().expect("review renders")
}

#[test]
fn td_pick_34_share_box_unticked_before_pick_in_english_and_spanish() {
    let cases = [
        (
            PageLanguage::En,
            "Share my first name and the job address with Sample Plumbing once they accept.",
        ),
        (
            PageLanguage::Es,
            "Compartir mi nombre de pila y la dirección del trabajo con Sample Plumbing cuando acepte.",
        ),
    ];
    for (language, label) in cases {
        for refused in [false, true] {
            let html = review(language, refused);
            let label_at = html.find(label).expect("label");
            assert!(label_at < html.find("id=\"final-pick\"").expect("button"));
            assert!(html.contains("type=\"checkbox\" id=\"share\" name=\"share\" value=\"yes\""));
            assert!(!html.contains(" checked"), "never rendered ticked");
            assert_eq!(html.contains("id=\"share-error\""), refused);
        }
    }
}
