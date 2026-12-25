//! A person or pet hurt or trapped by a garage door gets the one INT-004 911 text and the SAFE hold
//! (TD-INT-01; INT-002, INT-004, INT-005, D-7643); a door that only broke, or fell on a car, does
//! not. Fake words and fake IDs only.

use jiff::{SignedDuration, Timestamp};
use laftly_messaging::api::Language;
use secrecy::SecretString;
use sqlx::types::Uuid;

use crate::api::{Handled, Screened, TextIn, emergency_events, receive_text, safe_hold};
use crate::emergency::safety_call_trigger;
use crate::emergency::{Check, Hazard, check};
use crate::rules::{CONSENT_TEMPLATE, Inbound, SAFETY_TEMPLATE, Settings};
use crate::safety_text::safety_language;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

/// Someone hurt or trapped by a garage door.
const HURT: &[&str] = &[
    "garage door fell on my leg",
    "the garage door came down on my son",
    "my dog is trapped under the garage door",
    "my cat is stuck under the garage door",
    "the garage door spring snapped and hit me",
    "garage door crushed my hand",
    "my wife got hurt by the garage door",
    "someone is pinned under the garage door",
    "I'm trapped in the garage, the door won't open",
    "my hand is caught in the garage door",
    "the garage door closed on my little brother",
    "la puerta de la cochera me cayó encima",
    "la puerta del garaje me aplastó la mano",
    "mi perro está atrapado debajo de la puerta de la cochera",
    "mi hijo quedó atrapado en la puerta del garaje",
    "la puerta de la cochera le cayó en la pierna",
    "el resorte de la cochera golpeó a mi esposo",
    "la puerta de la cochera aplastó a mi gato",
];

/// Garage door repairs, and harm that is not a living being's or not the garage door's.
const REPAIRS: &[&str] = &[
    "garage door fell off the track",
    "garage door fell on my car",
    "a car hit my garage door",
    "my husband hit the garage door with the truck",
    "my son backed into the garage door and it is bent",
    "garage door spring snapped with a loud bang",
    "my car is trapped in the garage, the door won't open",
    "my car is trapped and my wife needs to go to work, garage door stuck",
    "garage door fell but nobody was hurt",
    "the garage door fell, no person hurt",
    "se me cayó la puerta de la cochera",
    "mi esposo le pegó a la puerta de la cochera con el carro",
    "la puerta de la cochera no sube",
    "my back door is stuck and the garage light is out",
    "bedroom door hit my hand",
    "the garage door hit my truck",
    "the garage door is stuck halfway",
    "my head hurts",
    "install a new garage door for my mom",
    "the garage door hit the back wall",
    "garage door hit the back of my car",
    "pego en la puerta de la cochera un letrero",
    "a car hit the garage door, I need a new one",
    "hit me up with a quote for a garage door",
];

/// TD-INT-01 (INT-002, D-7643): harm to a person or pet by a garage door is on the 911 list.
#[test]
fn a_person_or_pet_hurt_by_a_garage_door_matches() {
    for words in HURT {
        assert_eq!(
            check(words, false),
            Check::Match(Hazard::DoorInjury),
            "{words}"
        );
        assert_eq!(check(words, true), Check::Clear, "{words}");
    }
}

/// TD-INT-01 (INT-002, D-436, D-7643): a broken door is a repair and gets no 911 text.
#[test]
fn a_garage_door_repair_does_not_match() {
    for words in REPAIRS {
        assert_eq!(check(words, false), Check::Clear, "{words}");
    }
}

/// TD-INT-01 (INT-002): a fire-truck entry in the same message is still the one reported.
#[test]
fn an_earlier_entry_is_reported_first() {
    let words = "the garage door fell on my leg and I smell gas";
    assert_eq!(check(words, false), Check::Match(Hazard::Gas));
}

/// CALL-022 (D-7643): the safety voice call keeps its own list, so an injury alone never calls.
#[test]
fn a_door_injury_never_triggers_the_voice_call() {
    for words in HURT {
        assert!(!safety_call_trigger(words), "{words}");
    }
}

/// INT-004 (D-7628, D-7643): a Spanish report gets the Spanish 911 text.
#[test]
fn a_spanish_report_gets_the_spanish_text() {
    for words in HURT {
        let spanish = words.contains("cochera") || words.contains("garaje");
        let wanted = if spanish { Language::Es } else { Language::En };
        assert_eq!(safety_language(words, None, None), wanted, "{words}");
    }
}

async fn send(db: &mut Db, contact: Uuid, minute: i64, words: &str) -> Handled {
    let start: Timestamp = "2026-11-02T18:00:00Z".parse().expect("instant");
    let message = TextIn {
        inbox_id: Uuid::from_u128(0x7600 + u128::from(minute.unsigned_abs())),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: start + SignedDuration::from_mins(minute),
    };
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    receive_text(db, &secret, &message, Settings::default())
        .await
        .expect("handled")
}

/// TD-INT-01 (INT-002, INT-004, INT-005, D-7643): the first text is the 911 text, the event keeps
/// its code, and the cards wait for SAFE; then the request goes on.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_door_injury_gets_the_911_text_and_holds_cards_until_safe(mut db: Db) {
    let contact = Uuid::from_u128(0x761);
    let hurt = send(&mut db, contact, 0, "the garage door fell on my leg").await;
    let templates: Vec<&str> = hurt.texts.iter().map(|t| t.template).collect();
    assert_eq!(templates, [SAFETY_TEMPLATE, CONSENT_TEMPLATE]);
    assert_eq!(hurt.screened, Screened::Matched(Hazard::DoorInjury));
    let id = hurt.conversation.expect("request");
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    let events = emergency_events(&mut db, id).await.expect("events");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].matched, "door_injury");
    let safe = send(&mut db, contact, 1, "SAFE").await;
    assert_eq!(safe.screened, Screened::Safe);
    assert!(!safe_hold(&mut db, id).await.expect("hold"));
}
