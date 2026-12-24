//! Garage door work never reaches a handyman at any price (LIC-005, D-7629; TD-LIC-01, TD-LIC-09):
//! the homeowner's words in English and Spanish, the candidate job types, and the paint, seal,
//! trim and nearby work a handyman may still do. Every text is fake.

use crate::api::{
    CityListStanding, Eligibility, Holder, Job, JobRequest, LicenseKind, NeverHandyman,
    NoCardReason, eligibility_for_request, never_handyman,
};

/// Garage door work, however it is said.
const GARAGE_WORK: &[&str] = &[
    "garage door will not open",
    "my garage door doesn't open",
    "garage door not working",
    "garage door wont go up",
    "my garage door is hanging",
    "a car hit my garage door",
    "rollers on my garage door are worn",
    "garage door goes back up by itself",
    "garage door fell on my leg",
    "la puerta de la cochera no sube",
    "la puerta del garaje no funciona",
    "Heard a loud bang in the garage and now the door won't open",
    "Garage door opener just clicks and the door doesn't move",
    "Backed into garage door panel is bent",
    "heard a huge bang in garage and now door wont open",
    "garage door is crooked and hanging on one side",
    "se rompió el resorte de la cochera",
    "opener just clicks, door doesnt move",
    "want new insulated garage door and opener 16x7",
    "door reverses every time it closes",
    "garage door kinda loud",
    "garage-door won\u{2019}t open",
    "need a garage door tune up",
    "look at my garage door",
    "my garage won't open",
    "mi cochera no abre",
    "no abre el garaje",
    "El portón de la cochera está atorado",
    "abridor de la cochera no funciona",
    "quiero una puerta de cochera nueva",
    "fix the garage door and paint it",
    "the garage door needs to be fixed and painted",
    "paint the garage door, it won't close",
    "replace the weather strip, and the garage door spring broke",
    "the shelf by the garage door fell and now the garage door is stuck",
    "new garage door, painted white",
    "the garage door is broken and the paint is peeling",
    "garage door goes up then comes back down",
    "lubricate the garage door",
    "torsion spring replaced",
    "overhead door stuck",
    "the door of my garage is stuck",
    "arreglar la puerta de la cochera y pintarla",
    "la puerta nueva de la cochera no cierra",
    "a car hit the door in my garage",
    "door in garage wont close",
];

/// Work on the door's surface, beside it, or on another door.
const HANDYMAN_WORK: &[&str] = &[
    "Paint the garage door, it looks slow and heavy",
    "paint new garage door",
    "Trim and garage door are peeling, need repainting",
    "replace the weather strip on my garage door",
    "replace the garage door weather strip",
    "the rubber on my garage door needs to be replaced",
    "garage door weather strip is torn and needs to be replaced",
    "replace the rubber seal at the bottom of the garage door",
    "pintar la puerta de la cochera",
    "la puerta de la cochera necesita pintura",
    "cambiar el burlete de la puerta de la cochera",
    "patch the drywall by the garage door",
    "hang a shelf over my garage door",
    "put hooks next to the garage door",
    "parchar la pared junto a la puerta de la cochera",
    "the door to the garage wont close",
    "the closet door is stuck, the ladder is in the garage",
    "side door in the garage wont latch",
    "bedroom door won't close",
    "door knob in the garage is stuck",
    "hang shelves in the garage",
    "the back door sticks",
    "la puerta de la recamara no cierra",
    "fence gate wont close",
    "sliding door came off track",
    "garage window screen",
    "door repair",
    "install rubber seal on new garage door",
    "the garage cabinet door is loose",
    "front door won't close",
];

fn read(text: &str, candidate: &str) -> Option<NeverHandyman> {
    never_handyman(&JobRequest {
        text,
        candidates: &[candidate.to_owned()],
    })
}

fn card(text: &str) -> Eligibility {
    let job = Job {
        category: "handyman".to_owned(),
        job_type: "door repair".to_owned(),
        license: LicenseKind::None,
        handyman_allowed: true,
        listed: true,
    };
    let holder = Holder {
        handyman: true,
        city_list: CityListStanding::Matched,
        ..Holder::default()
    };
    let candidates = ["door repair".to_owned()];
    let request = JobRequest {
        text,
        candidates: &candidates,
    };
    eligibility_for_request(&job, &holder, &request)
}

/// TD-LIC-09 (LIC-005, D-7629): garage door work read as a handyman's "door repair" gets no
/// handyman card.
#[test]
fn garage_door_work_never_reaches_a_handyman() {
    for text in GARAGE_WORK {
        assert_eq!(
            read(text, "door repair"),
            Some(NeverHandyman::GarageDoor),
            "{text}"
        );
        assert_eq!(
            card(text),
            Eligibility::NoCard(NoCardReason::RefusedJobType),
            "{text}"
        );
    }
}

/// TD-LIC-09 (LIC-005, D-7629): paint, a rubber seal, trim, work beside the door and a room's own
/// door stay handyman work.
#[test]
fn surface_and_nearby_work_still_reaches_a_handyman() {
    for text in HANDYMAN_WORK {
        assert_eq!(read(text, "door repair"), None, "{text}");
        assert_eq!(card(text), Eligibility::HandymanCard, "{text}");
    }
}

/// TD-LIC-09 (LIC-005, D-7629): each garage door job type blocks a handyman as a candidate, whatever
/// the words say; the handyman's own job types do not.
#[test]
fn garage_door_candidates_never_reach_a_handyman() {
    for candidate in [
        "spring repair",
        "cable or track repair",
        "opener repair",
        "opener replacement",
        "door replacement",
        "garage_doors_other",
        "garage door spring",
    ] {
        assert_eq!(
            read("please help", candidate),
            Some(NeverHandyman::GarageDoor),
            "{candidate}"
        );
    }
    for candidate in ["door repair", "shelves", "drywall patch", "fence repair"] {
        assert_eq!(read("please help", candidate), None, "{candidate}");
    }
}

/// TD-LIC-09 (LIC-021, LIC-022): gas, smoke alarms, sprinklers and permit work keep their own
/// reason when a garage door is named too.
#[test]
fn earlier_reasons_come_first() {
    for (text, reason) in [
        ("gas smell and the garage door is stuck", NeverHandyman::Gas),
        (
            "smoke alarm and garage door opener",
            NeverHandyman::SmokeAlarm,
        ),
        (
            "remove the wall by the garage door, it is stuck",
            NeverHandyman::PermitType,
        ),
    ] {
        assert_eq!(read(text, "door repair"), Some(reason), "{text}");
    }
}
