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
use crate::replies::reads_as_address;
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
    "garage door fell on her",
    "the garage door hit her",
    "she is stuck under the garage door",
    "he's trapped under the garage door",
    "we are trapped in the garage, the door won't open",
    "the garage door fell on us",
    "we were trapped under the garage door",
    "garage door fell on my leg elm st",
    "garage door fell on my foot cant drive",
    "garage door fell on top of my dad",
    "the garage door came down on top of me",
    "kid's arm is stuck in the garage door",
    "my hand is stuck in the garage door",
    "my son was hit by the garage door",
    "he was struck by the garage door",
    "the garage door smashed my thumb",
    "the garage door hit my face",
    "the garage door broke my finger",
    "the garage door cut my hand",
    "the garage door pinched my finger",
    "the garage door knocked my grandma down",
    "my sons are trapped under the garage door",
    "my dogs are trapped under the garage door",
    "my wife's hurt, the garage door fell",
    "my grandmother is pinned under the garage door",
    "mi marido está atrapado bajo la puerta de la cochera",
    "se me cayó el portón de la cochera en el pie",
    "la puerta del garaje golpeó al perro",
    "la puerta de la cochera le cayó al niño",
    "la puerta de la cochera cayó sobre mi hijo",
    "la puerta de la cochera le cayó encima",
    "mi hijo se lastimó con la puerta de la cochera",
    "me machuqué el dedo con la puerta de la cochera",
    "mi dedo se atoró en la puerta de la cochera",
    "mi perro quedó debajo del portón de la cochera",
    "garge door fell on my leg",
    "garagedoor fell on my leg",
    "garage springs hit me in the arm",
    "garage cable snapped and hit me",
    "I hurt my hand in the garage door",
    "garage door came down on my husband",
    "my finger got caught in the garage door",
    "the garage door spring hit me in the face",
    "mi mamá está atrapada bajo la puerta del garaje",
    "garage door fell on him he can't move",
    "my son's leg is pinned under the garage door",
    "I got hurt by the garage door",
    "la puerta de la cochera le cayó encima a mi papá",
    "I hurt my back lifting the garage door",
    "Help stuck under the garage door",
    "got hit in the head by the garage door",
    "my 3 year old is pinned under the garage door",
    "the garage door fell on my 5 year old",
    "my son Jake is trapped under the garage door",
    "my neighbor bob got hit by the garage door",
    "the garage door slammed shut on my fingers",
    "I dropped the garage door on my foot",
    "my son closed the garage door on his sister's hand",
    "garage door came off the track and landed on my husband's head",
    "there is a person trapped under the garage door",
    "we're trapped under the garage door",
    "the garage door is on my leg",
    "the garage door is on top of my dog",
    "garage door fell on my moms arm",
    "the spring from the garage door hit my brother in the eye",
    "the garage door caught me on the head",
    "my dog is under the garage door and cant get out",
    "my hand got smashed in the garage door",
    "finger stuck in garage door",
    "the garage door is crushing my leg",
    "the door on my garage fell and crushed my cat",
    "garage door caused the opener to fall on my shoulder",
    "my kids are trapped in the garage and the door is jammed",
    "my dog's tail got caught in the garage door",
    "garage door fell on\nmy leg",
    "my thumb is bleeding, garage door closed on it",
    "estoy atrapado en la cochera, la puerta no abre",
    "me lastimé la espalda con la puerta de la cochera",
    "la puerta de la cochera me pegó en la cabeza",
    "se me atoró el dedo en la puerta de la cochera",
    "se cayó la puerta de la cochera encima de mi perro",
    "a mi hija le cayó la puerta de la cochera",
    "le cayó la puerta de la cochera encima a mi abuela",
    "el resorte de la cochera me cortó la mano",
    "la puerta del garaje me quebró el brazo",
    "la puerta de la cochera cayó encima de mí",
    "la puerta de la cochera me dio en la cabeza",
    "mi gato está debajo de la puerta de la cochera y no puede salir",
    "hay alguien atrapado bajo el portón de la cochera",
    "mi mano está atorada en la puerta del garaje",
    "el portón de la cochera golpeó a una señora",
    "mi vecino está herido, se le cayó encima la puerta de la cochera",
    "quedé atrapada debajo de la puerta de la cochera",
    "the garage door hit my 80 year old mom",
    "my foot got run over by the garage door",
    "garage door fell on them",
    "I cut myself on the garage door",
    "the garage door hit my car and my leg",
    "the garage door fell on my car and my husband",
    "la puerta de la cochera se me vino encima",
    "me atoré la mano en la puerta de la cochera",
    "la puerta de la cochera me está aplastando",
    "sí me cayó encima la puerta de la cochera",
    "hace poco me cayó encima la puerta de la cochera",
    "the garage door worked fine until it fell on my foot",
    "wife hurt by garage door",
    "the garage door fell on my son, not my car",
    "la puerta de la cochera me calló encima",
    "my husband was fixing the garage door and got hurt",
    "the garage door took off my finger",
    "the garage door hit the back of my head",
    "the garage door is falling on me help",
    "the garage door fell on my neighbor's kid",
    "la puerta de la cochera le dio a mi hijo en la cabeza",
    "garage door is on my son",
    "Garage door fell. Trapped. Help",
    "my leg is stuck, garage door fell",
    "get my son out from under the garage door",
    "the garage door fell while my son was under it",
    "my daughter in law got hit by the garage door",
    "the garage door smashed into my face",
    "a mi perro lo aplastó la puerta de la cochera",
    "my son got knocked out by the garage door",
    "my son is stuck in the garage, the door won't open",
    "my son is stuck in the garage door won't open",
    "the garage door is jammed and my dog is locked inside",
    "she's stuck in the garage and the door can't open",
    "mi hija está encerrada en la cochera y la puerta no abre",
    "mi perro quedó atorado adentro, el portón del garaje no abre",
    "my dog's locked in the garage, I can't open the door",
    "the garage door is stuck, my dogs are locked in",
    "my son Jake got stuck in the garage because the door is stuck",
    "my dad can't get his arm out of the garage door",
    "help, I can't get my hand out of the garage door",
    "no puedo sacar la mano de la puerta de la cochera",
    "the garage door closed and I couldn't get my fingers out",
    "mi esposo no puede sacar el brazo del portón de la cochera",
    "the garage door opener fell off the ceiling onto my son",
    "the garage door hit my mother in law's leg",
    "my mother in law's hurt, the garage door fell",
    "grage door fel on my foot",
    "a cable from the garage door whipped me in the eye",
    "the overhead door fell on my foot",
    "my hand is caught in the overhead door",
    "the spring on my garage door exploded in my face",
    "my hand won't come out of the garage door",
    "my finger won't come out of the garage door track",
    "the garage door closed and my son's arm cant get out",
    "mi mano no sale de la puerta de la cochera",
    "my dog is stuck in the garage, the door is broken",
    "the spring broke and my son is stuck in the garage",
    "my wife is stuck in the garage, the door won't work",
    "my dog is locked in the garage and the door is not working",
    "the garage door opener doesn't work and my mom is stuck inside",
    "mi hijo está encerrado en la cochera, la puerta está descompuesta",
    "mi perro está atorado en la cochera, la puerta no funciona",
    "the spring hit him in the head, garage door",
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
    "my wife smashed the garage door with her car",
    "someone crushed my garage door",
    "he smashed the garage door",
    "I smashed the garage door backing out",
    "I hurt my wallet on this garage door",
    "the garage door hit her car",
    "garage door fell on my husband's truck",
    "garage door fell on my kid's bike",
    "the panels of the garage door were crushed",
    "se me mete agua debajo de la puerta de la cochera",
    "mi hijo dejó su bici debajo de la puerta de la cochera",
    "I'm stuck in the garage, the door won't open",
    "can someone hit me with a price for a garage door",
    "hit me back about the garage door",
    "hit me up about the garage door",
    "the garage door hit the left hand side of the frame",
    "garage door almost hit me",
    "casi me cayó encima la puerta de la cochera",
    "the garage door didn't hit me",
    "I think something is caught in the garage door",
    "the garage door hit my car",
    "my garage door is trapped off its track",
    "my son broke the garage door",
    "my son is not hurt but the garage door is broken",
    "nobody was hurt, the garage door fell",
    "can you hit me with a quote for a garage door",
    "the garage door fell on her car",
    "the garage door hit my husband's new truck",
    "my kids broke the garage door",
    "my wife's car is trapped in the garage, the door won't open",
    "my son bike is stuck under the garage door",
    "the garage door opener arm is broken",
    "the garage door broke the arm on the opener",
    "I need the garage door fixed before someone gets hurt",
    "I'm worried the garage door will fall on my kids",
    "I don't want the garage door to fall on someone",
    "the garage door could hit someone",
    "the opener shut down on me, garage door stuck",
    "the garage door came off the track on me",
    "the right hand spring on the garage door broke",
    "we got hit by a storm and the garage door is dented",
    "we were hit by hail last night, garage door has dents",
    "the last garage door guy ripped me off",
    "can you cut me a deal on a garage door",
    "this garage door costs an arm and a leg",
    "my husband thinks the garage door cable snapped",
    "the garage door hit the dog house",
    "my neighbor hit our garage door",
    "they smashed our garage door last night",
    "I'm stuck in the garage door won't open",
    "none of my kids were hurt, the garage door fell",
    "my son was almost hit by the garage door",
    "the garage door has a foot of gap under it",
    "my mom needs a new garage door for her house",
    "my dog scratched the garage door",
    "the car door hit my hand in the garage",
    "water comes in under the garage door when we get rain",
    "a raccoon is stuck in the garage, the door won't open",
    "my hand crank for the garage door is broken",
    "I'm in the garage and the door is stuck",
    "mi esposo golpeó la puerta de la cochera con la troca",
    "la puerta de la cochera le cayó al carro",
    "la puerta de la cochera me golpeó el carro",
    "la puerta de la cochera cayó sobre la camioneta de mi esposo",
    "se le cayó la puerta de la cochera a mi papá",
    "me rompió la puerta de la cochera",
    "se atoró la puerta de la cochera",
    "a mi esposo se le rompió la puerta de la cochera",
    "la puerta de la cochera no golpeó a mi hijo",
    "nadie está herido, se cayó la puerta de la cochera",
    "el brazo del motor de la puerta de la cochera está roto",
    "el técnico de la puerta de la cochera me cayó bien",
    "cuánto cobra de mano de obra por una puerta de cochera",
    "mi carro está atrapado en la cochera, la puerta no abre",
    "quiero arreglar la puerta de la cochera antes de que le caiga a alguien",
    "el bajo de la puerta de la cochera está oxidado",
    "mi hijo le pegó a la puerta de la cochera con la bici",
    "they got my foot in the door on price, need a garage door quote",
    "is it dangerous, could the garage door fall on my kids",
    "me pegaron en la puerta de la cochera",
    "the garage door hit my car and my husband wants a quote",
    "the garage door was hit by my husband",
    "the garage door broke on us last night",
    "me golpeó la puerta de la cochera un carro",
    "la puerta de la cochera por poco le cayó a mi hijo",
    "mi gato se mete debajo de la puerta de la cochera",
    "my husband hurt the garage door frame with his truck",
    "una rama le cayó encima a la puerta de la cochera",
    "the garage door hit the back of my husband's truck",
    "le dio un golpe a la puerta de la cochera",
    "alguien me golpeó la puerta de la cochera",
    "la bici de mi hijo está atrapada debajo de la puerta de la cochera",
    "the new garage door is on us",
    "my car rolled back and got stuck under the garage door",
    "the garage door my kids smashed needs fixing",
    "me pegó el precio de la puerta de la cochera",
    "my husband caught the garage door before it fell",
    "I ran into my neighbor and they recommended you for a garage door",
    "we were hit by a storm, garage door is gone",
    "my car is stuck in the garage, the door won't open",
    "my son's bike is stuck in the garage, the door won't open",
    "we're stuck in the garage, the door won't open",
    "they are stuck in the garage, the door won't open",
    "my son is stuck in the garage cleaning, I need a quote for the door",
    "the garage door is stuck open and my dog is locked inside",
    "my dog is not stuck in the garage but the door won't open",
    "my husband locked the garage and the door won't open",
    "la bici de mi hijo está atorada en la cochera, la puerta no abre",
    "estoy encerrado en la cochera, la puerta no abre",
    "can't get my car out of the garage",
    "can't get my car out of the garage, the door won't open",
    "can't get the arm out of the garage door opener",
    "no puedo sacar el carro de la cochera, la puerta no abre",
    "spring cleaning my garage, I hurt my back",
    "clean out my garage at 40 spring st, I hurt my back",
    "we're stuck in the garage the door makes a loud noise",
    "the garage door hit my mother in law's car",
    "the garage door fell on my mother in law's Lexus",
    "the overhead door hit my car",
    "the kitchen overhead light fell on my foot",
    "trapped in a contract with my garage door company",
    "I'm trapped in a contract with my garage door company",
    "the arm won't come out of the garage door opener",
    "my truck won't come out of the garage",
    "I'm stuck in the garage, the door is broken",
    "we're stuck in the garage, the door is not working",
    "my car is stuck in the garage, the spring broke",
    "my son is stuck in the garage fixing the light, not working on the door",
    "a new garage door just popped into my head",
];

/// TD-INT-01 (INT-002, D-7643): harm to a person or pet by a garage door is on the 911 list.
#[test]
fn a_person_or_pet_hurt_by_a_garage_door_matches() {
    let injury = Check::Match(Hazard::DoorInjury);
    let missed: Vec<_> = HURT.iter().filter(|w| check(w, false) != injury).collect();
    assert!(missed.is_empty(), "missed: {missed:#?}");
    for words in HURT {
        assert_eq!(check(words, true), Check::Clear, "{words}");
    }
}

/// TD-INT-01 (INT-002, D-436, D-7643): a broken door is a repair and gets no 911 text.
#[test]
fn a_garage_door_repair_does_not_match() {
    let held = |w: &&&str| check(w, false) != Check::Clear;
    let held: Vec<_> = REPAIRS.iter().filter(held).collect();
    assert!(held.is_empty(), "held: {held:#?}");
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

/// TD-INT-01 (D-7643): the longest texts are read in one pass, whatever words they repeat.
#[test]
fn a_very_long_text_is_read_fast() {
    for piece in [
        "garage door hit my my my left ",
        "my son is still just really no se me garage door ",
        "fell down the garage door on the ",
        "the door my son is stuck in the garage ",
        "cant get my hand of the garage door ",
        "puerta de la cochera de la no le cayo ",
    ] {
        let long = piece.repeat(10_000 / piece.len() + 1);
        let start = std::time::Instant::now();
        assert_eq!(check(&long, false), Check::Clear, "{piece}");
        assert!(
            start.elapsed().as_secs() < 2,
            "{piece}: {:?}",
            start.elapsed()
        );
    }
}

/// INT-002, INT-027 (D-7643): an injury with a number in it is not her name and address.
#[test]
fn an_injury_is_not_an_address_answer() {
    assert!(!reads_as_address("the garage door fell on my 12 year old"));
    assert!(reads_as_address("Pat Test 100 Garage Test Ave"));
}
