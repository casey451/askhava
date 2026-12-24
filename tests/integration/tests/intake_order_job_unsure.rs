//! T723, TD-INT-57, INT-040, D-4602, D-4618, D-5550, D-5876, D-6036; fake data only.
//! T998 (D-6325 L01, D-6434, D-6550, D-6583): two-job precedence over SMS and web, the split
//! order, signed picture texts that never clarify a job-type wait (a ZIP caption still answers
//! ZIP) and the SAFE hold. Bare ZIPs and one-word commands never open a job (INT-007); the card
//! audience is CARD-001's; no copy changes here (TXT-003, WORD-028).
use std::collections::BTreeSet;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff::civil::date;
use laftly_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use laftly_catalog::api::load_embedded;
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    COUNT_MANY_TEMPLATE, COUNT_ONE_TEMPLATE, Handled, NOT_COVERED_KIND, NOT_COVERED_TEMPLATE,
    RawReply, Reply, TRADE_ASK_TEMPLATE, TextIn, WHICH_FITS_TEMPLATE, receive_raw_reply,
};
use laftly_intake::api::{HOW_SOON_TEMPLATE, ZIP_QUESTION_TEMPLATE};
use laftly_integration::set_app_role;
use laftly_licensing::api::{ROC_HEADER, import_city_list, import_roc_list};
use laftly_ops::api::Actor;
use laftly_privacy::api::Vault;
use laftly_quotes::api::NOT_UPDATE_TEXTS;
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
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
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
    set_app_role(db).await.expect("SET ROLE laftly_app");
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn two_bad(mut db: Db) {
    setup(&mut db, &[(Some(COOLING), AC)]).await;
    let c = 0x0555_0814;
    start(&mut db, c, HVAC).await;
    assert_eq!(sent(&mut db, c, "purple", 2).await, [WHICH_FITS_TEMPLATE]);
    assert_eq!(sent(&mut db, c, "purple", 3).await, [UNSURE]);
}

/// INT-019 and OPS-041: no answer is a wait; usable answer replaces, notice stays.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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
use laftly_intake::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, PageReply, chat_contact, chat_message,
    check_code_replay, send_code, start_chat, web_dispatch,
};
use laftly_messaging::api::Language;
const RIGHT: &str = "246810";

/// The fake Verify step: the right code is [`RIGHT`].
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
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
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

/// The inbound route compiled in exactly as in TD-INT-49.
#[path = r"../../../app/server/src/inbound_text.rs"]
#[allow(dead_code, reason = "only the inbound route and Webhooks are used")]
mod inbound_text;

/// D-6325 L01 (INT-040, INT-044): real signed picture texts through the inbound route and the
/// picture task never clarify a pending job-type wait; a ZIP caption still answers ZIP.
mod picture_regression {
    use super::inbound_text::{INBOUND_PATH, Webhooks, routes};
    use super::{AC, COOLING, HOME_ZIP, HVAC, UNSURE, at, notice, post, request, secret, vault};
    use super::{COUNT_ONE_TEMPLATE, WHICH_FITS_TEMPLATE};
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use hmac::{Hmac, KeyInit, Mac};
    use jiff::Timestamp;
    use jiff_sqlx::ToSqlx;
    use laftly_adapters::api::{AdapterError, FetchError, IdempotencyKey, LocalStorage};
    use laftly_core::api::{Claimed, Environment, HandlerError, ManualClock};
    use laftly_intake::api::rules::{SAFETY_TEMPLATE, Settings as IntakeSettings};
    use laftly_intake::api::{PICTURE_TEXT_KIND, PictureKeys, PictureSource, run_picture_text_at};
    use laftly_privacy::api::{NewContact, PhotoError, PhotoSeal, PictureText, PictureTextMedia};
    use laftly_privacy::api::{store_contact, take_picture_text};
    use secrecy::SecretString;
    use serde_json::Value;
    use sha1::Sha1;
    use sqlx::types::Uuid;
    use sqlx::{PgConnection, PgPool};
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt;
    const BASE: &str = "https://hooks.example.test";
    const TOKEN: &str = "fake_twilio_auth_token";
    const LAFTLY: &str = "+19285550100";
    const TWILIO: &str = "https://api.twilio.com/2010-04-01/Accounts/";
    const ACCOUNT: &str = "AC00000000000000000000000000000000";

    /// Fake Twilio message and media SIDs for `n`.
    fn sids(n: u32) -> (String, String) {
        (format!("MM{n:032x}"), format!("ME{n:032x}"))
    }

    /// The fake Twilio media URL of `media` in `message`.
    fn media_url(message: &str, media: &str) -> String {
        format!("{TWILIO}{ACCOUNT}/Messages/{message}/Media/{media}")
    }

    /// A small grey PNG.
    fn png() -> Vec<u8> {
        let mut out = Vec::new();
        image::RgbImage::from_pixel(640, 480, image::Rgb([120, 130, 140]))
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .expect("png");
        out
    }

    /// A temporary directory removed on drop.
    struct Dir(std::path::PathBuf);

    impl Drop for Dir {
        /// Removes the directory.
        fn drop(&mut self) {
            let _gone = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The Twilio media stand-in: serves the one picture and records every fetch and delete.
    #[derive(Default)]
    struct Media {
        file: Mutex<Option<Vec<u8>>>,
        fetched: Mutex<Vec<String>>,
        deleted: Mutex<Vec<String>>,
    }

    impl PictureTextMedia for Media {
        /// The served picture; none is a fetch that times out.
        async fn fetch_media(&self, url: &str) -> Result<Vec<u8>, FetchError> {
            self.fetched.lock().expect("fetched").push(url.to_owned());
            let file = self.file.lock().expect("file").clone();
            file.ok_or(FetchError::TimedOut)
        }

        /// Records the provider delete.
        async fn delete_media(&self, _: &IdempotencyKey, url: &str) -> Result<(), AdapterError> {
            self.deleted.lock().expect("deleted").push(url.to_owned());
            Ok(())
        }
    }

    /// The test `PictureSource` over the media and storage stand-ins (D-5337).
    struct StandIn {
        _dir: Dir,
        storage: LocalStorage,
        seal: PhotoSeal,
        secret: SecretString,
        media: Media,
    }

    impl PictureSource for StandIn {
        /// Takes the picture through the real privacy step.
        async fn take(
            &self,
            db: &mut PgConnection,
            job: Uuid,
            url: &str,
            at: (u32, Timestamp),
        ) -> Result<PictureText, PhotoError> {
            let (message, media) = url.split_once('/').expect("the SID tail");
            let url = media_url(message, media);
            let keys = (&self.seal, &self.storage, &self.secret);
            take_picture_text(db, keys, &self.media, (job, &url), at).await
        }

        /// Records the discard as a provider delete.
        async fn discard(&self, url: &str) -> bool {
            let (message, media) = url.split_once('/').expect("the SID tail");
            let mut deleted = self.media.deleted.lock().expect("deleted");
            deleted.push(media_url(message, media));
            true
        }
    }

    /// One test's parts: the app-role connection, the route, its clock, the task's keys and her.
    struct Kit {
        pool: PgPool,
        db: PgConnection,
        hooks: Arc<Webhooks>,
        clock: Arc<ManualClock>,
        keys: Arc<PictureKeys<StandIn>>,
        her: Uuid,
        phone: String,
    }

    impl Kit {
        /// Every media URL fetched.
        fn fetched(&self) -> Vec<String> {
            self.keys.source.media.fetched.lock().expect("f").clone()
        }

        /// Every media URL deleted at the provider.
        fn deleted(&self) -> Vec<String> {
            self.keys.source.media.deleted.lock().expect("d").clone()
        }
    }

    /// The task's stand-in keys over a fresh temporary store.
    fn picture_keys(test: u32) -> Arc<PictureKeys<StandIn>> {
        let root = std::env::temp_dir().join(format!("laftly-t998-{test}-{}", std::process::id()));
        let _fresh = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temporary directory");
        let key = SecretString::from(format!("1:{}", STANDARD.encode([5u8; 32])));
        let storage = LocalStorage::new(&format!("file://{}", root.display())).expect("storage");
        let source = StandIn {
            _dir: Dir(root),
            storage,
            seal: PhotoSeal::new(&key).expect("seal"),
            secret: secret(),
            media: Media::default(),
        };
        Arc::new(PictureKeys {
            source,
            secret: secret(),
        })
    }

    /// One AC business, her fake vault contact and the route at minute 0.
    async fn setup(pool: &PgPool, n: u32) -> Kit {
        let mut db = pool.acquire().await.expect("conn").detach();
        super::setup(&mut db, &[(Some(COOLING), AC)]).await;
        let phone = format!("+1928555{n:04}");
        let new = NewContact {
            name: None,
            phone: Some(SecretString::from(phone.clone())),
            email: None,
            address: None,
            onsite_contact: None,
        };
        let her = store_contact(&mut db, &vault(), &new).await.expect("her");
        let clock = Arc::new(ManualClock::new(at(0)));
        let hooks = Arc::new(Webhooks {
            pool: pool.clone(),
            clock: Arc::clone(&clock) as _,
            public_base: BASE.to_owned(),
            auth_token: SecretString::from(TOKEN),
            id_secret: secret(),
            vault: vault(),
            environment: Environment::Test,
            intake: IntakeSettings::default(),
        });
        let (pool, keys) = (pool.clone(), picture_keys(n));
        Kit {
            pool,
            db,
            hooks,
            clock,
            keys,
            her,
            phone,
        }
    }

    /// Form-encodes one value as Twilio does.
    fn encode(text: &str) -> String {
        text.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    }

    /// Her picture text `message` with body `words` and media `url`, posted signed to the inbound
    /// route at `minute`; the route's status.
    async fn picture(
        kit: &Kit,
        (message, words): (&str, &str),
        url: &str,
        minute: i64,
    ) -> StatusCode {
        kit.clock.set(at(minute));
        let mut fields = vec![
            ("MessageSid", message),
            ("From", kit.phone.as_str()),
            ("To", LAFTLY),
            ("Body", words),
            ("NumMedia", "1"),
            ("MediaUrl0", url),
        ];
        let body: Vec<String> = fields
            .iter()
            .map(|(n, v)| format!("{n}={}", encode(v)))
            .collect();
        fields.sort_unstable();
        let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(TOKEN.as_bytes()).expect("key");
        mac.update(format!("{BASE}{INBOUND_PATH}").as_bytes());
        for (name, value) in fields {
            mac.update(name.as_bytes());
            mac.update(value.as_bytes());
        }
        let signature = STANDARD.encode(mac.finalize().into_bytes());
        let request = Request::post(INBOUND_PATH)
            .header("X-Twilio-Signature", signature)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(Body::from(body.join("&")))
            .expect("request");
        let answer = routes(Arc::clone(&kit.hooks)).oneshot(request).await;
        answer.expect("answer").status()
    }

    /// The picture tasks due at `minute` and not done.
    async fn due(kit: &Kit, minute: i64) -> Vec<(i64, Value)> {
        sqlx::query_as(
            "SELECT id, payload FROM core.task WHERE kind = $1 AND done_at IS NULL AND run_at <= $2 \
             ORDER BY id",
        )
        .bind(PICTURE_TEXT_KIND)
        .bind(at(minute).to_sqlx())
        .fetch_all(&kit.pool)
        .await
        .expect("tasks")
    }

    /// Runs every picture task due at `minute` as its first claim.
    async fn run(kit: &Kit, minute: i64) -> Vec<Result<(), HandlerError>> {
        let mut ran = Vec::new();
        for (id, payload) in due(kit, minute).await {
            let (kind, keys) = (PICTURE_TEXT_KIND.to_owned(), Arc::clone(&kit.keys));
            let task = Claimed {
                id,
                kind,
                payload,
                attempts: 1,
            };
            ran.push(run_picture_text_at(kit.pool.clone(), keys, task, at(minute)).await);
        }
        ran
    }

    /// The number of stored photos of every job.
    async fn photos(kit: &Kit) -> i64 {
        let sql = "SELECT count(*) FROM privacy.photo";
        sqlx::query_scalar(sql)
            .fetch_one(&kit.pool)
            .await
            .expect("photos")
    }

    /// Her plain text at `minute`; the templates sent.
    async fn send(kit: &mut Kit, words: &str, minute: i64) -> Vec<&'static str> {
        let got = post(&mut kit.db, kit.her.as_u128(), words, minute).await;
        got.into_iter().map(|(t, _)| t).collect()
    }

    /// An HVAC request left waiting on the job-type clarification (INT-040).
    async fn waiting(kit: &mut Kit) -> Uuid {
        send(kit, HVAC, 0).await;
        assert_eq!(send(kit, HOME_ZIP, 1).await, [WHICH_FITS_TEMPLATE]);
        assert_eq!(send(kit, "Not sure", 2).await, [UNSURE]);
        request(&mut kit.db, kit.her.as_u128()).await
    }

    /// Posts picture `n` captioned `words` at `minute`, queues one picture task; its URL.
    async fn ingress(kit: &Kit, n: u32, words: &str, minute: i64) -> String {
        let (message, media) = sids(n);
        let url = media_url(&message, &media);
        *kit.keys.source.media.file.lock().expect("file") = Some(png());
        assert_eq!(
            picture(kit, (&message, words), &url, minute).await,
            StatusCode::OK
        );
        assert_eq!(due(kit, minute).await.len(), 1);
        url
    }

    /// The task stores the picture once and deletes it at the provider; nothing else changes.
    async fn stored_once(kit: &mut Kit, id: Uuid, url: String, minute: i64) {
        let before = super::snapshot(&mut kit.db, id).await;
        assert_eq!(run(kit, minute).await, [Ok(())]);
        assert_eq!(photos(kit).await, 1);
        assert_eq!(kit.fetched().as_slice(), std::slice::from_ref(&url));
        assert_eq!(kit.deleted(), [url]);
        assert_eq!(super::snapshot(&mut kit.db, id).await, before);
    }

    /// A plain-text job type still clarifies the wait afterwards.
    async fn finish(kit: &mut Kit, id: Uuid, minute: i64) {
        let got = send(kit, "AC not cooling", minute).await;
        assert_eq!(got.first(), Some(&COUNT_ONE_TEMPLATE));
        let job = super::choices(&mut kit.db, id, "job_type.hvac_repair").await;
        assert_eq!(job, ["ac_not_cooling"]);
        let told = super::choices(&mut kit.db, id, "coverage_done.hvac_repair").await;
        assert_eq!(told, ["told"]);
        assert_eq!(super::count(&mut kit.db, super::LINKS, id).await, 1);
        notice(&mut kit.db, id).await;
    }

    /// A captioned or bare picture text during the wait changes no marker and no notice.
    async fn cannot_clarify(pool: PgPool, n: u32, caption: &str) {
        let mut kit = setup(&pool, n).await;
        let id = waiting(&mut kit).await;
        let before = super::snapshot(&mut kit.db, id).await;
        let url = ingress(&kit, n, caption, 3).await;
        assert_eq!(super::snapshot(&mut kit.db, id).await, before);
        stored_once(&mut kit, id, url, 4).await;
        finish(&mut kit, id, 5).await;
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn caption_cannot_clarify(pool: PgPool) {
        cannot_clarify(pool, 731, "AC not cooling").await;
    }

    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn uncaptioned_picture_cannot_clarify(pool: PgPool) {
        cannot_clarify(pool, 733, "").await;
    }

    /// D-6434: under the SAFE hold a captioned picture is stored but clarifies nothing, and SAFE
    /// alone does not finish the wait (D-6583).
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn safe_hold_caption_cannot_clarify(pool: PgPool) {
        let mut kit = setup(&pool, 732).await;
        let id = waiting(&mut kit).await;
        let alarm = send(&mut kit, "I smell gas in the kitchen", 3).await;
        assert!(alarm.contains(&SAFETY_TEMPLATE), "{alarm:?}");
        let before = super::snapshot(&mut kit.db, id).await;
        let url = ingress(&kit, 732, "AC not cooling", 4).await;
        assert_eq!(super::snapshot(&mut kit.db, id).await, before);
        stored_once(&mut kit, id, url, 5).await;
        assert!(
            !send(&mut kit, "SAFE", 6)
                .await
                .contains(&COUNT_ONE_TEMPLATE)
        );
        finish(&mut kit, id, 7).await;
    }

    /// INT-044, D-6325 L01: a picture caption at the ZIP step still answers ZIP, so the next text
    /// answers the which-fits question rather than the ZIP question.
    #[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
    async fn zip_caption_still_answers_zip(pool: PgPool) {
        let mut kit = setup(&pool, 734).await;
        send(&mut kit, HVAC, 0).await;
        let id = request(&mut kit.db, kit.her.as_u128()).await;
        assert_eq!(super::choices(&mut kit.db, id, "zip").await, ["asked"]);
        assert!(
            super::choices(&mut kit.db, id, "which_fits")
                .await
                .is_empty()
        );
        let url = ingress(&kit, 734, HOME_ZIP, 1).await;
        assert!(
            !super::choices(&mut kit.db, id, "which_fits")
                .await
                .is_empty()
        );
        assert_eq!(run(&kit, 2).await, [Ok(())]);
        assert_eq!(photos(&kit).await, 1);
        assert_eq!(kit.deleted(), [url]);
        assert_eq!(send(&mut kit, "Not sure", 3).await, [UNSURE]);
        finish(&mut kit, id, 4).await;
    }
}

/// Exact marker rows (IDs, timestamps and job IDs included) and not-covered notice payloads.
async fn snapshot(
    db: &mut PgConnection,
    id: Uuid,
) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
    let markers = sqlx::query_scalar(
        "SELECT to_jsonb(a) FROM intake.intake_answer a WHERE conversation_id=$1 \
         AND (question_id LIKE 'job.%' OR question_id LIKE 'job_type.%' OR question_id LIKE 'job_set%' \
         OR question_id LIKE 'fit_unsure.%' OR question_id LIKE 'job_unsure.%' \
         OR question_id LIKE 'coverage_done.%' \
         OR question_id IN ('trade_check','which_fits','how_soon')) ORDER BY id",
    );
    let markers = markers.bind(id).fetch_all(&mut *db).await.expect("markers");
    let sql =
        "SELECT payload FROM core.task WHERE kind=$1 AND payload->>'conversation'=$2 ORDER BY id";
    let tasks = sqlx::query_scalar(sql)
        .bind(NOT_COVERED_KIND)
        .bind(id.to_string());
    (markers, tasks.fetch_all(db).await.expect("notices"))
}

/// Writes one marker row, ordering the declared second trade independently of the keyword
/// matcher; the request, ZIP, command, coverage and clarification still use the public entries.
async fn marker(db: &mut PgConnection, id: Uuid, question: &str, choice: &str, minute: i64) {
    sqlx::query(
        "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) \
         VALUES ($1, $2, $3, to_timestamp($4))",
    )
    .bind(id)
    .bind(question)
    .bind(choice)
    .bind(at(minute).as_second())
    .execute(db)
    .await
    .expect("marker");
}

/// Records the second trade reading: handyman (door repair) after HVAC, or HVAC after the door.
async fn second_reading(db: &mut PgConnection, id: Uuid, hvac_first: bool) {
    let other = if hvac_first {
        "handyman"
    } else {
        "hvac_repair"
    };
    marker(db, id, "trade_reading", other, 4).await;
    if hvac_first {
        marker(db, id, "job_type.handyman", "door_repair", 4).await;
    }
}

const DOOR_WORDS: &str = "my front door is sticking badly";
/// Two-job orders: HVAC first or the door first, the ALSO/TAMBIÉN command before or after ZIP.
const ORDERS: [(bool, bool, &str); 4] = [
    (true, true, "ALSO"),
    (true, false, "TAMBIÉN"),
    (false, true, "TAMBIÉN"),
    (false, false, "ALSO"),
];

/// A public entry: a carrier text, or a page turn that also leaves her outbox untouched.
#[derive(Clone, Copy)]
enum Channel {
    Sms(u128),
    Web((Uuid, Uuid, Uuid)),
}

impl Channel {
    /// Sends `words` at `minute`; the reply templates.
    async fn send(self, db: &mut PgConnection, words: &str, minute: i64) -> Vec<String> {
        match self {
            Self::Sms(c) => sent(db, c, words, minute)
                .await
                .into_iter()
                .map(str::to_owned)
                .collect(),
            Self::Web(ids) => {
                let sql = "SELECT count(*) FROM messaging.outbox \
                           WHERE recipient_kind='homeowner' AND recipient_id=$1";
                let before = count(db, sql, ids.2).await;
                let got = page(db, ids, words, minute).await;
                assert_eq!(count(db, sql, ids.2).await, before);
                templates(&got).into_iter().map(str::to_owned).collect()
            }
        }
    }
}

/// The number of `template` replies in `got`.
fn times(got: &[String], template: &str) -> usize {
    got.iter().filter(|t| *t == template).count()
}

/// HVAC first: its clarification is the earliest open question, so it finishes both jobs.
async fn hvac_first(db: &mut PgConnection, channel: Channel, id: Uuid, early: bool, command: &str) {
    assert_eq!(channel.send(db, "Not sure", 7).await, [UNSURE]);
    if !early {
        channel.send(db, command, 8).await;
    }
    assert!(choices(db, id, "coverage_done.handyman").await.is_empty());
    let got = channel.send(db, "AC not cooling", 9).await;
    assert_eq!(got.first().map(String::as_str), Some(COUNT_ONE_TEMPLATE));
    assert_eq!(times(&got, COUNT_ONE_TEMPLATE), 2);
    assert_eq!(choices(db, id, "coverage_done.handyman").await, ["told"]);
}

/// Door first: the later HVAC wait is clarified only once the earlier job's questions are done.
async fn door_first(
    db: &mut PgConnection,
    channel: Channel,
    id: Uuid,
    zip: &[String],
    command: Option<&str>,
) {
    assert_eq!(zip.first().map(String::as_str), Some(COUNT_ONE_TEMPLATE));
    let asked = match command {
        Some(command) => channel.send(db, command, 7).await,
        None => zip.to_vec(),
    };
    assert_eq!(times(&asked, UNSURE), 1);
    assert_eq!(choices(db, id, "job_unsure.hvac_repair").await, ["waiting"]);
    let before = choices(db, id, "job_type.hvac_repair").await;
    let got = channel.send(db, "AC not cooling", 9).await;
    assert_eq!(times(&got, COUNT_ONE_TEMPLATE), 0);
    assert_eq!(choices(db, id, "job_type.hvac_repair").await, before);
    finish_earlier_question(db, channel, id).await;
}

/// D-6325 L01: one two-job order over `channel`, ending with both jobs linked and one notice.
async fn two_job_case(
    db: &mut PgConnection,
    channel: Channel,
    id: Uuid,
    (hvac, early, command): (bool, bool, &str),
) {
    second_reading(db, id, hvac).await;
    if early {
        assert_eq!(channel.send(db, command, 5).await, [ZIP_QUESTION_TEMPLATE]);
        assert_eq!(count(db, LINKS, id).await, 2);
    }
    let zip = channel.send(db, HOME_ZIP, 6).await;
    if hvac {
        assert_eq!(zip, [WHICH_FITS_TEMPLATE]);
        hvac_first(db, channel, id, early, command).await;
    } else {
        door_first(db, channel, id, &zip, (!early).then_some(command)).await;
    }
    assert_eq!(count(db, LINKS, id).await, 2);
    notice(db, id).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sms_two_job_precedence(mut db: Db) {
    setup(&mut db, &[(None, PART), (Some(COOLING), AC)]).await;
    for (n, order) in (1..).zip(ORDERS) {
        let c = 0x0555_0900 + n;
        sent(&mut db, c, if order.0 { HVAC } else { DOOR_WORDS }, 0).await;
        let id = request(&mut db, c).await;
        two_job_case(&mut db, Channel::Sms(c), id, order).await;
    }
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn web_two_job_precedence(mut db: Db) {
    setup(&mut db, &[(None, PART), (Some(COOLING), AC)]).await;
    for (n, order) in (61..).zip(ORDERS) {
        let ids = web_request(&mut db, n, if order.0 { HVAC } else { DOOR_WORDS }).await;
        two_job_case(&mut db, Channel::Web(ids), ids.1, order).await;
    }
}

/// Isolates precedence at the closed-card seam (T860 owns page-card presentation): the first
/// job's address and card markers are planted, and the clarification still enters publicly.
async fn finish_earlier_question(db: &mut PgConnection, channel: Channel, id: Uuid) {
    let job: Uuid = sqlx::query_scalar("SELECT job_id FROM intake.conversation WHERE id=$1")
        .bind(id)
        .fetch_one(&mut *db)
        .await
        .expect("first job");
    marker(db, id, "address_contact", "stored", 10).await;
    marker(db, id, &format!("card.{}", job.simple()), "sent", 11).await;
    let got = channel.send(db, "AC not cooling", 12).await;
    assert_eq!(got, [COUNT_ONE_TEMPLATE]);
    assert_eq!(
        choices(db, id, "job_type.hvac_repair").await,
        ["ac_not_cooling"]
    );
    assert_eq!(choices(db, id, "coverage_done.hvac_repair").await, ["told"]);
    let rows = "SELECT count(*) FROM intake.intake_answer WHERE conversation_id=$1 \
                AND question_id='coverage_done.hvac_repair'";
    assert_eq!(count(db, rows, id).await, 1);
}

/// D-4488: the TD-INT-45 fixture plants the split offer, because the fake business set cannot
/// make `Coverage::Split`; this checks the next-turn order from that offer: SPLIT opens the
/// second job without answering ZIP and with no premature `job_unsure`.
async fn split_precedence(db: &mut PgConnection, channel: Channel, id: Uuid) {
    second_reading(db, id, false).await;
    marker(db, id, "split_offer", "hvac_repair", 5).await;
    assert!(choices(db, id, "job_unsure.hvac_repair").await.is_empty());
    let before_zip = choices(db, id, "zip").await;
    assert_eq!(channel.send(db, "SPLIT", 6).await, [ZIP_QUESTION_TEMPLATE]);
    assert_eq!(
        choices(db, id, "zip").await,
        before_zip,
        "SPLIT does not answer ZIP"
    );
    assert_eq!(count(db, LINKS, id).await, 2);
    assert!(choices(db, id, "job_unsure.hvac_repair").await.is_empty());
    let zip = channel.send(db, HOME_ZIP, 7).await;
    assert_eq!(zip.first().map(String::as_str), Some(COUNT_ONE_TEMPLATE));
    assert_eq!(times(&zip, UNSURE), 1);
    assert_eq!(choices(db, id, "job_unsure.hvac_repair").await, ["waiting"]);
    notice(db, id).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sms_split_before_wait(mut db: Db) {
    setup(&mut db, &[(None, PART), (Some(COOLING), AC)]).await;
    let c = 0x0555_0951;
    sent(&mut db, c, DOOR_WORDS, 0).await;
    let id = request(&mut db, c).await;
    split_precedence(&mut db, Channel::Sms(c), id).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn web_split_before_wait(mut db: Db) {
    setup(&mut db, &[(None, PART), (Some(COOLING), AC)]).await;
    let ids = web_request(&mut db, 65, DOOR_WORDS).await;
    split_precedence(&mut db, Channel::Web(ids), ids.1).await;
}

/// INT-032: a non-command page turn after the offer consumes it, just as a carrier reply does.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn web_split_after_intervening_turn_opens_nothing(mut db: Db) {
    setup(&mut db, &[(None, PART), (Some(COOLING), AC)]).await;
    let ids = web_request(&mut db, 66, DOOR_WORDS).await;
    let id = ids.1;
    second_reading(&mut db, id, false).await;
    marker(&mut db, id, "split_offer", "hvac_repair", 5).await;
    let channel = Channel::Web(ids);
    channel.send(&mut db, "not a ZIP", 6).await;
    channel.send(&mut db, "SPLIT", 7).await;
    assert_eq!(count(&mut db, LINKS, id).await, 1);
    assert!(
        choices(&mut db, id, "job_unsure.hvac_repair")
            .await
            .is_empty()
    );
}
