//! The trade question, word answers, the INT-010 after-window word share and INT-032's two trades
//! (TD-INT-04, TD-INT-35: INT-010, INT-012, INT-013, INT-015, INT-032). Pure cases, fake text only.

use jiff::{SignedDuration, Timestamp};

use crate::api::{
    Opinion, Reading, TradeAnswer, TradeQuestion, TradeStep, keyword_reading, second_opinion,
    starts_second, two_trades,
};
use crate::rules::{JOIN_SHARE_PERCENT, JOIN_WINDOW, follow_up_joins, shares_words};

fn question(options: &[&str], fallback: &str) -> TradeQuestion {
    TradeQuestion {
        options: options.iter().map(|o| (*o).to_owned()).collect(),
        fallback: fallback.to_owned(),
    }
}

fn owned(trades: &[&str]) -> Vec<String> {
    trades.iter().map(|t| (*t).to_owned()).collect()
}

fn hvac_or_handyman() -> TradeQuestion {
    question(&["hvac_repair", "handyman"], "hvac_repair")
}

fn trade(t: &str) -> TradeAnswer {
    TradeAnswer::Trade(t.to_owned())
}

/// TD-INT-04 (INT-012, D-103): "just a small repair" chooses handyman; "repair" alone, and a
/// word that only contains "air", never match heating/AC.
#[test]
fn td_int_04_word_answers_match_whole_words_only() {
    let q = hvac_or_handyman();
    assert_eq!(q.read("just a small repair"), trade("handyman"));
    assert_eq!(q.read("repair"), TradeAnswer::Unusable);
    assert_eq!(q.read("the repairman said so"), TradeAnswer::Unusable);
    assert_eq!(q.read("the AC one"), trade("hvac_repair"));
    assert_eq!(q.read("Heating!"), trade("hvac_repair"));
    assert_eq!(q.read("2"), trade("handyman"));
    assert_eq!(q.read("option #1 please"), trade("hvac_repair"));
    assert_eq!(q.read("3"), TradeAnswer::Unusable);
    assert_eq!(q.read("1 or 2"), TradeAnswer::Unusable);
    assert_eq!(q.read("AC or handyman"), TradeAnswer::Unusable);
    assert_eq!(q.read("Not sure"), TradeAnswer::NotSure);
    assert_eq!(q.read("no sé"), TradeAnswer::NotSure);
}

/// TD-INT-04 (INT-012, D-103): generic label words ("repair", "replacement") name no option, so
/// "just a small repair" picks handyman over appliance repair and "repair" alone picks nothing.
#[test]
fn td_int_04_generic_label_words_name_no_option() {
    let q = question(&["appliance_repair", "handyman"], "handyman");
    assert_eq!(q.read("just a small repair"), trade("handyman"));
    assert_eq!(q.read("the appliance"), trade("appliance_repair"));
    let roofs = question(&["roof_repair", "hvac_replacement"], "roof_repair");
    assert_eq!(roofs.read("repair"), TradeAnswer::Unusable);
    assert_eq!(roofs.read("a replacement"), TradeAnswer::Unusable);
    assert_eq!(roofs.read("the roof"), trade("roof_repair"));
}

/// TD-INT-04 (INT-015, D-103): option words come first; "no sé" is "Not sure" only nearly alone,
/// never inside an ordinary Spanish sentence.
#[test]
fn td_int_04_no_se_is_not_sure_only_alone() {
    let q = hvac_or_handyman();
    assert_eq!(q.read("No sé"), TradeAnswer::NotSure);
    assert_eq!(q.read("no sé cuál"), TradeAnswer::NotSure);
    assert_eq!(
        q.read("no se puede cerrar la puerta del patio"),
        TradeAnswer::Unusable
    );
    // L-1749: "it can't be done" is no "I don't know", however short.
    for words in ["no se puede", "No se puede.", "no se pudo", "no se pueden"] {
        assert_eq!(q.read(words), TradeAnswer::Unusable, "{words}");
    }
    for words in ["no sé.", "pues no sé", "no sé bien"] {
        assert_eq!(q.read(words), TradeAnswer::NotSure, "{words}");
    }
    assert_eq!(q.read("the AC, no sé"), trade("hvac_repair"));
    assert_eq!(q.read("not sure, maybe the handyman"), trade("handyman"));
}

/// TD-INT-04 (INT-015, D-103): the re-ask offers the same numbered options; a second unusable
/// reply applies the fallback and intake moves on, so the question is never asked a third time.
#[test]
fn td_int_04_reask_repeats_options_then_the_fallback_applies() {
    let readings = [
        Reading {
            trade: "electrical",
            job_type: None,
        },
        Reading {
            trade: "plumbing_repair",
            job_type: None,
        },
    ];
    let kw = keyword_reading("my thermostat is blank");
    let Opinion::Ask(q) = second_opinion(readings, &kw) else {
        panic!("the readings differ, so the trade is in doubt");
    };
    assert_eq!(q.options, ["electrical", "plumbing_repair", "hvac_repair"]);
    assert_eq!(
        q.step(q.read("hmm"), 1),
        TradeStep::AskAgain(q.options.clone()),
        "the re-ask repeats the numbered options"
    );
    assert_eq!(
        q.step(q.read("whatever"), 2),
        TradeStep::Fallback("hvac_repair".to_owned()),
        "exactly one keyword trade matched, so it is the fallback"
    );
    assert_eq!(
        q.step(q.read("not sure"), 1),
        TradeStep::Fallback("hvac_repair".to_owned())
    );
    assert_eq!(
        q.step(q.read("3"), 1),
        TradeStep::Chosen("hvac_repair".to_owned())
    );
}

/// TD-INT-04 (INT-015, D-103): with no keyword trade, or more than one, the fallback is the first
/// reading.
#[test]
fn td_int_04_fallback_is_the_first_reading_without_exactly_one_keyword_trade() {
    let readings = [
        Reading {
            trade: "electrical",
            job_type: None,
        },
        Reading {
            trade: "handyman",
            job_type: None,
        },
    ];
    for words in ["something is wrong", "the faucet and the furnace"] {
        let Opinion::Ask(q) = second_opinion(readings, &keyword_reading(words)) else {
            panic!("the readings differ");
        };
        assert_eq!(
            q.step(TradeAnswer::Unusable, 2),
            TradeStep::Fallback("electrical".to_owned())
        );
    }
}

/// TD-INT-04 (INT-013, D-104): agreeing readings with no other keyword trade settle the trade;
/// otherwise the question offers every distinct trade, up to three.
#[test]
fn td_int_04_question_only_when_the_trade_is_in_doubt() {
    let both = |t| {
        [Reading {
            trade: t,
            job_type: None,
        }; 2]
    };
    let settled = second_opinion(both("hvac_repair"), &keyword_reading("AC is warm"));
    assert_eq!(settled, Opinion::Settled("hvac_repair".to_owned()));
    let quiet = second_opinion(both("handyman"), &keyword_reading("odd noise"));
    assert_eq!(quiet, Opinion::Settled("handyman".to_owned()));
    let kw = keyword_reading("faucet, outlet and door");
    let Opinion::Ask(q) = second_opinion(both("hvac_repair"), &kw) else {
        panic!("the keywords name other trades");
    };
    assert_eq!(q.options, ["hvac_repair", "plumbing_repair", "electrical"]);
}

fn at(seconds: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    start + SignedDuration::from_secs(seconds)
}

fn numbered(range: std::ops::Range<usize>) -> String {
    range.map(|i| format!("w{i}")).collect::<Vec<_>>().join(" ")
}

/// INT-010. Neither repeating a word nor changing its accents gives it
/// another vote, even when the shared word occurs in both messages many times.
#[test]
fn the_join_share_counts_each_folded_word_once() {
    let message = "mi cañería, CANERIA y techo techo techo";
    let description = "la cañería cañería";
    assert!(shares_words(message, description, 50));
    assert!(!shares_words(message, description, 51));
    assert!(!shares_words("mi la y", description, 0));
    let distinct = numbered(0..1_000);
    assert!(!shares_words(&distinct, &numbered(510..1_500), 50));
    assert!(shares_words(&distinct, &numbered(500..1_500), 50));
}

/// TD-INT-35 (INT-010, D-485): after the window a same-trade message joins only when at least
/// half of its words, common words left out, are in the description: 5 of 10 joins, 49 of 100
/// opens a new job; one at exactly 2:00:00 follows that rule, and inside the window anything joins.
#[test]
fn td_int_35_after_two_hours_the_word_share_decides() {
    let description = numbered(0..49);
    let ten = format!("the {} my {}", numbered(0..5), numbered(200..205));
    assert!(shares_words(&ten, &description, JOIN_SHARE_PERCENT));
    let hundred = format!("{} {}", numbered(0..49), numbered(300..351));
    assert!(!shares_words(&hundred, &description, JOIN_SHARE_PERCENT));
    assert!(!shares_words("the my is", "the my is", JOIN_SHARE_PERCENT));
    let two_hours = at(7200);
    let joins = |now, same, msg: &str| {
        follow_up_joins(
            at(0),
            now,
            JOIN_WINDOW,
            same,
            msg,
            &description,
            JOIN_SHARE_PERCENT,
        )
    };
    assert!(joins(two_hours, true, &ten));
    assert!(!joins(two_hours, true, &hundred));
    assert!(
        !joins(two_hours, false, &ten),
        "another trade after the window opens a new job"
    );
    assert!(joins(at(7199), false, "different trade words"));
}

/// TD-INT-35 (INT-032, D-493): "Leaky faucet and broken outlet" starts plumbing and offers
/// electrical through the "That's 2 jobs" reply; ALSO or TAMBIÉN alone starts the second job.
#[test]
fn td_int_35_two_trades_and_the_also_reply() {
    assert_eq!(
        two_trades("Leaky faucet and broken outlet"),
        Some(("plumbing_repair", "electrical"))
    );
    assert_eq!(two_trades("Leaky faucet under the sink"), None);
    assert!(starts_second("ALSO"));
    assert!(starts_second("También!"));
    assert!(starts_second(" also "));
    assert!(!starts_second("also the door"));
    assert!(!starts_second("ok"));
}

/// TD-INT-22 (INT-012, INT-015, D-7602): an option she refuses is not named, and the other one is not
/// guessed from it; an option said plainly beside a refused one is the answer.
#[test]
fn td_int_22_a_refused_option_is_not_chosen() {
    let ask = TradeQuestion {
        options: vec!["roof_repair".to_owned(), "plumbing_repair".to_owned()],
        fallback: "plumbing_repair".to_owned(),
    };
    for words in [
        "not plumbing",
        "Not the plumbing one",
        "it isn't really plumbing",
        "no es plomeria",
        "no plumbing",
        "not a leak",
        "not 2",
        "not plumbing, not the roof",
    ] {
        assert_eq!(ask.read(words), TradeAnswer::Unusable, "{words}");
    }
    for (words, trade) in [
        ("plumbing", "plumbing_repair"),
        ("no, plumbing", "plumbing_repair"),
        ("not plumbing, the roof", "roof_repair"),
        ("the roof, not plumbing", "roof_repair"),
        ("the pipe is not dripping now", "plumbing_repair"),
        ("2", "plumbing_repair"),
    ] {
        assert_eq!(
            ask.read(words),
            TradeAnswer::Trade(trade.to_owned()),
            "{words}"
        );
    }
    assert_eq!(ask.read("not sure"), TradeAnswer::NotSure);
}

/// TD-INT-22 (INT-012, D-7609): the options a reply only refuses; one it also names plainly, or a
/// reply that names none, refuses nothing.
#[test]
fn td_int_22_the_options_a_reply_refuses() {
    let q = question(&["roof_repair", "plumbing_repair"], "plumbing_repair");
    let (roof, plumbing) = ("roof_repair", "plumbing_repair");
    for (words, refused) in [
        ("not plumbing", &[plumbing][..]),
        ("not 2", &[plumbing]),
        ("not roofing, it isn't the roof", &[roof]),
        ("not plumbing, not the roof", &[roof, plumbing]),
        ("not plumbing, the plumbing one", &[]),
        ("no, plumbing", &[]),
        ("neither", &[]),
        ("both", &[]),
        ("2", &[]),
    ] {
        assert_eq!(q.refused(words), refused, "{words}");
    }
    assert_eq!(q.read("no, plumbing"), trade(plumbing));
}

/// TD-INT-22 (INT-015, INT-012, D-7609): the fallback stands unless she refused it; then the first
/// offered trade she did not refuse; with every one refused, the fallback.
#[test]
fn td_int_22_a_refused_fallback_gives_way() {
    let (a, k, k1, k2) = ("roof_repair", "plumbing_repair", "electrical", "handyman");
    let two = question(&[a, k], k);
    let three = question(&[a, k1, k2], a);
    for (q, refused, applied) in [
        (&two, &[][..], k),
        (&two, &[k], a),
        (&two, &[a], k),
        (&two, &[a, k], k),
        (&three, &[a], k1),
        (&three, &[a, k1], k2),
        (&three, &[k1], a),
        (&three, &[k2], a),
        (&three, &[k1, a, k2], a),
    ] {
        assert_eq!(
            q.fallback_without(&owned(refused), None),
            applied,
            "{refused:?}"
        );
    }
}

/// TD-INT-22 (INT-013, INT-015, D-7614): a trade the AI is only fairly sure of comes after the trades
/// her words named, once, and the first of those is the fallback.
#[test]
fn td_int_22_a_fairly_sure_trade_is_offered_last() {
    let (a, k1, k2) = ("roof_repair", "plumbing_repair", "electrical");
    for (ai, keywords, options) in [
        (a, &[k1][..], &[k1, a][..]),
        (a, &[k1, k2], &[k1, k2, a]),
        (k2, &[k1, k2], &[k1, k2]),
    ] {
        let q = TradeQuestion::offering_unsure(ai, keywords);
        assert_eq!((q.options, q.fallback.as_str()), (owned(options), k1));
    }
}

/// TD-INT-22 (INT-015, D-7609, D-7614): a refusal never lands on the trade only the AI read, unsure.
#[test]
fn td_int_22_a_fairly_sure_trade_is_never_applied_for_her() {
    let (a, k1, k2) = ("roof_repair", "plumbing_repair", "electrical");
    for (keywords, refused, applied) in [
        (&[k1][..], &[k1][..], k1),
        (&[k1, k2], &[k1], k2),
        (&[k1, k2], &[k1, k2], k1),
        (&[k1, k2], &[a], k1),
    ] {
        let q = TradeQuestion::offering_unsure(a, keywords);
        let got = q.fallback_without(&owned(refused), Some(a));
        assert_eq!(got, applied, "{keywords:?} refused {refused:?}");
    }
}

/// The options roof repair and plumbing, plumbing the fallback, and what `reply` refuses and reads as.
fn heard(reply: &str) -> (Vec<String>, TradeAnswer) {
    let q = question(&["roof_repair", "plumbing_repair"], "plumbing_repair");
    (q.refused(reply), q.read(reply))
}

/// TD-INT-22 (INT-012, INT-015, D-7609): the ways a homeowner turns an option down, in both languages.
#[test]
fn td_int_22_refusals_in_both_languages() {
    let (roof, plumbing) = ("roof_repair", "plumbing_repair");
    for (reply, refused) in [
        ("I don't want a plumber", plumbing),
        ("I do not need a plumber", plumbing),
        ("i dont really need any plumbing", plumbing),
        ("we're not looking for a plumber", plumbing),
        ("no need for a plumber", plumbing),
        ("I don't think it's plumbing", plumbing),
        ("I don't think it's a leak", plumbing),
        ("I don't want 2", plumbing),
        ("not roofing", roof),
        ("I don't need a roofer", roof),
        ("no es plomería", plumbing),
        ("No es de plomería.", plumbing),
        ("no quiero plomero", plumbing),
        ("no necesito un plomero", plumbing),
        ("no creo que sea plomería", plumbing),
        ("no quiero el 2", plumbing),
        ("no es el techo", roof),
        ("no es del techo", roof),
    ] {
        let want = (vec![refused.to_owned()], TradeAnswer::Unusable);
        assert_eq!(heard(reply), want, "{reply}");
    }
    assert_eq!(heard("not sure, but not plumbing").0, [plumbing]);
    assert_eq!(heard("not sure, but not plumbing").1, TradeAnswer::NotSure);
}

/// TD-INT-22 (INT-012, D-7609): doubt, a request, a question or a wish about the problem refuses
/// nothing, and still chooses what it chose before.
#[test]
fn td_int_22_what_is_no_refusal() {
    for reply in [
        "I don't know, plumbing I guess",
        "i dont know plumbing i guess",
        "not sure, maybe plumbing",
        "no I need a plumber",
        "no, I need a plumber",
        "no need a plumber",
        "no it's plumbing",
        "no it is the plumbing",
        "why don't you send a plumber",
        "don't you think it's plumbing",
        "I don't know, I think it's plumbing",
        "I don't want the leak to get worse",
        "I don't want it leaking anymore",
        "can't find a plumber",
        "I don't want the roof, plumbing",
        "I don't need a plumber tomorrow, I need a plumber today",
        "I can't believe it's the plumbing",
    ] {
        let (refused, read) = heard(reply);
        assert!(!refused.contains(&"plumbing_repair".to_owned()), "{reply}");
        assert_eq!(read, trade("plumbing_repair"), "{reply}");
    }
    for reply in [
        "no sé",
        "no, quiero plomero",
        "plomería",
        "quiero plomero",
        "I don't want the roof to get worse",
    ] {
        assert!(heard(reply).0.is_empty(), "{reply}");
    }
}

/// TD-INT-04 (INT-012, L-1748, D-7632): a number beside another option's name is no answer; beside its
/// own option's words, or words that name none, or a refused one, the number stands.
#[test]
fn td_int_04_a_number_and_another_options_name_is_unusable() {
    let q = question(&["plumbing_repair", "hvac_repair"], "plumbing_repair");
    for words in ["2 plumbing", "plumbing, 2", "2 plumber", "1 the AC"] {
        assert_eq!(q.read(words), TradeAnswer::Unusable, "{words}");
    }
    for (words, option) in [
        ("2", "hvac_repair"),
        ("1 plumbing", "plumbing_repair"),
        ("option 2 please", "hvac_repair"),
        ("2, not plumbing", "hvac_repair"),
        ("2, my AC leaks", "hvac_repair"),
    ] {
        assert_eq!(q.read(words), trade(option), "{words}");
    }
}
