//! The route checks. Fake data only.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use jiff::Timestamp;
use laftly_businesses::api::register_source_code;
use laftly_core::api::Environment;
use laftly_intake::api::rules::Settings as IntakeSettings;
use laftly_intake::api::{ChatAnswer, ChatError, ChatIn, ChatSettings, Checked};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::postgres::PgConnection;
use tower::ServiceExt;

use askama::Template;

use super::{
    Ask, BAD_NUMBER, ChatKeys, ChatRead, EMPTY, FAILED, NO_CODES, Notice, OPEN, OPTED_OUT, Posted,
    RequestPage, Scrub, TOO_LONG, TOO_MANY, TRY_LATER, Turn, WORDS_MAX_CHARS, WRONG_CODE,
    after_check, chat_routes, keeps_number, refill,
};

/// AI-026's sentence, word for word (`docs/spec/ai.md:30`).
const AI_LINE: &str = "An AI service helps word our questions.";

/// A code step that must never be called.
struct NoCalls;

impl ChatKeys for NoCalls {
    fn secret(&self) -> &SecretString {
        unreachable!("no keys are given")
    }
    async fn send(
        &self,
        _: &PgPool,
        _: &SecretString,
        _: (&SecretString, Option<std::net::IpAddr>),
        _: Timestamp,
    ) -> Result<bool, ChatError> {
        unreachable!("no code is sent without the part")
    }
    async fn check(
        &self,
        _: &mut PgConnection,
        _: &SecretString,
        _: (&SecretString, &str),
        _: (ChatSettings, Timestamp),
    ) -> Result<Checked, ChatError> {
        unreachable!("no code is checked without the part")
    }
    async fn read(
        &self,
        _: &mut PgConnection,
        _: &SecretString,
        _: &SecretString,
    ) -> Result<ChatRead, ChatError> {
        unreachable!("nothing is read through keys that are not given")
    }
    async fn turn(
        &self,
        _: &mut PgConnection,
        _: &SecretString,
        _: (&ChatIn<'_>, &SecretString),
        _: IntakeSettings,
    ) -> Result<ChatAnswer, ChatError> {
        unreachable!("no turn runs through keys that are not given")
    }
}

/// A stand-in scrubber that drops digits, so the test's number never reaches `chat_message`.
fn no_digits(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_ascii_digit()).collect()
}

async fn call(pool: &PgPool, env: Environment, request: Request<Body>) -> (StatusCode, String) {
    let parts = (no_digits as Scrub, None::<NoCalls>);
    let app = chat_routes(pool.clone(), (env, IntakeSettings::default()), parts);
    let response = app.oneshot(request).await.expect("answer");
    let status = response.status();
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (status, String::from_utf8_lossy(&body).into_owned())
}

fn get(env: Environment, g: &str) -> (Environment, Request<Body>) {
    let request = Request::get(format!("/request?g={g}")).body(Body::empty());
    (env, request.expect("request"))
}

/// A form `POST` as `server`'s guard passes it on: with its cookie-derived token.
fn post(body: &str) -> Request<Body> {
    let mut request = Request::post("/request")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body.to_owned()))
        .expect("request");
    request
        .extensions_mut()
        .insert(super::ChatCsrf("fake-browser-token".to_owned()));
    request
}

/// AI-026 (TD-CON-10's off case), WEB-014, WEB-006: the AI line shows with the AI mode `Ai`
/// (dev, no records) and not with it `KeywordOnly` (live, no records); the English consent
/// sits above the Spanish draft, both above the chat box, with no agree button; a registered
/// `g` code in any case is carried as stored (INT-047).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn ai_line_follows_the_switch_and_consent_comes_first(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let code = register_source_code(&mut db, Timestamp::now())
        .await
        .expect("registered code");
    drop(db);
    let (env, request) = get(Environment::Dev, &code.to_ascii_uppercase());
    let (status, on) = call(&pool, env, request).await;
    assert_eq!(status, StatusCode::OK);
    let (env, request) = get(Environment::Live, &code);
    let (status, off) = call(&pool, env, request).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "a live request still renders the page"
    );
    off.find("<form")
        .expect("the live page renders the chat form");
    assert!(on.contains(AI_LINE) && !off.contains(AI_LINE));
    let es = on.find("<div lang=\"es\"").expect("Spanish draft");
    let en = on.find("data-fixed=\"WEB-014\"").expect("English consent");
    let chat = on.find("<form").expect("chat box");
    assert!(en < es && es < on.find(AI_LINE).expect("AI line") && es < chat);
    assert!(on.contains(&format!("name=\"g\" value=\"{code}\"")));
    assert_eq!(on.matches("<button").count(), 1, "no agree button");
}

/// CON-025: without the part the number step sends and stores nothing (the code step,
/// which alone puts the number in the vault and sends, is never called: [`NoCalls`] would panic)
/// and says codes can't be sent, answering 200; a form with no session key is a 400.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn number_step_without_the_part_sends_and_stores_nothing(pool: PgPool) {
    let chat = "0123456789abcdef0123456789abcdef";
    let id = "6f1c2a1e-1b7a-4c51-9a8e-2a3d4c5b6a71";
    let first = format!("chat={chat}&message={id}&step=message&words=My+sink+leaks");
    let (status, page) = call(&pool, Environment::Dev, post(&first)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("name=\"number\""), "asks for the number");
    assert!(
        page.contains("name=\"said\" value=\"you My sink leaks\""),
        "chat carried"
    );
    let number = format!("chat={chat}&message={id}&step=number&number=928-555-0100");
    let (status, page) = call(&pool, Environment::Dev, post(&number)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(NO_CODES.0.contains("codes right now") && page.contains("codes right now"));
    assert!(!page.contains("928-555-0100"));
    let (status, _) = call(&pool, Environment::Dev, post("step=message")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// A11Y-030: an over-limit chat message or home carry is refused with
/// the focused error and her first 1,000 characters back; a too-long one-line field is a 400.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn over_limit_words_are_refused_with_the_error(pool: PgPool) {
    let chat = "0123456789abcdef0123456789abcdef";
    let id = "6f1c2a1e-1b7a-4c51-9a8e-2a3d4c5b6a71";
    let long = format!("{}Z", "a".repeat(WORDS_MAX_CHARS));
    let turn = format!("chat={chat}&message={id}&step=message&words={long}");
    for body in [turn, format!("words={long}")] {
        let (status, page) = call(&pool, Environment::Dev, post(&body)).await;
        assert_eq!(status, StatusCode::OK);
        assert!(page.contains("over 1,000 characters, so we didn") && TOO_LONG.1);
        assert!(page.contains("aria-invalid=\"true\""));
        assert!(page.contains(&format!(">\n{}</textarea>", "a".repeat(WORDS_MAX_CHARS))));
        assert!(!page.contains("aZ"), "never echoes past the limit");
    }
    let g = "g=".to_owned() + &"a".repeat(super::FIELD_MAX_BYTES + 1);
    for body in [
        format!("words=sink&{g}"),
        format!("chat={chat}&message={id}&{g}"),
    ] {
        let (status, _) = call(&pool, Environment::Dev, post(&body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}

/// SEC-014, CON-025: a refused new request asks again for the job with the try-later line,
/// and each other check answer asks the right next question.
#[test]
fn check_answers_pick_the_next_question() {
    let refused = after_check(&Checked::Refused);
    assert!(refused.0 == Ask::Message && refused.1 == Some(TRY_LATER));
    assert!(TRY_LATER.0.contains("try again later"));
    let open = after_check(&Checked::Verified(sqlx::types::Uuid::nil(), Vec::new()));
    assert!(open.0 == Ask::Message && open.1 == Some(OPEN));
    assert!(after_check(&Checked::Wrong) == (Ask::Code, Some(WRONG_CODE)));
    assert!(after_check(&Checked::TooManyTries) == (Ask::Number, Some(TOO_MANY)));
}

/// Fake words and a fake number for the refill checks.
const WORDS: &str = "The tap drips all night";
const TYPED: &str = "+19285550101";

/// The page asking `ask` with `notice`, her words and number given, rendered with no pool.
fn shown(ask: Ask, notice: Option<Notice>) -> String {
    chat_page(ask, notice).render().expect("page")
}

fn chat_page(ask: Ask, notice: Option<Notice>) -> RequestPage {
    let (notice, error) = notice.unwrap_or(("", false));
    let turn = Turn {
        csrf: String::new(),
        chat: "0123456789abcdef0123456789abcdef".to_owned(),
        g: String::new(),
        said: super::said_line("you My sink leaks").into_iter().collect(),
        number: TYPED.to_owned(),
        photo: None,
    };
    RequestPage {
        banner_shown: false,
        ai_on: false,
        live_number: String::new(),
        existing: ("en", String::new()),
        verified: false,
        consent_es: "es".to_owned(),
        consent_en: "en".to_owned(),
        turn,
        ask,
        notice,
        error,
        message: String::new(),
        words: WORDS.to_owned(),
    }
}

/// The warning stays above the message box even when a failed send restores the words.
#[test]
fn message_box_has_both_emergency_reminders() {
    for notice in [None, Some(EMPTY), Some(FAILED), Some(TRY_LATER)] {
        for verified in [false, true] {
            let mut page = chat_page(Ask::Message, notice);
            page.verified = verified;
            let html = page.render().expect("page");
            let (before, _) = html.split_once("<textarea").expect("message box");
            assert!(before.contains("If anyone is hurt or in danger, call 911 now."));
            assert!(before.contains("Si alguien está herido o en peligro, llame al 911 ahora."));
        }
    }
}

#[test]
fn answer_points_to_the_last_question() {
    let mut page = chat_page(Ask::Message, None);
    let first = page.render().expect("first");
    assert!(first.contains("What job do you need done?"));
    assert!(first.contains("Leave out your name, phone and address."));
    assert!(tag(&first, "chat-words").contains("aria-describedby=\"chat-words-hint\""));
    page.turn
        .reply(laftly_intake::api::rules::SAFETY_TEMPLATE, "Call 911.");
    assert!(!page.turn.answering());
    page.turn.add(true, "Where is the leak?");
    let html = page.render().expect("question");
    assert!(html.contains(">Your answer</label>"));
    assert!(tag(&html, "chat-words").contains("aria-describedby=\"chat-question\""));
    page.turn
        .add(true, "What is your first name and street address?");
    let html = page.render().expect("address");
    assert!(!html.contains("Leave out your name"));
    assert!(!html.contains("chat-words-hint"));
    assert!(tag(&html, "chat-words").contains("aria-describedby=\"chat-question\""));
    assert_eq!(html.matches("id=\"chat-question\"").count(), 1);
}

/// The opening tag of the element with `id` in `html`.
fn tag<'a>(html: &'a str, id: &str) -> &'a str {
    let at = html.find(&format!("id=\"{id}\"")).expect("element");
    let start = html[..at].rfind('<').expect("tag start");
    &html[start..at + html[at..].find('>').expect("tag end")]
}

/// TD-A11Y-04 (A11Y-030, A11Y-035): each notice that refuses her answer or sends her back a
/// step is the focused error summary first in `main`, linking to the field, which carries
/// `aria-invalid`; the title begins "Error: "; her words or number are back, never a code.
#[test]
fn td_a11y_04_refusing_notices_are_a_focused_summary_first_in_main() {
    let (message, number, code) = (Ask::Message, Ask::Number, Ask::Code);
    let cases = [
        (EMPTY, message, "chat-words"),
        (FAILED, message, "chat-words"),
        (TRY_LATER, message, "chat-words"),
        (BAD_NUMBER, number, "chat-number"),
        (OPTED_OUT, number, "chat-number"),
        (NO_CODES, number, "chat-number"),
        (TOO_MANY, number, "chat-number"),
        (WRONG_CODE, code, "chat-code"),
    ];
    for (notice, ask, field) in cases {
        let html = shown(ask, Some(notice));
        assert!(html.contains("<title>Error: "), "{}", notice.0);
        let (_, main) = html
            .split_once("<main id=\"main\" tabindex=\"-1\">")
            .expect("main");
        let summary = "<div id=\"chat-notice\" role=\"alert\" tabindex=\"-1\" autofocus>";
        assert!(main.trim_start().starts_with(summary), "{}", notice.0);
        assert!(main.contains(&format!("<p><a href=\"#{field}\">")));
        assert_eq!(html.matches("id=\"chat-notice\"").count(), 1);
        let input = tag(&html, field);
        assert!(input.contains("aria-invalid=\"true\""), "{field}");
        assert!(input.contains(&format!("aria-describedby=\"{field}-hint chat-notice\"")));
        let kept = match ask {
            Ask::Message => html.contains(&format!(">\n{WORDS}</textarea>")),
            Ask::Number => input.contains(&format!("value=\"{TYPED}\"")),
            Ask::Code => !input.contains("value="),
            Ask::Live => false,
        };
        assert!(kept, "{}", notice.0);
    }
}

/// TD-A11Y-04 (A11Y-030): the received notice stays in the status region after the
/// chat so far, with no "Error: ", no focus and no field marked invalid.
#[test]
fn td_a11y_04_progress_notices_stay_in_the_status_region() {
    let html = shown(Ask::Message, Some(OPEN));
    assert!(!html.contains("Error: ") && !html.contains("autofocus"));
    let region = html
        .find("id=\"chat-notice\" role=\"status\"")
        .expect("status");
    let line = html.find(&OPEN.0.replace('\'', "&#39;")).expect("line");
    let h1 = html.find("<h1").expect("h1");
    assert!(h1 < html.find("<ol>").expect("chat") && html.find("<ol>") < Some(region));
    assert!(region < line && !html.contains("aria-invalid"));
}

/// A11Y-030: the number is kept on the code step and after a refused number only;
/// her words come back only after a refused or failed message step.
#[test]
fn refilled_values_follow_the_step() {
    assert!(keeps_number(Ask::Code, None) && keeps_number(Ask::Number, Some(BAD_NUMBER)));
    assert!(!keeps_number(Ask::Number, None) && !keeps_number(Ask::Message, Some(FAILED)));
    let form = |step: &str| Posted {
        step: step.to_owned(),
        words: "A".repeat(super::WORDS_MAX_CHARS + 5),
        ..Posted::default()
    };
    let back = refill(&form("message"), Ask::Message, Some(EMPTY));
    assert_eq!(back.chars().count(), super::WORDS_MAX_CHARS);
    assert!(!refill(&form(""), Ask::Message, Some(FAILED)).is_empty());
    assert!(refill(&form("message"), Ask::Message, Some(OPEN)).is_empty());
    assert!(refill(&form("message"), Ask::Number, None).is_empty());
    assert!(refill(&form("code"), Ask::Message, Some(TRY_LATER)).is_empty());
}
