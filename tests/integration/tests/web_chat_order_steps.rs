//! T858, TD-INT-30 (INT-043, D-446), D-5989, D-6091, D-6101, D-5997, D-5848. Fake data only.
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_intake::api::TextIn;
use laftly_intake::api::rules::{Inbound, SAFETY_TEMPLATE, Settings, UNDER_18_TEMPLATE};
use laftly_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, IntakeError, PageReply, WebTurn,
    chat_message, check_code_replay, send_code, start_chat, web_dispatch,
};
use laftly_messaging::api::Language;
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::{PgConnection, types::Uuid};
type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;
const RIGHT: &str = "246810";
/// The fake code step: [`RIGHT`] is the right code; nothing leaves the test.
struct FakeVerify;

impl CodeStep for FakeVerify {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, laftly_intake::api::ChatError> {
        Ok(true)
    }

    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

/// Fake ID secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Fake vault.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x31), &key(0x32), &url).expect("vault")
}

/// Fixed test clock.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T18:00:00Z".parse().expect("instant");
    start + jiff::SignedDuration::from_mins(minute)
}

/// Fake session key.
fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

/// Session `k`'s fake number, 928 555 01xx.
fn phone(k: u8) -> String {
    format!("928-555-01{k:02}")
}

/// A pending code and its original page message ID.
async fn pending(db: &mut PgConnection, k: u8, words: &str, minute: i64) -> Uuid {
    let session = start_chat(db, &key(k), None, at(minute))
        .await
        .expect("start");
    let first = ChatIn {
        message_id: first_id(k),
        words,
        received_at: at(minute + 1),
    };
    chat_message(db, &secret(), &key(k), &first, Settings::default())
        .await
        .expect("message");
    send_code(
        db,
        (&vault(), &FakeVerify),
        &key(k),
        &SecretString::from(phone(k)),
        at(minute + 2),
    )
    .await
    .expect("code");
    session
}
/// Original pre-code message ID.
fn first_id(k: u8) -> Uuid {
    Uuid::from_u128(0x864000 + u128::from(k))
}
/// Replay her normalized page words on the code check; T864 public API is not yet on main.
async fn verify(
    db: &mut PgConnection,
    k: u8,
    said: Option<&str>,
    minute: i64,
) -> Result<(Checked, Vec<PageReply>), ChatError> {
    let raw = said.map(|s| SecretString::from(s.to_owned()));
    let settings = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    check_code_replay(
        db,
        (&secret(), &vault(), &FakeVerify),
        &key(k),
        (&SecretString::from(phone(k)), RIGHT, raw.as_ref()),
        (settings, at(minute + 3)),
    )
    .await
}
/// A verified request, its exact web session and contact.
#[derive(Clone, Copy)]
struct Open {
    request: Uuid,
    session: Uuid,
    contact: Uuid,
}
/// Open using the public code replay API.
async fn open(db: &mut PgConnection, k: u8, words: &str, minute: i64) -> (Open, Vec<PageReply>) {
    let session = pending(db, k, words, minute).await;
    let (checked, shown) = verify(db, k, Some(words), minute).await.expect("verify");
    let Checked::Verified(request, _) = checked else {
        panic!("expected verified")
    };
    let contact =
        sqlx::query_scalar("SELECT contact_id FROM intake.web_chat_session WHERE id = $1")
            .bind(session)
            .fetch_one(db)
            .await
            .expect("contact");
    (
        Open {
            request,
            session,
            contact,
        },
        shown,
    )
}
/// The actual page dispatch entry with a deterministic message ID.
async fn dispatch(
    db: &mut PgConnection,
    x: Open,
    words: &str,
    minute: i64,
) -> Result<WebTurn, IntakeError> {
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x858000 + minute as u128),
        contact: x.contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    };
    web_dispatch(db, (x.session, x.request), &msg, Settings::default()).await
}
/// Ordered page templates, not queued text.
fn templates(replies: &[PageReply]) -> Vec<&'static str> {
    replies.iter().map(|r| r.template).collect()
}
/// Dispatch and require an answer on the same request.
async fn send(db: &mut PgConnection, x: Open, words: &str, minute: i64) -> Vec<&'static str> {
    let turn = dispatch(db, x, words, minute).await.expect("page turn");
    assert_eq!(turn.conversation, x.request);
    for reply in turn
        .replies
        .iter()
        .filter(|reply| reply.template == PHOTO_ASK_TEMPLATE)
    {
        assert!(
            !reply.body.contains("Text the photos here")
                && !reply.body.contains("add them on your page:")
                && !reply.body.contains("https://")
                && reply.body.contains(
                    "Please leave people, house numbers and license plates out of photos."
                )
        );
    }
    templates(&turn.replies)
}
/// Count an exact bound ID using only static SQL (SQLx 0.9).
async fn count(db: &mut PgConnection, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(db)
        .await
        .expect("count")
}
/// Homeowner queue baseline, not the consent text itself.
async fn outbox(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE recipient_kind = 'homeowner'")
        .fetch_one(db)
        .await
        .expect("outbox")
}
/// Exact request answer count.
async fn markers(db: &mut PgConnection, id: Uuid, question: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = $2",
    )
    .bind(id)
    .bind(question)
    .fetch_one(db)
    .await
    .expect("marker")
}
const ANSWERS: &str = "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1";
const SESSION: &str = "SELECT count(*) FROM intake.web_chat_session WHERE id = $1";
use jiff::civil::date;
use laftly_businesses::api::{
    Acting, Checks, EMERGENCY_YES_LIFE, Event, JobTypeChoice, add_owner, apply, create,
    record_alert_answer, request_welcome, save_business_name, send_emergency_test, set_after_hours,
    set_emergency_emails, set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_intake::api::rules::NAME_ADDRESS_TEMPLATE;
use laftly_intake::api::{
    CHOICE_TEMPLATE, CONCEPT_OFFER_TEMPLATE, COUNT_MANY_TEMPLATE, ChatStep,
    EMERGENCY_RELEASED_KIND, HOW_SOON_TEMPLATE, LOOK_ASK_TEMPLATE, LOOK_DESCRIBE_TEMPLATE,
    NIGHT_MANY_TEMPLATE, PHOTO_ASK_TEMPLATE, Path, Step, TRADE_QUESTION_TEMPLATE,
    ZIP_QUESTION_TEMPLATE, web_chat_order,
};
use laftly_integration::set_app_role;
use laftly_licensing::api::{ROC_HEADER, import_city_list, import_roc_list};
use laftly_ops::api::Actor;
use std::collections::BTreeSet;
const TOWN: &str = "lake_havasu_city";
/// A Lake Havasu City ZIP (INT-048).
const HOME_ZIP: &str = "86403";
/// A first text naming one trade (`handyman`) and one job type of it, door repair (D-4441).
const DOOR: &str = "my front door is sticking badly";
/// The fake city list the two handyman businesses are matched on.
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7301,Sample Fixit One LLC,,,2019-03-04\nCL-7302,Sample Fixit Two LLC,,,2019-03-04\n";
const NAMES: [&str; 2] = ["One", "Two"];
/// The minute of 21:00 Arizona on the tests' clock, which starts at 11:00.
const NIGHT: i64 = 600;

/// With `plumbing`, a fake active ROC license for `b`; otherwise a handyman sign-up.
async fn qualify(db: &mut PgConnection, b: Uuid, plumbing: bool) {
    if plumbing {
        sqlx::query("INSERT INTO licensing.license_check (business_id, source, license_number, list_date, status, checked_at) VALUES ($1, 'roc', 'ROC900137', '2026-11-01', 'active', now())")
            .bind(b).execute(&mut *db).await.expect("license");
    } else {
        sqlx::query(
            "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
         VALUES ($1, $2, now(), ARRAY['handyman'])",
        )
        .bind(b)
        .bind(Uuid::new_v4())
        .execute(&mut *db)
        .await
        .expect("signed up as a handyman");
    }
}
/// The owner of `b` covers after-hours emergencies with a current alert test (BIZ-007, D-2010).
async fn after_hours(db: &mut PgConnection, b: Uuid, owner: Acting) {
    let on = set_emergency_emails(db, owner, true, at(-59)).await;
    on.expect("on");
    send_emergency_test(db, owner, at(-59)).await.expect("test");
    let yes = record_alert_answer(db, owner, true, at(-59)).await;
    yes.expect("yes");
    let life = (at(-58), EMERGENCY_YES_LIFE);
    set_after_hours(db, b, true, life).await.expect("tick");
}
/// The `n`th (0 or 1) active, welcomed business serving the town, ticking door repair (or, with
/// `plumbing`, leak repair); with `night`, its owner covers after-hours emergencies.
async fn business(db: &mut PgConnection, n: usize, night: bool, plumbing: bool) {
    let b = create(db, false, at(-60)).await.expect("business");
    qualify(db, b, plumbing).await;
    let member = add_owner(db, b, Uuid::new_v4(), at(-60))
        .await
        .expect("owner");
    let owner = Acting {
        business: b,
        member,
    };
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let checked = apply(db, b, Event::Checked(ok), Actor::System, at(-60)).await;
    checked.expect("active");
    request_welcome(db, b, at(-60)).await.expect("welcome");
    welcome_sent(db, b, at(-60)).await.expect("sent");
    let name = format!("Sample Fixit {} LLC", NAMES[n]);
    let named = save_business_name(db, b, (&name, None), None).await;
    named.expect("name");
    let actor = Actor::Business(b);
    set_towns(db, b, &[TOWN], actor).await.expect("towns");
    let choice = if plumbing {
        JobTypeChoice::new("plumbing_repair", "leak repair")
    } else {
        JobTypeChoice::new("handyman", "door repair")
    };
    let allowed: BTreeSet<_> = [choice.clone()].into();
    let ticked = set_job_types(db, b, &[choice], &allowed, actor).await;
    ticked.expect("job types");
    if night {
        after_hours(db, b, owner).await;
    }
}

/// The catalog, the fake city list and both handyman businesses (after-hours ones with `night`),
/// then the app role.
async fn setup(db: &mut PgConnection, night: bool, plumbing: bool) {
    load_embedded(db).await.expect("catalog");
    let listed = import_city_list(db, date(2026, 11, 1), CITY).await;
    listed.expect("city list");
    if plumbing {
        let roc = format!("{ROC_HEADER}\nROC900137,R-37,Active,2012-05-01\n");
        import_roc_list(db, date(2026, 11, 1), &roc)
            .await
            .expect("roc list");
    }
    business(db, 0, night, plumbing).await;
    business(db, 1, night, plumbing).await;
    set_app_role(db).await.expect("SET ROLE laftly_app");
}

/// Request `id`'s stored answers to the questions named like `like`, as "question=choice", oldest
/// first.
async fn answers(db: &mut PgConnection, id: Uuid, like: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT question_id || '=' || choice FROM intake.intake_answer \
         WHERE conversation_id = $1 AND question_id LIKE $2 ORDER BY answered_at, id",
    )
    .bind(id)
    .bind(like)
    .fetch_all(db)
    .await
    .expect("answers")
}

/// How many `intake.emergency_released` events are queued.
async fn released(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(EMERGENCY_RELEASED_KIND)
        .fetch_one(db)
        .await
        .expect("tasks")
}

const REGULAR: &[&str] = &["INT-016", "INT-030", "INT-039", "INT-044", "INT-027"];
const URGENT: &[&str] = &[
    "INT-016", "INT-030", "INT-006", "INT-039", "INT-044", "INT-027",
];
const EMERGENCY: &[&str] = &[
    "INT-016", "INT-030", "INT-006", "TXT-032", "INT-039", "INT-044", "INT-027",
];
const NIGHT_SAFE: &[&str] = &[
    "INT-016", "INT-030", "INT-004", "INT-030", "INT-033", "INT-006", "INT-039", "INT-044",
    "INT-027",
];
const DESIGN: &[&str] = &[
    "INT-016", "INT-030", "INT-039", "INT-044", "INT-045", "INT-027",
];
/// Template-to-requirement projection; unknown replies cannot be silently dropped.
fn cite(template: &str) -> &'static str {
    match template {
        COUNT_MANY_TEMPLATE => "INT-016",
        HOW_SOON_TEMPLATE => "INT-030",
        NIGHT_MANY_TEMPLATE => "INT-033",
        CHOICE_TEMPLATE => "INT-006",
        TRADE_QUESTION_TEMPLATE => "INT-039",
        PHOTO_ASK_TEMPLATE => "INT-044",
        LOOK_ASK_TEMPLATE | LOOK_DESCRIBE_TEMPLATE => "INT-045",
        NAME_ADDRESS_TEMPLATE => "INT-027",
        SAFETY_TEMPLATE => "INT-004",
        _ => panic!("unexpected template {template}"),
    }
}
/// Record actual replies and the emergency release task before its same-turn questions.
async fn record(
    db: &mut PgConnection,
    x: Open,
    words: &str,
    minute: i64,
    seen: &mut Vec<&'static str>,
) -> Vec<&'static str> {
    let before = released(db).await;
    let got = send(db, x, words, minute).await;
    let after = released(db).await;
    if after > before {
        assert_eq!(after, before + 1);
        seen.push("TXT-032");
    }
    for template in &got {
        seen.push(cite(template));
    }
    got
}
/// The page's actual coverage turn starts the sequence.
async fn ready(db: &mut PgConnection, night: bool) -> (Open, i64, i64, Vec<&'static str>) {
    ready_for(db, night, false).await
}
/// D-6434: emergency uses a trade with an emergency bank question.
async fn ready_for(
    db: &mut PgConnection,
    night: bool,
    plumbing: bool,
) -> (Open, i64, i64, Vec<&'static str>) {
    setup(db, night, plumbing).await;
    let minute = if night { NIGHT } else { 0 };
    let (x, shown) = open(
        db,
        1,
        if plumbing {
            "my kitchen sink leaks under the cabinet"
        } else {
            DOOR
        },
        minute,
    )
    .await;
    assert_eq!(templates(&shown), [ZIP_QUESTION_TEMPLATE]);
    let base = outbox(db).await;
    let mut seen = Vec::new();
    assert_eq!(
        record(db, x, HOME_ZIP, minute + 4, &mut seen).await,
        [COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE]
    );
    (x, minute + 5, base, seen)
}
/// The retained handyman question-bank answers, ending at the photo ask.
async fn bank(db: &mut PgConnection, x: Open, minute: i64, seen: &mut Vec<&'static str>) -> i64 {
    let mut n = minute;
    for words in ["door repair", "1", "not sure", "it sticks at the top"] {
        let got = record(db, x, words, n, seen).await;
        n += 1;
        assert_eq!(
            got,
            [if n == minute + 4 {
                PHOTO_ASK_TEMPLATE
            } else {
                TRADE_QUESTION_TEMPLATE
            }]
        );
    }
    n
}
/// Compare to both literal and public order, never sort the observed sequence.
fn golden(
    mut seen: Vec<&str>,
    expected: &[&str],
    path: Path,
    emergency: bool,
    design: bool,
    hold: bool,
) {
    seen.dedup();
    assert_eq!(seen, expected);
    if hold {
        seen.drain(2..4);
    }
    let mut projected = Vec::new();
    let mut active = false;
    for step in web_chat_order(path, emergency) {
        if let ChatStep::Then(step) = step {
            if step == Step::TradeCheck {
                active = true;
            }
            if active && (design || step != Step::Design) {
                projected.push(step.cites());
            }
            if step == Step::NameAddress {
                break;
            }
        }
    }
    assert_eq!(seen, projected);
}
/// Pins the markers written when regular intake reaches name and address.
async fn done(db: &mut PgConnection, x: Open, base: i64) {
    for q in ["photo_ask", "photo_done", "name_address_asked"] {
        assert_eq!(markers(db, x.request, q).await, 1);
    }
    assert_eq!(outbox(db).await, base);
}
/// TD-INT-30 (INT-043, D-446): regular web order.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_30_regular_runs_the_web_column_in_order(mut db: Db) {
    let (x, n, base, mut seen) = ready(&mut db, false).await;
    record(&mut db, x, "2", n, &mut seen).await;
    let n = bank(&mut db, x, n + 1, &mut seen).await;
    assert_eq!(
        record(&mut db, x, "no", n, &mut seen).await,
        [NAME_ADDRESS_TEMPLATE]
    );
    golden(seen, REGULAR, Path::Regular, false, false, false);
    assert_eq!(
        answers(&mut db, x.request, "how_soon").await,
        ["how_soon=few_days"]
    );
    assert_eq!(markers(&mut db, x.request, "emergency_choice").await, 0);
    assert_eq!(released(&mut db).await, 0);
    done(&mut db, x, base).await;
}
/// TD-INT-30 (INT-043, D-446): urgent regular and emergency choice controls.
async fn urgent(db: &mut PgConnection, emergency: bool) {
    let (x, n, base, mut seen) = ready_for(db, false, emergency).await;
    assert_eq!(record(db, x, "1", n, &mut seen).await, [CHOICE_TEMPLATE]);
    let choice = if emergency { "1" } else { "2" };
    assert_eq!(
        record(db, x, choice, n + 1, &mut seen).await,
        [TRADE_QUESTION_TEMPLATE]
    );
    assert_eq!(released(db).await, if emergency { 1 } else { 0 });
    if !emergency {
        assert_eq!(
            answers(db, x.request, "emergency_choice").await,
            ["emergency_choice=regular"]
        );
    }
    let n = if emergency {
        assert_eq!(
            record(db, x, "1", n + 2, &mut seen).await,
            [PHOTO_ASK_TEMPLATE]
        );
        n + 3
    } else {
        bank(db, x, n + 2, &mut seen).await
    };
    record(db, x, "no", n, &mut seen).await;
    golden(
        seen,
        if emergency { EMERGENCY } else { URGENT },
        Path::Urgent,
        emergency,
        false,
        false,
    );
    done(db, x, base).await;
}
/// TD-INT-30 (INT-043, D-446): urgent but regular.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_30_urgent_regular_runs_the_web_column_in_order(mut db: Db) {
    urgent(&mut db, false).await;
}
/// TD-INT-30 (INT-043, D-446): release before the first bank question.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_30_emergency_releases_before_the_questions(mut db: Db) {
    urgent(&mut db, true).await;
}
/// TD-INT-30 (INT-043, D-446): night SAFE hold before choice.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_30_night_with_safe_runs_the_web_column_in_order(mut db: Db) {
    let (x, n, base, mut seen) = ready(&mut db, true).await;
    record(&mut db, x, "I smell gas", n, &mut seen).await;
    assert_eq!(count(&mut db,"SELECT count(*) FROM intake.emergency_event WHERE conversation_id=$1 AND warned_by='page' AND safe_at IS NULL",x.request).await,1);
    record(&mut db, x, "SAFE", n + 1, &mut seen).await;
    assert_eq!(count(&mut db,"SELECT count(*) FROM intake.emergency_event WHERE conversation_id=$1 AND warned_by='page' AND safe_at IS NOT NULL",x.request).await,1);
    record(&mut db, x, "2", n + 2, &mut seen).await;
    record(&mut db, x, "2", n + 3, &mut seen).await;
    let n = bank(&mut db, x, n + 4, &mut seen).await;
    record(&mut db, x, "no", n, &mut seen).await;
    golden(seen, NIGHT_SAFE, Path::Night(2), false, false, true);
    assert_eq!(released(&mut db).await, 0);
    done(&mut db, x, base).await;
}
/// TD-INT-30 (INT-043, D-446): painting's look questions follow photo skip.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_30_design_category_asks_the_look_questions(mut db: Db) {
    let (x, n, base, mut seen) = ready(&mut db, false).await;
    sqlx::query("UPDATE intake.intake_answer SET choice='painting' WHERE conversation_id=$1 AND question_id='trade_reading'")
        .bind(x.request).execute(&mut *db).await.expect("design category");
    let mut last = record(&mut db, x, "2", n, &mut seen).await;
    for minute in n + 1..n + 12 {
        if last.contains(&PHOTO_ASK_TEMPLATE) {
            break;
        }
        last = record(&mut db, x, "1", minute, &mut seen).await;
    }
    assert_eq!(last, [PHOTO_ASK_TEMPLATE]);
    let n = n + 12;
    assert_eq!(
        record(&mut db, x, "no", n + 1, &mut seen).await,
        [LOOK_ASK_TEMPLATE]
    );
    assert_eq!(
        record(&mut db, x, "no", n + 2, &mut seen).await,
        [LOOK_DESCRIBE_TEMPLATE]
    );
    let last = record(&mut db, x, "light gray, modern, matte", n + 3, &mut seen).await;
    assert_eq!(last, [NAME_ADDRESS_TEMPLATE]);
    assert!(!last.contains(&CONCEPT_OFFER_TEMPLATE));
    for q in ["look_ask", "look_describe", "look_described"] {
        assert_eq!(markers(&mut db, x.request, q).await, 1);
    }
    golden(seen, DESIGN, Path::Regular, false, true, false);
    done(&mut db, x, base).await;
}
/// Every order made from `expected` by swapping two different steps.
fn swaps(expected: &[&'static str]) -> Vec<Vec<&'static str>> {
    let mut out = Vec::new();
    for i in 0..expected.len() {
        for j in i + 1..expected.len() {
            let mut changed = expected.to_vec();
            changed.swap(i, j);
            out.push(changed);
        }
    }
    out.retain(|changed| changed != expected);
    out
}
/// TD-INT-30 (INT-043, D-446): `golden` accepts each path's list and rejects every swap of two
/// different steps in it.
#[test]
fn td_int_30_any_swap_fails() {
    let cases = [
        (REGULAR, Path::Regular, false, false, false),
        (URGENT, Path::Urgent, false, false, false),
        (EMERGENCY, Path::Urgent, true, false, false),
        (NIGHT_SAFE, Path::Night(2), false, false, true),
        (DESIGN, Path::Regular, false, true, false),
    ];
    for (expected, path, emergency, design, hold) in cases {
        golden(expected.to_vec(), expected, path, emergency, design, hold);
        for changed in swaps(expected) {
            let run = || golden(changed.clone(), expected, path, emergency, design, hold);
            assert!(std::panic::catch_unwind(run).is_err(), "{changed:?}");
        }
    }
}
/// D-5997: every page reply while held starts with the actual safety template words.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_hold_every_reply_starts_with_the_int_004_words(mut db: Db) {
    let (x, n, base, mut seen) = ready(&mut db, false).await;
    let expected = laftly_messaging::api::render(SAFETY_TEMPLATE, Language::En, false, &[])
        .expect("safety render")
        .body;
    let hold = dispatch(&mut db, x, "I smell gas", n).await.expect("hold");
    assert_eq!(hold.replies[0].body, expected);
    let held = dispatch(&mut db, x, "2", n + 1).await.expect("held reply");
    assert_eq!(held.replies[0].template, SAFETY_TEMPLATE);
    assert_eq!(held.replies[0].body, expected);
    assert_eq!(markers(&mut db, x.request, "how_soon").await, 0);
    assert_eq!(outbox(&mut db).await, base);
    record(&mut db, x, "SAFE", n + 2, &mut seen).await;
    record(&mut db, x, "2", n + 3, &mut seen).await;
    assert_eq!(
        record(&mut db, x, "2", n + 4, &mut seen).await,
        [TRADE_QUESTION_TEMPLATE]
    );
    let n = bank(&mut db, x, n + 5, &mut seen).await;
    dispatch(&mut db, x, "I smell gas", n)
        .await
        .expect("photo hold");
    let held = dispatch(&mut db, x, "no", n + 1).await.expect("held photo");
    assert_eq!(held.replies[0].template, SAFETY_TEMPLATE);
    assert_eq!(held.replies[0].body, expected);
    assert_eq!(markers(&mut db, x.request, "photo_done").await, 0);
    assert_eq!(outbox(&mut db).await, base);
}
/// D-6091: age stop below 13 removes request data and the page session within the same turn.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_under_13_stop_forgets_the_session_in_the_turn(mut db: Db) {
    let (x, n, base, _) = ready(&mut db, false).await;
    assert_eq!(send(&mut db, x, "I'm 12", n).await, [UNDER_18_TEMPLATE]);
    assert_eq!(count(&mut db, "SELECT count(*) FROM intake.web_chat_session WHERE id=$1 AND contact_id IS NULL AND age_stopped", x.session).await, 1);
    assert_eq!(count(&mut db, ANSWERS, x.request).await, 0);
    let session = start_chat(&mut db, &key(1), None, at(n + 1))
        .await
        .expect("new start");
    assert_eq!(session, x.session);
    let fresh = start_chat(&mut db, &key(99), None, at(n + 1))
        .await
        .expect("fresh key");
    assert_ne!(fresh, x.session);
    assert_eq!(count(&mut db,"SELECT count(*) FROM intake.web_chat_session WHERE id=$1 AND contact_id IS NULL AND conversation_id IS NULL",session).await,1);
    assert_eq!(outbox(&mut db).await, base);
    // Match the site's start_chat + chat_message sequence with the exact old message ID.
    let retry = ChatIn {
        message_id: Uuid::from_u128(0x858000 + n as u128),
        words: "I'm 12",
        received_at: at(n),
    };
    let answer = chat_message(&mut db, &secret(), &key(1), &retry, Settings::default())
        .await
        .expect("stopped screen");
    assert!(matches!(
        answer,
        laftly_intake::api::ChatAnswer::Shown(UNDER_18_TEMPLATE, _)
    ));
    assert_eq!(count(&mut db,"SELECT count(*) FROM intake.web_chat_session WHERE id=$1 AND contact_id IS NULL AND conversation_id IS NULL",session).await,1);
    assert_eq!(count(&mut db, ANSWERS, x.request).await, 0);
    assert_eq!(outbox(&mut db).await, base);
}
/// D-6091: ages 13–17 close the request but retain the session.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_under_18_stop_keeps_the_session(mut db: Db) {
    let (x, n, base, _) = ready(&mut db, false).await;
    assert_eq!(send(&mut db, x, "I'm 15", n).await, [UNDER_18_TEMPLATE]);
    assert_eq!(count(&mut db, SESSION, x.session).await, 1);
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.conversation WHERE id=$1 AND closed_at IS NOT NULL",
            x.request
        )
        .await,
        1
    );
    assert_eq!(outbox(&mut db).await, base);
}
/// Retry of the exact same message ID returns current prompt, not a fresh answer.
async fn retry(db: &mut PgConnection, x: Open, words: &str, minute: i64, expected: &str) {
    let first = send(db, x, words, minute).await;
    assert_eq!(first, [expected]);
    let before = count(db, ANSWERS, x.request).await;
    assert_eq!(send(db, x, words, minute).await, first);
    assert_eq!(count(db, ANSWERS, x.request).await, before);
}
/// D-6091: retries at timing, photo and name/address boundaries do not store answers.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_retry_reshows_the_current_question_and_stores_nothing(mut db: Db) {
    let (x, n, base, _) = ready(&mut db, false).await;
    retry(&mut db, x, "2", n, TRADE_QUESTION_TEMPLATE).await;
    for (i, words) in ["door repair", "1", "not sure"].iter().enumerate() {
        assert_eq!(
            send(&mut db, x, words, n + 1 + i as i64).await,
            [TRADE_QUESTION_TEMPLATE]
        );
    }
    retry(
        &mut db,
        x,
        "it sticks at the top",
        n + 4,
        PHOTO_ASK_TEMPLATE,
    )
    .await;
    retry(&mut db, x, "no", n + 5, NAME_ADDRESS_TEMPLATE).await;
    assert_eq!(markers(&mut db, x.request, "address_contact").await, 0);
    done(&mut db, x, base).await;
}
/// D-6091: adding a conflicting SMS consent makes page rendering refuse.
async fn conflicting_consent(db: &mut PgConnection, x: Open, insert: bool) {
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner");
    if insert {
        sqlx::query("INSERT INTO intake.consent_record (homeowner_id,conversation_id,channel,inbox_id,consent_version,consented_at) SELECT homeowner_id,id,'sms',$2,'fake',now() FROM intake.conversation WHERE id=$1")
            .bind(x.request).bind(Uuid::from_u128(0x858fff)).execute(&mut *db).await.expect("conflict");
    } else {
        sqlx::query("DELETE FROM intake.consent_record WHERE conversation_id=$1 AND channel='sms' AND inbox_id=$2")
            .bind(x.request).bind(Uuid::from_u128(0x858fff)).execute(&mut *db).await.expect("remove conflict");
    }
    set_app_role(db).await.expect("app role");
}
/// D-6091: failed render rolls back the turn and retry writes one marker.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_failed_render_rolls_back_and_asks_once(mut db: Db) {
    let (x, n, base, _) = ready(&mut db, false).await;
    for (i, words) in ["2", "door repair", "1", "not sure"].iter().enumerate() {
        send(&mut db, x, words, n + i as i64).await;
    }
    let before = count(&mut db, ANSWERS, x.request).await;
    conflicting_consent(&mut db, x, true).await;
    assert!(matches!(
        dispatch(&mut db, x, "it sticks at the top", n + 4).await,
        Err(IntakeError::UnknownRequest)
    ));
    assert_eq!(count(&mut db, ANSWERS, x.request).await, before);
    assert_eq!(markers(&mut db, x.request, "photo_ask").await, 0);
    conflicting_consent(&mut db, x, false).await;
    assert_eq!(
        send(&mut db, x, "it sticks at the top", n + 4).await,
        [PHOTO_ASK_TEMPLATE]
    );
    assert_eq!(markers(&mut db, x.request, "photo_ask").await, 1);
    assert_eq!(outbox(&mut db).await, base);
}
/// D-6101: unreadable timing and choice re-show the same question without storing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_unusable_timing_or_choice_reply_asks_again(mut db: Db) {
    let (x, n, base, _) = ready(&mut db, false).await;
    assert_eq!(send(&mut db, x, "soonish", n).await, [HOW_SOON_TEMPLATE]);
    assert_eq!(markers(&mut db, x.request, "how_soon").await, 0);
    assert_eq!(send(&mut db, x, "1", n + 1).await, [CHOICE_TEMPLATE]);
    assert_eq!(send(&mut db, x, "maybe", n + 2).await, [CHOICE_TEMPLATE]);
    assert_eq!(markers(&mut db, x.request, "emergency_choice").await, 0);
    assert_eq!(outbox(&mut db).await, base);
}

/// D-6305 I05: fail on the final page-turn marker, after the bank answer and photo marker.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_late_failure_rolls_back_answer_and_photo_marker(mut db: Db) {
    let (x, n, base, _) = ready(&mut db, false).await;
    for (i, words) in ["2", "door repair", "1", "not sure"].iter().enumerate() {
        send(&mut db, x, words, n + i as i64).await;
    }
    let before = count(&mut db, ANSWERS, x.request).await;
    let marker = format!(
        "page_turn.{}",
        Uuid::from_u128(0x858000 + (n + 4) as u128).simple()
    );
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner");
    sqlx::query("CREATE FUNCTION public.t858_fail() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.question_id LIKE 'page_turn.%' THEN RAISE EXCEPTION 'fake late page failure'; END IF; RETURN NEW; END $$")
        .execute(&mut *db).await.expect("function");
    sqlx::query("CREATE TRIGGER t858_fail BEFORE INSERT ON intake.intake_answer FOR EACH ROW EXECUTE FUNCTION public.t858_fail()")
        .execute(&mut *db).await.expect("trigger");
    set_app_role(&mut db).await.expect("app");
    assert!(matches!(
        dispatch(&mut db, x, "it sticks at the top", n + 4).await,
        Err(IntakeError::Database)
    ));
    assert_eq!(count(&mut db, ANSWERS, x.request).await, before);
    assert_eq!(markers(&mut db, x.request, "photo_ask").await, 0);
    assert_eq!(markers(&mut db, x.request, &marker).await, 0);
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner");
    sqlx::query("DROP TRIGGER t858_fail ON intake.intake_answer")
        .execute(&mut *db)
        .await
        .expect("drop trigger");
    set_app_role(&mut db).await.expect("app");
    assert_eq!(
        send(&mut db, x, "it sticks at the top", n + 4).await,
        [PHOTO_ASK_TEMPLATE]
    );
    assert_eq!(markers(&mut db, x.request, "photo_ask").await, 1);
    assert_eq!(markers(&mut db, x.request, &marker).await, 1);
    assert_eq!(outbox(&mut db).await, base);
}

/// INT-049, D-6091: a stale ZIP POST and a SAFE re-show cannot restore the single re-ask.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_zip_retry_and_safe_preserve_single_reask(mut db: Db) {
    use laftly_intake::api::ZIP_AGAIN_TEMPLATE;
    setup(&mut db, false, false).await;
    let (x, shown) = open(&mut db, 1, DOOR, 0).await;
    assert_eq!(templates(&shown), [ZIP_QUESTION_TEMPLATE]);
    let base = outbox(&mut db).await;
    retry(&mut db, x, "not sure", 4, ZIP_AGAIN_TEMPLATE).await;
    assert_eq!(markers(&mut db, x.request, "zip").await, 2);
    assert_eq!(send(&mut db, x, "I smell gas", 5).await, [SAFETY_TEMPLATE]);
    assert_eq!(send(&mut db, x, "SAFE", 6).await, [ZIP_AGAIN_TEMPLATE]);
    assert_eq!(markers(&mut db, x.request, "zip").await, 2);
    assert!(send(&mut db, x, "not sure", 7).await.is_empty());
    assert_eq!(
        send(&mut db, x, HOME_ZIP, 8).await,
        [COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE]
    );
    let before = count(&mut db, ANSWERS, x.request).await;
    assert_eq!(send(&mut db, x, "not sure", 4).await, [HOW_SOON_TEMPLATE]);
    assert_eq!(count(&mut db, ANSWERS, x.request).await, before);
    assert_eq!(outbox(&mut db).await, base);
}

/// INT-044: an empty or Unicode-whitespace page reply is not a photo skip.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn page_blank_photo_reply_does_not_advance(mut db: Db) {
    let (x, n, base, mut seen) = ready(&mut db, false).await;
    record(&mut db, x, "2", n, &mut seen).await;
    let n = bank(&mut db, x, n + 1, &mut seen).await;
    for (i, blank) in ["", " \u{2003}\t"].iter().enumerate() {
        assert_eq!(
            send(&mut db, x, blank, n + i as i64).await,
            [PHOTO_ASK_TEMPLATE]
        );
        assert_eq!(markers(&mut db, x.request, "photo_ask").await, 1);
        assert_eq!(markers(&mut db, x.request, "photo_done").await, 0);
    }
    assert_eq!(send(&mut db, x, "no", n + 2).await, [NAME_ADDRESS_TEMPLATE]);
    done(&mut db, x, base).await;
}

/// INT-032, D-1020: the first SMS can accept a page offer only if no later
/// page reply has consumed it. The offer-producing page marker itself is exempt.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn split_after_page_to_sms_handoff(mut db: Db) {
    use laftly_intake::api::rules::CONSENT_TEMPLATE;
    use laftly_intake::api::{RawReply, Reply, ZIP_AGAIN_TEMPLATE, receive_raw_reply};

    setup(&mut db, false, false).await;
    for (k, words, consumed) in [
        (1_u8, "SPLIT", false),
        (2, "DIVIDIR", false),
        (3, "SPLIT", true),
        (4, "DIVIDIR", true),
    ] {
        let minute = i64::from(k) * 10;
        let (x, _) = open(&mut db, k, DOOR, minute).await;
        let before = outbox(&mut db).await;
        let turn = minute + 4;
        assert_eq!(
            send(&mut db, x, "not sure", turn).await,
            [ZIP_AGAIN_TEMPLATE]
        );
        // Seed the offer at the applied page turn, as in intake_order_two_jobs (D-4488).
        sqlx::query(
            "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) \
             VALUES ($1, 'split_offer', 'plumbing_repair', to_timestamp($2))",
        )
        .bind(x.request)
        .bind(at(turn).as_second())
        .execute(&mut *db)
        .await
        .expect("offer");
        if consumed {
            assert!(send(&mut db, x, "not sure", turn + 1).await.is_empty());
        }
        let msg = TextIn {
            inbox_id: Uuid::new_v4(),
            contact: x.contact,
            inbound: Inbound {
                words,
                opt_out: false,
                help: false,
                emergency: false,
                ai_spanish: None,
            },
            received_at: at(turn + 2),
        };
        let raw = RawReply {
            raw: &SecretString::from(words.to_owned()),
            vault: &vault(),
        };
        let reply = receive_raw_reply(&mut db, &secret(), (&msg, raw), (Settings::default(), &[]))
            .await
            .expect("SMS handoff");
        let Reply::Handled(handled) = reply else {
            panic!("expected handled reply")
        };
        let templates: Vec<_> = handled.texts.iter().map(|q| q.template).collect();
        let jobs = answers(&mut db, x.request, "job.%").await;
        if consumed {
            assert_eq!(jobs.len(), 1, "{words}: {jobs:?}");
            assert_eq!(templates, [CONSENT_TEMPLATE]);
        } else {
            assert_eq!(jobs.len(), 2, "{words}: {jobs:?}");
            assert_eq!(
                markers(&mut db, x.request, "job.plumbing_repair.none").await,
                1
            );
            assert_eq!(templates, [CONSENT_TEMPLATE, ZIP_QUESTION_TEMPLATE]);
        }
        assert_eq!(outbox(&mut db).await - before, templates.len() as i64);
    }
}
