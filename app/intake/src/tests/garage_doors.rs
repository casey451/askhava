//! How the keyword rules read garage door words (AI-011, INT-012, LIC-005; D-7629): every trade a
//! first message names, not only the first, so one fault never reads as two jobs and garage door
//! work never reads as a handyman's. Pure cases, fake text only.

use crate::golden_run::golden_rows;
use crate::matching::keyword_reading;

/// AI-011, LIC-005 (D-7629): each garage door golden row names that trade and no other.
#[test]
fn golden_garage_door_rows_name_one_trade() {
    let rows = golden_rows().expect("golden set");
    let garage: Vec<_> = rows.iter().filter(|r| r.trade == "garage_doors").collect();
    assert_eq!(garage.len(), 11);
    for row in garage {
        let trades = keyword_reading(&row.text).trades;
        assert_eq!(trades, ["garage_doors"], "{}: {}", row.id, row.text);
    }
}

/// AI-011, LIC-005 (D-7629): a garage door fault in everyday words, English and Spanish, is garage
/// doors alone: no handyman, and no electrician for a door panel.
#[test]
fn garage_door_faults_name_garage_doors_alone() {
    for words in [
        "garage door will not open",
        "my garage door doesn't open",
        "garage door not working",
        "garage door wont go up",
        "my garage door is hanging",
        "a car hit my garage door",
        "rollers on my garage door are worn",
        "garage door goes back up by itself",
        "garage door fell on my leg",
        "garage door wont latch",
        "backed into garage door panel is bent",
        "panel on my garage door is dented",
        "la puerta de la cochera no sube",
        "la puerta del garaje no funciona",
        "el porton de la cochera no abre",
        "mi cochera no abre",
        "my garage wont open",
        "heard a huge bang in garage and now door wont open",
        "opener just clicks, door doesnt move",
        "door reverses every time it closes",
        "garage door wont open and the paint is peeling",
    ] {
        assert_eq!(keyword_reading(words).trades, ["garage_doors"], "{words}");
    }
}

/// AI-011 (D-7629): paint is painting, a rubber seal or work beside the door is a handyman's, and a
/// room's door stays a handyman's.
#[test]
fn garage_door_paint_seals_and_other_doors_keep_their_trades() {
    for (words, trade) in [
        ("Paint the garage door, it looks slow and heavy", "painting"),
        ("paint new garage door", "painting"),
        (
            "Trim and garage door are peeling, need repainting",
            "painting",
        ),
        ("pintar la puerta de la cochera", "painting"),
        ("la puerta de la cochera necesita pintura", "painting"),
        ("replace the weather strip on my garage door", "handyman"),
        ("replace the garage door seal", "handyman"),
        ("cambiar el burlete de la puerta de la cochera", "handyman"),
        ("patch the drywall by the garage door", "handyman"),
        ("the door to the garage wont close", "handyman"),
        ("bedroom door wont close", "handyman"),
    ] {
        assert_eq!(keyword_reading(words).trades, [trade], "{words}");
    }
}

/// AI-011 (D-7629): a seal and a fault in one message name both trades, never the handyman alone.
#[test]
fn a_seal_beside_a_fault_still_names_garage_doors() {
    for words in [
        "replace my garage door seal and spring",
        "the seal on the bottom of the garage door and it wont open",
    ] {
        let trades = keyword_reading(words).trades;
        assert!(trades.contains(&"garage_doors"), "{words}: {trades:?}");
    }
}
