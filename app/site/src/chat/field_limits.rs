//! Limits on the size and number of messages the request page accepts.
//! Requirements: WEB-009, PRIV-008.

use super::{
    FIELD_MAX_BYTES, MAX_SAID, Posted, SAID_LINE_MAX_CHARS, WORDS_MAX_CHARS, box_first, fields_fit,
    recent_said, words_fit,
};

/// 1,000 characters fit and 1,001 do not, for ASCII and four-byte Unicode.
#[test]
fn words_fit_by_characters_and_bytes() {
    for one in ["a", "é", "\u{1F6BF}"] {
        assert!(
            words_fit(&one.repeat(WORDS_MAX_CHARS)),
            "{one} at the limit"
        );
        assert!(
            !words_fit(&one.repeat(WORDS_MAX_CHARS + 1)),
            "{one} one over"
        );
    }
    assert!(words_fit(""));
    assert!(!words_fit(&"a".repeat(4 * WORDS_MAX_CHARS + 1)));
}

/// A CRLF line break counts as one character, as the box's `maxlength` counts it.
#[test]
fn crlf_counts_as_one_character() {
    let crlf = format!("{}\r\n{}", "a".repeat(499), "a".repeat(499));
    assert!(words_fit(&crlf), "998 a and one CRLF fit");
    assert!(!words_fit(&"a".repeat(WORDS_MAX_CHARS + 1)), "1,001, no CR");
    assert!(!words_fit(&format!("{crlf}aa")), "1,001 with one CRLF");
    let breaks = "a\r\n".repeat(WORDS_MAX_CHARS);
    assert_eq!(
        box_first(&breaks).chars().filter(|&c| c != '\r').count(),
        WORDS_MAX_CHARS
    );
    assert_eq!(box_first(&format!("{crlf}aaa")), format!("{crlf}a"));
    let full = "a".repeat(WORDS_MAX_CHARS - 1);
    assert!(words_fit(&format!("{full}\r\n")), "999 a and one CRLF fit");
    let max = "a".repeat(WORDS_MAX_CHARS);
    assert!(!words_fit(&format!("{max}\r")), "1,000 a and a lone CR");
    assert!(!words_fit(&format!("{max}{}", "\r".repeat(3_000))));
    assert_eq!(box_first(&format!("{max}\r")), max);
    assert_eq!(box_first(&format!("{max}\r\nmore")), max);
    assert_eq!(box_first(&format!("{full}\r\nmore")), format!("{full}\r\n"));
}

/// Each one-line field is bounded on its own.
#[test]
fn every_one_line_field_is_bounded() {
    assert!(fields_fit(&Posted::default()));
    let fit = "a".repeat(FIELD_MAX_BYTES);
    let over = "a".repeat(FIELD_MAX_BYTES + 1);
    let setters: [fn(&mut Posted, &str); 7] = [
        |f, v| f.csrf = v.to_owned(),
        |f, v| f.chat = v.to_owned(),
        |f, v| f.message = v.to_owned(),
        |f, v| f.g = v.to_owned(),
        |f, v| f.step = v.to_owned(),
        |f, v| f.number = v.to_owned(),
        |f, v| f.code = v.to_owned(),
    ];
    for set in setters {
        let mut form = Posted::default();
        set(&mut form, &fit);
        assert!(fields_fit(&form));
        set(&mut form, &over);
        assert!(!fields_fit(&form));
    }
}

/// Only the last [`MAX_SAID`] lines are kept and an oversized line is dropped.
#[test]
fn transcript_keeps_recent_bounded_lines() {
    let many: Vec<String> = (0..MAX_SAID + 5).map(|n| format!("you line {n}")).collect();
    let kept = recent_said(&many.join("\n"));
    assert_eq!(kept.len(), MAX_SAID);
    assert_eq!(kept[0].text, "line 5");
    assert_eq!(kept[MAX_SAID - 1].text, format!("line {}", MAX_SAID + 4));
    let at = format!("you {}", "a".repeat(SAID_LINE_MAX_CHARS - 4));
    let over = format!("you {}", "a".repeat(SAID_LINE_MAX_CHARS - 3));
    assert_eq!(recent_said(&at).len(), 1);
    assert!(
        recent_said(&format!("{over}\nus hi"))
            .iter()
            .all(|s| s.ours)
    );
    assert!(recent_said("malformed\nthem hi").is_empty());
}
