//! A person or pet hurt or trapped gets the 911 text in every trade, and ordinary job talk does not.
//! Requirements: INT-002, INT-003, INT-004, INT-005, INT-025, INT-027, CALL-022.
//! Decisions: D-7690. Test design: TD-INT-01.
//!
//! The lists go through `emergency::check`, the one screen the text and the web chat both use.
//! Fake words and fake IDs only.

use jiff::{SignedDuration, Timestamp};
use laftly_messaging::api::Language;
use secrecy::SecretString;
use sqlx::types::Uuid;

use crate::api::{
    ChatAnswer, Handled, Screened, TextIn, emergency_events, receive_text, safe_hold,
    safety_template_of,
};
use crate::emergency::{Check, Hazard, check, is_safe_reply, safety_call_trigger};
use crate::replies::reads_as_address;
use crate::rules::{
    CONSENT_TEMPLATE, HURT_TEMPLATE, Inbound, SAFETY_TEMPLATE, Settings, is_safety_template,
};
use crate::safety_text::safety_language;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

/// A person or a pet hurt or trapped now, in many trades.
const HURT: &[&str] = &[
    // The owner's own examples and their like.
    "my dad is trapped under the garage door and hurt",
    "my son fell off the roof and isn't moving",
    "my wife cut her hand badly on the disposal, bleeding",
    "the dog is stuck under the deck",
    // Doors and gates.
    "garage door fell on my leg",
    "the garage door came down on my son",
    "someone is pinned under the garage door",
    "the garage door spring snapped and hit me in the face",
    "garage door crushed my hand",
    "my hand is caught in the garage door",
    "the gate closed on my little brother and he's trapped",
    "I'm trapped in the garage, the door won't open",
    "my toddler is locked in the bathroom",
    "my daughter locked herself in the bathroom and can't get out",
    "the baby is locked in the car",
    "I locked my son in the car by accident",
    "we're trapped in the elevator",
    "garage door fell on my leg elm st",
    "Help stuck in the elevator",
    // Roofing, trees and ladders.
    "my husband fell off the ladder",
    "the roofer fell through the ceiling",
    "a tree fell on my neighbor",
    "a big branch came down on my husband's head",
    "tree limb hit my wife in the head",
    "I'm stuck on the roof, the ladder fell",
    "my cat is stuck up in the tree",
    "roof collapsed on us",
    "the ceiling came down on my kids",
    "my dad fell from the ladder and he's unconscious",
    "My son Jake is trapped under the tree",
    // Plumbing and appliances.
    "my kid's finger is stuck in the drain",
    "finger stuck in the drain",
    "my hand is stuck in the disposal",
    "the disposal caught my fingers",
    "the washer fell on my foot",
    "can't get my hand out of the sink drain",
    "I can't get my son's arm out of the toilet",
    "water heater fell on him",
    // Electric.
    "my husband got electrocuted",
    "my son got shocked by the outlet",
    "the dryer shocked me",
    // Pools, yards and cars.
    "my dog fell in the pool and can't get out",
    "a kid is drowning in the pool",
    "the mower cut his foot",
    "my neighbor ran over my dog",
    "a snake bit my dog",
    "my brother was hit by a car in the driveway",
    "the truck rolled over my foot",
    "the boat trailer pinned my brother",
    "the jack slipped and the rv is on my dad, he's crushed",
    // Signs of life.
    "my mom isn't breathing",
    "he is not breathing",
    "she stopped breathing",
    "I can't breathe",
    "my dad passed out, can't wake him up",
    "my wife collapsed",
    "my grandma fell and can't get up",
    "my roommate is unresponsive",
    "need an ambulance",
    "there's blood everywhere",
    "bleeding badly",
    "his arm is bleeding",
    "someone is bleeding on the porch",
    // A thing that did it, told in other ways.
    "the spring snapped and hit me",
    "the shelf broke my finger",
    "my foot got run over by the trailer",
    "I dropped a brick on my foot",
    "the fan fell off the ceiling onto my son",
    "the dryer is on my leg",
    "the shed is on top of my dog",
    "the car battery exploded in my face",
    "a nail went through my hand",
    "the wall fell while my son was under it",
    "the glass broke and cut my daughter",
    "it hit my car and my leg",
    "my son got knocked out by the gate",
    "my dog's locked in the shed, I can't open the door",
    // Said other ways.
    "my mother in law is trapped in the attic",
    "my 3 year old is trapped behind the couch",
    "one of my kids is hurt",
    "2 people hurt",
    "my dogs are trapped in the shed",
    "my wife's hurt",
    "there is a person trapped under the house",
    "I got hurt, need help",
    "I hurt myself with the saw",
    "he cut his finger off",
    "my dad might be hurt",
    "I don't know if my dad is hurt",
    "my dad has been trapped since yesterday",
    "my dog is trapped under the deck we built last year",
    "get my son out from under the car",
    "help get my dog out of the wall",
    "trapped under the deck",
    "The shed fell. Trapped. Help",
    "my dad fell. he's hurt",
    "No my dad is trapped",
    // Someone else, or the house, is fine.
    "the roof is fine but my son fell off the ladder",
    "I'm ok but a tree fell on my husband",
    "I'm not hurt but the tree fell on my dad",
    // Falls, burns and broken bones, with no job asked for.
    "my mom fell in the shower",
    "fell in the shower and hit her head",
    "my mom fell in the shower and hit her head, need grab bars",
    "my mom fell and can't get up",
    "mom fell cant get up",
    "she fell and can not get up",
    "I fell and can't move",
    "my mom just fell in the tub, I need a quote for grab bars too",
    "my husband was painting the house and fell",
    "He slipped and fell off the roof",
    "fell off the ladder, can't move my leg",
    "my mom fell need a doctor",
    "my mom just broke her arm",
    "broke her leg just now",
    "my grandma broke her hip",
    "my son burned his hand on the stove",
    "his leg is broken",
    "I got burned by the water heater",
    "scalding water burned my son",
    // What went in, came down or stung.
    "a beam crushed my dad at work",
    "my son's arm is under the garage door",
    "stuck under my car, help",
    "my baby is stuck",
    "my daughter is stuck to the pool drain",
    "my dad is laying on the ground not moving",
    "he got a shock from the water heater and passed out",
    "glass in my eye",
    "nail through my hand",
    "I stepped on a nail",
    "trench collapsed with a worker inside",
    "my husband is under the car, the jack fell",
    "a scorpion stung my baby",
    "my finger got chopped off",
    "he won't stop bleeding",
    // Typed in a hurry, or told of several people.
    "son traped in elevator",
    "my son got electricuted",
    "hand stuck in garbage disposal",
    "baby locked in car its hot",
    "my grandpa is stuck on the floor",
    "everyone is trapped in the elevator",
    "someone drowned in my pool",
    "my husband isn't hurt but my son is",
    "The roof caved in. No one is hurt upstairs, but my dad is trapped downstairs.",
    "My AC stopped this morning so my husband went up on the roof to look at it. He slipped and fell \
     off the roof. He is awake but his leg is broken. Please send someone",
    // Spanish.
    "mi papá está atrapado",
    "se cayó de la escalera y está herido",
    "mi hijo se cayó del techo",
    "mi esposa se cortó la mano y está sangrando",
    "me corté la mano con el vidrio",
    "mi perro está atorado debajo de la terraza",
    "mi mamá no respira",
    "mi abuelo no se mueve",
    "mi hija está encerrada en el baño y no puede salir",
    "hay alguien atrapado en el elevador",
    "le cayó un árbol encima a mi vecino",
    "me cayó encima el calentador",
    "se me cayó encima la puerta de la cochera",
    "una rama cayó sobre mi hijo",
    "la puerta me aplastó la mano",
    "la puerta de la cochera golpeó a mi esposo",
    "mi esposo se electrocutó",
    "mi abuela se desmayó",
    "se desmayó mi esposa",
    "estoy atrapado en el ático",
    "mi gato quedó atrapado en la pared",
    "necesito una ambulancia",
    "hay mucha sangre",
    "mi mano está atorada en el triturador",
    "un perro mordió a mi hija",
    "mi vecino está inconsciente",
    "no puedo sacar la mano del desagüe",
    "a mi hijo le cayó una rama en la cabeza",
    "mi hijo se está ahogando en la alberca",
    "se cayó mi papá del techo",
    "sí me cayó encima la rama",
    "la rama me dio en la cabeza",
    "a mi hija le cayó la repisa",
    "me está aplastando el refrigerador",
    "me rompí la pierna",
    "mi perro quedó debajo del portón",
    "mi mamá se cayó en la ducha",
    "se cayó mi mamá y no se puede levantar",
    "mi hijo se quebró el brazo",
    "un alacrán picó a mi hija",
    "atropellaron a mi perro",
];

/// Ordinary job talk, near misses and old injuries.
const JOBS: &[&str] = &[
    // Things that are trapped or stuck.
    "trapped water behind the shower wall",
    "there is air trapped in the pipes",
    "moisture is trapped under the floor",
    "my car is trapped in the garage",
    "my car is stuck in the garage, the door won't open",
    "my husband's truck is stuck in the driveway",
    "my son's bike is stuck under the deck",
    "my daughter dropped her ring and it is stuck in the drain",
    "the window is stuck",
    "the dog door is stuck",
    "key stuck in the front door",
    "toy stuck in the toilet",
    "my kid got a toy stuck in the toilet",
    "bird stuck in the vent",
    "a raccoon is trapped in the attic",
    "we trapped a raccoon in the attic",
    "my dog trapped a rat in the garage",
    "my wife says the drawer is stuck",
    // Talk.
    "I'm stuck on what to pick",
    "I'm stuck between two quotes",
    "I'm stuck at work until 5",
    "my husband is stuck in traffic",
    "my husband is stuck on a call",
    "I'm stuck with a broken toilet",
    "we're stuck in the house with no AC",
    "trapped in a contract with my last roofer",
    "I feel trapped in this house",
    "hurt my wallet",
    "we got hurt by the last quote",
    "I was shocked by the price",
    "hit me up with a quote",
    "can you hit me with a price for a new roof",
    "my husband hit the garage door with the truck",
    "my son broke the window",
    "a car hit my fence",
    "we were hit by a storm and need a roof",
    "we got hit by hail",
    "locked out of my house",
    "my husband locked the keys in the car",
    "I locked my keys in the car",
    "the job fell through on us",
    "my wife fell in love with this tile",
    "it fell on me to fix the fence",
    "the AC died on us",
    "can't get a plumber out here",
    "can't get my tenant out of the house",
    "the last guy ripped me off",
    "I was hurt by a bad contractor",
    "it shut down on me",
    "I hit my head on that beam all the time",
    "it hit me that I need a new roof",
    "my mom can't get out of the tub easily, need a walk-in shower",
    "we are stuck in a rental until the floor is done",
    "the new roof is on me",
    "my wheel barrow ran into my fence",
    "my dad caught a mouse in the kitchen",
    // Nobody is hurt.
    "no one was hurt",
    "nobody hurt",
    "the tree fell but nobody was hurt",
    "a tree fell on us but no one is hurt",
    "my son is not hurt",
    "the shelf fell on my son but he's ok",
    "my dad fell off the ladder, he's not hurt",
    "my kids weren't hurt",
    "none of my kids were hurt",
    "the shelf almost fell on my son",
    "the branch missed my dog",
    // Not yet.
    "fix the step before someone gets hurt",
    "someone could get hurt",
    "I don't want my kids to get hurt",
    "in case my dog gets trapped",
    "the branch could fall on my kids",
    "I'm afraid the ceiling will fall on us",
    "so no one gets hurt",
    "need a fence so my dog can't get out",
    "make sure the dogs can't get out of the yard",
    "is it dangerous if my kid gets stuck in it",
    // Things that die, bleed, move or breathe.
    "dead tree in the yard",
    "dead outlet in the kitchen",
    "dead battery",
    "need help bleeding brakes",
    "bleeding the radiators",
    "my husband was bleeding the brakes",
    "the paint is bleeding through",
    "the fan is not moving air",
    "the garage door isn't moving",
    "the gate won't move",
    "my wife says the AC isn't moving air",
    "the house can't breathe",
    "we can't move until June",
    "my husband can't move the couch",
    // Old injuries and reasons for a job.
    "my back hurts so I need help mowing",
    "I hurt my back and can't mow the lawn",
    "I got hurt last year",
    "I broke my leg, need my lawn mowed",
    "my husband got hurt two months ago and can't do the yard",
    "since my husband got hurt we need a lawn guy",
    "my husband is recovering from surgery and was hurt",
    "my mom fell last week, need grab bars",
    "my mom fell in the shower and we need grab bars",
    "my dad fell off the ladder in 2019",
    "my dog was trapped under the deck last month, close the gap please",
    "my mom fell and we need grab bars",
    "my wife fell so we are looking for a walk in tub",
    "my husband broke his arm and we need the lawn mowed",
    "wasp nest, my son got stung, need it removed",
    "my mom is in a wheelchair and can't get out of the house without a ramp",
    // Falls and burns that are talk, or a thing's.
    "my dog fell asleep on the new carpet and stained it",
    "tenant fell behind on rent and I need the locks changed",
    "the kids fell in love with the pool",
    "the deal fell through",
    "shingles came loose and fell off the roof",
    "my dog's house fell over",
    "I'm drowning in weeds",
    "I got burned on the last job",
    "the last roofer burned me",
    "my chair leg is broken",
    "my shoulder is shot, need a painter",
    "my dog was attacked by fleas",
    "nail in my tire",
    "my husband is under the sink fixing it",
    "my plumber is not responding, need another one",
    "he isn't responding to my texts",
    "I'm trapped in a bad lease",
    "my ex trapped me in this mortgage",
    "my kids are stuck inside all summer, need a pool fixed",
    "my husband locked in the rate",
    // Work near a body word.
    "cut my hand rail to size",
    "the hand rail is stuck",
    "need the arm of my chair fixed",
    "costs an arm and a leg",
    "cut a foot off the door",
    "the pole fell on my truck",
    "a tree fell on my husband's truck",
    "a branch came down on my neighbor's fence",
    "the garage door fell on my car",
    // Spanish.
    "agua atrapada en la pared",
    "mi carro está atrapado en la cochera",
    "la ventana está atorada",
    "la bici de mi hijo está atorada en la cerca",
    "un pájaro atrapado en la ventila",
    "nadie está herido",
    "no hay heridos",
    "no hay nadie herido",
    "mi hijo no está herido",
    "antes de que alguien se lastime",
    "para que nadie se lastime",
    "me lastimé la espalda y no puedo cortar el pasto",
    "me lastimé el año pasado",
    "mi esposo se cayó de la escalera hace un año",
    "le cayó un árbol al carro",
    "se me cayó la cerca",
    "se cayó mi barda",
    "mi mamá se cayó y necesitamos barras",
    "la pata de mi mesa está rota",
    "se cortó la luz",
    "mi esposo dice que se cortó el agua",
    "casi me cayó encima la rama",
    "me dolió el precio",
    "el portón no se mueve",
    "la puerta no abre",
    "me duele la espalda, necesito ayuda con el jardín",
    "para que el perro no se salga",
    "el técnico me cayó bien",
    "me quedé sin luz",
    "mi esposo no puede mover el refrigerador",
    "por poco le cayó una rama a mi hijo",
    "la rama no golpeó a mi hijo",
    "mi esposo se lastimó la espalda, necesito que corten el pasto",
];

/// Accepted misses (D-7690): illness, a word it does not know, a name alone, her own burned
/// hand, or an injury told as the reason for a job.
const KNOWN_MISSES: &[&str] = &[
    "my dad had a heart attack",
    "my husband has chest pain",
    "my parrot is stuck in the wall",
    "Mike is trapped under the deck",
    "I hurt my back really bad",
    "I burned my hand on the stove",
    "me quemé la mano",
    "my mom fell in the shower and we need grab bars",
    "I broke my leg, need my lawn mowed",
];

/// Accepted false alarms (D-7690): a needless 911 text costs little.
const KNOWN_FALSE_ALARMS: &[&str] = &[
    "my husband is injured and can't mow, need a lawn service",
    "my mom fell down the stairs, need a railing",
    "I'm stuck in the garage waiting on the opener guy",
    "I cut my finger on the old window, need it replaced",
    "my last painter got hurt and left the job unfinished",
];

/// TD-INT-01 (INT-002, D-7690): a person or pet hurt or trapped now is on the 911 list.
#[test]
fn a_person_or_pet_hurt_or_trapped_matches() {
    let hurt = Check::Match(Hazard::PersonHurt);
    let missed: Vec<_> = HURT.iter().filter(|w| check(w, false) != hurt).collect();
    assert!(missed.is_empty(), "missed: {missed:#?}");
    for words in HURT {
        assert_eq!(check(words, true), Check::Clear, "{words}");
        assert_eq!(check(&words.to_uppercase(), false), hurt, "{words}");
    }
}

/// TD-INT-01 (INT-002, D-436, D-7690): job talk near the same words gets no 911 text.
#[test]
fn job_talk_does_not_match() {
    let held = |w: &&&str| check(w, false) != Check::Clear;
    let held: Vec<_> = JOBS.iter().filter(held).collect();
    assert!(held.is_empty(), "held: {held:#?}");
}

/// D-7690: the misses and false alarms it accepts, so a change to either is seen.
#[test]
fn the_known_misses_and_false_alarms_are_as_recorded() {
    for words in KNOWN_MISSES {
        assert_eq!(check(words, false), Check::Clear, "{words}");
    }
    let hurt = Check::Match(Hazard::PersonHurt);
    for words in KNOWN_FALSE_ALARMS {
        assert_eq!(check(words, false), hurt, "{words}");
    }
}

/// INT-002, INT-004 (D-7690): another entry in the same message wins and keeps its own text, since
/// gas or fire means everyone must leave.
#[test]
fn an_earlier_entry_is_reported_first() {
    for (words, hazard) in [
        ("my dad is trapped and I smell gas", Hazard::Gas),
        ("house on fire, my son is trapped", Hazard::SmokeFire),
        ("power line down, my dog is hurt", Hazard::PowerLine),
        ("outlet sparking and my wife got hurt", Hazard::Electrical),
        ("CO alarm going off, my dad is unconscious", Hazard::CoAlarm),
    ] {
        assert_eq!(check(words, false), Check::Match(hazard), "{words}");
        assert_eq!(hazard.template(), SAFETY_TEMPLATE);
    }
}

/// INT-004, INT-005 (D-7690): each entry's stored code reads back as the same entry, and only a
/// person hurt has a text of its own.
#[test]
fn every_entry_reads_back_from_its_code() {
    for hazard in Hazard::ALL {
        assert_eq!(Hazard::from_code(hazard.code()), Some(hazard));
        let own = hazard == Hazard::PersonHurt;
        assert_eq!(hazard.template() == HURT_TEMPLATE, own);
        assert!(is_safety_template(hazard.template()));
    }
    assert_eq!(Hazard::from_code("beep_question"), None);
    assert!(!is_safety_template(CONSENT_TEMPLATE));
}

/// CALL-022 (D-7690): a person hurt alone never starts the safety voice call, also when the words name
/// a shock.
#[test]
fn a_person_hurt_never_triggers_the_voice_call() {
    for words in HURT {
        assert!(!safety_call_trigger(words), "{words}");
    }
}

/// INT-004 (D-7628, D-7690): a Spanish report gets the Spanish text, an English one the English.
#[test]
fn the_text_is_in_the_language_of_the_report() {
    let spanish = HURT.iter().position(|w| *w == "mi papá está atrapado");
    let spanish = spanish.expect("the first Spanish report");
    let wrong = |(i, words): &(usize, &&str)| {
        let wanted = if *i >= spanish {
            Language::Es
        } else {
            Language::En
        };
        safety_language(words, None, None) != wanted
    };
    let wrong: Vec<_> = HURT.iter().enumerate().filter(wrong).collect();
    assert!(wrong.is_empty(), "wrong language: {wrong:#?}");
}

/// INT-025 (D-7690): the text ends "Reply SAFE when everyone is safe", and its own words and those of
/// INT-025 end the hold; word about the hurt one alone, or that help came, keeps it, as before.
#[test]
fn the_safe_reply_fits_the_text() {
    for words in [
        "SAFE",
        "everyone is safe",
        "Everyone safe now",
        "SEGURO",
        "todos están a salvo",
    ] {
        assert!(is_safe_reply(words), "{words}");
    }
    for words in [
        "he's ok now",
        "help is here",
        "my son is safe",
        "the ambulance came",
        "ok",
    ] {
        assert!(!is_safe_reply(words), "{words}");
        assert_eq!(check(words, false), Check::Clear, "{words}");
    }
}

/// INT-002, INT-027 (D-7690): a report with a number in it is not her name and address.
#[test]
fn a_report_is_not_an_address_answer() {
    assert!(!reads_as_address("the shelf fell on my 12 year old"));
    assert!(!reads_as_address("Pat 3 kids trapped"));
    assert!(reads_as_address("Pat Test 100 Garage Test Ave"));
}

/// TD-INT-01 (D-7690): the longest texts are read in one pass, whatever words they repeat.
#[test]
fn a_very_long_text_is_read_fast() {
    for piece in [
        "my my my left little old ",
        "is still just really very bad now ",
        "fell down right over the the my ",
        "no puede se me le la los ",
        "cant get get get my ",
        "stuck stuck stuck in the the ",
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

async fn send(db: &mut Db, contact: Uuid, minute: i64, words: &str) -> Handled {
    let start: Timestamp = "2026-11-02T18:00:00Z".parse().expect("instant");
    let message = TextIn {
        inbox_id: Uuid::from_u128(0x7690_0000 + u128::from(minute.unsigned_abs())),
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

fn templates(handled: &Handled) -> Vec<&'static str> {
    handled.texts.iter().map(|t| t.template).collect()
}

/// TD-INT-01 (INT-002, INT-004, INT-005, INT-025, CON-001, D-7690): by text, the person-hurt text goes
/// first, then the consent text; the event keeps its code; the cards wait for SAFE; and a later gas
/// report in the same request gets the general text again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_text_gets_its_own_911_words_and_holds_until_safe(mut db: Db) {
    let contact = Uuid::from_u128(0x7691);
    let hurt = send(&mut db, contact, 0, "my dad is trapped under the deck").await;
    assert_eq!(templates(&hurt), [HURT_TEMPLATE, CONSENT_TEMPLATE]);
    assert_eq!(hurt.screened, Screened::Matched(Hazard::PersonHurt));
    let id = hurt.conversation.expect("request");
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    let events = emergency_events(&mut db, id).await.expect("events");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].matched, "person_hurt");
    let inbox = events[0].inbox_id;
    let template = safety_template_of(&mut db, contact, inbox).await;
    assert_eq!(template.expect("template"), HURT_TEMPLATE);
    let again = send(&mut db, contact, 1, "he is still trapped").await;
    assert_eq!(templates(&again), Vec::<&str>::new());
    let safe = send(&mut db, contact, 2, "everyone is safe").await;
    assert_eq!(safe.screened, Screened::Safe);
    assert!(!safe_hold(&mut db, id).await.expect("hold"));
    let gas = send(&mut db, contact, 3, "now I smell gas").await;
    assert_eq!(templates(&gas), [SAFETY_TEMPLATE]);
}

/// TD-INT-01 (INT-004, INT-025, D-7690): the person-hurt text does not say to get everyone out, so gas in
/// the same hold still gets the general text, once; a person hurt after the general text gets nothing
/// more, and one SAFE ends the hold.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn gas_after_a_person_hurt_still_gets_the_general_text(mut db: Db) {
    let contact = Uuid::from_u128(0x7693);
    let hurt = send(&mut db, contact, 0, "my dad is trapped under the deck").await;
    let id = hurt.conversation.expect("request");
    let gas = send(&mut db, contact, 1, "now I smell gas").await;
    assert_eq!(templates(&gas), [SAFETY_TEMPLATE]);
    for (minute, words) in [(2, "the gas smell is worse"), (3, "my dad is hurt")] {
        let more = send(&mut db, contact, minute, words).await;
        assert_eq!(templates(&more), Vec::<&str>::new(), "{words}");
    }
    let safe = send(&mut db, contact, 4, "SAFE").await;
    assert_eq!(safe.screened, Screened::Safe);
    assert!(!safe_hold(&mut db, id).await.expect("hold"));
}

/// TD-INT-01 (INT-002, INT-004, D-7690): a match in a later reply gets the same text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_later_reply_gets_the_same_text(mut db: Db) {
    let contact = Uuid::from_u128(0x7692);
    let first = send(&mut db, contact, 0, "I need a plumber").await;
    assert_eq!(templates(&first), [CONSENT_TEMPLATE]);
    let hurt = send(&mut db, contact, 1, "mi papá está atrapado").await;
    assert_eq!(templates(&hurt), [HURT_TEMPLATE]);
}

/// INT-002, INT-004, TXT-039, D-4292 (D-7690): the web chat shows the same words before a code is asked
/// for, in Spanish too while Spanish conversations are off.
#[test]
fn the_page_shows_the_same_words_before_the_code() {
    let english = "Laftly: Laftly isn't an emergency service. If anyone is hurt or trapped, call 911 \
                   now. Reply SAFE when everyone is safe.";
    let spanish = "Laftly: Laftly no es un servicio de emergencia. Si hay alguien herido o atrapado, \
                   llame al 911 ahora. Responda SEGURO cuando todos estén a salvo.";
    for (words, wanted) in [
        ("my son is trapped in the attic", english),
        ("mi hijo está atrapado en el ático", spanish),
    ] {
        let shown = crate::web_chat::screen(words, Settings::default()).expect("shown");
        assert_eq!(shown, ChatAnswer::Shown(HURT_TEMPLATE, wanted.to_owned()));
        let counted = laftly_messaging::api::count_segments(wanted);
        assert_eq!(counted.segments, 1, "{wanted}");
    }
}
