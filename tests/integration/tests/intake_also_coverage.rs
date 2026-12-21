//! T760 / INT-032, INT-017; D-4360, D-4777, D-5670. No assigned new TD row;
//! TD-INT-54 existing behavior pinned. Real SMS entry and PostgreSQL; fake data only.
use askhava_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use askhava_catalog::api::load_embedded;
use askhava_intake::api::rules::{Inbound, Settings};
use askhava_intake::api::{
    COUNT_MANY_TEMPLATE, COUNT_ONE_TEMPLATE, Handled, JobStart, NOT_COVERED_KIND,
    NOT_COVERED_TEMPLATE, Opened, PEST_CONTROL, PEST_OFF_TEMPLATE, RawReply, Reply, Request,
    Routing, TextIn, ZIP_QUESTION_TEMPLATE, begin_job, receive_raw_reply, recruiting_demand,
    tell_coverage,
};
use askhava_integration::set_app_role;
use askhava_jobs::api::{JobStatus, current, move_to};
use askhava_licensing::api::import_city_list;
use askhava_ops::api::Actor;
use askhava_privacy::api::Vault;
use askhava_quotes::api::Coverage;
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
fn message(contact: u128, words: &str, minute: i64) -> TextIn<'_> {
    TextIn {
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
    }
}

/// `words` from fake contact `contact` at `minute`, through the route's entry; the templates
/// queued, in order.
async fn sent(db: &mut PgConnection, contact: u128, words: &str, minute: i64) -> Vec<&'static str> {
    let msg = message(contact, words, minute);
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
    assert_eq!(status.status.code(), "not_covered");
    let demand = recruiting_demand(&mut db, id).await.expect("coverage gap");
    assert_eq!(demand.len(), 1);
    assert_eq!(demand[0].trade, "plumbing_repair");
    sent(&mut db, contact, "2", 3).await;
    assert_eq!(coverage_count(&mut db, contact).await, 2);
}

/// L-1792, LIC-018, LIC-012, OPS-041: neither a prohibited service nor switched-off
/// pest control is a gap the owner could fill by recruiting more businesses.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn policy_refusals_keep_the_first_job_live_without_recruiting(mut db: Db) {
    let contact = 0x0555_0764;
    setup(&mut db).await;
    businesses(&mut db).await;
    let words = "the front door sticks and I need home watch to collect rent";
    sent(&mut db, contact, words, 0).await;
    let id = request(&mut db, contact).await;
    sent(&mut db, contact, "ALSO", 1).await;
    let first = linked(&mut db, id, "job.handyman.none").await;
    let watch = linked(&mut db, id, "job.home_watch.none").await;
    let pest = add_switched_off_pest(&mut db, id).await;
    let zip = sent(&mut db, contact, HOME_ZIP, 3).await;
    assert_eq!(count(&zip, COUNT_MANY_TEMPLATE), 1);
    assert_eq!(count(&zip, NOT_COVERED_TEMPLATE), 1);
    assert_eq!(count(&zip, PEST_OFF_TEMPLATE), 1);
    let original = current(&mut db, first).await.expect("first job");
    assert!(!original.status.is_final());
    assert_eq!(links(&mut db, id).await.len(), 3);
    for (job, status, template) in [
        (watch, "not_covered", NOT_COVERED_TEMPLATE),
        (pest, "closed_early", PEST_OFF_TEMPLATE),
    ] {
        assert_eq!(
            current(&mut db, job).await.expect("job").status.code(),
            status
        );
        let ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT subject_ids FROM messaging.outbox WHERE recipient_id = $1 AND template_id = $2",
        )
        .bind(Uuid::from_u128(contact))
        .bind(template)
        .fetch_one(&mut *db)
        .await
        .expect("linked reply");
        assert!(ids.contains(&id) && ids.contains(&job));
    }
    assert_no_recruiting(&mut db, id).await;
}

/// OPS-041: neither the owner report nor the email task should gain an entry.
async fn assert_no_recruiting(db: &mut PgConnection, id: Uuid) {
    let rows = recruiting_demand(db, id).await.expect("demand");
    assert!(rows.is_empty());
    let tasks: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(NOT_COVERED_KIND)
        .fetch_one(db)
        .await
        .expect("tasks");
    assert_eq!(tasks, 0);
}

/// Add a linked pest job before the ZIP check and switch its category off.
async fn add_switched_off_pest(db: &mut PgConnection, conversation: Uuid) -> Uuid {
    let start = JobStart {
        conversation,
        words: "scorpions in the house",
        emergency: false,
        trade: PEST_CONTROL,
        at: at(2),
    };
    let Opened::Created(pest) = begin_job(db, &start).await.expect("pest job") else {
        panic!("expected new pest job")
    };
    sqlx::query("RESET ROLE")
        .execute(&mut *db)
        .await
        .expect("owner role");
    let owner = Actor::Owner(Uuid::from_u128(0x0e1));
    askhava_catalog::api::set_category_enabled(db, PEST_CONTROL, false, owner)
        .await
        .expect("switched off");
    set_app_role(db).await.expect("app role");
    pest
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
        assert_eq!(status.status.code(), "not_covered");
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

/// INT-017: call the public coverage boundary without an outer transaction.
async fn uncovered(
    db: &mut PgConnection,
    conversation: Uuid,
    job: Uuid,
    trade: &str,
    msg: &TextIn<'_>,
) -> bool {
    let request = Request {
        town: TOWN,
        area: &[TOWN],
        trade,
        trade_open: true,
        words: msg.inbound.words,
        move_states: None,
        job_types: &[],
    };
    let routing = Routing {
        conversation,
        msg,
        language: askhava_messaging::api::Language::En,
        spanish_on: false,
        label: trade,
        job_type: None,
    };
    let args = (&request, Coverage::NotCovered, job);
    tell_coverage(db, &secret(), args, &routing)
        .await
        .expect("coverage")
        .is_some()
}

/// Commit the competing change only when coverage is blocked on it.
async fn release_after_wait(mut tx: sqlx::Transaction<'_, sqlx::Postgres>, waiter: i32) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let blocked: bool =
                sqlx::query_scalar("SELECT pg_backend_pid() = ANY(pg_blocking_pids($1))")
                    .bind(waiter)
                    .fetch_one(&mut *tx)
                    .await
                    .expect("lock wait");
            if blocked {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("coverage waited for the other transaction");
    tx.commit().await.expect("release");
}

async fn backend(db: &mut PgConnection) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(db)
        .await
        .expect("pid")
}

/// L-1865: the target reaches a final status after the coverage call starts.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn coverage_losing_to_a_final_move_has_no_effects(pool: sqlx::PgPool) {
    let contact = 0x0555_0765;
    let mut db = pool.acquire().await.expect("db");
    let id = before_zip(&mut db, contact).await;
    let job = linked(&mut db, id, "job.plumbing_repair.none").await;
    let waiter = backend(&mut db).await;
    let mut tx = pool.begin().await.expect("begin");
    let step = (JobStatus::Intake, JobStatus::Cancelled);
    move_to(&mut tx, job, step, at(2), Actor::System)
        .await
        .expect("cancel")
        .applied()
        .expect("moved");
    let msg = message(contact, HOME_ZIP, 3);
    let (sent, ()) = tokio::join!(
        uncovered(&mut db, id, job, "plumbing_repair", &msg),
        release_after_wait(tx, waiter),
    );
    assert!(!sent);
    assert_no_recruiting(&mut db, id).await;
    assert_eq!(coverage_count(&mut db, contact).await, 0);
    let audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.audit_log WHERE subject_id = $1 AND action = 'intake.not_covered'",
    )
    .bind(id)
    .fetch_one(&mut *db)
    .await
    .expect("audit");
    assert_eq!(audits, 0);
}

/// L-1865, INT-032: two sibling decisions must agree which one closes the request.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn concurrent_coverage_closes_the_last_sibling_once(pool: sqlx::PgPool) {
    let contact = 0x0555_0766;
    let mut db = pool.acquire().await.expect("db");
    let id = before_zip(&mut db, contact).await;
    let first = linked(&mut db, id, "job.handyman.none").await;
    let second = linked(&mut db, id, "job.plumbing_repair.none").await;
    let waiter = backend(&mut db).await;
    let mut tx = pool.begin().await.expect("begin");
    let a = message(contact, HOME_ZIP, 2);
    let b = message(contact, HOME_ZIP, 3);
    assert!(uncovered(&mut tx, id, first, "handyman", &a).await);
    let (sent, ()) = tokio::join!(
        uncovered(&mut db, id, second, "plumbing_repair", &b),
        release_after_wait(tx, waiter),
    );
    assert!(sent);
    let closed: bool =
        sqlx::query_scalar("SELECT closed_at IS NOT NULL FROM intake.conversation WHERE id = $1")
            .bind(id)
            .fetch_one(&mut *db)
            .await
            .expect("conversation");
    assert!(closed);
    assert!(!uncovered(&mut db, id, second, "plumbing_repair", &b).await);
    let demand = recruiting_demand(&mut db, id).await.expect("demand");
    assert_eq!(demand.len(), 2);
    assert_eq!(coverage_count(&mut db, contact).await, 2);
}

/// L-1862: begin_job has linked a sibling but has not committed. A standalone
/// whole-request refusal must wait before listing links and include that sibling.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn whole_request_closure_includes_a_job_committed_while_waiting(pool: sqlx::PgPool) {
    use askhava_intake::api::{Outcome, apply_routing, route};

    let contact = 0x0555_0767;
    let mut db = pool.acquire().await.expect("db");
    let conversation = before_zip(&mut db, contact).await;
    let original = linked(&mut db, conversation, "job.handyman.none").await;
    let waiter = backend(&mut db).await;
    let mut tx = pool.begin().await.expect("begin");
    let start = JobStart {
        conversation,
        words: "the electrical outlet is broken",
        emergency: false,
        trade: "electrical",
        at: at(2),
    };
    let Opened::Created(sibling) = begin_job(&mut tx, &start).await.expect("sibling") else {
        panic!("expected a new sibling");
    };
    let msg = message(contact, "needles", 3);
    let request = Request {
        town: "needles",
        area: &[TOWN],
        trade: "handyman",
        trade_open: true,
        words: msg.inbound.words,
        move_states: None,
        job_types: &[],
    };
    let outcome = route(&request);
    assert_eq!(outcome, Outcome::OutOfArea);
    let routing = Routing {
        conversation,
        msg: &msg,
        language: askhava_messaging::api::Language::En,
        spanish_on: false,
        label: "handyman",
        job_type: None,
    };
    let key = secret();
    let (reply, ()) = tokio::join!(
        apply_routing(&mut db, &key, (&request, outcome), &routing),
        release_after_wait(tx, waiter),
    );
    assert!(reply.expect("apply").is_some());
    for job in [original, sibling] {
        let moved = current(&mut db, job).await.expect("job");
        assert_eq!(moved.status.code(), "closed_early");
    }
    assert_eq!(
        begin_job(&mut db, &start).await.expect("closed"),
        Opened::Refused
    );
}
