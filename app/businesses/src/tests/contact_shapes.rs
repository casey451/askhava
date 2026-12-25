//! Every way round the About us screen a review found is refused, and honest lines pass.
//! Requirements: BIZ-022, PICK-007, PICK-041. Decisions: D-7653. Hermes: L-2670, L-2678, L-2685.
//!
//! The screen covers what a homeowner could dial, open or act on: a phone number split by any mark
//! or part spelled, "call us" wording, and a domain or email split or spelled out. Fake text only.

use crate::about_us::{AboutUsRefusal, screen, screen_public_name};

fn refused(lines: &[&str]) {
    for line in lines {
        assert_eq!(screen(line, false), Err(AboutUsRefusal::Contact), "{line}");
        let named = screen_public_name(line);
        assert_eq!(named, Err(AboutUsRefusal::Contact), "{line}");
    }
}

fn stay(lines: &[&str]) {
    for line in lines {
        assert_eq!(screen(line, false), Ok(()), "{line}");
        assert_eq!(screen_public_name(line), Ok(()), "{line}");
    }
}

/// L-2670: a phone number is one whatever marks split it, in the line and the public name.
#[test]
fn l2670_a_number_split_by_any_mark_is_refused() {
    refused(&[
        "Havasu Fake Pros 928/555/0142",
        "928_555_0142",
        "928, 555, 0142",
        "928,555,0142",
        "928,555 0142",
        "928 \u{2022} 555 \u{2022} 0142",
        "928\u{2022}555\u{2022}0142",
        "928 | 555 | 0142",
        "928+555+0142",
        "928*555*0142",
        "928\u{2014}555\u{2014}0142",
        "928:555:0142",
        "(928)/555-0142",
        "+1/928/555/0142",
        "555/0142",
        "555, 0142",
        "555, 0100",
        "9/2/8/5/5/5/0/1/4/2",
        "9 2 8, 5 5 5, 0 1 4 2",
        "9-2-8/5-5-5/0-1-4-2",
        "92,85,55,01,42",
        "928/555/01/42",
        "928/555/0142%",
        "928/555%/0142",
        "928/555/ $0142",
        "928 5:55 0142",
        "928x555x0142",
        "928 x 555 x 0142",
        "928555/0142",
        "Since 1998, 928/555/0142",
        "Desde 1998, 928/555/0142",
        "555 O142",
        "928/555/o142",
        "$20 off, 928/555/0142",
        "ROC 928555/0142",
        "9 to 5, 928/555/0142",
    ]);
}

/// L-2670: years, prices, sizes, hours, dates, ZIP codes and license numbers are no phone number.
#[test]
fn l2670_honest_numbers_stay() {
    stay(&[
        "In business 1998, 2004 and today",
        "Awards 1998, 2004, 2010",
        "Since 1998, 500 homes served",
        "Since 1998/2004",
        "Desde 1998, 500 casas",
        "Jobs from $1,500, most under $2,000",
        "Jobs $150, $2,000 or $15,000",
        "Homes 1,500-3,000 sq ft",
        "Over 1,000,000 bolts turned",
        "Open 8:00-5:00, 7 days",
        "Abierto 8:00-17:00, 7 d\u{ed}as",
        "Open 24/7, 365 days",
        "24/7/365, 5 trucks",
        "Open 24/7, 1998 to now",
        "Started 1/15/2004",
        "ROC 312345, 15 years",
        "ROC #312345, 1 crew",
        "ROC# 312345/1998",
        "Lic. no. 312345, 4 trucks",
        "Licencia 312345, 20 a\u{f1}os",
        "Serving 86403, 86404, 86406",
        "Serving 86403/86404",
        "Tanks: 500, 1000 gallon",
        "Trees of 5, 10, 15, 20 gallon",
        "Slabs 10, 20, 30, 40, 50 ft",
        "2x4, 2x6 and 4x4 lumber",
        "100% done on time, 100% clean, 100% ours",
        "Since 10/2015, 5 trucks",
        "Est. 5/2012, 15 years in Havasu",
        "Est. 05/2012, 5 crews",
        "Open 7-5, 8-12, 9-1",
        "Open 7-5, 8-4, 9-1, 9-3",
        "Abierto 7-5, 8-12, 9-1",
        "Tile in 24, 18, 12, 6 inch",
        "Doors 30, 32, 36, 8 ft",
        "Puertas de 30, 32, 36, 8 pies",
        "Rates 75, 125, 50 an hour",
        "Hwy 95, 40, 163",
        "4.9/5, 1200 jobs",
        "5/5, 1200 trabajos",
        "Lumber 2x4, 2x6, 4x4, 6x6, 8x8",
        "Sheds 100x200, 300x400",
        "Zones 1, 2, 3, 4, 5, 6, 7",
        "Repairs $250, $1200 installs",
    ]);
}

/// L-2670, L-2682: number words in tens and teens spell a phone number too, English and Spanish.
#[test]
fn number_words_in_tens_are_refused_and_ranges_stay() {
    refused(&[
        "Fifty-five fifty-five, twelve",
        "cincuenta y cinco, doce, cuarenta y dos",
        "cincuenta y cinco, once, cuarenta y dos",
        "diez y seis, veinte y dos, diez y ocho",
        "928 cincuenta y cinco 0142",
        "nine-2-eight-5-five",
        "9two8five5five0142",
        "9 two 8 five 55 0142",
    ]);
    stay(&[
        "Treinta y cinco a\u{f1}os de experiencia",
        "Casas de veinte o treinta a\u{f1}os",
        "Treinta o treinta y cinco casas al mes",
        "Twenty-five years in Havasu",
        "Veinte y dos a\u{f1}os en Havasu",
        "De diez y seis a veinte y dos pies",
        "Two 10x12 sheds, one 2x4 at a time",
        "Three crews, 24 homes a month",
        "1st call, 2nd look, 3rd coat",
        "We only quote once",
        "One crew, two trucks and three dogs",
    ]);
}

/// L-2678: contact wording is refused with "us" as with "me", in Spanish too.
#[test]
fn l2678_call_us_wording_is_refused() {
    for line in [
        "Call us today",
        "CALL US",
        "Text us a photo",
        "E-mail us for times",
        "Message us anytime",
        "DM us",
        "Contact us first",
        "Reach out to us",
        "Give us a call",
        "Call or text for times",
        "Our number is on the truck",
        "Ll\u{e1}manos hoy",
        "Ll\u{e1}menos hoy",
        "Escr\u{ed}benos",
        "M\u{e1}ndanos un mensaje",
        "Cont\u{e1}ctenos ya",
        "Nuestro n\u{fa}mero est\u{e1} en la troca",
        "Call us today, or call us old-fashioned",
        "Call me. Old homes welcome",
        "Call us! Old homes are our specialty",
        "Call us, old homes welcome",
        "Call us old homes or new",
        "Text me one photo",
        "Text us one photo",
        "Call me one time",
        "Call us crazy? Call us today",
        "Text us picky questions",
        "WhatsApp one tap away",
        "Ll\u{e1}menos una vez",
        "Ll\u{e1}manos. Anticuados no somos",
    ] {
        assert_eq!(screen(line, false), Err(AboutUsRefusal::Contact), "{line}");
    }
    for line in ["Our number one rule", "Nuestro n\u{fa}mero uno es usted"] {
        assert_eq!(screen(line, false), Err(AboutUsRefusal::Claim), "{line}");
    }
}

/// L-2678: lines that only sound like contact wording stay.
#[test]
fn l2678_honest_wording_stays() {
    for line in [
        "Call us old-fashioned, but we show up",
        "Call us picky about paint",
        "Call me old-fashioned",
        "Ll\u{e1}manos anticuados, pero llegamos a tiempo",
        "Call-outs in Havasu",
        "On call every weekend",
        "We call before we come",
        "Llamamos antes de llegar",
        "Neighbors call, we fix it",
        "We text you a photo when done",
        "Ask us about shade",
        "Trust us with your roof",
        "Nuestros clientes nos llaman honestos",
        "Se habla espa\u{f1}ol",
        "Let us handle the mess",
        "Family crew of 6",
        "No call-out fees under $100",
        "Mailboxes set in concrete",
    ] {
        assert_eq!(screen(line, false), Ok(()), "{line}");
    }
}

/// L-2685: a domain or email split by spaces or spelled out is a link, in the public name too.
#[test]
fn l2685_a_split_or_spelled_domain_is_refused() {
    refused(&[
        "acme . com",
        "acme .com",
        "acme. com",
        "acme . net",
        "acme .us",
        "acme (.) us",
        "acme[.]us",
        "acme. us",
        "Photos at acme. Net.",
        "acme\u{3002} com",
        "acme\u{3002}us",
        "acme\u{B7}com",
        "acme.co",
        "acme.io/work",
        "acme dot com",
        "acme (dot) com",
        "acme-dot-net",
        "Acme DOT Com",
        "acmedotcom",
        "acme dot c o m",
        "acme punto com",
        "acme punto mx",
        "acme dot app",
        "pat at acme dot co",
        "pat arroba acme punto co",
        "acme.app",
        "Photos: acme.shop",
        "acme.me/work",
        "pat at acme dot com",
        "pat (at) acme (dot) example",
        "pat arroba acme punto com",
        "pat arroba acme",
        "pat (at) acme",
        "pat[at]acme",
    ]);
}

/// L-2685: sentences, abbreviations and bullets that hold the same letters stay.
#[test]
fn l2685_honest_dots_stay() {
    stay(&[
        "We work in Havasu. Us locals know it.",
        "Prices are fair. Net 30 for builders.",
        "Jones Bros. Co.",
        "Red Dot Co",
        "Polka Dot Co.",
        "The Polka Dot Shop",
        "Blue Dot TV Mounting",
        "Dot Us Painting",
        "Done right.Me and my crew",
        "Acme & Sons Co.",
        "Paint \u{2022} TV mounting \u{2022} Drywall",
        "Here at 8 on the dot every time",
        "Llegamos a las 8 en punto. Siempre.",
        "Open 8 a.m. to 5 p.m.",
        "We fix it ...us too",
        "Work with us. Info on the truck.",
        "Domestic work only (.us)",
        "Polka dot tile laid straight",
        "Serving Lake Havasu, CA and AZ",
        "Lake Havasu City, AZ. CA license on file",
        "No job too small. TV mounts too.",
        "Done right. Every time.",
    ]);
}

/// D-7653: a long name is read in linear time.
#[test]
fn a_long_name_is_read_quickly() {
    for piece in ["86403, ", "1 . x", "at a dot ", "treinta y uno o ", "5/o"] {
        let name = piece.repeat(20_000);
        let started = std::time::Instant::now();
        let _ = screen_public_name(&name);
        let took = started.elapsed();
        assert!(took.as_secs() < 5, "{piece:?} {took:?}");
    }
}
