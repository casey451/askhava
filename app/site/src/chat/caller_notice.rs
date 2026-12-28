//! Tests that the current caller notice stays out of chat history.
//! Requirements: TXT-027, TXT-034.

use laftly_intake::api::{PageReply, WEB_CALL_NOTICE, WebTurn};
use sqlx::types::Uuid;

use super::{Posted, Turn};

#[test]
fn callback_number_is_shown_only_in_the_current_response() {
    let form = Posted {
        chat: Uuid::new_v4().simple().to_string(),
        ..Posted::default()
    };
    let mut turn = Turn::posted(&form, String::new()).expect("form");
    turn.add(false, "What happens now?");
    let conversation = Uuid::new_v4();
    turn.show_page(&WebTurn {
        conversation,
        replies: vec![PageReply {
            conversation,
            template: WEB_CALL_NOTICE,
            body: "Sample Hinge will call from +19285550199".to_owned(),
        }],
        photo: None,
    });
    assert!(turn.displayed_said()[0].text.contains("+19285550199"));
    assert!(!turn.answering());
    assert_eq!(turn.said_field(), "you What happens now?");
}
