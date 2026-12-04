//! T723, TD-INT-57, INT-040, D-4602, D-4618, D-5550, D-5876, D-6036; fake data only.
use std::collections::BTreeSet;

use askhava_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use askhava_catalog::api::load_embedded;
use askhava_intake::api::rules::{Inbound, Settings};
use askhava_intake::api::{
    COUNT_MANY_TEMPLATE, COUNT_ONE_TEMPLATE, Handled, NOT_COVERED_KIND, NOT_COVERED_TEMPLATE,
    RawReply, Reply, TRADE_ASK_TEMPLATE, TextIn, WHICH_FITS_TEMPLATE, receive_raw_reply,
};
use askhava_intake::api::{HOW_SOON_TEMPLATE, ZIP_QUESTION_TEMPLATE};
use askhava_integration::set_app_role;
use askhava_licensing::api::{ROC_HEADER, import_city_list, import_roc_list};
use askhava_ops::api::Actor;
use askhava_privacy::api::Vault;
use askhava_quotes::api::NOT_UPDATE_TEXTS;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff::civil::date;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;
type BusinessFixture<'a> = (Option<&'a str>, &'a [(&'a str, &'a str)]);

const TOWN: &str = "lake_havasu_city";
/// A Lake Havasu City ZIP (INT-048).
const HOME_ZIP: &str = "86403";
/// A first text naming the handyman trade and none of its job types.
const HANDYMAN: &str = "I need a handyman for a few things";
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7301,Sample Hinge One LLC,,,2019-03-04\nCL-7302,Sample Hinge Two LLC,,,2019-03-04\n";
const HVAC: &str = "I need HVAC service";
const AC: &[(&str, &str)] = &[("hvac_repair", "AC not cooling")];
const COOLING: &str = "R-39R Air Conditioning and Refrigeration";
const DRAIN: &[(&str, &str)] = &[("plumbing_repair", "drain clearing")];
const HEATER: &[(&str, &str)] = &[("plumbing_repair", "water heater replacement")];
const DOOR: (&str, &str) = ("handyman", "door repair");
const LINKS: &str = "SELECT count(*) FROM intake.intake_answer WHERE conversation_id = $1 \
                     AND question_id LIKE 'job.%'";

/// Test fixture or assertion helper.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}

/// Test fixture or assertion helper.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x73), &key(0x74), &url).expect("vault")
}

/// Test fixture or assertion helper.
fn at(minute: i64) -> Timestamp {
    // November 1 ROC list and daily check are fresh at the deterministic worker clock.
    Timestamp::from_second(1_793_556_000 + minute * 60).expect("time")
}

/// Test fixture or assertion helper.
fn text_in(contact: u128, words: &str, minute: i64) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(
            contact
                .wrapping_mul(100)
                .wrapping_add(0x73_0000 + minute.unsigned_abs() as u128),
        ),
        contact: Uuid::from_u128(contact),
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    }
}

/// `words` from fake contact `contact` at `minute`: the queued texts' templates and outbox IDs.
async fn post(
    db: &mut PgConnection,
    contact: u128,
    words: &str,
    minute: i64,
) -> Vec<(&'static str, Uuid)> {
    let msg = text_in(contact, words, minute);
    let raw = SecretString::from(words.to_owned());
    let vault = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    let reply = receive_raw_reply(db, &secret(), (&msg, keys), (Settings::default(), &[])).await;
    match reply.expect("reply") {
        Reply::Handled(Handled { texts, .. }) | Reply::NameAddress(_, Handled { texts, .. }) => {
            texts.iter().map(|q| (q.template, q.outbox_id)).collect()
        }
        other => panic!("handled, got {other:?}"),
    }
}

/// The templates `words` queued, in order.
async fn sent(db: &mut PgConnection, contact: u128, words: &str, minute: i64) -> Vec<&'static str> {
    let got = post(db, contact, words, minute).await;
    got.into_iter().map(|(t, _)| t).collect()
}

/// Load the catalog, fake license lists and businesses with independently chosen ticks.
async fn setup(db: &mut PgConnection, businesses: &[BusinessFixture<'_>]) -> Vec<Uuid> {
    load_embedded(db).await.expect("catalog");
    import_city_list(db, date(2026, 11, 1), CITY)
        .await
        .expect("city list");
    let mut roc = format!("{ROC_HEADER}\nROC900000,R-37,Active,2012-05-01\n");
    for (n, (class, _)) in businesses.iter().enumerate() {
        if let Some(class) = class {
            roc.push_str(&format!("ROC900{n:03}1,\"{class}\",Active,2012-05-01\n"));
        }
    }
    import_roc_list(db, date(2026, 11, 1), &roc)
        .await
        .expect("roc list");
    let mut ids = Vec::new();
    for (n, (class, ticked)) in businesses.iter().enumerate() {
        ids.push(business(db, n, class.is_none(), ticked).await);
    }
    set_app_role(db).await.expect("SET ROLE askhava_app");
    ids
}

/// Fake city-list or ROC holder; ticked interests do not define its license scope.
async fn business(
    db: &mut PgConnection,
    n: usize,
    handyman: bool,
    ticked: &[(&str, &str)],
) -> Uuid {
    let b = create(db, false, at(0)).await.expect("business");
    if handyman {
        sqlx::query(
            "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
            VALUES ($1, $2, now(), ARRAY['handyman'])",
        )
        .bind(b)
        .bind(Uuid::new_v4())
        .execute(&mut *db)
        .await
        .expect("signup");
    } else {
        sqlx::query("INSERT INTO licensing.license_check (business_id, source, license_number, \
            list_date, status, checked_at) VALUES ($1, 'roc', $2, '2026-11-01', 'active', '2026-11-01T18:00:00Z')")
            .bind(b).bind(format!("ROC900{n:03}1")).execute(&mut *db).await.expect("license");
    }
    add_owner(db, b, Uuid::new_v4(), at(0))
        .await
        .expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    apply(db, b, Event::Checked(ok), Actor::System, at(0))
        .await
        .expect("active");
    request_welcome(db, b, at(0)).await.expect("welcome");
    welcome_sent(db, b, at(0)).await.expect("sent");
    let name = ["Sample Hinge One LLC", "Sample Hinge Two LLC"][n % 2];
    save_business_name(db, b, (name, None), None)
        .await
        .expect("name");
    let actor = Actor::Business(b);
    set_towns(db, b, &[TOWN], actor).await.expect("towns");
    let choices: Vec<_> = ticked
        .iter()
        .map(|(t, j)| JobTypeChoice::new(t, j))
        .collect();
    let allowed: BTreeSet<_> = choices.iter().cloned().collect();
    set_job_types(db, b, &choices, &allowed, actor)
        .await
        .expect("job types");
    b
}

/// Fake contact `contact`'s newest request.
async fn request(db: &mut PgConnection, contact: u128) -> Uuid {
    sqlx::query_scalar(
        "SELECT c.id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id \
         WHERE h.contact_id = $1 ORDER BY c.opened_at DESC LIMIT 1",
    )
    .bind(Uuid::from_u128(contact))
    .fetch_one(db)
    .await
    .expect("request")
}

/// Test fixture or assertion helper.
async fn count(db: &mut PgConnection, sql: &'static str, id: Uuid) -> i64 {
    let n = sqlx::query_scalar(sql).bind(id).fetch_one(db).await;
    n.expect(sql)
}

const ALL: &[(&str, &str)] = &[
    ("handyman", "door repair"),
    ("handyman", "drywall patch"),
    ("handyman", "shelves"),
    ("handyman", "fence repair"),
];
const PART: &[(&str, &str)] = &[DOOR];
const POOL: &[(&str, &str)] = &[
    ("pool_repair", "pump repair"),
    ("pool_repair", "filter repair"),
    ("pool_repair", "pool leak"),
    ("pool_repair", "equipment replacement"),
];
const UNSURE: &str = "job_unsure";
const DEMAND: &str = "SELECT count(*) FROM intake.recruiting_demand WHERE conversation_id = $1";

/// Start a trade-only request and answer its ZIP.
async fn start(db: &mut PgConnection, c: u128, words: &str) -> Uuid {
    sent(db, c, words, 0).await;
    assert_eq!(sent(db, c, HOME_ZIP, 1).await, [WHICH_FITS_TEMPLATE]);
    request(db, c).await
}

/// Newest folded set for one trade; historical answers must not leak into it.
async fn choices(db: &mut PgConnection, id: Uuid, question: &str) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT choice FROM intake.intake_answer WHERE conversation_id=$1 \
        AND question_id=$2 AND answered_at=(SELECT max(answered_at) FROM intake.intake_answer \
        WHERE conversation_id=$1 AND question_id=$2) ORDER BY choice",
    )
    .bind(id)
    .bind(question)
    .fetch_all(db)
    .await
    .expect("choices")
}

/// Exactly one notice, IDs-only and aggregate fields; no free-form homeowner data.
async fn notice(db: &mut PgConnection, id: Uuid) {
    let rows: Vec<serde_json::Value> = sqlx::query_scalar(
        "SELECT payload FROM core.task \
        WHERE kind=$1 AND payload->>'conversation'=$2",
    )
    .bind(NOT_COVERED_KIND)
    .bind(id.to_string())
    .fetch_all(&mut *db)
    .await
    .expect("notice");
    assert_eq!(rows.len(), 1);
    let fields: BTreeSet<_> = rows[0]
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        fields,
        [
            "conversation",
            "trade",
            "label",
            "town",
            "number",
            "month_count"
        ]
        .into()
    );
    assert!(rows[0]["month_count"].as_i64().is_some_and(|n| n >= 1));
    assert_eq!(count(db, DEMAND, id).await, 1);
    let key: String = sqlx::query_scalar(
        "SELECT dedupe_key FROM core.task WHERE kind=$1 AND payload->>'conversation'=$2",
    )
    .bind(NOT_COVERED_KIND)
    .bind(id.to_string())
    .fetch_one(db)
    .await
    .expect("dedupe key");
    assert_eq!(
        key,
        format!(
            "intake.not_covered.{id}.{}",
            rows[0]["trade"].as_str().expect("trade")
        )
    );
}

/// D-6434: both full-license handymen count regardless of how many job types they tick.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn unsure_all(mut db: Db) {
    setup(&mut db, &[(None, ALL), (None, PART)]).await;
    let c = 0x0555_0811;
    let id = start(&mut db, c, HANDYMAN).await;
    let got = sent(&mut db, c, "Not sure", 2).await;
    assert_eq!(got.first(), Some(&COUNT_MANY_TEMPLATE));
    assert!(!got.contains(&NOT_COVERED_TEMPLATE));
    assert_eq!(
        choices(&mut db, id, "job_type.handyman").await,
        ["door_repair", "drywall_patch", "fence_repair", "shelves"]
    );
    assert_eq!(
        choices(&mut db, id, "fit_unsure.handyman").await,
        ["not_certain"]
    );
    assert_eq!(count(&mut db, DEMAND, id).await, 0);
}

/// INT-040: partial match waits, logs a single recruiting notice and never closes.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn unsure_partial(mut db: Db) {
    setup(&mut db, &[(Some(COOLING), AC)]).await;
    let c = 0x0555_0812;
    let id = start(&mut db, c, HVAC).await;
    assert_eq!(sent(&mut db, c, "Not sure", 2).await, [UNSURE]);
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM intake.conversation WHERE id=$1 AND closed_at IS NOT NULL",
            id
        )
        .await,
        0
    );
    assert_eq!(
        count(
            &mut db,
            "SELECT count(*) FROM quotes.shown_card WHERE request_id=$1",
            id
        )
        .await,
        0
    );
    let status: String = sqlx::query_scalar(
        "SELECT j.status FROM jobs.job j JOIN intake.conversation c ON c.job_id=j.id WHERE c.id=$1",
    )
    .bind(id)
    .fetch_one(&mut *db)
    .await
    .expect("job status");
    assert_eq!(status, "intake");
    notice(&mut db, id).await;
}

/// INT-017: no eligible singleton follows the original not-covered path only.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn unsure_none(mut db: Db) {
    setup(&mut db, &[]).await;
    let c = 0x0555_0813;
    let id = start(&mut db, c, HANDYMAN).await;
    assert_eq!(
        sent(&mut db, c, "Not sure", 2).await,
        [NOT_COVERED_TEMPLATE]
    );
    notice(&mut db, id).await;
}

/// INT-015: two unusable replies settle the fit question, not a third ask.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn two_bad(mut db: Db) {
    setup(&mut db, &[(Some(COOLING), AC)]).await;
    let c = 0x0555_0814;
    start(&mut db, c, HVAC).await;
    assert_eq!(sent(&mut db, c, "purple", 2).await, [WHICH_FITS_TEMPLATE]);
    assert_eq!(sent(&mut db, c, "purple", 3).await, [UNSURE]);
}

/// INT-019 and OPS-041: no answer is a wait; usable answer replaces, notice stays.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn wait_then_replacement(mut db: Db) {
    setup(&mut db, &[(Some(COOLING), AC)]).await;
    let c = 0x0555_0815;
    let id = start(&mut db, c, HVAC).await;
    assert_eq!(sent(&mut db, c, "Not sure", 2).await, [UNSURE]);
    assert!(sent(&mut db, c, "purple", 3).await.is_empty());
    let got = sent(&mut db, c, "AC not cooling", 4).await;
    assert_eq!(got.first(), Some(&COUNT_ONE_TEMPLATE));
    assert!(!got.contains(&TRADE_ASK_TEMPLATE));
    assert_eq!(
        choices(&mut db, id, "job_type.hvac_repair").await,
        ["ac_not_cooling"]
    );
    assert_eq!(count(&mut db, LINKS, id).await, 1);
    notice(&mut db, id).await;
}

/// D-4618: the two clarification phrases keep their licensed-only pair.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn licensed_clarification(mut db: Db) {
    setup(
        &mut db,
        &[
            (Some("R-37R Sewers, Drains and Pipe Laying"), DRAIN),
            (Some("R-37"), HEATER),
        ],
    )
    .await;
    for (c, phrase, expected) in [
        (
            0x0555_0816,
            "water heater is leaking",
            vec!["leak_repair", "water_heater_replacement"],
        ),
        (
            0x0555_0817,
            "it's the water heater",
            vec!["water_heater_replacement"],
        ),
    ] {
        let id = start(&mut db, c, "need a plumber").await;
        assert_eq!(sent(&mut db, c, "Not sure", 2).await, [UNSURE]);
        let got = sent(&mut db, c, phrase, 3).await;
        assert_eq!(got.first(), Some(&COUNT_ONE_TEMPLATE));
        assert!(!got.contains(&TRADE_ASK_TEMPLATE));
        assert_eq!(
            choices(&mut db, id, "job_type.plumbing_repair").await,
            expected
        );
        assert_eq!(count(&mut db, LINKS, id).await, 1);
        notice(&mut db, id).await;
    }
}

/// D-5876, D-6434: pool fallback is the four catalog types, never unnamed gas heater; the card
/// release with exact recipients is T998's (D-6550).
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn pool_catalog(mut db: Db) {
    let pool = [(Some("R-6"), POOL), (Some("B-6"), &POOL[..1])];
    setup(&mut db, &pool).await;
    let c = 0x0555_0818;
    sent(&mut db, c, "filtro de alberca roto", 0).await;
    let got = sent(&mut db, c, HOME_ZIP, 1).await;
    assert_eq!(got, [COUNT_MANY_TEMPLATE, HOW_SOON_TEMPLATE]);
    let id = request(&mut db, c).await;
    assert_eq!(
        choices(&mut db, id, "job_type.pool_repair").await,
        [
            "equipment_replacement",
            "filter_repair",
            "pool_leak",
            "pump_repair"
        ]
    );
}

/// TD-TXT-25: homeowner clarification is never a quiet-window update.
#[test]
fn job_unsure_is_not_update_text() {
    assert!(NOT_UPDATE_TEXTS.contains(&UNSURE));
}

// T864/T857 draft public page entry; opening through the same fake Verify fixture as consent_per_request.rs.
use askhava_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, PageReply, chat_contact, chat_message,
    check_code_replay, send_code, start_chat, web_dispatch,
};
use askhava_messaging::api::Language;
const RIGHT: &str = "246810";

/// The fake Verify step: the right code is [`RIGHT`].
struct FakeVerify;

impl CodeStep for FakeVerify {
    /// Stand-in verification send: no provider is called.
    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        Ok(())
    }
    /// Accept only the fixture code.
    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

/// Test fixture or assertion helper.
fn key(n: u8) -> SecretString {
    SecretString::from(format!("fake-session-key-{n:02}"))
}

/// A carrier text from `contact` with inbox ID `inbox` at `minute`.
fn text(contact: Uuid, inbox: u128, words: &str, minute: i64) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(inbox),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    }
}

/// Opens a web-chat request through the right code for fake number 928 555 01`k`; returns the
/// request and her vault contact.
async fn web_request(db: &mut PgConnection, k: u8, words: &str) -> (Uuid, Uuid, Uuid) {
    let (secret, vault) = (secret(), vault());
    start_chat(db, &key(k), None, at(0)).await.expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(u128::from(k)),
        words,
        received_at: at(1),
    };
    chat_message(db, &secret, &key(k), &first, Settings::default())
        .await
        .expect("message");
    let number = SecretString::from(format!("928-555-01{k:02}"));
    send_code(db, (&vault, &FakeVerify), &key(k), &number, at(2))
        .await
        .expect("send");
    let s = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let raw = SecretString::from(words.to_owned());
    let (checked, shown) = check_code_replay(
        db,
        (&secret, &vault, &FakeVerify),
        &key(k),
        (&number, RIGHT, Some(&raw)),
        (s, at(3)),
    )
    .await
    .expect("check");
    assert!(templates(&shown).contains(&ZIP_QUESTION_TEMPLATE));
    let Checked::Verified(id, _) = checked else {
        panic!("not verified");
    };
    let contact = chat_contact(db, &key(k))
        .await
        .expect("contact")
        .expect("set");
    let session: Uuid = sqlx::query_scalar("SELECT web_chat_session FROM intake.consent_record WHERE conversation_id=$1 AND channel='web_chat'")
        .bind(id).fetch_one(db).await.expect("session");
    (session, id, contact)
}

/// Real page dispatch using T864 draft's public signature; no direct internal calls.
async fn page(
    db: &mut PgConnection,
    ids: (Uuid, Uuid, Uuid),
    words: &str,
    minute: i64,
) -> Vec<PageReply> {
    let (session, request, contact) = ids;
    let msg = text(contact, Uuid::new_v4().as_u128(), words, minute);
    web_dispatch(db, (session, request), &msg, Settings::default())
        .await
        .expect("page")
        .replies
}
/// Reply template codes, not rendered contact values.
fn templates(replies: &[PageReply]) -> Vec<&str> {
    replies.iter().map(|r| r.template).collect()
}

/// D-6036: partial match returns page copy and not a homeowner outbox row.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn web_partial_job_unsure(mut db: Db) {
    setup(&mut db, &[(Some(COOLING), AC)]).await;
    let ids = web_request(&mut db, 51, HVAC).await;
    let sql = "SELECT count(*) FROM messaging.outbox WHERE recipient_kind='homeowner' AND recipient_id=$1";
    let before = count(&mut db, sql, ids.2).await;
    let zip = page(&mut db, ids, HOME_ZIP, 5).await;
    assert!(templates(&zip).contains(&WHICH_FITS_TEMPLATE));
    let got = page(&mut db, ids, "Not sure", 6).await;
    assert_eq!(templates(&got), [UNSURE]);
    assert_eq!(count(&mut db, sql, ids.2).await, before);
    notice(&mut db, ids.1).await;
}
