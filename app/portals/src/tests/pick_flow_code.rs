//! Checks the pick code form and which fields it keeps on refusal.
//! Requirements: PICK-014, PICK-018, A11Y-011, A11Y-012.

use askama::Template;

use super::{CodeForm, CodeView, code_problem, email_problem, reach_problem};

/// A Finish with `code` and `email` by email (fake values).
fn finish(code: &str, email: &str) -> String {
    let form = CodeForm {
        reviewed_package: None,
        csrf: String::new(),
        quote: 2,
        code: code.to_owned(),
        reach: "email".to_owned(),
        email: email.to_owned(),
        send: "pick".to_owned(),
        _backup: String::new(),
        _share: String::new(),
        business: String::new(),
    };
    let view = CodeView::checked(1042, "t".to_owned(), "c".to_owned(), form);
    view.render().expect("code step renders")
}

#[test]
fn sec_033_a11y_012_typed_code_never_rendered_other_fields_kept() {
    for code in ["97531", "975310"] {
        let html = finish(code, "sample-at-example");
        assert!(html.contains("id=\"email-error\""), "the email failed");
        assert!(!html.contains(code), "no typed code in the body");
        assert!(
            html.contains("name=\"code\" value=\"\" "),
            "code field empty"
        );
        assert!(html.contains("value=\"sample-at-example\""), "email kept");
    }
    assert!(finish("97531", "sample@example.com").contains("id=\"code-error\""));
}

#[test]
fn pick_014_pasted_code_with_spaces_or_dashes_passes() {
    assert_eq!(code_problem("123 456"), None);
    assert_eq!(code_problem("123-456"), None);
    assert!(code_problem("").is_some());
    assert!(code_problem("12345").is_some());
}

#[test]
fn pick_018_only_call_or_email_and_a_shaped_email() {
    assert_eq!(reach_problem("call"), None);
    assert_eq!(reach_problem("email"), None);
    assert!(reach_problem("text").is_some());
    assert_eq!(email_problem("sample@example.com"), None);
    for bad in [
        "",
        "sample",
        "a@b",
        "a b@example.com",
        "a@@example.com",
        "@example.com",
    ] {
        assert!(email_problem(bad).is_some(), "{bad}");
    }
}
