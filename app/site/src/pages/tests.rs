//! Tests for pages.

use askama::Template;
use jiff::SignedDuration;
use laftly_catalog::api::CategoryListing;
use laftly_core::api::brand;
use laftly_payments::api::Tier;
use sqlx::types::Uuid;

use super::{
    AccessibilityPage, BusinessFacts, BusinessHelpPage, BusinessPage, CityGuide, CoveragePage,
    EsBusinessPage, EsHomePage, EsHowItWorksPage, Fees, HelpPage, HowItWorksPage, RocComplaintPage,
    SampleCard, ServicesPage, Settings, SitePages, WORDS_MAX_CHARS, Waiting, WhoRuns, home_market,
    home_page, wait_words,
};

/// The home page with no numbers, `who`'s facts and a fake token.
fn home(who: WhoRuns) -> String {
    let pages = SitePages {
        who,
        ..SitePages::default()
    };
    home_page(&pages, false, None, (None, "fake-token".to_owned())).expect("renders")
}

/// INT-048: the home page reads the one market `markets.yaml` lists, so a second
/// market (the inventory) fails here and forces the copy question instead of a guess; and
/// every listed market has `short_name` and `state_name`, so a missing one fails `Ci`, not the
/// live page.
#[test]
fn d_1515_the_home_page_reads_the_one_market_with_both_names() {
    let markets = laftly_catalog::api::markets().expect("markets").markets();
    assert_eq!(
        markets.len(),
        1,
        "D-1515: a second market needs the home copy decided (T242's inventory)"
    );
    for market in markets {
        assert!(market.short_name.is_some(), "{} short_name", market.id);
        assert!(market.state_name.is_some(), "{} state_name", market.id);
    }
    let market = home_market().expect("market");
    let kicker = format!("{}, {}", market.name, market.state_name);
    let html = home(WhoRuns::default());
    assert!(html.contains(&format!("<p class=\"kicker\">{kicker}</p>")));
    assert!(html.contains(&format!("Local quotes for {} homes", market.short_name)));
}

/// WEB-009, A11Y-029, SEC-042: the request box posts to `/request` with the token, a
/// visible label, the hint tied by `aria-describedby`, no placeholder and the chat's limit.
#[test]
fn web_009_the_request_box_posts_with_a_label_and_the_token() {
    let html = home(WhoRuns::default());
    assert!(html.contains("<form class=\"request-box\" method=\"post\" action=\"/request\""));
    assert!(html.contains("<input type=\"hidden\" name=\"csrf\" value=\"fake-token\">"));
    assert!(html.contains("<label for=\"job\">What needs doing?</label>"));
    assert!(html.contains(&format!(
        "<textarea id=\"job\" name=\"words\" rows=\"3\" maxlength=\"{WORDS_MAX_CHARS}\" aria-describedby=\"job-hint\">"
    )));
    assert!(html.contains("<button type=\"submit\">Get quotes</button>"));
    assert!(!html.contains("placeholder"));
}

/// A tier's fee in whole dollars, read from the fee settings.
fn dollars(tier: Tier) -> u64 {
    tier.cents() / 100
}

/// TD-WEB-09 (WEB-026): both how-it-works pages hold the fee sentence with the amounts
/// of the fee tiers, so a changed fee setting changes the pages with it.
#[test]
fn td_web_09_the_fee_sentence_matches_the_fee_tiers() {
    let (name, (s, m, l)) = (
        brand().display_name(),
        (
            dollars(Tier::Small),
            dollars(Tier::Medium),
            dollars(Tier::Large),
        ),
    );
    let fees = Fees::from_tiers;
    let en = HowItWorksPage {
        banner_shown: false,
        fees: fees(),
    }
    .render()
    .expect("en");
    assert!(en.contains(&format!(
        "The business you choose pays {name} a set introduction fee (${s}, ${m} or ${l}, by quote size). You pay {name} nothing."
    )));
    let es = EsHowItWorksPage {
        banner_shown: false,
        fees: fees(),
    }
    .render()
    .expect("es");
    assert!(es.contains("<html lang=\"es\">"));
    assert!(es.contains(&format!(
        "(${s}, ${m} o ${l}, según el tamaño de la cotización)"
    )));
    assert!(es.contains(&format!("Usted no le paga nada a {name}.")));
}

/// TD-WEB-01 (WEB-003, WEB-004, WEB-005, WEB-009, WORD-002): the footer's "Homeowners" column,
/// tagline and statement, the launch-offer line and the chat offer; no directory, events or
/// /chat link and no script.
#[test]
fn td_web_01_footer_launch_offer_and_chat() {
    let html = home(WhoRuns::default());
    let footer = &html[html.find("<footer").expect("footer")..];
    assert!(footer.contains("<h2>Homeowners</h2>"));
    for link in [
        "/how-it-works\">How it works",
        "/services\">Services",
        "/request\">Get quotes",
        "/help\">Help",
    ] {
        assert!(footer.contains(link), "{link}");
    }
    assert!(footer.contains("Local quotes. Your choice."));
    let name = brand().display_name();
    assert!(footer.contains(&format!("{name} is not a contractor and does not perform, bid on or supervise work. We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly.")));
    assert!(html.contains("Launch offer: your first win is free, on any job size, when you join in the first 90 days or within 90 days after your trade opens."));
    assert!(html.contains("<a href=\"/request\">Get quotes</a>"));
    for gone in [
        "/chat\"",
        "/categories",
        "/events",
        "More than quotes",
        "<script",
    ] {
        assert!(!html.contains(gone), "{gone}");
    }
}

/// TD-WEB-07 (WEB-021, WEB-022): the "Who runs" block says "usually", carries the 911 note and
/// never "Safety texts go out at any hour."; each optional fact shows only when set.
#[test]
fn td_web_07_who_runs_block() {
    let name = brand().display_name();
    let bare = home(WhoRuns::default());
    assert!(bare.contains(&format!(
        "{name} is run by {}, a Lake Havasu City business.",
        brand().legal_name()
    )));
    assert!(bare.contains("help and charge questions usually within 2 days"));
    assert!(bare.contains(&format!("Don't rely on {name} in an emergency: call 911.")));
    assert!(bare.contains("a downed power line or someone hurt or trapped"));
    assert!(!bare.contains("Safety texts go out at any hour."));
    for absent in [
        "Mailing address",
        "Arizona Corporation Commission",
        "business license:",
    ] {
        assert!(!bare.contains(absent), "{absent}");
    }
    let full = home(WhoRuns {
        mailing_address: Some("PO Box 0000, Fake Town, AZ".to_owned()),
        record_url: Some("https://example.test/record".to_owned()),
        city_license: Some("FAKE-0000".to_owned()),
    });
    assert!(full.contains("Mailing address: PO Box 0000, Fake Town, AZ"));
    assert!(full.contains("<a href=\"https://example.test/record\">"));
    assert!(full.contains("Lake Havasu City business license: FAKE-0000"));
}

/// A switched-on fake category with `kind` of license.
fn trade(code: &str, plural: &str, kind: &str) -> CategoryListing {
    let (code, name, plural) = (code.to_owned(), format!("Fake {code}"), plural.to_owned());
    let license_kind = kind.to_owned();
    CategoryListing {
        id: Uuid::nil(),
        code,
        name,
        plural,
        enabled: true,
        license_kind,
    }
}

/// TD-WEB-01 (WEB-015): each licensed trade's section opens with "Get quotes from licensed
/// <plural>." and the long statement; a trade with no license never says "licensed".
#[test]
fn td_web_01_services_sections_open_with_the_licensed_line() {
    let html = ServicesPage {
        banner_shown: false,
        trades: vec![
            trade("fake_pipes", "pipe fixers", "roc"),
            trade("fake_mops", "moppers", "none"),
        ],
    }
    .render()
    .expect("renders");
    let name = brand().display_name();
    let pipes = &html[html.find("id=\"fake_pipes\"").expect("section")..];
    let opening = format!(
        "<p data-fixed=\"WEB-015\">Get quotes from licensed pipe fixers.</p>\n<p data-fixed=\"WEB-015\">{name} is not a contractor and does not perform, bid on or supervise work. We pass along your request and show you quotes from independent local businesses, as they wrote them. You choose, and you hire the business directly.</p>"
    );
    assert!(pipes.contains(&opening), "{pipes}");
    assert!(html.contains("Get quotes from local moppers."));
    assert!(!html.contains("licensed moppers"));
}

/// TD-WEB-01 TD-WORD-02 TD-WORD-03 TD-WEB-07 TD-WEB-06 TD-TERMS-04 (WEB-008, WEB-025, WORD-009,
/// AI-018): the person answer, the reply-time line, the WEB-025 answer in both languages, the
/// AI wording that follows the switch, and the CSRF field.
#[test]
fn td_web_01_help_page_answers() {
    let page = |ai_on| HelpPage {
        who: WhoRuns::default(),
        banner_shown: false,
        ai_on,
        old_name: brand().forbidden_alone()[0].clone(),
        csrf: "fake-token".to_owned(),
    };
    let (off, on) = (
        page(false).render().expect("off"),
        page(true).render().expect("on"),
    );
    let (name, old_name) = (brand().display_name(), &brand().forbidden_alone()[0]);
    assert!(off.contains("Who runs ") && off.contains("Quién opera "));
    assert!(off.contains(&format!(
        "{name} is a local service. Our texts are automated."
    )));
    assert!(off.contains(&format!("The {name} owner reads HELP messages and flagged messages, usually within 2 days, or within 24 hours if your job is urgent. Messages are not watched around the clock. In an emergency, call 911.")));
    for html in [&off, &on] {
        assert!(html.contains("If anyone is hurt, trapped or in danger, call 911."));
    }
    assert!(!off.contains("a real person reviews anything flagged"));
    assert!(off.contains(&format!(
        "{name} isn't connected to any business with \"{old_name}\" in its name."
    )));
    assert!(off.contains(&format!("<p lang=\"es\">{name} no tiene ninguna relación con negocios que lleven \"{old_name}\" en su nombre.</p>")));
    assert!(off.contains(AI_OFF) && !off.contains(AI_ON));
    assert!(on.contains(AI_ON) && !on.contains(AI_OFF));
    assert!(off.contains("<input type=\"hidden\" name=\"csrf\" value=\"fake-token\">"));
    assert!(off.contains(&format!("Send the {name} owner a message")));
    assert!(!off.contains("AI-powered"));
}

/// TD-WEB-01 (WEB-011, WEB-023): the ROC page links on to the ROC's complaint form; the
/// coverage page lists open and "not yet" names and the Canadian-number line.
#[test]
fn td_web_01_roc_and_coverage_pages() {
    let roc = RocComplaintPage {
        banner_shown: false,
    }
    .render()
    .expect("roc");
    assert!(roc.contains("href=\"https://roc.az.gov/file-complaint\""));
    let coverage = CoveragePage {
        banner_shown: false,
        open: vec!["Fake open".to_owned()],
        not_yet: vec!["Fake later".to_owned()],
    }
    .render()
    .expect("coverage");
    let not_yet = coverage.find("<li>Fake later</li>").expect("not yet");
    assert!(coverage.find("<li>Fake open</li>").expect("open") < not_yet);
    assert!(coverage.contains("<h2>Texting from other countries</h2>"));
    assert!(
        coverage
            .contains("Texts work with US mobile numbers. Canadian numbers are not confirmed yet.")
    );
}

/// AI-018's switched-off sentence (`docs/spec/ai.md:22`).
const AI_OFF: &str = "Our texts are automated. When it's switched on, an AI service helps word our questions and write your job card from your request, after our software removes names, phone numbers, emails and street numbers. You see the card before it goes.";
/// The start of AI-018's switched-on paragraph.
const AI_ON: &str = "To sort your request and help word our questions, an AI service from Anthropic reads your job description";

/// WEB-028: a wait reads in minutes under two hours, else in rounded hours.
#[test]
fn waits_read_in_minutes_then_hours() {
    assert_eq!(wait_words(SignedDuration::from_secs(60)), "1 minute");
    assert_eq!(wait_words(SignedDuration::from_mins(119)), "119 minutes");
    assert_eq!(wait_words(SignedDuration::from_mins(150)), "3 hours");
    assert_eq!(wait_words(SignedDuration::from_mins(-5)), "0 minutes");
}

/// WEB-020: the three city-license settings fill the guide, trimmed, and an empty
/// one counts as unset (fake dev settings).
#[test]
fn web_020_city_guide_reads_its_three_settings() {
    let guide = |cost: &str, url: &str| {
        let pairs = [
            ("LAFTLY_APP_ENV", "dev"),
            ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
            ("LAFTLY_STORAGE_BASE_URL", "file:///tmp/fake-t202"),
            (
                "LAFTLY_ID_SECRET",
                "test-only-id-secret-for-t202-not-a-real-key",
            ),
            ("LAFTLY_CITY_LICENSE_COST", cost),
            ("LAFTLY_CITY_LICENSE_TIME", ""),
            ("LAFTLY_CITY_LICENSE_URL", url),
        ];
        let pairs = pairs.map(|(k, v)| (k.to_owned(), v.to_owned()));
        CityGuide::from_settings(&Settings::from_pairs(pairs).expect("settings"))
    };
    let set = guide(" $50 ", "https://fake.example/license");
    assert_eq!(set.cost.as_deref(), Some("$50"));
    assert_eq!(set.time, None);
    assert_eq!(set.url.as_deref(), Some("https://fake.example/license"));
    assert!(set.shown());
    assert!(!guide("", "").shown());
}

/// Fake business-page facts: a licensed and a no-license card, one waiting trade, `guide`.
fn facts(guide: CityGuide) -> BusinessFacts {
    let card = |code: &str, guide| SampleCard {
        code: code.to_owned(),
        name: format!("Fake {code}"),
        guide,
    };
    BusinessFacts {
        cards: vec![card("fake_pipes", false), card("fake_mops", true)],
        later: vec![Waiting {
            name: "Fake later".to_owned(),
            waiting: 4,
        }],
        guide,
        who: WhoRuns::default(),
        fees: Fees::from_tiers(),
        old_name: brand().forbidden_alone()[0].clone(),
    }
}

/// The business page in English and Spanish with `texting_on` and `guide`.
fn business(texting_on: bool, guide: &CityGuide) -> (String, String) {
    let en = BusinessPage {
        banner_shown: false,
        texting_on,
        facts: facts(guide.clone()),
    };
    let es = EsBusinessPage {
        banner_shown: false,
        texting_on,
        facts: facts(guide.clone()),
    };
    (en.render().expect("en"), es.render().expect("es"))
}

/// The part of `html` from `start` to the next section's end.
fn section<'a>(html: &'a str, start: &str) -> &'a str {
    let from = &html[html.find(start).expect("section")..];
    &from[..from.find("</section>").expect("end")]
}

/// TD-WEB-03 TD-WEB-07 (WEB-018, WEB-019, WEB-020, WEB-021, WORD-017): both WORD-017 lines, a
/// fake sample card per open trade, the city guide on the no-license card only, the waiting
/// line, the "Who runs" block with "usually" and the day-job line, the Spanish sign-up link, and
/// no prototype wording, in English and Spanish.
#[test]
fn td_web_03_business_page_cards_guide_and_lines() {
    let guide = CityGuide {
        cost: Some("Fake cost".to_owned()),
        time: Some("Fake time".to_owned()),
        url: Some("https://example.test/city".to_owned()),
    };
    let (en, es) = business(false, &guide);
    assert!(en.contains("You quote once. No bidding rounds, no paid placement."));
    assert!(en.contains("Every card says how many businesses got it."));
    assert!(section(&en, "id=\"sample-fake_mops\"").contains("Cost: Fake cost"));
    assert!(section(&en, "id=\"sample-fake_mops\"").contains("https://example.test/city"));
    assert!(!section(&en, "id=\"sample-fake_pipes\"").contains("city business license"));
    assert!(en.contains("Opens when there are enough requests; 4 businesses waiting."));
    let name = brand().display_name();
    assert!(en.contains(&format!(
        "{name} is run by {}, a Lake Havasu City business. Its owner lives in Havasu.",
        brand().legal_name()
    )));
    assert!(en.contains("The owner has a full-time day job. Sign-up reviews are usually answered within 4 days, and help and charge questions usually within 2 days."));
    assert!(en.contains("href=\"/b/signup\"") && en.contains("four months"));
    for gone in [
        " lead",
        "no bidding wars",
        "Mailing address",
        "<img",
        "<script",
    ] {
        assert!(!en.contains(gone) && !es.contains(gone), "{gone}");
    }
    assert!(es.contains("<html lang=\"es\">") && es.contains("href=\"/b/signup?lang=es\""));
    assert!(es.contains("Sin rondas de ofertas, sin posiciones pagadas."));
    assert!(es.contains("Cada tarjeta dice cuántos negocios la recibieron."));
    assert!(section(&es, "id=\"muestra-fake_mops\"").contains("Costo: Fake cost"));
    assert!(!section(&es, "id=\"muestra-fake_pipes\"").contains("licencia comercial"));
    assert!(es.contains("Abre cuando haya suficientes solicitudes; 4 negocios esperando."));
    assert!(es.contains("normalmente se revisan en 4 días"));
}

/// TD-WEB-03 (WEB-020): the city guide is hidden while every part is unset, and a set
/// part shows alone.
#[test]
fn td_web_03_city_guide_shows_only_set_parts() {
    let (en, es) = business(false, &CityGuide::default());
    assert!(!en.contains("city business license") && !es.contains("licencia comercial de la"));
    let link_only = CityGuide {
        url: Some("https://example.test/city".to_owned()),
        ..CityGuide::default()
    };
    let (en, _) = business(false, &link_only);
    let mops = section(&en, "id=\"sample-fake_mops\"");
    assert!(mops.contains("https://example.test/city") && !mops.contains("Cost:"));
}

/// TD-WEB-05 (WEB-024): the switch-off notice line by default and the switch-on line when
/// business texting is on, in English and Spanish.
#[test]
fn td_web_05_notice_line_follows_the_switch() {
    const OFF: &str = "Job requests and picks come by email. We don't text or call businesses.";
    const ES_OFF: &str = "No enviamos mensajes de texto ni llamamos a los negocios.";
    let name = brand().display_name();
    let on = format!(
        "Choose how you get job requests and picks: email, text or both. {name} never calls you with a recording."
    );
    let (en, es) = business(false, &CityGuide::default());
    assert!(en.contains(OFF) && !en.contains(&on) && es.contains(ES_OFF));
    let (en, es) = business(true, &CityGuide::default());
    assert!(en.contains(&on) && !en.contains(OFF) && !es.contains(ES_OFF));
    assert!(es.contains(&format!("{name} nunca le llama con una grabación.")));
}

/// TD-WEB-06 (WEB-025): the business page holds the WEB-025 answer in English and Spanish.
#[test]
fn td_web_06_business_page_answers_the_old_name_question() {
    let (en, es) = business(false, &CityGuide::default());
    let (name, old) = (brand().display_name(), &brand().forbidden_alone()[0]);
    assert!(en.contains(&format!(
        "{name} isn't connected to any business with \"{old}\" in its name."
    )));
    assert!(es.contains(&format!(
        "{name} no tiene ninguna relación con negocios que lleven \"{old}\" en su nombre."
    )));
}

/// TD-WEB-03 (BIZ-030, REC-009, WORD-002): "How you're charged" and the fee table take their
/// numbers from the fee settings; the $150-a-month pool example sits in the $75 row; ongoing
/// services count as four months, capped at the middle fee.
#[test]
fn td_web_03_charges_and_pricing_match_the_fee_settings() {
    let (s, m, l) = (
        dollars(Tier::Small),
        dollars(Tier::Medium),
        dollars(Tier::Large),
    );
    let (en, es) = business(false, &CityGuide::default());
    assert!(en.contains(&format!(
        "Pay only when you confirm a pick: ${s} / ${m} / ${l} by job size."
    )));
    assert!(en.contains(&format!(
        "You pay one fixed fee when you confirm a pick: ${s}, ${m} or ${l} by job size."
    )));
    let name = brand().display_name();
    assert!(en.contains(&format!("{name} is not a contractor. It passes along this request and the homeowner's choice. If the homeowner picks you, they hire you directly; {name} doesn't direct, schedule, supervise or pay for the work.")));
    assert_eq!(Tier::for_basis(150 * 100 * 4), Tier::Medium);
    assert_eq!(laftly_payments::api::RECURRING_MONTHS, 4);
    let cap = i32::try_from(m).expect("fits");
    assert_eq!(
        laftly_payments::api::RecurringCap::from_dollars(cap),
        Ok(laftly_payments::api::RecurringCap::DEFAULT)
    );
    assert!(en.contains(&format!("counts as $600.</td><td>${m}</td>")));
    assert!(en.contains(&format!("The fee never goes over ${m}.")));
    assert!(es.contains(&format!("cuenta como $600.</td><td>${m}</td>")));
    assert!(es.contains(&format!("${s} / ${m} / ${l} según el tamaño del trabajo")));
    for (edge, tier) in [
        (49_999, Tier::Small),
        (50_000, Tier::Medium),
        (150_000, Tier::Medium),
        (150_001, Tier::Large),
    ] {
        assert_eq!(Tier::for_basis(edge), tier, "{edge}");
    }
}

/// TD-WEB-01 TD-WEB-07 TD-WORD-02 (WEB-002, WEB-022, WORD-002, WORD-007, WORD-013): the Spanish
/// home page is in Spanish with the fee line, the first-name privacy line, WEB-022's whole
/// emergency line and the Spanish footer statement; the business help page holds WEB-020's
/// safety tip.
#[test]
fn td_web_01_spanish_home_and_business_help() {
    let es = EsHomePage {
        banner_shown: false,
        who: WhoRuns::default(),
        fees: Fees::from_tiers(),
        market: home_market().expect("market"),
        texting: None,
    }
    .render()
    .expect("es");
    let (name, (s, m, l)) = (
        brand().display_name(),
        (
            dollars(Tier::Small),
            dollars(Tier::Medium),
            dollars(Tier::Large),
        ),
    );
    assert!(es.contains("<html lang=\"es\">"));
    assert!(es.contains(&format!(
        "tarifa de presentación fija según el tamaño del trabajo: ${s}, ${m} o ${l}."
    )));
    assert!(es.contains("Su número nunca se comparte."));
    assert!(es.contains("Su nombre de pila y su dirección van solo al negocio que usted elija."));
    assert!(es.contains(&format!(
        "{name} no es un servicio de emergencias y no evalúa qué requiere una respuesta de \
         emergencia. Si su mensaje menciona gas, humo, fuego, una alarma de monóxido de \
         carbono sonando, un cable eléctrico caído o a alguien herido o atrapado, le enviamos un recordatorio automático \
         para que llame al 911. No dependa de {name} en una emergencia: llame al 911."
    )));
    assert!(es.contains(&format!(
        "{name} no es contratista y no realiza, cotiza ni supervisa trabajos."
    )));
    assert!(!es.contains("<h2>Homeowners</h2>"));
    let help = BusinessHelpPage {
        banner_shown: false,
    }
    .render()
    .expect("help");
    assert!(help.contains("<h2>Safety when you work alone</h2>"));
    assert!(help.contains("tell someone where the job is and when you expect to finish"));
    assert!(help.contains("If anyone is in danger, call 911."));
}

/// TD-WEB-08 (A11Y-020): the statement page holds the statement's title and its
/// rendered body, the one copy in `docs/legal/accessibility-statement.md`.
#[test]
fn td_web_08_statement_page_holds_the_rendered_statement() {
    let doc = crate::legal_pages::accessibility_statement();
    let page = AccessibilityPage {
        banner_shown: false,
        doc: &doc,
    }
    .render()
    .expect("statement");
    assert!(page.contains(&format!("<h1>{}</h1>", doc.title)), "{page}");
    assert!(page.contains(doc.body.as_str()), "{page}");
}
