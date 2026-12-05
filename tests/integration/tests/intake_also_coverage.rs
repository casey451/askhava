//! T760 / INT-032, INT-017; D-4360, D-4777, D-5670. No assigned new TD row;
//! TD-INT-54 existing behavior pinned. Real SMS entry and PostgreSQL; fake data only.
use askhava_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use askhava_catalog::api::load_embedded;
use askhava_intake::api::rules::{Inbound, Settings};
use askhava_intake::api::{
    COUNT_MANY_TEMPLATE, COUNT_ONE_TEMPLATE, Handled, JobStart, NOT_COVERED_TEMPLATE, Opened,
    RawReply, Reply, TextIn, ZIP_QUESTION_TEMPLATE, begin_job, receive_raw_reply,
};
use askhava_integration::set_app_role;
use askhava_licensing::api::import_city_list;
use askhava_ops::api::Actor;
use askhava_privacy::api::Vault;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff::civil::date;
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;
use std::collections::BTreeSet;
type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;
const TOWN: &str = "lake_havasu_city";
/// A Lake Havasu City ZIP (INT-048).
const HOME_ZIP: &str = "86403";
/// A first text naming two trades, `handyman` first, then `plumbing_repair`.
const TWO_TRADES: &str = "the front door sticks and the toilet runs";
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7171,Sample Fixit One LLC,,,2019-03-04\nCL-7172,Sample Fixit Two LLC,,,2019-03-04\n";
const NAMES: [&str; 2] = ["One", "Two"];
/// Request `id`'s job links, by name.
const LINKS: &str = "SELECT question_id FROM intake.intake_answer WHERE conversation_id = $1 \
                     AND question_id LIKE 'job.%' ORDER BY question_id";
/// Fake idempotency secret.
fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key".to_owned())
}
/// Fake vault keys.
fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://askhava_app@db.invalid/askhava".to_owned());
    Vault::new(&key(0x73), &key(0x74), &url).expect("vault")
}
/// Fixed fixture clock.
fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_793_000_000 + minute * 60).expect("time")
}
/// `words` from fake contact `contact` at `minute`, through the route's entry; the templates
/// queued, in order.
async fn sent(db: &mut PgConnection, contact: u128, words: &str, minute: i64) -> Vec<&'static str> {
    let msg = TextIn {
        inbox_id: Uuid::from_u128(0x73_0000 + contact * 100 + minute.unsigned_abs() as u128),
        contact: Uuid::from_u128(contact),
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    };
    let raw = SecretString::from(words.to_owned());
    let vault = vault();
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    let reply = receive_raw_reply(db, &secret(), (&msg, keys), (Settings::default(), &[])).await;
    match reply.expect("reply") {
        Reply::Handled(Handled { texts, .. }) | Reply::NameAddress(_, Handled { texts, .. }) => {
            texts.iter().map(|q| q.template).collect()
        }
        _ => panic!("expected handled reply"),
    }
}
/// The catalog and the fake city list; then the app role.
async fn setup(db: &mut PgConnection) {
    load_embedded(db).await.expect("catalog");
    import_city_list(db, date(2026, 11, 1), CITY)
        .await
        .expect("city list");
    set_app_role(db).await.expect("SET ROLE askhava_app");
}
/// The `n`th (0 or 1) active, welcomed handyman business serving the town, ticking door repair.
async fn business(db: &mut PgConnection, n: usize) {
    let b = create(db, false, at(0)).await.expect("business");
    sqlx::query(
        "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
         VALUES ($1, $2, now(), ARRAY['handyman'])",
    )
    .bind(b)
    .bind(Uuid::from_u128(0x7600_1000 + n as u128))
    .execute(&mut *db)
    .await
    .expect("signed up as a handyman");
    add_owner(db, b, Uuid::from_u128(0x7600_2000 + n as u128), at(0))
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
    let name = format!("Sample Fixit {} LLC", NAMES[n]);
    save_business_name(db, b, (&name, None), None)
        .await
        .expect("name");
    let actor = Actor::Business(b);
    set_towns(db, b, &[TOWN], actor).await.expect("towns");
    let choice = JobTypeChoice::new("handyman", "door repair");
    let allowed: BTreeSet<_> = [choice.clone()].into();
    set_job_types(db, b, &[choice], &allowed, actor)
        .await
        .expect("job types");
}
/// Both handyman businesses.
async fn businesses(db: &mut PgConnection) {
    business(db, 0).await;
    business(db, 1).await;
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
/// Request `id`'s job links, by name.
async fn links(db: &mut PgConnection, id: Uuid) -> Vec<String> {
    let rows = sqlx::query_scalar(LINKS).bind(id).fetch_all(db).await;
    rows.expect("links")
}
/// The job ID of request `id`'s job link `name`.
async fn linked(db: &mut PgConnection, id: Uuid, name: &str) -> Uuid {
    let choice: String = sqlx::query_scalar(
        "SELECT choice FROM intake.intake_answer WHERE conversation_id = $1 AND question_id = $2",
    )
    .bind(id)
    .bind(name)
    .fetch_one(db)
    .await
    .expect("link");
    Uuid::parse_str(&choice).expect("job ID")
}
/// Count all coverage lines actually queued to this contact.
async fn coverage_count(db: &mut PgConnection, contact: u128) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1 AND template_id IN ('coverage_count_many', 'coverage_count_one', 'not_covered', 'split_offer')")
        .bind(Uuid::from_u128(contact)).fetch_one(db).await.expect("coverage count")
}
/// Count occurrences of a reply template in one turn.
fn count(texts: &[&str], template: &str) -> usize {
    texts.iter().filter(|&&t| t == template).count()
}
/// Open the ordinary ALSO path before ZIP, retaining the real dispatcher entry.
async fn before_zip(db: &mut PgConnection, contact: u128) -> Uuid {
    setup(db).await;
    businesses(db).await;
    sent(db, contact, TWO_TRADES, 0).await;
    let id = request(db, contact).await;
    assert_eq!(sent(db, contact, "ALSO", 1).await, [ZIP_QUESTION_TEMPLATE]);
    assert_eq!(
        links(db, id).await,
        ["job.handyman.none", "job.plumbing_repair.none"]
    );
    assert_eq!(coverage_count(db, contact).await, 0);
    id
}
/// T760: preserve the two-job behavior; coverage is told on the ZIP turn, not before.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn also_before_zip_gets_coverage_once(mut db: Db) {
    let contact = 0x0555_0760;
    let id = before_zip(&mut db, contact).await;
    let zip = sent(&mut db, contact, HOME_ZIP, 2).await;
    assert_eq!(
        zip.get(..2),
        Some(&[COUNT_MANY_TEMPLATE, NOT_COVERED_TEMPLATE][..])
    );
    assert_eq!(coverage_count(&mut db, contact).await, 2);
    let second = linked(&mut db, id, "job.plumbing_repair.none").await;
    let status = askhava_jobs::api::current(&mut db, second)
        .await
        .expect("second job");
    assert_eq!(status.status, askhava_jobs::api::JobStatus::NotCovered);
    sent(&mut db, contact, "2", 3).await;
    assert_eq!(coverage_count(&mut db, contact).await, 2);
}
/// T760/D-5670: a linked third pre-ZIP job outside place.trades[1] must also be checked.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn linked_job_outside_tell_also_gets_coverage(mut db: Db) {
    let contact = 0x0555_0761;
    let id = before_zip(&mut db, contact).await;
    let opened = begin_job(
        &mut db,
        &JobStart {
            conversation: id,
            words: "the electrical outlet is broken",
            emergency: false,
            trade: "electrical",
            at: at(2),
        },
    )
    .await
    .expect("open third linked job");
    let Opened::Created(third) = opened else {
        panic!("third job must be new")
    };
    assert_eq!(links(&mut db, id).await.len(), 3);
    assert_eq!(coverage_count(&mut db, contact).await, 0);
    let zip = sent(&mut db, contact, HOME_ZIP, 3).await;
    assert_eq!(count(&zip, COUNT_MANY_TEMPLATE), 1);
    assert_eq!(
        count(&zip, NOT_COVERED_TEMPLATE),
        2,
        "both uncovered trades get their own line"
    );
    let second = linked(&mut db, id, "job.plumbing_repair.none").await;
    for job in [second, third] {
        let status = askhava_jobs::api::current(&mut db, job)
            .await
            .expect("linked job");
        assert_eq!(status.status, askhava_jobs::api::JobStatus::NotCovered);
    }
    let demand: i64 = sqlx::query_scalar("SELECT count(*) FROM intake.recruiting_demand WHERE conversation_id = $1 AND trade = 'electrical'")
        .bind(id).fetch_one(&mut *db).await.expect("third trade demand");
    assert_eq!(demand, 1);
    assert_eq!(coverage_count(&mut db, contact).await, 3);
    distinct_coverage_subjects(&mut db, contact, id, [second, third]).await;
    sent(&mut db, contact, HOME_ZIP, 3).await;
    assert_eq!(coverage_count(&mut db, contact).await, 3);
    sent(&mut db, contact, "2", 4).await;
    assert_eq!(coverage_count(&mut db, contact).await, 3);
}
/// Check that each uncovered job has its own durable outbox subject.
async fn distinct_coverage_subjects(
    db: &mut PgConnection,
    contact: u128,
    id: Uuid,
    jobs: [Uuid; 2],
) {
    let subjects: Vec<Vec<Uuid>> = sqlx::query_scalar(
        "SELECT subject_ids FROM messaging.outbox WHERE recipient_id = $1 AND template_id = 'not_covered'",
    )
    .bind(Uuid::from_u128(contact))
    .fetch_all(db)
    .await
    .expect("coverage subjects");
    let inbox = Uuid::from_u128(0x73_0000 + contact * 100 + 3);
    assert_eq!(subjects.len(), 2);
    for job in jobs {
        assert_eq!(
            subjects
                .iter()
                .filter(|ids| {
                    ids.len() == 3
                        && ids.contains(&id)
                        && ids.contains(&inbox)
                        && ids.contains(&job)
                })
                .count(),
            1
        );
    }
}

/// T760/D-6464: when the first job's check closes the request through `routing::apply_with`
/// (handyman switched off between ALSO and the ZIP, LIC-003, so its route is `TradeNotOpen`),
/// the linked ALSO job gets no coverage line: one refusal, every linked job out of intake.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn first_job_close_tells_linked_jobs_nothing(mut db: Db) {
    let contact = 0x0555_0763;
    let id = before_zip(&mut db, contact).await;
    let mut jobs = Vec::new();
    for name in ["job.handyman.none", "job.plumbing_repair.none"] {
        jobs.push(linked(&mut db, id, name).await);
    }
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner role");
    let owner = Actor::Owner(Uuid::from_u128(0x0e1));
    askhava_catalog::api::set_category_enabled(&mut db, "handyman", false, owner)
        .await
        .expect("switched off");
    set_app_role(&mut db).await.expect("SET ROLE askhava_app");
    let zip = sent(&mut db, contact, HOME_ZIP, 2).await;
    assert_eq!(zip, [NOT_COVERED_TEMPLATE]);
    assert_eq!(coverage_count(&mut db, contact).await, 1);
    for job in jobs {
        let status = askhava_jobs::api::current(&mut db, job).await.expect("job");
        assert!(status.status.is_final(), "every linked job left intake");
    }
    sent(&mut db, contact, "2", 3).await;
    assert_eq!(coverage_count(&mut db, contact).await, 1);
}

/// T760: an already checked live job never gets another line on a later answer.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn already_checked_live_job_is_not_told_again(mut db: Db) {
    let contact = 0x0555_0762;
    let id = before_zip(&mut db, contact).await;
    let first = linked(&mut db, id, "job.handyman.none").await;
    let zip = sent(&mut db, contact, HOME_ZIP, 2).await;
    assert_eq!(count(&zip, COUNT_MANY_TEMPLATE), 1);
    assert_eq!(coverage_count(&mut db, contact).await, 2);
    let status = askhava_jobs::api::current(&mut db, first)
        .await
        .expect("first job");
    assert!(!status.status.is_final());
    for (minute, words) in [(3, "2"), (4, "door repair"), (5, "1")] {
        let texts = sent(&mut db, contact, words, minute).await;
        assert_eq!(
            count(&texts, COUNT_MANY_TEMPLATE)
                + count(&texts, COUNT_ONE_TEMPLATE)
                + count(&texts, NOT_COVERED_TEMPLATE),
            0
        );
    }
    assert_eq!(coverage_count(&mut db, contact).await, 2);
}
