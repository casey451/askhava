//! The email action links through the assembled router (TD-SEC-44, TD-BIZ-50; T301; BIZ-038,
//! PICK-040, PICK-007, SEC-025, SEC-026, SEC-034, SEC-042, SEC-048, BIZ-049; D-1955, D-2128,
//! D-2710, D-3189, D-3675).
//!
//! `server::build_router` over a real test database, no optional part configured: every kind's
//! `GET` shows its page twice and changes nothing; a token for another kind, object or person,
//! an expired token and a removed member's token get the one not-found answer; only the Quote
//! form's `POST` with its CSRF token acts, once (a firm quote with every quote fact), and a quote
//! with a phone number bounces and stores nothing; every other kind's `POST` is not found and
//! uses nothing; a cross-site or wrong-token `POST` is a 403 and changes nothing; every answer is
//! `no-store`. TD-BIZ-50: a price above the business's largest job is warned and sent only when
//! posted again with the warned cents; a business with no capability row is never warned. The
//! security events of the refusals are checked over HTTP by `door_matrix.rs` (TD-SEC-61). Every
//! name, phone and ID is fake. T456 (PICK-043, D-3890): the Hold link's `POST` acts by the link
//! alone, once, moving the stored Confirm end; a refused Hold says why (409) and leaves the link
//! unused, and a removed member's link on a held pick is the one not-found answer (the emergency
//! and Away refusals are `tests/integration/tests/hold_away.rs`'). T543 (BIZ-034, D-285,
//! D-3890): the Away link's `POST` acts once with the link's own person's session, storing the
//! end the hours give; out-of-range hours show the page again with the A11Y-030 error and leave
//! the link unused; another person's link or one naming another business is the one not-found
//! answer, unused. T463 (BIZ-028, D-309, D-3675, D-3890): the Busy link's `POST` acts once with
//! the link's own person's session, pausing job cards and storing the end; days outside 1 to 60
//! show the page again with `BUSY_DAYS_ERROR` and leave the link unused, as does a business that
//! is not active (409); another person's link or one naming another business is not found.
//! T457 (SEC-004, SEC-027, D-3675, D-3889): the Confirm link's `POST` with no session texts a
//! code through the fake Verify of `with_confirm_link_codes` and uses nothing; a wrong code uses
//! nothing; the right code uses the link, signs that device in and answers 303 to the Confirm
//! page; the link's own person's live session goes straight there unless their inbox is shared;
//! with no codes or no texting phone nothing is sent or used. T458 (CALL-011, CALL-012,
//! BIZ-033, D-3675): the Link this phone link's `POST` acts once with the link's own person's
//! session on the blocked call's pending link: the owner's phone is linked and approved, a
//! "Confirm and billing" member's waits for the owner and the page says so; signed out is the
//! sign-in answer; an expired or another business's pending link says the phone could not be
//! linked (409) and leaves the link unused. D-3877 (PICK-052): a note the served quote form
//! returns writes one `quotes.note_returned` audit row with the reason's code name, never the
//! note. The pending links come from `calls`' own `api` (a line, its start, `link_after_dial`).
//! T714 (TD-SEC-80; SEC-004, PICK-033, D-4425): a Confirm link from `mint_text_confirm_link`
//! passed with the code starts a 30-minute session (live at 29:59, refused at 30:00 as no
//! session is, read with `business_principal` as the Confirm page reads it, since that page
//! needs the Stripe hooks, D-5629), an emailed one's still answers at 29 days; only a text-minted grant is
//! `text_started`; the token under another kind or object or with anything appended is answered
//! as an unissued token and starts no session; a misshapen token is refused before any read;
//! and only Confirm is minted by text. T814 (SEC-026, D-5316): a used link pressed again acts no
//! more and shows its result: a Quote link the job page with the one stored quote (a new price
//! stores nothing), a Confirm link the same 303, every other kind the "already used" page; a used
//! link of a removed member, of one who lost the role, past its end, or of another signed-in
//! person is the one not-found answer.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Method, Request, header};
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{
    AdapterError, CodeChannel, IdempotencyKey, MaskedPool, TwilioConfig, VerifyAdapter,
};
use laftly_businesses::api::{
    AccountStatus, Acting, Capability, CapabilityAnswers, Checks, Event, Known, LargestJob,
    PauseReason, Roles, add_member, add_owner, apply, away_until, business, busy_until,
    create as create_business, record_session_step_up, remove_member, save_capability, set_roles,
    waiting_phones,
};
use laftly_calls::api::{
    Connected, assign_number, call_start_confirmed, link_after_dial, pending_link,
};
use laftly_catalog::api::load_embedded;
use laftly_core::api::{Guarded, Settings, SystemClock};
use laftly_jobs::api::{JobStatus, create, move_to, record_job_facts};
use laftly_licensing::api::{ClassMap, Holder, Job, LicenseKind};
use laftly_messaging::api::sender_line;
use laftly_ops::api::{Actor as AuditActor, export_audit};
use laftly_picks::api::{ConfirmSettings, HoldAsk, PagePick, hold_ask, notice_sent, page_pick};
use laftly_portals::api::{
    ActionKind, ActionLinkError, ActionTarget, BUSY_DAYS_ERROR, BusinessPrincipal, CookieJar,
    PortalsError, SIGNIN_LINK_ROUTE, SignIn, SignInAddress, SignInMail, csrf_token,
    ensure_pre_session, mint_action_link, mint_text_confirm_link, open_action_link,
    send_sign_in_link, signin_post, use_action_link,
};
use laftly_portals::api::{
    CardDetach, CodeAddress, CodeFuture, CodeSent, CodeTo, ConfirmCodes, SESSION_COOKIE,
    business_principal, leave, set_inbox_shared,
};
use laftly_privacy::api::{Vault, mailbox_for};
use laftly_quotes::api::{
    CardBusiness, CardFacts, CardJob, CardParts, DEFAULT_MIN_WORDS, OfferTown, Place, Price,
    build_card, card_digest, keep_card, mark_card_sent, quoted_prices, send_cards, stored_facts,
};
use laftly_server::action_links::LinkCodeAddress;
use laftly_server::business_signup::IdentityCodes;
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

const HOST: &str = "laftly.example";

/// A token no link was minted with.
const UNISSUED: &str = "0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f0f";

/// The quote facts every quote carries (PICK-040), visiting ten days from now.
fn facts() -> String {
    let day = Timestamp::now() + SignedDuration::from_hours(240);
    let date = day.to_zoned(TimeZone::UTC).date();
    format!(
        "&trip_fee=none&parts=included&permit=not_needed&may_change=no&visit_date={date}\
&visit_part=morning&spanish=no"
    )
}

/// A firm $325 quote with every quote fact (PICK-040).
fn firm() -> String {
    format!("&amount=325&notes=Parts+and+labor+included.{}", facts())
}

/// The same quote with a phone number in its note (PICK-007).
fn phoned() -> String {
    format!("&amount=325&notes=Call+me+at+928+555+0190{}", facts())
}

/// One answer: status, whether it is `no-store`, and its body.
#[derive(Debug, PartialEq, Eq)]
struct Reply {
    status: u16,
    no_store: bool,
    text: String,
}

/// How a `POST` is sent.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Site {
    Own,
    Cross,
    WrongToken,
}

/// One business: its ID and owner member.
#[derive(Clone, Copy)]
struct Team {
    business: Uuid,
    member: Uuid,
}

/// The router, the pool and a carded job of one business.
struct World {
    app: Router,
    pool: PgPool,
    team: Team,
    job: Uuid,
    /// The owner's sign-in mailbox.
    mailbox: Uuid,
}

/// The assembled router with no optional part (D-481).
fn router(pool: PgPool) -> Router {
    laftly_server::build_router(pool, Router::new(), (None, None, None, None))
}

/// Sends `method path` signed out, with `extra` form fields.
async fn send(w: &World, request: (&Method, &str, &str), site: Site) -> Reply {
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    send_as(w, request, site, &jar).await
}

/// `method path` with `jar`'s cookies, its CSRF token (or a wrong one) and `extra` fields.
fn request(
    (method, path, extra): (&Method, &str, &str),
    site: Site,
    jar: &CookieJar,
) -> Request<Body> {
    let csrf = match site {
        Site::WrongToken => "0".repeat(64),
        Site::Own | Site::Cross => csrf_token(jar).unwrap_or_default(),
    };
    let fetch = if site == Site::Cross {
        "cross-site"
    } else {
        "same-origin"
    };
    let cookies: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    Request::builder()
        .method(method.clone())
        .uri(path)
        .header(header::HOST, HOST)
        .header(header::ORIGIN, format!("https://{HOST}"))
        .header("sec-fetch-site", fetch)
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(format!("csrf={csrf}{extra}")))
        .expect("request")
}

/// Sends [`request`] through the router and reads its answer.
async fn send_as(w: &World, asked: (&Method, &str, &str), site: Site, jar: &CookieJar) -> Reply {
    let response = w.app.clone().oneshot(request(asked, site, jar)).await;
    let (parts, body) = response.expect("response").into_parts();
    let cache = parts.headers.get(header::CACHE_CONTROL);
    let no_store = cache
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("no-store"));
    let bytes = to_bytes(body, 1 << 22).await.expect("body");
    Reply {
        status: parts.status.as_u16(),
        no_store,
        text: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

/// An active, verified R-39 business serving Lake Havasu City that ticked AC not cooling.
fn card_business(id: Uuid) -> CardBusiness {
    CardBusiness {
        id,
        status: AccountStatus::Active,
        verified: true,
        towns: BTreeSet::from(["lake_havasu_city".to_owned()]),
        ticked: BTreeSet::from([("hvac_repair".to_owned(), "AC not cooling".to_owned())]),
        classes: vec!["R-39".to_owned()],
        licenses: Holder::default(),
    }
}

/// An AC repair job in Lake Havasu City, as matching reads it.
fn card_job() -> CardJob {
    let job = Job {
        category: "hvac_repair".to_owned(),
        job_type: "AC not cooling".to_owned(),
        license: LicenseKind::Roc,
        handyman_allowed: false,
        listed: true,
    };
    let town = OfferTown {
        code: "lake_havasu_city".to_owned(),
        state: "AZ".to_owned(),
    };
    CardJob {
        towns: vec![town],
        candidates: vec![job],
        text: String::new(),
    }
}

/// Keeps and marks sent `job`'s card, made from fake parts (D-3189).
async fn sent(db: &mut PgConnection, job: Uuid, now: Timestamp) {
    let parts = CardParts {
        category: "AC repair".to_owned(),
        town: "Lake Havasu City".to_owned(),
        place: Place::House,
        description: "The AC runs but the air from the vents stays warm.".to_owned(),
        answers: Vec::new(),
        timing: None,
        danger: None,
        photos: Vec::new(),
        concept: None,
    };
    let card = build_card(&parts, DEFAULT_MIN_WORDS);
    let digest = card_digest(card.text());
    let facts = CardFacts {
        category: "hvac_repair".to_owned(),
        candidates: vec!["AC not cooling".to_owned()],
        emergency: false,
    };
    let kept = keep_card(db, (Uuid::new_v4(), job), &digest, &card, &facts, now).await;
    kept.expect("kept");
    assert!(mark_card_sent(db, job, &digest, now).await.expect("sent"));
}

/// An open job with its facts row, carded to `team` with the card kept and sent.
async fn carded_job(db: &mut PgConnection, team: Team, now: Timestamp) -> Uuid {
    let job = create(db, now, false, AuditActor::System)
        .await
        .expect("job");
    let open = (JobStatus::Intake, JobStatus::Open);
    let moved = move_to(db, job, open, now, AuditActor::System).await;
    assert_eq!(moved.expect("open"), Guarded::Applied(()));
    let types = ["AC not cooling".to_owned()];
    record_job_facts(db, job, "hvac_repair", &types)
        .await
        .expect("facts");
    let map = ClassMap::shipped().expect("license map");
    let to = [card_business(team.business)];
    let cards = send_cards(db, map, job, &card_job(), &to, now).await;
    assert_eq!(cards.expect("card").len(), 1);
    sent(db, job, now).await;
    job
}

/// A business with its owner and a carded job.
async fn world(pool: &PgPool) -> World {
    let mut db = pool.acquire().await.expect("db");
    load_embedded(&mut db).await.expect("catalog");
    let now = Timestamp::now();
    let business = create_business(&mut db, false, now)
        .await
        .expect("business");
    let mailbox = Uuid::new_v4();
    let member = add_owner(&mut db, business, mailbox, now)
        .await
        .expect("owner");
    let team = Team { business, member };
    let job = carded_job(&mut db, team, now).await;
    World {
        app: router(pool.clone()),
        pool: pool.clone(),
        team,
        job,
        mailbox,
    }
}

/// A `kind` link for `object` for `member` of `team`'s business, live from `from` to `ends`.
async fn mint(
    w: &World,
    (kind, object): (ActionKind, Uuid),
    member: Uuid,
    (from, ends): (Timestamp, Timestamp),
) -> String {
    let mut db = w.pool.acquire().await.expect("db");
    let target = ActionTarget {
        kind,
        object,
        member,
        business: w.team.business,
    };
    let hold = HoldAsk {
        by: Roles::BOTH,
        emergency: false,
        held: false,
        away_delayed: false,
    };
    let link = mint_action_link(&mut db, target, Some(hold), (from, ends)).await;
    let link = link.expect("minted");
    let path = link.expose_secret().split(HOST).last().map(str::to_owned);
    path.unwrap_or_else(|| link.expose_secret().to_owned())
}

/// A live `kind` link for the owner.
async fn live(w: &World, kind: ActionKind, object: Uuid) -> String {
    let now = Timestamp::now();
    let span = (now, now + SignedDuration::from_hours(2));
    mint(w, (kind, object), w.team.member, span).await
}

/// The path `/b/a/<kind>/<object>/<token>` of a full link.
fn path_of(link: &str) -> String {
    let at = link.find("/b/a/").expect("an action path");
    link[at..].to_owned()
}

/// Whether the link at `path` is still unused and unexpired.
async fn unused(w: &World, path: &str) -> bool {
    let parts: Vec<&str> = path.trim_start_matches("/b/a/").split('/').collect();
    let kind = ActionKind::from_slug(parts[0]).expect("kind");
    let object = Uuid::parse_str(parts[1]).expect("object");
    let mut db = w.pool.acquire().await.expect("db");
    open_action_link(&mut db, (kind, object), parts[2], Timestamp::now())
        .await
        .is_ok()
}

/// The one not-found answer: an unissued Quote token on the job.
async fn not_found(w: &World, method: &Method) -> Reply {
    let path = format!("/b/a/quote/{}/{UNISSUED}", w.job);
    let reply = send(w, (method, &path, ""), Site::Own).await;
    assert_eq!(reply.status, 404);
    assert!(reply.no_store, "the not-found answer is no-store (SEC-034)");
    reply
}

/// The object a `kind` link names in these cases: the job for Quote, the business otherwise.
fn object_for(w: &World, kind: ActionKind) -> Uuid {
    if kind == ActionKind::Quote {
        w.job
    } else {
        w.team.business
    }
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_every_kind_get_shows_its_page_twice_and_changes_nothing(pool: PgPool) {
    let w = world(&pool).await;
    for kind in ActionKind::ALL {
        let path = path_of(&live(&w, kind, object_for(&w, kind)).await);
        for _ in 0..2 {
            let reply = send(&w, (&Method::GET, &path, ""), Site::Own).await;
            assert_eq!(reply.status, 200, "{kind:?}: {}", reply.text);
            assert!(reply.no_store, "{kind:?} is no-store (SEC-034)");
            assert!(
                reply.text.contains("name=\"csrf\""),
                "{kind:?} has its button"
            );
        }
        assert!(
            unused(&w, &path).await,
            "{kind:?}: a GET used the link (SEC-026)"
        );
    }
    let quote = path_of(&live(&w, ActionKind::Quote, w.job).await);
    let form = send(&w, (&Method::GET, &quote, ""), Site::Own).await;
    assert!(
        form.text.contains("Send quote for job"),
        "the Quote link opens the quote form"
    );
    assert!(form.text.contains("/static/portals/forms.css"));
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_wrong_kind_object_person_expired_and_removed_are_not_found(pool: PgPool) {
    let w = world(&pool).await;
    let now = Timestamp::now();
    let mine = path_of(&live(&w, ActionKind::Quote, w.job).await);
    let token = mine.rsplit('/').next().expect("token").to_owned();
    let other = {
        let mut db = pool.acquire().await.expect("db");
        carded_job(&mut db, w.team, now).await
    };
    let stranger = {
        let mut db = pool.acquire().await.expect("db");
        let business = create_business(&mut db, false, now)
            .await
            .expect("business");
        add_owner(&mut db, business, Uuid::new_v4(), now)
            .await
            .expect("owner");
        business
    };
    let past = (
        now - SignedDuration::from_hours(3),
        now - SignedDuration::from_hours(1),
    );
    let expired = path_of(&mint(&w, (ActionKind::Quote, w.job), w.team.member, past).await);
    let removed = removed_member_link(&w, now).await;
    let cases = [
        format!("/b/a/hold/{}/{token}", w.job),
        format!("/b/a/quote/{other}/{token}"),
        format!("/b/a/quote/{stranger}/{token}"),
        format!("/b/a/nothing/{}/{token}", w.job),
        format!("/b/a/quote/not-a-uuid/{token}"),
        expired,
        removed,
    ];
    for method in [Method::GET, Method::POST] {
        let answer = not_found(&w, &method).await;
        for path in &cases {
            let reply = send(&w, (&method, path, &firm()), Site::Own).await;
            assert_eq!(
                reply, answer,
                "{method} {path}: not the one not-found answer"
            );
        }
    }
    assert!(unused(&w, &mine).await, "no wrong token used the real link");
    let mut db = pool.acquire().await.expect("db");
    let facts = stored_facts(&mut db, w.job, w.team.business)
        .await
        .expect("facts");
    assert!(facts.is_none(), "nothing was quoted");
}

/// A Quote link minted for a "Cards and quotes" member who is then removed (SEC-024).
async fn removed_member_link(w: &World, now: Timestamp) -> String {
    let mut db = w.pool.acquire().await.expect("db");
    let by = Acting {
        business: w.team.business,
        member: w.team.member,
    };
    let roles = Roles::new(true, false).expect("roles");
    let member = add_member(&mut db, by, Uuid::new_v4(), roles, now)
        .await
        .expect("member");
    drop(db);
    let span = (now, now + SignedDuration::from_hours(2));
    let link = mint(w, (ActionKind::Quote, w.job), member, span).await;
    let mut db = w.pool.acquire().await.expect("db");
    remove_member(&mut db, by, member, now)
        .await
        .expect("removed");
    path_of(&link)
}

/// Read the existing counts through the same public counter as admission.
/// Each returned hit includes this test's increment, rolled back here. Include
/// the previous hour in case the clock crossed the boundary during the POST.
async fn assert_quote_hits(w: &World, expected: i32) {
    use laftly_core::api::{RateDecision, ip_bucket, rate_limit_hit_on};
    use laftly_portals::api::{QUOTES_PER_BUSINESS, QUOTES_PER_IP};

    let business = format!("{}:id:{}", QUOTES_PER_BUSINESS.scope, w.team.business);
    // The fixture has no client header or ConnectInfo.
    let ip = ip_bucket(QUOTES_PER_IP.scope, std::net::Ipv4Addr::UNSPECIFIED.into());
    let mut tx = w.pool.begin().await.expect("counter transaction");
    let hour = SignedDuration::from_hours(1);
    let now = Timestamp::now();
    for bucket in [business, ip] {
        let mut previous = 0;
        for at in [now - hour, now] {
            let decision = rate_limit_hit_on(&mut tx, &bucket, at, hour, i32::MAX)
                .await
                .expect("read admission count");
            let RateDecision::Allowed { hits } = decision else {
                panic!("unexpected counter limit");
            };
            previous += hits - 1;
        }
        assert_eq!(previous, expected);
    }
    tx.rollback()
        .await
        .expect("leave admission counts unchanged");
}

/// L-0009: one checkout must suffice even for overlapping submissions. A returned form
/// keeps both admission hits while leaving the link usable for a later valid submission.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn quote_admission_with_one_connection(pool: PgPool) {
    let single = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(2))
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .expect("pool of one");
    let w = world(&single).await;
    let removed = removed_member_link(&w, Timestamp::now()).await;
    let refused = send(&w, (&Method::POST, &removed, &firm()), Site::Own).await;
    assert_eq!(refused.status, 404, "a removed member cannot spend a hit");
    assert_quote_hits(&w, 0).await;
    let path = path_of(&live(&w, ActionKind::Quote, w.job).await);
    let bounced = send(&w, (&Method::POST, &path, &phoned()), Site::Own).await;
    assert_eq!(bounced.status, 200);
    assert!(bounced.text.contains("id=\"notes-error\""));
    assert!(unused(&w, &path).await);
    assert_quote_hits(&w, 1).await;

    let quote = firm();
    let post = || send(&w, (&Method::POST, &path, &quote), Site::Own);
    let (first, second) = tokio::join!(post(), post());
    for reply in [first, second] {
        assert_eq!(reply.status, 200);
        assert!(reply.text.contains("Quotes so far: 1."));
    }
    assert!(!unused(&w, &path).await);
    let mut db = single.acquire().await.expect("db");
    let prices = quoted_prices(&mut db, w.job).await.expect("prices");
    assert_eq!(prices.len(), 1);
    assert_eq!(prices[0].price, Some(Price::VisitFee(32_500)));
}

/// PICK-039: the form first opens with no price, so it says how its fee will be set instead of
/// leaving "Your fee if picked" empty; so does the form shown again without a price. Once a price
/// gives a fee line, that line stands alone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_quote_form_says_how_its_fee_is_set_before_there_is_a_price(pool: PgPool) {
    let w = world(&pool).await;
    let path = path_of(&live(&w, ActionKind::Quote, w.job).await);
    let rule = "<h2>Your fee if picked</h2>\n<p id=\"fee-rule\">If picked, this quote's fee is $25 \
                (the set fee for a diagnostic visit in this category).</p>";
    let first = send(&w, (&Method::GET, &path, ""), Site::Own).await;
    let missing = send(&w, (&Method::POST, &path, "&notes=Hi"), Site::Own).await;
    for form in [&first, &missing] {
        let text = form.text.replace("&#39;", "'");
        assert!(text.contains(rule), "{text}");
    }
    let bounced = send(&w, (&Method::POST, &path, &phoned()), Site::Own).await;
    assert!(bounced.text.contains("<ul id=\"fee-lines\"><li>If picked,"));
    assert!(!bounced.text.contains("fee-rule"), "{}", bounced.text);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_the_quote_form_acts_once_and_bounces_a_phone_number(pool: PgPool) {
    let w = world(&pool).await;
    let path = path_of(&live(&w, ActionKind::Quote, w.job).await);
    let bounced = send(&w, (&Method::POST, &path, &phoned()), Site::Own).await;
    assert_eq!(bounced.status, 200);
    assert!(
        bounced.text.contains("Error: "),
        "the bounce shows its reason"
    );
    assert!(
        bounced.text.contains("id=\"notes-error\""),
        "the note's contact bounce shows by the notes box"
    );
    assert!(
        unused(&w, &path).await,
        "a bounced quote leaves the link unused"
    );
    let missing = send(&w, (&Method::POST, &path, "&notes=Hi"), Site::Own).await;
    assert_eq!(missing.status, 200);
    assert!(
        missing.text.contains("Error: "),
        "a missing price and facts show the form again"
    );
    assert!(
        missing.text.contains("<ul id=\"fee-lines\"></ul>"),
        "no fee line without a price"
    );
    let mut db = pool.acquire().await.expect("db");
    let none = stored_facts(&mut db, w.job, w.team.business)
        .await
        .expect("facts");
    assert!(none.is_none(), "nothing stored before a good quote");
    let timed = format!("{}&minutes=17", firm());
    let sent = send(&w, (&Method::POST, &path, &timed), Site::Own).await;
    let minutes = laftly_quotes::api::median_quote_minutes(
        &mut db,
        &[w.job],
        Timestamp::UNIX_EPOCH,
        Timestamp::MAX,
    )
    .await
    .expect("scorecard");
    assert_eq!(minutes, Some(SignedDuration::from_mins(17)));
    assert_eq!(sent.status, 200, "{}", sent.text);
    assert!(sent.no_store);
    assert!(sent.text.contains("Quotes so far: 1."), "{}", sent.text);
    let facts = stored_facts(&mut db, w.job, w.team.business)
        .await
        .expect("facts");
    assert!(
        facts.is_some(),
        "the quote and its facts are stored together"
    );
    assert!(!unused(&w, &path).await, "the stored quote used the link");
    let other = firm().replace("amount=325", "amount=990");
    let again = send(&w, (&Method::POST, &path, &other), Site::Own).await;
    assert_eq!(
        (again.status, again.no_store),
        (200, true),
        "{}",
        again.text
    );
    assert!(
        again.text.contains("Quotes so far: 1."),
        "a used link shows the job page again, one quote stored (SEC-026, D-5316): {}",
        again.text
    );
    let prices = quoted_prices(&mut db, w.job).await.expect("prices");
    let prices: Vec<_> = prices.into_iter().map(|q| (q.business, q.price)).collect();
    let stored = vec![(w.team.business, Some(Price::VisitFee(32_500)))];
    assert_eq!(
        prices, stored,
        "the second price is not stored: still 32500 cents"
    );
    let line = quote_line(&again.text);
    assert_eq!(
        line, "Sent to 1 business. Quotes so far: 1.",
        "{}",
        again.text
    );
    assert!(
        !line.contains("$990"),
        "the page's quote line shows no new price"
    );
}

/// D-5889: the job page's quote line (`job-counts`), read alone so the page's random CSRF token,
/// job ID and link token can never match a price.
fn quote_line(page: &str) -> &str {
    let start = "<p id=\"job-counts\">";
    let line = page.split_once(start).map_or("", |(_, rest)| rest);
    line.split_once("</p>").map_or("", |(line, _)| line)
}

/// SEC-026, D-5316, D-5320: the page a used link's second press shows for every kind but Quote
/// and Confirm: 200, `no-store`, the portal link and nothing of the job.
fn already_used(reply: &Reply) -> bool {
    reply.status == 200
        && reply.no_store
        && reply.text.contains("This link was already used")
        && reply.text.contains("href=\"/b\"")
}

/// A "Cards and quotes" member of `w`'s business and their used Quote link on a new carded job.
async fn used_member_quote(w: &World, ends: Timestamp) -> (Uuid, String) {
    let now = Timestamp::now();
    let mut db = w.pool.acquire().await.expect("db");
    let roles = Roles::new(true, false).expect("roles");
    let member = add_member(&mut db, owner_acting(w), Uuid::new_v4(), roles, now)
        .await
        .expect("member");
    let job = carded_job(&mut db, w.team, now).await;
    drop(db);
    let link = mint(w, (ActionKind::Quote, job), member, (now, ends)).await;
    let path = path_of(&link);
    let sent = send(w, (&Method::POST, &path, &firm()), Site::Own).await;
    assert_eq!(sent.status, 200, "{}", sent.text);
    assert!(!unused(w, &path).await, "the quote used the link");
    (member, path)
}

/// `w`'s owner acting for the business.
fn owner_acting(w: &World) -> Acting {
    Acting {
        business: w.team.business,
        member: w.team.member,
    }
}

/// TD-SEC-44, SEC-025, SEC-026, D-5316: a used link of a removed member, of a member who lost
/// the role, and one past its window are the one not-found answer, and nothing more is stored.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_a_used_link_of_a_removed_or_role_less_member_or_past_its_end_is_not_found(
    pool: PgPool,
) {
    let w = world(&pool).await;
    let answer = not_found(&w, &Method::POST).await;
    let later = Timestamp::now() + SignedDuration::from_hours(2);
    let (removed, gone) = used_member_quote(&w, later).await;
    let mut db = pool.acquire().await.expect("db");
    remove_member(&mut db, owner_acting(&w), removed, Timestamp::now())
        .await
        .expect("removed");
    let (demoted, lost) = used_member_quote(&w, later).await;
    let roles = Roles::new(false, true).expect("roles");
    set_roles(&mut db, owner_acting(&w), demoted, roles)
        .await
        .expect("roles changed");
    let soon = Timestamp::now() + SignedDuration::from_secs(3);
    let (_, ended) = used_member_quote(&w, soon).await;
    let wait = soon.duration_since(Timestamp::now()) + SignedDuration::from_millis(200);
    tokio::time::sleep(wait.unsigned_abs()).await;
    for path in [gone, lost, ended] {
        let again = send(&w, (&Method::POST, &path, &firm()), Site::Own).await;
        assert_eq!(again, answer, "{path}: not the one not-found answer");
    }
}

/// TD-SEC-44, SEC-025, D-5316: a used Pause link pressed by another signed-in member of the same
/// business is the one not-found answer and changes nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_a_used_session_link_of_another_person_is_not_found(pool: PgPool) {
    let w = world(&pool).await;
    let (me, jar) = signed_in(&w).await;
    let (_, other) = signed_in(&w).await;
    let checks = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    moved(&w, Event::Checked(checks)).await;
    let pause = live_for(&w, (ActionKind::Pause, w.team.business), me).await;
    assert_eq!(act(&w, &pause, Site::Own, &jar).await.status, 200);
    let theirs = act(&w, &pause, Site::Own, &other).await;
    assert_eq!(theirs, not_found(&w, &Method::POST).await, "SEC-025");
    assert_eq!(status(&w).await, ("paused", Some("self")), "paused once");
}

/// A card detacher for a business with no saved card: never asked.
struct NoCards;

impl CardDetach for NoCards {
    fn detach(&self, _: &str) -> impl Future<Output = Result<(), AdapterError>> + Send {
        std::future::ready(Err(AdapterError::NotSent))
    }
}

/// TD-SEC-44, BIZ-051, SEC-026, D-5758: leaving uses up every unused link of the business without
/// pressing it, so a Hold or Confirm link nobody pressed is then the one not-found answer, never
/// "already used" nor the Confirm 303.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_a_link_cancelled_by_leaving_is_not_found(pool: PgPool) {
    let w = world(&pool).await;
    let answer = not_found(&w, &Method::POST).await;
    let pick = waiting_pick(&w).await;
    let hold = path_of(&live(&w, ActionKind::Hold, pick).await);
    let confirm = path_of(&live(&w, ActionKind::Confirm, pick).await);
    let jar = session_of(&w, w.mailbox).await;
    let now = Timestamp::now();
    let mut db = pool.acquire().await.expect("db");
    let owner = business_principal(&mut db, &jar, now).await.expect("read");
    let owner = owner.expect("the owner is signed in");
    let step = record_session_step_up(&mut db, owner_acting(&w), owner.session(), now).await;
    step.expect("code");
    leave(&mut db, &owner, (None, &NoCards), now)
        .await
        .expect("left");
    drop(db);
    for path in [hold, confirm] {
        assert!(!unused(&w, &path).await, "{path}: leaving used it up");
        let pressed = send(&w, (&Method::POST, &path, ""), Site::Own).await;
        assert_eq!(pressed, answer, "{path}: not the one not-found answer");
    }
}

/// The kinds whose `POST` acts with a business session (T455, T543, T463, T458, D-3675, D-3839,
/// D-3890).
const SESSION_ACTS: [ActionKind; 7] = [
    ActionKind::LinkPhone,
    ActionKind::Away,
    ActionKind::Busy,
    ActionKind::Pause,
    ActionKind::Resume,
    ActionKind::AskCharge,
    ActionKind::Approve,
];

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_every_other_kind_post_is_not_found_and_uses_nothing(pool: PgPool) {
    let w = world(&pool).await;
    let answer = not_found(&w, &Method::POST).await;
    for kind in ActionKind::ALL
        .into_iter()
        .filter(|k| *k != ActionKind::Quote && !SESSION_ACTS.contains(k))
        .filter(|k| *k != ActionKind::Confirm)
    {
        let path = path_of(&live(&w, kind, object_for(&w, kind)).await);
        let reply = send(&w, (&Method::POST, &path, "&days=3"), Site::Own).await;
        assert_eq!(
            reply, answer,
            "{kind:?}: not the one not-found answer (D-3675)"
        );
        assert!(unused(&w, &path).await, "{kind:?}: its POST used the link");
    }
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_a_cross_site_or_wrong_token_post_is_refused(pool: PgPool) {
    let w = world(&pool).await;
    let path = path_of(&live(&w, ActionKind::Quote, w.job).await);
    for site in [Site::Cross, Site::WrongToken] {
        let reply = send(&w, (&Method::POST, &path, &firm()), site).await;
        assert_eq!(reply.status, 403, "a refused POST is a 403 (SEC-042)");
        assert!(reply.no_store);
    }
    assert!(
        unused(&w, &path).await,
        "a refused POST leaves the link unused"
    );
    let mut db = pool.acquire().await.expect("db");
    let facts = stored_facts(&mut db, w.job, w.team.business)
        .await
        .expect("facts");
    assert!(facts.is_none(), "a refused POST stores nothing");
}

/// Stores `largest` as `team`'s largest job (BIZ-049).
async fn largest_job(w: &World, largest: LargestJob) {
    let mut db = w.pool.acquire().await.expect("db");
    let answers = CapabilityAnswers {
        ticked: Vec::new(),
        towns: vec!["lake_havasu_city".to_owned()],
        capability: Capability {
            largest,
            recurring: false,
        },
        after_hours: false,
    };
    let saved = save_capability(
        &mut db,
        w.team.business,
        Known::default(),
        &answers,
        (AuditActor::System, Timestamp::now()),
    );
    saved.await.expect("capability");
}

/// PICK-039, D-3672: the warned form, priced, shows its fee lines.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_50_a_quote_over_the_largest_job_is_warned_then_sent_once(pool: PgPool) {
    let w = world(&pool).await;
    largest_job(&w, LargestJob::Cents(20_000)).await;
    let path = path_of(&live(&w, ActionKind::Quote, w.job).await);
    let warned = send(&w, (&Method::POST, &path, &firm()), Site::Own).await;
    assert!(
        warned.text.contains("id=\"largest-warning\""),
        "{}",
        warned.text
    );
    assert!(
        warned
            .text
            .contains("name=\"over_largest\" value=\"32500\"")
    );
    assert!(unused(&w, &path).await, "a warned quote is not sent");
    assert!(
        warned.text.contains("<ul id=\"fee-lines\"><li>If picked,"),
        "the warned form shows the introduction fee by job size before submit (PICK-039)"
    );
    let other = format!("{}&over_largest=30000", firm());
    let again = send(&w, (&Method::POST, &path, &other), Site::Own).await;
    assert!(
        again.text.contains("id=\"largest-warning\""),
        "another amount is warned again"
    );
    assert!(unused(&w, &path).await);
    let confirmed = format!("{}&over_largest=32500", firm());
    let sent = send(&w, (&Method::POST, &path, &confirmed), Site::Own).await;
    assert!(sent.text.contains("Quotes so far: 1."), "{}", sent.text);
    assert!(!unused(&w, &path).await, "the confirmed quote is sent once");
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_50_a_business_with_no_capability_row_is_never_warned(pool: PgPool) {
    let w = world(&pool).await;
    let path = path_of(&live(&w, ActionKind::Quote, w.job).await);
    let big = firm().replace("amount=325", "amount=900000");
    let sent = send(&w, (&Method::POST, &path, &big), Site::Own).await;
    assert!(!sent.text.contains("largest-warning"), "{}", sent.text);
    assert!(sent.text.contains("Quotes so far: 1."), "{}", sent.text);
}

/// The one sign-in address of one person; the link it "emails" is kept.
struct OneMail {
    to: SignInAddress,
    sent: Mutex<Option<String>>,
}

impl SignInMail for OneMail {
    async fn addresses(
        &self,
        _: &mut PgConnection,
        _: &str,
    ) -> Result<Vec<SignInAddress>, PortalsError> {
        Ok(vec![self.to])
    }

    async fn send_link(
        &self,
        _: &mut PgConnection,
        _: SignInAddress,
        link: &SecretString,
    ) -> Result<(), PortalsError> {
        let token = link.expose_secret().rsplit('/').next().map(str::to_owned);
        *self.sent.lock().unwrap_or_else(PoisonError::into_inner) = token;
        Ok(())
    }
}

/// A new "Confirm and billing" member of `w`'s business, signed in through its emailed sign-in
/// link on the router (D-1724): its ID and cookies.
async fn signed_in(w: &World) -> (Uuid, CookieJar) {
    let (now, mailbox) = (Timestamp::now(), Uuid::new_v4());
    let mut db = w.pool.acquire().await.expect("db");
    let by = Acting {
        business: w.team.business,
        member: w.team.member,
    };
    let roles = Roles::new(false, true).expect("roles");
    let member = add_member(&mut db, by, mailbox, roles, now)
        .await
        .expect("member");
    drop(db);
    (member, session_of(w, mailbox).await)
}

/// The cookies of the member of `w`'s business whose sign-in mailbox is `mailbox`, signed in
/// through its emailed sign-in link on the router (D-1724).
async fn session_of(w: &World, mailbox: Uuid) -> CookieJar {
    let now = Timestamp::now();
    let mut db = w.pool.acquire().await.expect("db");
    let to = SignInAddress {
        business: w.team.business,
        mailbox,
    };
    let mail = Arc::new(OneMail {
        to,
        sent: Mutex::default(),
    });
    send_sign_in_link(&mut db, &*mail, to, now)
        .await
        .expect("link");
    let token = mail
        .sent
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let path = format!("/b/sign-in/{}", token.expect("a link emailed"));
    let pre = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let press = Router::new().route(SIGNIN_LINK_ROUTE, post(signin_post::<OneMail>));
    let app = SignIn::new_link_only_for_tests(w.pool.clone(), Arc::new(SystemClock), mail)
        .into_router(press);
    let pressed = app.oneshot(request((&Method::POST, &path, ""), Site::Own, &pre));
    let pressed = pressed.await.expect("pressed");
    let cookies: Vec<&str> = pressed
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok()?.split(';').next())
        .filter(|pair| !pair.ends_with('='))
        .collect();
    let mut headers = HeaderMap::new();
    headers.insert(header::COOKIE, cookies.join("; ").parse().expect("cookies"));
    CookieJar::from_headers(&headers)
}

/// `w`'s business moved by `event` (a fake earlier state), as the owner or sign-up would.
async fn moved(w: &World, event: Event) {
    let mut db = w.pool.acquire().await.expect("db");
    let now = Timestamp::now();
    let actor = AuditActor::Owner(Uuid::new_v4());
    apply(&mut db, w.team.business, event, actor, now)
        .await
        .expect("moved");
}

/// `w`'s business's status and pause reason, by their stored codes.
async fn status(w: &World) -> (&'static str, Option<&'static str>) {
    let mut db = w.pool.acquire().await.expect("db");
    let read = business(&mut db, w.team.business).await.expect("business");
    (read.status.code(), read.pause_reason.map(PauseReason::code))
}

/// A live `kind` link on `object` for `member`.
async fn live_for(w: &World, (kind, object): (ActionKind, Uuid), member: Uuid) -> String {
    let now = Timestamp::now();
    let span = (now, now + SignedDuration::from_hours(2));
    path_of(&mint(w, (kind, object), member, span).await)
}

/// A `POST` of `path` with no fields but the CSRF token.
async fn act(w: &World, path: &str, site: Site, jar: &CookieJar) -> Reply {
    send_as(w, (&Method::POST, path, ""), site, jar).await
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_pause_and_resume_act_once_with_the_persons_session(pool: PgPool) {
    let w = world(&pool).await;
    let (me, jar) = signed_in(&w).await;
    let pause = live_for(&w, (ActionKind::Pause, w.team.business), me).await;
    let out = send(&w, (&Method::POST, &pause, ""), Site::Own).await;
    assert_eq!(out.status, 401, "signed out is asked to sign in (SEC-004)");
    assert!(out.no_store && out.text.contains("/b/sign-in"));
    for site in [Site::Cross, Site::WrongToken] {
        assert_eq!(
            act(&w, &pause, site, &jar).await.status,
            403,
            "refused (SEC-042)"
        );
    }
    let pending = act(&w, &pause, Site::Own, &jar).await;
    assert_eq!(pending.status, 409, "{}", pending.text);
    assert!(
        pending.text.contains("Only an active account"),
        "it says why"
    );
    assert!(
        unused(&w, &pause).await,
        "a refused pause leaves the link unused"
    );
    assert_eq!(status(&w).await, ("pending", None));
    let checks = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    moved(&w, Event::Checked(checks)).await;
    let done = act(&w, &pause, Site::Own, &jar).await;
    assert_eq!(done.status, 200, "{}", done.text);
    assert!(done.no_store && done.text.contains("Job cards paused"));
    assert_eq!(status(&w).await, ("paused", Some("self")));
    let again = act(&w, &pause, Site::Own, &jar).await;
    assert!(already_used(&again), "a used link: {}", again.text);
    assert_eq!(status(&w).await, ("paused", Some("self")), "paused once");
    let resume = live_for(&w, (ActionKind::Resume, w.team.business), me).await;
    assert_eq!(act(&w, &resume, Site::Own, &jar).await.status, 200);
    assert_eq!(status(&w).await, ("active", None));
    moved(&w, Event::Pause(PauseReason::Owner)).await;
    let resume = live_for(&w, (ActionKind::Resume, w.team.business), me).await;
    let theirs = act(&w, &resume, Site::Own, &jar).await;
    assert_eq!(theirs.status, 409, "a pause not its own is not resumed");
    assert!(theirs.text.contains("Only a pause you set yourself"));
    assert!(unused(&w, &resume).await);
    assert_eq!(status(&w).await, ("paused", Some("owner")));
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_another_persons_link_or_no_charge_is_not_found(pool: PgPool) {
    let w = world(&pool).await;
    let (me, jar) = signed_in(&w).await;
    let (_, other) = signed_in(&w).await;
    let answer = not_found(&w, &Method::POST).await;
    let pause = live_for(&w, (ActionKind::Pause, w.team.business), me).await;
    let theirs = send_as(&w, (&Method::POST, &pause, ""), Site::Own, &other).await;
    assert_eq!(theirs, answer, "another person's link (SEC-025, D-3614)");
    assert!(unused(&w, &pause).await);
    let uncharged = live_for(&w, (ActionKind::AskCharge, Uuid::new_v4()), me).await;
    let none = send_as(&w, (&Method::POST, &uncharged, ""), Site::Own, &jar).await;
    assert_eq!(
        none, answer,
        "no charge of this business (BIZ-032, FEE-031)"
    );
    assert!(unused(&w, &uncharged).await, "and the link stays unused");
}

/// PICK-043: `w`'s job quoted through its Quote link, then picked on the page, its Confirm
/// window started now (no SQL here: TD-SEC-10 keeps the server's tests to the crates' `api`).
async fn waiting_pick(w: &World) -> Uuid {
    let quote = path_of(&live(w, ActionKind::Quote, w.job).await);
    let sent = send(w, (&Method::POST, &quote, &firm()), Site::Own).await;
    assert_eq!(sent.status, 200, "{}", sent.text);
    let now = Timestamp::now();
    let mut tx = w.pool.begin().await.expect("tx");
    let made = page_pick(&mut tx, (w.job, false), 1, AuditActor::System, now).await;
    let PagePick::Picked(pick) = made.expect("pick") else {
        panic!("no pick")
    };
    let due = notice_sent(&mut tx, pick, now, ConfirmSettings::default()).await;
    assert!(due.expect("sent").is_some(), "a running window");
    tx.commit().await.expect("commit");
    pick
}

/// Whether a HOLD is stored for waiting pick `pick` (PICK-043).
async fn held(w: &World, pick: Uuid) -> bool {
    let mut db = w.pool.acquire().await.expect("db");
    let ask = hold_ask(&mut db, pick, Roles::BOTH).await.expect("ask");
    ask.expect("waits").1.held
}

/// TD-SEC-44, PICK-043, BIZ-038, D-3890: the Hold link's `GET`, twice, changes nothing; a
/// cross-site `POST` is refused; its own `POST` holds the pick by the link alone, once, and
/// names the new end; the used link is then the one not-found answer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_the_hold_link_holds_the_pick_once(pool: PgPool) {
    let w = world(&pool).await;
    let pick = waiting_pick(&w).await;
    let path = path_of(&live(&w, ActionKind::Hold, pick).await);
    for _ in 0..2 {
        let page = send(&w, (&Method::GET, &path, ""), Site::Own).await;
        assert_eq!((page.status, page.no_store), (200, true));
    }
    let cross = send(&w, (&Method::POST, &path, ""), Site::Cross).await;
    assert_eq!(cross.status, 403);
    assert!(!held(&w, pick).await, "nothing held yet");
    assert!(unused(&w, &path).await);
    let done = send(&w, (&Method::POST, &path, ""), Site::Own).await;
    assert_eq!((done.status, done.no_store), (200, true), "{}", done.text);
    assert!(done.text.contains("id=\"new-end\""), "{}", done.text);
    assert!(held(&w, pick).await, "the HOLD is stored");
    assert!(!unused(&w, &path).await, "the link is used");
    let again = send(&w, (&Method::POST, &path, ""), Site::Own).await;
    assert!(already_used(&again), "a used link: {}", again.text);
    assert!(!again.text.contains("new-end"), "it holds no more");
}

/// TD-SEC-44, PICK-043, SEC-025, D-252, D-1956: a second Hold says why (409) and changes
/// nothing, its link unused; a removed member's Hold link is the one not-found answer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_a_refused_hold_says_why_and_uses_nothing(pool: PgPool) {
    let w = world(&pool).await;
    let pick = waiting_pick(&w).await;
    let first = path_of(&live(&w, ActionKind::Hold, pick).await);
    let second = path_of(&live(&w, ActionKind::Hold, pick).await);
    let by = Acting {
        business: w.team.business,
        member: w.team.member,
    };
    let mut db = pool.acquire().await.expect("db");
    let billing = Roles::new(false, true).expect("roles");
    let gone = add_member(&mut db, by, Uuid::new_v4(), billing, Timestamp::now()).await;
    let gone = gone.expect("member");
    let removed = live_for(&w, (ActionKind::Hold, pick), gone).await;
    let out = remove_member(&mut db, by, gone, Timestamp::now()).await;
    out.expect("removed");
    let done = send(&w, (&Method::POST, &first, ""), Site::Own).await;
    assert_eq!(done.status, 200, "{}", done.text);
    let refused = send(&w, (&Method::POST, &second, ""), Site::Own).await;
    assert_eq!(refused.status, 409);
    assert!(refused.text.contains("already held"), "{}", refused.text);
    assert!(unused(&w, &second).await, "a refused Hold uses nothing");
    let theirs = send(&w, (&Method::POST, &removed, ""), Site::Own).await;
    assert_eq!(theirs, not_found(&w, &Method::POST).await, "SEC-025");
    assert!(unused(&w, &removed).await);
}

/// `w`'s business's stored away end while it is ahead.
async fn away_end(w: &World) -> Option<Timestamp> {
    let mut db = w.pool.acquire().await.expect("db");
    away_until(&mut db, w.team.business, Timestamp::now())
        .await
        .expect("away read")
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_the_away_link_sets_the_time_once_with_the_persons_session(pool: PgPool) {
    let w = world(&pool).await;
    let (me, jar) = signed_in(&w).await;
    let away = live_for(&w, (ActionKind::Away, w.team.business), me).await;
    let page = send_as(&w, (&Method::GET, &away, ""), Site::Own, &jar).await;
    assert!(page.text.contains("<label for=\"hours\">Hours until you"));
    assert!(
        page.text.contains("(1 to 4)</label>"),
        "the setting's limit"
    );
    let out = send(&w, (&Method::POST, &away, "&hours=2"), Site::Own).await;
    assert_eq!(out.status, 401, "signed out is asked to sign in (SEC-004)");
    for site in [Site::Cross, Site::WrongToken] {
        let refused = send_as(&w, (&Method::POST, &away, "&hours=2"), site, &jar).await;
        assert_eq!(refused.status, 403, "refused (SEC-042)");
    }
    for hours in ["0", "5", "two", ""] {
        let field = format!("&hours={hours}");
        let bad = send_as(&w, (&Method::POST, &away, &field), Site::Own, &jar).await;
        assert_eq!(bad.status, 422, "{hours:?}: {}", bad.text);
        assert!(bad.no_store && bad.text.contains("<title>Error: "));
        assert!(bad.text.contains("Enter a number of hours from 1 to 4."));
        assert!(bad.text.contains("aria-describedby=\"hours-error\""));
    }
    assert!(
        unused(&w, &away).await,
        "a refused submit leaves the link unused"
    );
    assert_eq!(away_end(&w).await, None, "and stores nothing");
    let set = send_as(&w, (&Method::POST, &away, "&hours=2"), Site::Own, &jar).await;
    assert_eq!(set.status, 200, "{}", set.text);
    assert!(
        set.no_store && set.text.contains("Away until "),
        "D-285's answer line"
    );
    let end = away_end(&w).await;
    assert!(end.is_some_and(|t| t > Timestamp::now()));
    let again = send_as(&w, (&Method::POST, &away, "&hours=3"), Site::Own, &jar).await;
    assert!(already_used(&again), "a used link: {}", again.text);
    assert_eq!(away_end(&w).await, end, "the end is set once");
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_another_persons_or_businesss_away_link_is_not_found(pool: PgPool) {
    let w = world(&pool).await;
    let (me, _) = signed_in(&w).await;
    let (_, other) = signed_in(&w).await;
    let answer = not_found(&w, &Method::POST).await;
    let mine = live_for(&w, (ActionKind::Away, w.team.business), me).await;
    let theirs = send_as(&w, (&Method::POST, &mine, "&hours=2"), Site::Own, &other).await;
    assert_eq!(theirs, answer, "another person's link (SEC-025)");
    assert!(unused(&w, &mine).await);
    let elsewhere = live_for(&w, (ActionKind::Away, Uuid::new_v4()), me).await;
    let (_, jar) = signed_in(&w).await;
    let wrong = send_as(&w, (&Method::POST, &elsewhere, "&hours=2"), Site::Own, &jar).await;
    assert_eq!(wrong, answer, "a link naming another business");
    assert!(unused(&w, &elsewhere).await, "and the link stays unused");
    assert_eq!(away_end(&w).await, None, "nothing stored");
}

/// `w`'s business's stored "Busy until" end while it is ahead.
async fn busy_end(w: &World) -> Option<Timestamp> {
    let mut db = w.pool.acquire().await.expect("db");
    busy_until(&mut db, w.team.business, Timestamp::now())
        .await
        .expect("busy read")
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_the_busy_link_pauses_once_with_the_persons_session(pool: PgPool) {
    let w = world(&pool).await;
    let (me, jar) = signed_in(&w).await;
    let busy = live_for(&w, (ActionKind::Busy, w.team.business), me).await;
    let page = send_as(&w, (&Method::GET, &busy, ""), Site::Own, &jar).await;
    assert!(
        page.text.contains("Number of days (1 to 60)"),
        "{}",
        page.text
    );
    let out = send(&w, (&Method::POST, &busy, "&days=3"), Site::Own).await;
    assert_eq!(out.status, 401, "signed out is asked to sign in (SEC-004)");
    for site in [Site::Cross, Site::WrongToken] {
        let refused = send_as(&w, (&Method::POST, &busy, "&days=3"), site, &jar).await;
        assert_eq!(refused.status, 403, "refused (SEC-042)");
    }
    for days in ["0", "61", "two", ""] {
        let field = format!("&days={days}");
        let bad = send_as(&w, (&Method::POST, &busy, &field), Site::Own, &jar).await;
        assert_eq!(bad.status, 422, "{days:?}: {}", bad.text);
        assert!(bad.no_store && bad.text.contains(BUSY_DAYS_ERROR));
        assert!(
            bad.text.contains("aria-describedby=\"days-error\""),
            "A11Y-030"
        );
    }
    let pending = send_as(&w, (&Method::POST, &busy, "&days=3"), Site::Own, &jar).await;
    assert_eq!(pending.status, 409, "{}", pending.text);
    assert!(
        pending.text.contains("Only an active account"),
        "it says why"
    );
    assert!(
        unused(&w, &busy).await,
        "a refused submit leaves the link unused"
    );
    assert_eq!(
        (status(&w).await, busy_end(&w).await),
        (("pending", None), None)
    );
    let checks = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    moved(&w, Event::Checked(checks)).await;
    let set = send_as(&w, (&Method::POST, &busy, "&days=3"), Site::Own, &jar).await;
    assert_eq!(set.status, 200, "{}", set.text);
    assert!(
        set.no_store && set.text.contains("Busy until "),
        "BIZ-028's line"
    );
    assert_eq!(
        status(&w).await,
        ("paused", Some("self")),
        "job cards paused"
    );
    let end = busy_end(&w).await.expect("the end is stored");
    let ahead = end.duration_since(Timestamp::now());
    let days = SignedDuration::from_hours(71)..=SignedDuration::from_hours(72);
    assert!(days.contains(&ahead), "the end is 3 days on");
    let again = send_as(&w, (&Method::POST, &busy, "&days=5"), Site::Own, &jar).await;
    assert!(already_used(&again), "a used link: {}", again.text);
    assert_eq!(busy_end(&w).await, Some(end), "the end is set once");
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_another_persons_or_businesss_busy_link_is_not_found(pool: PgPool) {
    let w = world(&pool).await;
    let (me, _) = signed_in(&w).await;
    let (_, other) = signed_in(&w).await;
    let answer = not_found(&w, &Method::POST).await;
    let mine = live_for(&w, (ActionKind::Busy, w.team.business), me).await;
    let theirs = send_as(&w, (&Method::POST, &mine, "&days=3"), Site::Own, &other).await;
    assert_eq!(theirs, answer, "another person's link (SEC-025)");
    assert!(unused(&w, &mine).await);
    let elsewhere = live_for(&w, (ActionKind::Busy, Uuid::new_v4()), me).await;
    let (_, jar) = signed_in(&w).await;
    let wrong = send_as(&w, (&Method::POST, &elsewhere, "&days=3"), Site::Own, &jar).await;
    assert_eq!(wrong, answer, "a link naming another business");
    assert!(unused(&w, &elsewhere).await, "and the link stays unused");
    assert_eq!(busy_end(&w).await, None, "nothing stored");
}

/// The code the fake Verify accepts.
const RIGHT_CODE: &str = "424242";

/// The fake sign-in address of an email-only person (D-5315).
const EMAIL_ONLY: &str = "owner.only@example.com";

/// Each code the fake Verify sent: to whom and by which channel.
type Sends = Arc<Mutex<Vec<(String, CodeChannel)>>>;

/// A fake Verify: counts and records its sends and accepts only [`RIGHT_CODE`].
struct FakeVerify(Arc<AtomicUsize>, Sends);

impl VerifyAdapter for FakeVerify {
    async fn send_code(
        &self,
        _: &IdempotencyKey,
        to: &str,
        channel: CodeChannel,
    ) -> Result<String, AdapterError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let mut sends = self.1.lock().unwrap_or_else(PoisonError::into_inner);
        sends.push((to.to_owned(), channel));
        Ok("sent".to_owned())
    }

    async fn check_code(&self, _: &str, code: &str) -> Result<bool, AdapterError> {
        Ok(code == RIGHT_CODE)
    }
}

/// Everyone's code address: a fake 555 phone, or an email-only person's [`EMAIL_ONLY`].
struct FakeAddress(bool);

impl CodeAddress for FakeAddress {
    fn code_to<'a>(
        &'a self,
        _: &'a mut PgConnection,
        _: Uuid,
    ) -> CodeFuture<'a, Result<CodeTo, PortalsError>> {
        let to = if self.0 {
            CodeTo::Phone(SecretString::from("+19285550142"))
        } else {
            CodeTo::Email(SecretString::from(EMAIL_ONLY))
        };
        Box::pin(async move { Ok(to) })
    }
}

/// [`world`] whose router has the Confirm link's codes over the fake Verify (D-3889), and the
/// fake's send count; `phone` says whether people have a phone that gets texts.
async fn coded(pool: &PgPool, phone: bool) -> (World, Arc<AtomicUsize>) {
    let (w, count, _) = with_codes(world(pool).await, FakeAddress(phone));
    (w, count)
}

/// `w` whose router has the Confirm link's codes over the fake Verify and `to`, with the fake's
/// send count and record.
fn with_codes(mut w: World, to: impl CodeAddress) -> (World, Arc<AtomicUsize>, Sends) {
    let (count, sends) = (Arc::new(AtomicUsize::new(0)), Sends::default());
    let fake = FakeVerify(Arc::clone(&count), Arc::clone(&sends));
    let key = SecretString::from("a-fake-key-of-thirty-two-bytes-00");
    let codes = ConfirmCodes::new(IdentityCodes::new(fake), to, key);
    let parts = laftly_server::RouterParts::from((None, None, None, None));
    let parts = parts.with_confirm_link_codes(codes);
    w.app = laftly_server::build_router(w.pool.clone(), Router::new(), parts);
    (w, count, sends)
}

/// The codes `sends` recorded so far.
fn sent_codes(sends: &Sends) -> Vec<(String, CodeChannel)> {
    sends.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// A `POST` of `path` with `extra` fields and `jar`: its status, its `Location` and the cookies
/// it set.
async fn landed(w: &World, path: &str, extra: &str, jar: &CookieJar) -> (u16, String, CookieJar) {
    let asked = request((&Method::POST, path, extra), Site::Own, jar);
    let response = w.app.clone().oneshot(asked).await.expect("response");
    let header_text = |v: &header::HeaderValue| v.to_str().ok().map(str::to_owned);
    let to = response.headers().get(header::LOCATION);
    let to = to.and_then(header_text).unwrap_or_default();
    let cookies: Vec<String> = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| Some(v.to_str().ok()?.split(';').next()?.to_owned()))
        .filter(|pair| !pair.ends_with('='))
        .collect();
    let mut headers = HeaderMap::new();
    headers.insert(header::COOKIE, cookies.join("; ").parse().expect("cookies"));
    let status = response.status().as_u16();
    (status, to, CookieJar::from_headers(&headers))
}

/// TD-SEC-44, SEC-004, BIZ-038, PICK-021, D-3675: signed out, the Confirm link's first press
/// texts one code and uses nothing; a wrong code uses nothing; the right code uses the link,
/// signs that device in as the link's person and answers 303 to the Confirm page, once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_the_confirm_link_asks_for_a_code_then_signs_that_device_in(pool: PgPool) {
    let (w, sends) = coded(&pool, true).await;
    let pick = Uuid::new_v4();
    let path = path_of(&live(&w, ActionKind::Confirm, pick).await);
    let first = send(&w, (&Method::POST, &path, ""), Site::Own).await;
    assert_eq!(first.status, 200, "{}", first.text);
    assert!(first.no_store && first.text.contains("We texted a code to your phone."));
    assert!(first.text.contains("name=\"code\"") && first.text.contains("for=\"code\""));
    assert_eq!(sends.load(Ordering::SeqCst), 1, "one code sent");
    let wrong = send(&w, (&Method::POST, &path, "&code=000000"), Site::Own).await;
    assert_eq!(wrong.status, 422);
    assert!(wrong.text.contains("<title>Error: ") && wrong.text.contains("href=\"#code\""));
    assert!(wrong.text.contains("Check the text and type it again."));
    assert!(
        unused(&w, &path).await,
        "a sent or wrong code used the link"
    );
    let cross = send(&w, (&Method::POST, &path, "&code=424242"), Site::Cross).await;
    assert_eq!(cross.status, 403, "a cross-site code is refused (SEC-048)");
    assert!(unused(&w, &path).await, "a cross-site code used the link");
    let pre = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let right = format!("&code={RIGHT_CODE}");
    let (status, to, jar) = landed(&w, &path, &right, &pre).await;
    assert_eq!((status, to), (303, format!("/b/picks/{pick}/confirm")));
    assert!(!unused(&w, &path).await, "the right code uses the link");
    let mut db = w.pool.acquire().await.expect("db");
    let who = business_principal(&mut db, &jar, Timestamp::now()).await;
    let who = who
        .expect("read")
        .expect("that device is signed in (SEC-004)");
    assert_eq!(
        (who.member(), who.business()),
        (w.team.member, w.team.business)
    );
    let pre = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let (again, to, replayed) = landed(&w, &path, &right, &pre).await;
    let confirm = format!("/b/picks/{pick}/confirm");
    assert_eq!(
        (again, to),
        (303, confirm),
        "a used link: the same 303 (D-5316)"
    );
    let nobody = business_principal(&mut db, &replayed, Timestamp::now()).await;
    assert!(
        nobody.expect("read").is_none(),
        "the replay signs nobody in"
    );
    assert_eq!(sends.load(Ordering::SeqCst), 1, "still one code sent");
}

/// TD-SEC-44, SEC-004, SEC-027, BIZ-038: the link's own person's live session needs no code
/// (303, link used, nothing sent); another person's link in that session, and their own once
/// "This inbox is shared" is on, get the code step and use nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_a_live_session_skips_the_code_unless_the_inbox_is_shared(pool: PgPool) {
    let (w, sends) = coded(&pool, true).await;
    let (member, jar) = signed_in(&w).await;
    let pick = Uuid::new_v4();
    let own = live_for(&w, (ActionKind::Confirm, pick), member).await;
    let (status, to, _) = landed(&w, &own, "", &jar).await;
    assert_eq!((status, to), (303, format!("/b/picks/{pick}/confirm")));
    assert!(!unused(&w, &own).await, "the press used the link");
    assert_eq!(sends.load(Ordering::SeqCst), 0, "no code inside a session");
    let owners = path_of(&live(&w, ActionKind::Confirm, pick).await);
    let other = act(&w, &owners, Site::Own, &jar).await;
    assert_eq!(
        other.status, 200,
        "another person's link asks for their code"
    );
    assert!(unused(&w, &owners).await && sends.load(Ordering::SeqCst) == 1);
    let (mut db, now) = (w.pool.acquire().await.expect("db"), Timestamp::now());
    let by = Acting {
        business: w.team.business,
        member,
    };
    let who = business_principal(&mut db, &jar, now).await;
    let who = who.expect("read").expect("signed in");
    let code = record_session_step_up(&mut db, by, who.session(), now);
    code.await.expect("step-up");
    let phone = CodeTo::Phone(SecretString::from("+19285550142"));
    let shared = set_inbox_shared(&mut db, &who, (true, &phone), now).await;
    shared.expect("shared");
    drop(db);
    let next = live_for(&w, (ActionKind::Confirm, Uuid::new_v4()), member).await;
    let asked = act(&w, &next, Site::Own, &jar).await;
    assert_eq!(
        asked.status, 200,
        "a shared inbox needs a fresh code (SEC-027)"
    );
    assert!(asked.text.contains(&CodeSent::Sent.line()[..30]));
    assert!(unused(&w, &next).await && sends.load(Ordering::SeqCst) == 2);
}

/// TD-SEC-44, TD-BIZ-25, SEC-004, D-3889, D-5315: with no codes configured the Confirm link
/// sends, checks and uses nothing and says the code could not be sent; a person with no phone
/// that gets texts is emailed one code at their sign-in address, none by text or call, with the
/// link unused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_without_codes_or_a_texting_phone_the_confirm_link_uses_nothing(pool: PgPool) {
    let bare = world(&pool).await;
    let path = path_of(&live(&bare, ActionKind::Confirm, Uuid::new_v4()).await);
    for extra in ["", "&code=424242"] {
        let reply = send(&bare, (&Method::POST, &path, extra), Site::Own).await;
        assert_eq!(reply.status, 200, "{extra}");
        assert!(reply.text.contains("send the code. Press"), "{extra}");
        assert!(unused(&bare, &path).await, "{extra}: used with no codes");
    }
    let (w, _, sends) = with_codes(world(&pool).await, FakeAddress(false));
    let path = path_of(&live(&w, ActionKind::Confirm, Uuid::new_v4()).await);
    let reply = send(&w, (&Method::POST, &path, ""), Site::Own).await;
    assert_eq!(reply.status, 200);
    assert!(
        reply.text.contains(CodeSent::Emailed.line()),
        "{}",
        reply.text
    );
    let email = (EMAIL_ONLY.to_owned(), CodeChannel::Email);
    assert_eq!(
        sent_codes(&sends),
        vec![email],
        "one email, no text or call"
    );
    assert!(unused(&w, &path).await, "the emailed code used the link");
}

/// TD-BIZ-25, SEC-004, D-5315: an email-only person's right emailed code signs that browser in
/// as the link's person and uses the link once (303 to the Confirm page); a replay sends nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_25_the_right_emailed_code_signs_in_and_uses_the_link_once(pool: PgPool) {
    let (w, _, sends) = with_codes(world(&pool).await, FakeAddress(false));
    let pick = Uuid::new_v4();
    let path = path_of(&live(&w, ActionKind::Confirm, pick).await);
    let (jar, _, _) = coded_in(&w, &path).await;
    assert!(!unused(&w, &path).await, "the right code used the link");
    assert!(session_at(&w, &jar, Timestamp::now()).await, "signed in");
    let pre = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let right = format!("&code={RIGHT_CODE}");
    let (status, to, replayed) = landed(&w, &path, &right, &pre).await;
    assert_eq!((status, to), (303, format!("/b/picks/{pick}/confirm")));
    assert!(
        !session_at(&w, &replayed, Timestamp::now()).await,
        "a replay signs nobody in"
    );
    let email = (EMAIL_ONLY.to_owned(), CodeChannel::Email);
    assert_eq!(sent_codes(&sends), vec![email], "one email only");
}

/// TD-BIZ-25, SEC-004, D-5315: a wrong emailed code is the code step again and uses nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_25_a_wrong_emailed_code_uses_nothing(pool: PgPool) {
    let (w, _, _) = with_codes(world(&pool).await, FakeAddress(false));
    let path = path_of(&live(&w, ActionKind::Confirm, Uuid::new_v4()).await);
    let wrong = send(&w, (&Method::POST, &path, "&code=000000"), Site::Own).await;
    assert_eq!(wrong.status, 422, "{}", wrong.text);
    assert!(wrong.text.contains("Check the text and type it again."));
    assert!(unused(&w, &path).await, "a wrong code used the link");
}

/// TD-BIZ-25, SEC-027, D-5315: an email-only person whose inbox is marked shared (set straight
/// through `set_inbox_shared` with a fake phone, since the switch refuses an email-only person)
/// gets no email, and neither a signed-out press nor a code uses the link.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_25_a_shared_inbox_gets_no_emailed_code(pool: PgPool) {
    let (w, _, sends) = with_codes(world(&pool).await, FakeAddress(false));
    let (member, jar) = signed_in(&w).await;
    share_inbox(&w, member, &jar).await;
    let path = live_for(&w, (ActionKind::Confirm, Uuid::new_v4()), member).await;
    let reply = send(&w, (&Method::POST, &path, ""), Site::Own).await;
    assert_eq!(reply.status, 200);
    assert!(reply.text.contains("link a phone that gets texts"));
    let right = send(&w, (&Method::POST, &path, "&code=424242"), Site::Own).await;
    assert_eq!(right.status, 422, "the code is not checked");
    assert!(unused(&w, &path).await, "a shared inbox used the link");
    assert!(sent_codes(&sends).is_empty(), "no email to a shared inbox");
}

/// TD-BIZ-25, SEC-004, D-5315: the real `LinkCodeAddress` opens a member's vault-sealed fake
/// sign-in address: one email there, and the right code uses that member's link.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_25_the_link_code_address_emails_the_sealed_sign_in_address(pool: PgPool) {
    let w = world(&pool).await;
    let address = "member.sealed@example.com";
    let mut db = w.pool.acquire().await.expect("db");
    let mailbox = mailbox_for(&mut db, &vault(), address).await.expect("box");
    let added = add_member(
        &mut db,
        owner_acting(&w),
        mailbox,
        Roles::BOTH,
        Timestamp::now(),
    );
    let member = added.await.expect("member");
    drop(db);
    let to = LinkCodeAddress::new(Some(Arc::new(vault())));
    let (w, _, sends) = with_codes(w, to);
    let path = live_for(&w, (ActionKind::Confirm, Uuid::new_v4()), member).await;
    let (jar, _, _) = coded_in(&w, &path).await;
    assert!(
        held_at(&w, &jar, member, Timestamp::now()).await,
        "signed in"
    );
    assert!(!unused(&w, &path).await, "the right code used the link");
    let email = (address.to_owned(), CodeChannel::Email);
    assert_eq!(
        sent_codes(&sends),
        vec![email],
        "one email to the sealed address"
    );
}

/// Two fake unlinked phones that were blocked on a call (555-01xx, never dialled).
const BLOCKED: [&str; 2] = ["+19285550187", "+19285550164"];

/// A one-number masked pool of fake settings.
fn masked_pool() -> MaskedPool {
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let config = TwilioConfig::from_settings(&settings, pairs).expect("pool");
    config.pool().clone()
}

/// A vault of fake keys: it only keys the blocked phones' digests here.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x73), &key(0x74), &url).expect("vault")
}

/// CALL-011: the pending link a blocked call from `caller` at `at` leaves on a new line of
/// `business`, through `calls`' own `api` (the line, its start, `link_after_dial`): its ID.
async fn pending(w: &World, business: Uuid, caller: &str, at: Timestamp) -> Uuid {
    let mut db = w.pool.acquire().await.expect("db");
    let job = Connected {
        job: Uuid::new_v4(),
        homeowner: Uuid::new_v4(),
        business,
    };
    let line = assign_number(&mut db, &masked_pool(), job, at).await;
    let line = line.expect("line").id();
    let sid = || format!("CA{}", Uuid::new_v4().simple());
    let parent = sid();
    call_start_confirmed(&mut db, line, &parent, &sid(), at)
        .await
        .expect("start");
    let caller = SecretString::from(caller.to_owned());
    let stored = link_after_dial(&mut db, &vault(), &parent, &caller, at).await;
    assert_eq!(stored, Ok(true), "the blocked call stored a pending link");
    let link = pending_link(&mut db, line, at).await.expect("read");
    link.expect("a pending link")
}

/// Whether the sender directory finds `caller` as a phone of `w`'s business, and how many of
/// the business's phones wait for the owner.
async fn phones(w: &World, caller: &str) -> (bool, usize) {
    let mut db = w.pool.acquire().await.expect("db");
    let found = sender_line(&mut db, &vault(), caller).await.expect("read");
    let waiting = waiting_phones(&mut db, w.team.business).await;
    (
        found.is_some_and(|(business, _)| business == w.team.business),
        waiting.expect("waiting").len(),
    )
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_the_link_phone_link_links_once_with_the_persons_session(pool: PgPool) {
    let w = world(&pool).await;
    let (me, jar) = signed_in(&w).await;
    let now = Timestamp::now();
    let request = pending(&w, w.team.business, BLOCKED[0], now).await;
    let path = live_for(&w, (ActionKind::LinkPhone, request), me).await;
    let out = send(&w, (&Method::POST, &path, ""), Site::Own).await;
    assert_eq!(out.status, 401, "signed out: sign in first (SEC-004)");
    let cross = act(&w, &path, Site::Cross, &jar).await;
    assert_eq!(cross.status, 403, "a cross-site POST is refused (SEC-042)");
    assert!(unused(&w, &path).await, "neither used the link");
    assert_eq!(phones(&w, BLOCKED[0]).await, (false, 0), "nor linked it");
    stepped_up(&w, me, &jar).await;
    let linked = act(&w, &path, Site::Own, &jar).await;
    assert_eq!(linked.status, 200, "{}", linked.text);
    assert!(linked.no_store);
    assert!(
        linked
            .text
            .contains("The owner must approve this phone before it works."),
        "a member's link waits for the owner (CALL-012, BIZ-033): {}",
        linked.text
    );
    assert_eq!(
        phones(&w, BLOCKED[0]).await,
        (false, 1),
        "linked, waiting, not in the sender directory"
    );
    assert!(!unused(&w, &path).await, "the link is used");
    let again = act(&w, &path, Site::Own, &jar).await;
    assert!(already_used(&again), "a used link: {}", again.text);
    assert_eq!(phones(&w, BLOCKED[0]).await, (false, 1), "it acts once");
    let request = pending(&w, w.team.business, BLOCKED[1], now).await;
    let owners = live_for(&w, (ActionKind::LinkPhone, request), w.team.member).await;
    let theirs = act(&w, &owners, Site::Own, &jar).await;
    assert_eq!(
        theirs,
        not_found(&w, &Method::POST).await,
        "another person's link (SEC-025)"
    );
    assert!(unused(&w, &owners).await);
    let owner = session_of(&w, w.mailbox).await;
    stepped_up(&w, w.team.member, &owner).await;
    let linked = act(&w, &owners, Site::Own, &owner).await;
    assert_eq!(linked.status, 200, "{}", linked.text);
    assert!(
        linked.text.contains("This phone is now linked"),
        "{}",
        linked.text
    );
    assert_eq!(
        phones(&w, BLOCKED[1]).await,
        (true, 1),
        "the owner's link works at once"
    );
}

/// SEC-038, BIZ-033: linking a phone needs a code passed in that session in the last 5 minutes, for
/// a member and for the owner. Without one the answer is the page that leads to the step-up page,
/// as for Approve: no phone is linked and the link stays unused. With one the same link works.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sec_038_applies_to_linking_a_phone_too(pool: PgPool) {
    let w = world(&pool).await;
    let (me, jar) = signed_in(&w).await;
    let owner = session_of(&w, w.mailbox).await;
    let people = [
        (me, jar, BLOCKED[0], (false, 1)),
        (w.team.member, owner, BLOCKED[1], (true, 1)),
    ];
    for (member, jar, caller, after) in people {
        let before = phones(&w, caller).await;
        let request = pending(&w, w.team.business, caller, Timestamp::now()).await;
        let path = live_for(&w, (ActionKind::LinkPhone, request), member).await;
        let first = act(&w, &path, Site::Own, &jar).await;
        assert_eq!(first.status, 401, "{}", first.text);
        assert!(first.no_store);
        assert!(first.text.contains("/b/step-up"), "{}", first.text);
        assert!(unused(&w, &path).await, "the link stays unused");
        assert_eq!(phones(&w, caller).await, before, "no phone is linked");
        stepped_up(&w, member, &jar).await;
        let linked = act(&w, &path, Site::Own, &jar).await;
        assert_eq!(linked.status, 200, "{}", linked.text);
        assert_eq!(phones(&w, caller).await, after);
    }
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_a_refused_link_phone_link_says_so_and_uses_nothing(pool: PgPool) {
    let w = world(&pool).await;
    let (me, jar) = signed_in(&w).await;
    stepped_up(&w, me, &jar).await;
    let now = Timestamp::now();
    let day_ago = now - SignedDuration::from_hours(25);
    let expired = pending(&w, w.team.business, BLOCKED[0], day_ago).await;
    let mut db = pool.acquire().await.expect("db");
    let rival = create_business(&mut db, false, now).await;
    drop(db);
    let other = pending(&w, rival.expect("business"), BLOCKED[1], now).await;
    for (request, why) in [
        (expired, "expired"),
        (other, "another business's"),
        (Uuid::new_v4(), "unknown"),
    ] {
        let path = live_for(&w, (ActionKind::LinkPhone, request), me).await;
        let refused = act(&w, &path, Site::Own, &jar).await;
        assert_eq!(refused.status, 409, "{why}: {}", refused.text);
        assert!(refused.no_store);
        assert!(
            refused
                .text
                .contains("We could not link this phone. Nothing changed."),
            "{why}: {}",
            refused.text
        );
        assert!(unused(&w, &path).await, "{why}: the link stays unused");
        for caller in BLOCKED {
            assert_eq!(phones(&w, caller).await, (false, 0), "{why}: no phone");
        }
    }
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_a_returned_note_is_audited_without_its_text(pool: PgPool) {
    let w = world(&pool).await;
    let path = path_of(&live(&w, ActionKind::Quote, w.job).await);
    let mut db = pool.acquire().await.expect("db");
    let before = export_audit(&mut db, 0, 1000).await.expect("audit");
    let last = before.last().map_or(0, |row| row.id);
    let priceless = send(&w, (&Method::POST, &path, "&notes=Hi"), Site::Own).await;
    assert_eq!(priceless.status, 200);
    let none = export_audit(&mut db, last, 1000).await.expect("audit");
    assert!(none.is_empty(), "a bounce with a good note writes no row");
    let bounced = send(&w, (&Method::POST, &path, &phoned()), Site::Own).await;
    assert_eq!(bounced.status, 200);
    let rows = export_audit(&mut db, last, 1000).await.expect("audit");
    assert_eq!(rows.len(), 1, "one row for the returned note (PICK-052)");
    let row = &rows[0];
    assert_eq!(row.action, "quotes.note_returned");
    assert_eq!(
        (row.actor_id, row.subject_id),
        (Some(w.team.business), w.job)
    );
    assert_eq!(
        row.field.as_deref(),
        Some("contact"),
        "the reason's code name only, never the note (PRIV-028)"
    );
    assert!(unused(&w, &path).await, "the bounce leaves the link unused");
}

/// TD-SEC-80: the owner's `kind` link for `object` minted by text, live for two hours: its path.
async fn text_link(
    w: &World,
    (kind, object): (ActionKind, Uuid),
) -> Result<String, ActionLinkError> {
    let mut db = w.pool.acquire().await.expect("db");
    let now = Timestamp::now();
    let target = ActionTarget {
        kind,
        object,
        member: w.team.member,
        business: w.team.business,
    };
    let span = (now, now + SignedDuration::from_hours(2));
    let link = mint_text_confirm_link(&mut db, target, span).await?;
    Ok(path_of(link.expose_secret()))
}

/// Signed out, the Confirm link at `path` asks for the code, then the right code signs a new
/// device in: that device's cookies, and the times just before and just after the code.
async fn coded_in(w: &World, path: &str) -> (CookieJar, Timestamp, Timestamp) {
    let asked = send(w, (&Method::POST, path, ""), Site::Own).await;
    assert_eq!(asked.status, 200, "the code step");
    let pre = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let before = Timestamp::now();
    let (status, _, jar) = landed(w, path, &format!("&code={RIGHT_CODE}"), &pre).await;
    assert_eq!(status, 303, "the right code signs in");
    (jar, before, Timestamp::now())
}

/// Whether `jar` is the owner's business session at `at`, read with `business_principal` as the
/// Confirm page reads it (D-5629).
async fn session_at(w: &World, jar: &CookieJar, at: Timestamp) -> bool {
    let mut db = w.pool.acquire().await.expect("db");
    let who = business_principal(&mut db, jar, at).await.expect("read");
    who.is_some_and(|p| (p.member(), p.business()) == (w.team.member, w.team.business))
}

/// The business page `/b` with `jar` now, through the router: its status.
async fn home(w: &World, jar: &CookieJar) -> u16 {
    send_as(w, (&Method::GET, "/b", ""), Site::Own, jar)
        .await
        .status
}

/// TD-SEC-80, SEC-004, PICK-033, D-4425: a text-minted Confirm link passed with the code starts a
/// session that ends 30 minutes after the code: live at 29:59, refused at 30:00 as no session is.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_80_a_text_started_session_lasts_30_minutes(pool: PgPool) {
    let (w, sends) = coded(&pool, true).await;
    let pick = Uuid::new_v4();
    let path = text_link(&w, (ActionKind::Confirm, pick))
        .await
        .expect("minted");
    let (jar, before, after) = coded_in(&w, &path).await;
    assert_eq!(sends.load(Ordering::SeqCst), 1, "one code sent");
    assert!(!unused(&w, &path).await, "the right code used the link");
    let pre = ensure_pre_session(CookieJar::new()).expect("pre-session");
    assert_eq!(home(&w, &jar).await, 200, "the device is signed in");
    assert_ne!(home(&w, &pre).await, 200, "no session is refused");
    let almost = before + SignedDuration::from_secs(29 * 60 + 59);
    assert!(session_at(&w, &jar, almost).await, "live at 29:59");
    let ended = after + SignedDuration::from_mins(30);
    assert!(!session_at(&w, &jar, ended).await, "refused at 30:00");
    assert!(!session_at(&w, &pre, ended).await, "as no session is");
}

/// TD-SEC-80, SEC-004, D-3675: an emailed Confirm link passed with the code still starts a
/// 30-day session, which answers at 29 days.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_80_an_emailed_confirm_session_still_answers_at_29_days(pool: PgPool) {
    let (w, _) = coded(&pool, true).await;
    let path = path_of(&live(&w, ActionKind::Confirm, Uuid::new_v4()).await);
    let (jar, _, after) = coded_in(&w, &path).await;
    assert_eq!(home(&w, &jar).await, 200, "the device is signed in");
    let later = after + SignedDuration::from_hours(29 * 24);
    assert!(session_at(&w, &jar, later).await, "live at 29 days");
}

/// TD-SEC-80, D-4425: only a text-minted link's grant is `text_started`.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_80_only_a_text_minted_grant_is_text_started(pool: PgPool) {
    let w = world(&pool).await;
    let pick = Uuid::new_v4();
    let texted = text_link(&w, (ActionKind::Confirm, pick))
        .await
        .expect("minted");
    let emailed = path_of(&live(&w, ActionKind::Confirm, pick).await);
    let mut db = pool.acquire().await.expect("db");
    for (path, text) in [(texted, true), (emailed, false)] {
        let token = path.rsplit('/').next().expect("token");
        let used = use_action_link(
            &mut db,
            (ActionKind::Confirm, pick),
            token,
            None,
            Timestamp::now(),
        );
        let grant = used.await.expect("a grant");
        assert_eq!(grant.text_started(), text, "{path}");
    }
}

/// TD-SEC-80: the text-minted Confirm `token` for `pick` (at `path`) under every other kind,
/// under another pick, and with text appended.
fn elsewhere(path: &str, pick: Uuid, token: &str) -> Vec<String> {
    let mut cases: Vec<String> = ActionKind::ALL
        .into_iter()
        .filter(|kind| *kind != ActionKind::Confirm)
        .map(|kind| format!("/b/a/{}/{pick}/{token}", kind.slug()))
        .collect();
    cases.push(format!("/b/a/confirm/{}/{token}", Uuid::new_v4()));
    for tail in ["%3Atext", ":text", "0", "%20"] {
        cases.push(format!("{path}{tail}"));
    }
    cases
}

/// TD-SEC-80, SEC-025, D-4425: a text-minted token under another kind or object, or with
/// anything appended, is the one not-found answer, uses nothing and starts no session.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_80_a_text_token_elsewhere_or_appended_is_not_found(pool: PgPool) {
    let (w, sends) = coded(&pool, true).await;
    let pick = Uuid::new_v4();
    let path = text_link(&w, (ActionKind::Confirm, pick))
        .await
        .expect("minted");
    let token = path.rsplit('/').next().expect("token").to_owned();
    let cases = elsewhere(&path, pick, &token);
    let right = format!("&code={RIGHT_CODE}");
    for method in [Method::GET, Method::POST] {
        let answer = not_found(&w, &method).await;
        for case in &cases {
            let reply = send(&w, (&method, case, &right), Site::Own).await;
            let today = case.replace(&token, UNISSUED);
            let unissued = send(&w, (&method, &today, &right), Site::Own).await;
            assert_eq!(
                reply, unissued,
                "{method} {case}: as an unissued token today"
            );
            if case.starts_with(&path) {
                assert_eq!(reply, answer, "{method} {case}: not found");
            }
        }
    }
    let mut db = pool.acquire().await.expect("db");
    for kind in ActionKind::ALL
        .into_iter()
        .filter(|k| *k != ActionKind::Confirm)
    {
        let open = open_action_link(&mut db, (kind, pick), &token, Timestamp::now()).await;
        assert_eq!(
            open,
            Err(ActionLinkError::Ended),
            "checked as {}",
            kind.slug()
        );
    }
    let pre = ensure_pre_session(CookieJar::new()).expect("pre-session");
    for case in cases.iter().filter(|case| case.starts_with(&path)) {
        let (status, _, jar) = landed(&w, case, &right, &pre).await;
        assert_eq!(status, 404, "{case}");
        assert!(
            !session_at(&w, &jar, Timestamp::now()).await,
            "{case}: no session"
        );
    }
    assert!(unused(&w, &path).await, "nothing used the link");
    assert_eq!(sends.load(Ordering::SeqCst), 0, "no code sent");
}

/// TD-SEC-80, D-4425: a token that is not 64 lower-case hex characters is refused before any
/// read (in a broken transaction, where a read would fail as a store error).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_80_a_misshapen_token_is_refused_before_any_read(pool: PgPool) {
    let mut tx = pool.begin().await.expect("tx");
    let broken = sqlx::query!("SELECT 1 / $1::int AS x", 0)
        .fetch_one(&mut *tx)
        .await;
    assert!(broken.is_err(), "the transaction is now aborted");
    let at = (ActionKind::Confirm, Uuid::new_v4());
    let now = Timestamp::now();
    let upper = UNISSUED.to_uppercase();
    let long = format!("{UNISSUED}0");
    for token in [
        upper.as_str(),
        &long,
        &UNISSUED[1..],
        "",
        &format!("{UNISSUED}:text")[..],
    ] {
        let open = open_action_link(&mut tx, at, token, now).await;
        assert_eq!(open, Err(ActionLinkError::Ended), "open {token}");
        let used = use_action_link(&mut tx, at, token, None, now).await;
        assert_eq!(used, Err(ActionLinkError::Ended), "use {token}");
    }
    let read = open_action_link(&mut tx, at, UNISSUED, now).await;
    assert!(
        matches!(read, Err(ActionLinkError::Store(_))),
        "a good shape is read"
    );
}

/// TD-SEC-80, D-4425: minting any kind but Confirm by text is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_80_only_confirm_is_minted_by_text(pool: PgPool) {
    let w = world(&pool).await;
    for kind in ActionKind::ALL {
        let minted = text_link(&w, (kind, w.job)).await;
        assert_eq!(
            minted.is_ok(),
            kind == ActionKind::Confirm,
            "{}",
            kind.slug()
        );
        if kind != ActionKind::Confirm {
            assert_eq!(minted, Err(ActionLinkError::NotAllowed));
        }
    }
}

/// SEC-038: `member` (signed in as `jar`) passes a step-up code in that session now.
async fn stepped_up(w: &World, member: Uuid, jar: &CookieJar) -> BusinessPrincipal {
    let (mut db, now) = (w.pool.acquire().await.expect("db"), Timestamp::now());
    let by = Acting {
        business: w.team.business,
        member,
    };
    let who = business_principal(&mut db, jar, now).await;
    let who = who.expect("read").expect("signed in");
    let code = record_session_step_up(&mut db, by, who.session(), now);
    code.await.expect("step-up");
    who
}

/// TD-SEC-80: `member` (signed in as `jar`) marks their inbox shared after a fresh step-up.
async fn share_inbox(w: &World, member: Uuid, jar: &CookieJar) {
    let who = stepped_up(w, member, jar).await;
    let (mut db, now) = (w.pool.acquire().await.expect("db"), Timestamp::now());
    let phone = CodeTo::Phone(SecretString::from("+19285550142"));
    let shared = set_inbox_shared(&mut db, &who, (true, &phone), now).await;
    shared.expect("shared");
}

/// TD-SEC-80: the text-minted Confirm link of `member` for a new pick: its path.
async fn text_link_for(w: &World, member: Uuid) -> String {
    let mut db = w.pool.acquire().await.expect("db");
    let now = Timestamp::now();
    let target = ActionTarget {
        kind: ActionKind::Confirm,
        object: Uuid::new_v4(),
        member,
        business: w.team.business,
    };
    let span = (now, now + SignedDuration::from_hours(2));
    let link = mint_text_confirm_link(&mut db, target, span).await;
    path_of(link.expect("minted").expose_secret())
}

/// Whether `jar` is `member`'s business session at `at`, read as the Confirm page reads it.
async fn held_at(w: &World, jar: &CookieJar, member: Uuid, at: Timestamp) -> bool {
    let mut db = w.pool.acquire().await.expect("db");
    let who = business_principal(&mut db, jar, at).await.expect("read");
    who.is_some_and(|p| p.member() == member)
}

/// TD-SEC-80, SEC-004, SEC-027, D-4425, D-5630: a person signed in with a 30-day session and
/// "This inbox is shared" on passes a text-minted, then an emailed, Confirm link with the right
/// code: each link is used, no new session cookie is set, and the session they held is kept as
/// it was, still live at 29 days, never shortened to 30 minutes or started again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_80_a_shared_inbox_code_keeps_the_live_session(pool: PgPool) {
    let (w, sends) = coded(&pool, true).await;
    let (member, jar) = signed_in(&w).await;
    share_inbox(&w, member, &jar).await;
    let emailed = live_for(&w, (ActionKind::Confirm, Uuid::new_v4()), member).await;
    for path in [text_link_for(&w, member).await, emailed] {
        let asked = act(&w, &path, Site::Own, &jar).await;
        assert_eq!(asked.status, 200, "a shared inbox asks for the code");
        let (status, _, set) = landed(&w, &path, &format!("&code={RIGHT_CODE}"), &jar).await;
        assert_eq!(status, 303, "the right code goes on to the Confirm page");
        assert!(!unused(&w, &path).await, "the right code used the link");
        assert!(set.get(SESSION_COOKIE).is_none(), "no new session cookie");
    }
    assert_eq!(sends.load(Ordering::SeqCst), 2, "one code per link");
    let later = Timestamp::now() + SignedDuration::from_hours(29 * 24);
    assert!(
        held_at(&w, &jar, member, later).await,
        "the session is kept"
    );
}

/// L-2922: even a live Quote link cannot authorize a departed account.
/// Isolate the account transition without the portal's later link cleanup.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn departure_vetoes_a_still_unused_quote_link(pool: PgPool) {
    let w = world(&pool).await;
    let path = path_of(&live(&w, ActionKind::Quote, w.job).await);
    let mut tx = pool.begin().await.expect("departure");
    laftly_businesses::api::leave(&mut tx, w.team.business, Timestamp::now())
        .await
        .expect("left");
    tx.commit().await.expect("commit removal");
    assert!(unused(&w, &path).await);
    let reply = send(&w, (&Method::POST, &path, &firm()), Site::Own).await;
    assert_eq!(reply.status, 404);
    assert!(unused(&w, &path).await);
    let mut db = pool.acquire().await.expect("db");
    assert!(
        quoted_prices(&mut db, w.job)
            .await
            .expect("prices")
            .is_empty()
    );
    assert!(
        stored_facts(&mut db, w.job, w.team.business)
            .await
            .expect("facts")
            .is_none()
    );
}
