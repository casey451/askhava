//! Portal pages read their lists in a fixed number of statements, however many rows they show.
//! Requirements: PRIV-031, OPS-005, OPS-030, OPS-031, OPS-036, JOB-016, BIZ-033, SEC-047.
//! Decisions: D-7660.
//!
//! Each page is read for a few rows and for many, each time on its own connection, whose executed
//! statements are counted (`laftly_integration::executed`); what it shows is checked row by row,
//! in order, with an empty list and with a row that is missing or gone. The owner's session proof
//! and two of the routes come from the composition root, so `app/server/src/lib.rs` is compiled in
//! place, as `problem_complaint.rs` does. Every ID, word, address and number is fake.

use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_businesses::api::{Roles, add_member, add_owner, create as create_business};
use laftly_core::api::{ManualClock, OwnerFlagLimits};
use laftly_integration::{executed, one_connection};
use laftly_jobs::api::{PROBLEM_ALERT, PROBLEM_SAFETY_ALERT};
use laftly_portals::api::{
    BUSINESS_SESSION_LIFE, CookieJar, DigestInputs, OWNER_HELP_ROUTE, OwnerAuth, Realm,
    SecondFactor, bootstrap_owner, owner_digest_view, owner_flags, owner_help_routes,
    owner_sign_in, problem_reports, start_session,
};
use laftly_privacy::api::{OwnerSessionProof, Vault, mailbox_for};
use secrecy::SecretString;
use sha1::Sha1;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tower::ServiceExt;

/// The composition root, `app/server/src/lib.rs`, with its modules, compiled into this test crate
/// for its `session_minter` and `build_router` only.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the session minter and the router are used")]
mod server;
use server::*;

/// Rows on the short list and on the long one.
const FEW: usize = 2;
const MANY: usize = 25;

fn id(group: u128, n: usize) -> Uuid {
    Uuid::from_u128((group << 64) + n as u128 + 1)
}

fn hours(n: usize) -> SignedDuration {
    SignedDuration::from_hours(i64::try_from(n).expect("hours"))
}

fn mins(n: usize) -> SignedDuration {
    SignedDuration::from_mins(i64::try_from(n).expect("minutes"))
}

fn proof() -> OwnerSessionProof {
    session_minter().owner(id(0x7660, 0))
}

/// Runs one seeding statement with an ID, a second ID, a text and a time.
async fn seed(
    db: &mut PgConnection,
    sql: &'static str,
    (a, b, text, at): (Uuid, Uuid, &str, Timestamp),
) {
    let query = sqlx::query(sql).bind(a).bind(b).bind(text);
    query
        .bind(at.to_sqlx())
        .execute(db)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

/// Job `n` of `group`, created at `at`, with the job number `number`.
async fn job(db: &mut PgConnection, (group, n): (u128, usize), number: usize, at: Timestamp) {
    let row = "INSERT INTO jobs.job (id, status, created_at, status_at, timer_from) \
        SELECT $1, 'connected', $4, $4, $4 WHERE $2::uuid IS NOT NULL AND $3::text IS NOT NULL";
    seed(db, row, (id(group, n), id(group, n), "", at)).await;
    let numbered = "INSERT INTO jobs.job_number (number, job_id, issued_at) \
        SELECT $3::bigint, $1, $4 WHERE $2::uuid IS NOT NULL";
    let number = number.to_string();
    seed(db, numbered, (id(group, n), id(group, n), &number, at)).await;
}

/// The status and body of a same-origin `GET` of `uri` under `jar`.
async fn get(app: &Router, uri: &str, jar: &CookieJar) -> String {
    let cookies: Vec<String> = (jar.iter())
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let request = Request::builder()
        .uri(uri)
        .header(header::HOST, "laftly.example")
        .header(header::COOKIE, cookies.join("; "))
        .header("sec-fetch-site", "same-origin")
        .body(Body::empty())
        .expect("request");
    let answer = app.clone().oneshot(request).await.expect("answer");
    let status = answer.status().as_u16();
    let bytes = to_bytes(answer.into_body(), 1 << 22).await.expect("body");
    let text = String::from_utf8(bytes.to_vec()).expect("utf8");
    assert_eq!(status, 200, "{uri}: {text}");
    text
}

const HOMEOWNER: u128 = 0x7661;
const REQUEST: u128 = 0x7662;
const JOB: u128 = 0x7663;
const LATER_JOB: u128 = 0x7664;

/// The day of fake request `n`.
fn asked_at(n: usize) -> Timestamp {
    let first: Timestamp = "2026-03-02T16:00:00Z".parse().expect("time");
    first + hours(n * 24)
}

/// One closed request `n` of contact `her` with its consent, job, two description texts, an answer
/// given twice and feedback, all hers. Every third job has no description and no feedback.
async fn her_request(db: &mut PgConnection, her: Uuid, n: usize) {
    let (request, own, at) = (id(REQUEST, n), id(JOB, n), asked_at(n));
    job(db, (JOB, n), 5000 + n, at).await;
    let language = if n % 2 == 1 { "es" } else { "en" };
    let opened = "INSERT INTO intake.conversation (id, homeowner_id, job_id, language, \
        first_inbox_id, consent_template, consent_sent_at, opened_at, closed_at) \
        SELECT $1, h.id, $2, $3, gen_random_uuid(), 'fake_consent', $4, $4, \
        $4 + interval '1 hour' FROM intake.homeowner h";
    seed(db, opened, (request, own, language, at)).await;
    let consent = "INSERT INTO intake.consent_record (homeowner_id, conversation_id, channel, \
        inbox_id, consent_version, consented_at) SELECT h.id, $1, 'sms', $2, $3, $4 \
        FROM intake.homeowner h";
    let version = format!("fake.v{n}");
    seed(db, consent, (request, her, &version, at + mins(1))).await;
    answered(db, (request, own), ("bank.fixture", "2"), at + mins(2)).await;
    answered(db, (request, own), ("bank.fixture", "1"), at + mins(3)).await;
    if n % 3 == 2 {
        return;
    }
    described(db, (request, own), (n, "second"), at + mins(9)).await;
    described(db, (request, own), (n, "first"), at + mins(4)).await;
    let feedback = "INSERT INTO jobs.feedback (job_id, body, share, received_at) \
        SELECT $1, $3, $2::uuid IS NULL, $4";
    let body = format!("Fake feedback {n}");
    seed(db, feedback, (own, own, &body, at + hours(30))).await;
}

async fn answered(
    db: &mut PgConnection,
    (request, job): (Uuid, Uuid),
    (question, choice): (&str, &str),
    at: Timestamp,
) {
    let sql = "INSERT INTO intake.intake_answer (conversation_id, question_id, choice, answered_at) \
        SELECT $1, split_part($3, '=', 1), split_part($3, '=', 2), $4 WHERE $2::uuid IS NOT NULL";
    let given = format!("{question}={choice}");
    seed(db, sql, (request, job, &given, at)).await;
}

async fn described(
    db: &mut PgConnection,
    (request, job): (Uuid, Uuid),
    (n, which): (usize, &str),
    at: Timestamp,
) {
    let sql = "INSERT INTO quotes.job_description (request_id, job_id, message_id, words, \
        recorded_at) VALUES ($1, $2, gen_random_uuid(), $3, $4)";
    let words = format!("Fake {which} text {n}");
    seed(db, sql, (request, job, &words, at)).await;
}

/// A homeowner with `requests` closed requests, the first of which later opened a second job.
async fn her_history(db: &mut PgConnection, requests: usize) -> Uuid {
    let her = id(HOMEOWNER, 0);
    let known = "INSERT INTO intake.homeowner (contact_id, created_at) \
        SELECT $1, $4 WHERE $2::uuid IS NOT NULL AND $3::text IS NOT NULL";
    seed(db, known, (her, her, "", asked_at(0))).await;
    for n in 0..requests {
        her_request(db, her, n).await;
    }
    let (request, later) = (id(REQUEST, 0), id(LATER_JOB, 0));
    job(db, (LATER_JOB, 0), 6000, asked_at(90)).await;
    let also = "INSERT INTO intake.request_job (conversation_id, job_id, opened_at) \
        SELECT $1, $2, $4 WHERE $3::text IS NOT NULL";
    seed(db, also, (request, later, "", asked_at(90))).await;
    let question = format!("bank.{}.fixture", later.simple());
    answered(db, (request, later), (&question, "4"), asked_at(90)).await;
    described(db, (request, later), (90, "later"), asked_at(90)).await;
    her
}

/// Her file through the served route on a connection of its own, and the statements it took.
async fn downloaded(pool: &PgPool, her: Uuid) -> (serde_json::Value, i64) {
    let mut db = pool.acquire().await.expect("db");
    let (day, now) = (hours(24), Timestamp::now());
    let session = (Realm::Homeowner, her);
    let jar = start_session(&mut db, CookieJar::new(), session, day, now).await;
    let one = one_connection(pool).await;
    let hooks: Hooks = (None, None, None, None);
    let app = build_router(one.clone(), Router::new(), RouterParts::from(hooks));
    let file = get(&app, "/h/my-data", &jar.expect("session")).await;
    let file = serde_json::from_str(&file).expect("a JSON file");
    (file, executed(&one, "%").await)
}

/// The words of `file`'s `section`, in file order.
fn words<'a>(file: &'a serde_json::Value, section: &str) -> Vec<&'a str> {
    let items = file[section].as_array().expect(section);
    (items.iter())
        .map(|i| i["words"].as_str().expect("words"))
        .collect()
}

/// PRIV-031, L-0307, L-0111: her download takes the same statements for 2 past requests as for
/// 25. Each request keeps its language, consent wording and order; each job its two texts oldest
/// first, its latest answer only and its feedback; a job with none has none, and a later job of
/// the same request its own answer.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn her_download_takes_a_fixed_number_of_statements(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let her = her_history(&mut db, FEW).await;
    let (short, few) = downloaded(&pool, her).await;
    assert_eq!(words(&short, "requests").len(), FEW);
    for n in FEW..MANY {
        her_request(&mut db, her, n).await;
    }
    let (file, many) = downloaded(&pool, her).await;
    let requests = words(&file, "requests");
    let consent = words(&file, "consent");
    assert_eq!((requests.len(), consent.len()), (MANY, MANY));
    for n in 0..MANY {
        let language = if n % 2 == 1 { "Spanish" } else { "English" };
        assert!(requests[n].contains(language), "{n}: {}", requests[n]);
        let version = format!("(wording fake.v{n})");
        assert!(consent[n].contains(&version), "{n}: {}", consent[n]);
    }
    let mut jobs = words(&file, "jobs");
    let mut feedback = words(&file, "feedback");
    let (mut told, mut said) = (Vec::new(), Vec::new());
    for n in (0..MANY).filter(|n| n % 3 != 2) {
        told.push(format!(
            "What you told us about the job: Fake first text {n} Fake second text {n}"
        ));
        said.push(format!(
            "Your feedback: Fake feedback {n} You did not tick the box to let us share it."
        ));
    }
    told.push("What you told us about the job: Fake later text 90".to_owned());
    for list in [&mut jobs, &mut feedback] {
        list.sort_unstable();
    }
    told.sort_unstable();
    said.sort_unstable();
    assert_eq!(jobs, told);
    assert_eq!(feedback, said);
    let answers = words(&file, "answers");
    let count = |option: &str| {
        let line = format!("What is it about? Your answer: {option}");
        answers.iter().filter(|a| **a == line).count()
    };
    assert_eq!(
        (count("Sink or faucet"), count("Water heater")),
        (MANY, 1),
        "{answers:?}"
    );
    assert_eq!(answers.len(), MANY + 1);
    assert_eq!(few, many, "statements for {FEW} and {MANY} requests");
}

const REPORTED: u128 = 0x7671;
const INBOX: u128 = 0x7672;
const FIRM: u128 = 0x7673;
const COMPLAINED: u128 = 0x7674;

/// PROBLEM report `n` at `at`: its job, kept words, check-in answer row, alert and, for an even
/// `n`, a paid pick of firm 0. Every fourth is a safety report.
async fn report(db: &mut PgConnection, n: usize, at: Timestamp) {
    job(db, (REPORTED, n), 7000 + n, at - hours(1)).await;
    let (job, inbox) = (id(REPORTED, n), id(INBOX, n));
    let kept = "INSERT INTO privacy.message_body (inbox_id, job_id, words, safety, created_at) \
        VALUES ($1, $2, $3, false, $4)";
    seed(db, kept, (inbox, job, &format!("Fake words {n}"), at)).await;
    let row = "INSERT INTO ops.audit_log (at, actor_kind, action, subject_kind, subject_id, field) \
        SELECT $4, 'system', 'jobs.check_in_answer', 'jobs.job', $1, $3 WHERE $2::uuid IS NOT NULL";
    seed(db, row, (job, job, "day3_problem", at)).await;
    let kind = if n % 4 == 3 {
        PROBLEM_SAFETY_ALERT
    } else {
        PROBLEM_ALERT
    };
    let alert = "INSERT INTO ops.alert (id, raised_at, kind, severity, subject_kind, subject_id) \
        VALUES ($1, $4, $3, 'normal', 'messaging.inbox', $2)";
    seed(db, alert, (job, inbox, kind, at)).await;
    if n.is_multiple_of(2) {
        let pick = "INSERT INTO picks.pick (job_id, business_id, quote_number, channel, status, \
            picked_at) VALUES ($1, $2, 1, 'page', $3, $4)";
        seed(db, pick, (job, id(FIRM, 0), "paid", at - mins(30))).await;
    }
}

/// Complaint `n` against firm 0 on the job of report `n`, listed for the digest at `at`; an even
/// one has the firm's reply.
async fn complaint(db: &mut PgConnection, n: usize, at: Timestamp) {
    let (own, job) = (id(COMPLAINED, n), id(REPORTED, n));
    let sql = "INSERT INTO businesses.complaint (id, business_id, job_id, kind, safety, \
        received_at, reply, replied_at) SELECT $1, b.id, $2, 'no_show', false, \
        $4 - interval '6 days', NULLIF($3, ''), \
        CASE WHEN $3 <> '' THEN $4 - interval '5 days' END FROM businesses.business b";
    let reply = if n.is_multiple_of(2) {
        "Fake reply."
    } else {
        ""
    };
    seed(db, sql, (own, job, reply, at)).await;
    let alert = "INSERT INTO ops.alert (raised_at, kind, severity, subject_kind, subject_id) \
        SELECT $4, $3, 'normal', 'businesses.complaint', $1 WHERE $2::uuid IS NOT NULL";
    seed(db, alert, (own, job, "businesses.complaint", at)).await;
}

/// The week's reports `from..to` and a complaint for every report but the multiples of 3.
async fn reports(db: &mut PgConnection, (from, to): (usize, usize), now: Timestamp) {
    for n in from..to {
        let at = now - hours(100) + hours(n);
        report(db, n, at).await;
        if n % 3 != 0 {
            complaint(db, n, at).await;
        }
    }
}

async fn firm(db: &mut PgConnection, now: Timestamp) {
    let sql = "INSERT INTO businesses.business (id, status, created_at, status_changed_at) \
        SELECT $1, $3, $4, $4 WHERE $2::uuid IS NOT NULL";
    seed(db, sql, (id(FIRM, 0), id(FIRM, 0), "active", now)).await;
}

/// JOB-016, PRIV-006, L-0443, L-0442: Casey's list of PROBLEM reports takes the same statements
/// for 2 as for 25, newest first, each with its own number, words and marks; one whose words are gone
/// is left out.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn problem_reports_take_a_fixed_number_of_statements(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let now = Timestamp::now();
    firm(&mut db, now).await;
    let mut counted = Vec::new();
    for (from, to) in [(0, FEW), (FEW, MANY)] {
        reports(&mut db, (from, to), now).await;
        let one = one_connection(&pool).await;
        let mut conn = one.acquire().await.expect("one");
        let list = problem_reports(&mut conn, &proof(), now).await;
        let list = list.expect("list");
        drop(conn);
        counted.push(executed(&one, "%").await);
        assert_eq!(list.len(), to);
        for (row, n) in list.iter().zip((0..to).rev()) {
            assert_eq!(row.alert, id(REPORTED, n));
            assert_eq!(row.words, format!("Fake words {n}"));
            assert_eq!(usize::try_from(row.number), Ok(7000 + n));
            assert_eq!((row.safety, row.counted), (n % 4 == 3, n % 3 != 0), "{n}");
        }
    }
    assert_eq!(counted[0], counted[1], "statements for {FEW} and {MANY}");
    let gone = "DELETE FROM privacy.message_body WHERE inbox_id = $1 \
        AND $2::uuid IS NOT NULL AND $3::text IS NOT NULL AND $4::timestamptz IS NOT NULL";
    seed(&mut db, gone, (id(INBOX, 4), id(INBOX, 4), "", now)).await;
    let list = problem_reports(&mut db, &proof(), now).await.expect("list");
    assert_eq!(list.len(), MANY - 1);
    assert!(list.iter().all(|row| row.alert != id(REPORTED, 4)));
}

fn inputs() -> DigestInputs<'static> {
    DigestInputs {
        limits: OwnerFlagLimits::default(),
        restore_actions: ["fake.restore_passed", "fake.restore_failed"],
    }
}

/// The digest page's refs under `item`.
fn refs(view: &laftly_portals::api::OwnerDigestView, item: &str) -> Vec<String> {
    let line = view.digest.lines.iter().find(|l| l.item == item);
    line.expect(item).refs.clone()
}

/// OPS-030, L-0317, L-0319: the owner's digest takes the same statements for 2 PROBLEM reports
/// and their complaints as for 25, with every job number, reply mark and the kept words in order,
/// and answers with none of them too.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_digest_takes_a_fixed_number_of_statements(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let now = Timestamp::now();
    firm(&mut db, now).await;
    let empty = owner_digest_view(&mut db, Some(&proof()), now, &inputs()).await;
    let empty = empty.expect("an empty week");
    assert!(refs(&empty, "Complaints").is_empty() && empty.problem_words.is_empty());
    let mut counted = Vec::new();
    for (from, to) in [(0, FEW), (FEW, MANY)] {
        reports(&mut db, (from, to), now).await;
        let one = one_connection(&pool).await;
        let mut conn = one.acquire().await.expect("one");
        let view = owner_digest_view(&mut conn, Some(&proof()), now, &inputs()).await;
        let view = view.expect("view");
        drop(conn);
        counted.push(executed(&one, "%").await);
        let numbers: Vec<String> = (0..to).map(|n| format!("#{}", 7000 + n)).collect();
        assert_eq!(refs(&view, "PROBLEM replies"), numbers);
        let complaints: Vec<String> = (0..to)
            .filter(|n| n % 3 != 0)
            .map(|n| {
                let replied = if n % 2 == 0 { "replied" } else { "no reply" };
                format!("#{} {replied}", 7000 + n)
            })
            .collect();
        assert_eq!(refs(&view, "Complaints"), complaints);
        let kept: Vec<(i64, &str)> = (view.problem_words.iter())
            .map(|p| (p.number, p.words.as_str()))
            .collect();
        let wanted: Vec<String> = (0..to).map(|n| format!("Fake words {n}")).collect();
        assert_eq!(kept.len(), to);
        for (n, (number, said)) in kept.into_iter().enumerate() {
            assert_eq!((usize::try_from(number), said), (Ok(7000 + n), &*wanted[n]));
        }
    }
    assert_eq!(counted[0], counted[1], "statements for {FEW} and {MANY}");
}

const TRADED: u128 = 0x7681;

/// Trade `t`'s job of `back` months before November 2026: carded, connected and answered
/// `day3_no` that month, or `day3_done` when `done`.
async fn month_job(db: &mut PgConnection, (t, back): (usize, usize), done: bool) {
    let at: Timestamp = "2026-11-15T19:00:00Z".parse().expect("time");
    let at = at - hours(24 * 30 * back);
    let n = t * 100 + back;
    let own = id(TRADED, n);
    job(db, (TRADED, n), 20_000 + n, at).await;
    let card = "INSERT INTO quotes.shown_card (request_id, job_id, digest, card_text, town, place, \
        photo_ids, category, candidates, emergency, recorded_at, sent_at) VALUES ($1, $2, \
        '0123456789abcdef0123456789abcdef', 'Fake card', 'Fake Town', 'house', '{}', $3, '{}', \
        false, $4, $4)";
    seed(db, card, (own, own, &format!("fake_trade_{t:02}"), at)).await;
    let moved = "INSERT INTO jobs.status_history (job_id, version, from_status, to_status, at) \
        SELECT $1, 1, 'payment_pending', $3, $4 WHERE $2::uuid IS NOT NULL";
    seed(db, moved, (own, own, "connected", at + hours(1))).await;
    let row = "INSERT INTO ops.audit_log (at, actor_kind, action, subject_kind, subject_id, field) \
        SELECT $4, 'system', 'jobs.check_in_answer', 'jobs.job', $1, $3 WHERE $2::uuid IS NOT NULL";
    let field = if done { "day3_done" } else { "day3_no" };
    seed(db, row, (own, own, field, at + hours(80))).await;
}

/// OPS-031, L-0325: the NO-or-OTHER flag reads every trade's months at once: the same statements
/// for 1 trade over 2 months as for 12 trades over 6. A trade is flagged only when each month is
/// over the share, so one with a good month and one with a month missing are not.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_no_or_other_flag_takes_a_fixed_number_of_statements(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let now: Timestamp = "2026-11-20T19:00:00Z".parse().expect("now");
    let mut counted = Vec::new();
    let mut flagged = Vec::new();
    for (trades, months) in [(1, 2), (12, 6)] {
        for t in (trades / 12)..trades {
            for back in 1..=6 {
                if (t, back) != (5, 4) {
                    month_job(&mut db, (t, back), (t, back) == (3, 6)).await;
                }
            }
        }
        let limits = OwnerFlagLimits {
            no_or_other_months: months,
            ..OwnerFlagLimits::default()
        };
        let one = one_connection(&pool).await;
        let mut conn = one.acquire().await.expect("one");
        let flags = owner_flags(&mut conn, now, &limits).await.expect("flags");
        drop(conn);
        counted.push(executed(&one, "%").await);
        flagged.push(flags.no_or_other);
    }
    assert_eq!(flagged[0], ["fake_trade_00"]);
    let all: Vec<String> = (0..12)
        .filter(|t| ![3, 5].contains(t))
        .map(|t| format!("fake_trade_{t:02}"))
        .collect();
    assert_eq!(flagged[1], all);
    assert_eq!(counted[0], counted[1], "statements for 1 and 12 trades");
    let none = OwnerFlagLimits {
        no_or_other_months: 0,
        ..OwnerFlagLimits::default()
    };
    let flags = owner_flags(&mut db, now, &none).await.expect("flags");
    assert_eq!(flags.no_or_other.len(), 12, "no month to check flags all");
}

const PASSWORD: &str = "fake owner pass phrase 2026";
const TOKEN: &str = "fake-bootstrap-token-0123456789abcdef";

/// RFC 6238's 6-digit SHA-1 code for `secret` at `now`.
fn totp_code(secret: &[u8], now: Timestamp) -> String {
    let step = u64::try_from(now.as_second() / 30).expect("step");
    let mut mac = <Hmac<Sha1> as KeyInit>::new_from_slice(secret).expect("key");
    mac.update(&step.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let word = u32::from_be_bytes(hash[offset..offset + 4].try_into().expect("four bytes"));
    format!("{:06}", (word & 0x7fff_ffff) % 1_000_000)
}

/// The bootstrapped owner, signed in at `now`; the session's jar.
async fn owner(db: &mut PgConnection, now: Timestamp) -> CookieJar {
    bootstrap_owner(db, (Some(TOKEN), &vault()), PASSWORD, now)
        .await
        .expect("bootstrap");
    let (factor, owner, sealed): (Uuid, Uuid, Vec<u8>) =
        sqlx::query_as("SELECT id, owner_id, totp_secret FROM portals.owner_factor")
            .fetch_one(&mut *db)
            .await
            .expect("secret");
    let secret = vault()
        .open_owner_totp((factor, owner), &sealed)
        .expect("opened")
        .to_vec();
    let code = totp_code(&secret, now);
    let auth = OwnerAuth::new("laftly.test", "https://laftly.test")
        .expect("relying party")
        .with_vault(Some(Arc::new(vault())));
    let factor = (PASSWORD, SecondFactor::Totp(&code));
    owner_sign_in(db, CookieJar::new(), factor, &auth, now)
        .await
        .expect("signed in")
}

const HELP: u128 = 0x7691;
const SAID: u128 = 0x7692;

/// Messages `from..to` of the help request, a minute apart; message 1's words are gone.
async fn said(db: &mut PgConnection, (from, to): (usize, usize), at: Timestamp) {
    for n in from..to {
        let message = "INSERT INTO ops.help_message (request_id, body_ref, from_owner, at) \
            VALUES ($1, $2, $3::boolean, $4)";
        let by_owner = (n % 2 == 1).to_string();
        let when = at + mins(n);
        seed(db, message, (id(HELP, 0), id(SAID, n), &by_owner, when)).await;
        if n != 1 {
            let kept = "INSERT INTO privacy.message_body (inbox_id, job_id, words, safety, \
                created_at) VALUES ($1, $2, $3, false, $4)";
            let words = format!("Fake help words {n}.");
            seed(db, kept, (id(SAID, n), id(HELP, 0), &words, when)).await;
        }
    }
}

/// OPS-036, PRIV-006, L-0499: a help request's page takes the same statements for 2 messages as
/// for 25 and shows each one's words in time order; words the 30-day cut removed read as gone.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_help_request_takes_a_fixed_number_of_statements(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let now: Timestamp = "2026-11-21T04:00:00Z".parse().expect("time");
    let at = now - hours(5);
    let asked = "INSERT INTO ops.help_request (id, asker, asker_id, opened_at, due_at) \
        VALUES ($1, $3, $2, $4, $4 + interval '1 day')";
    seed(&mut db, asked, (id(HELP, 0), id(HELP, 1), "homeowner", at)).await;
    let jar = owner(&mut db, now).await;
    let uri = format!("{OWNER_HELP_ROUTE}?request={}", id(HELP, 0));
    let mut counted = Vec::new();
    for (from, to) in [(0, FEW), (FEW, MANY)] {
        said(&mut db, (from, to), at).await;
        let one = one_connection(&pool).await;
        let clock = Arc::new(ManualClock::new(now));
        let app = owner_help_routes(one.clone(), clock, Some(session_minter()), None);
        let page = get(&app, &uri, &jar).await;
        counted.push(executed(&one, "%").await);
        let list = page.split("<ol>").nth(1).expect("list");
        let rows: Vec<&str> = list.split("<li>").skip(1).collect();
        assert_eq!(rows.len(), to);
        for (n, row) in rows.iter().enumerate() {
            let who = if n % 2 == 1 {
                "You wrote"
            } else {
                "They wrote"
            };
            let words = if n == 1 {
                "(message deleted after 30 days)".to_owned()
            } else {
                format!("Fake help words {n}.")
            };
            assert!(row.starts_with(who) && row.contains(&words), "{n}: {row}");
        }
    }
    assert_eq!(counted[0], counted[1], "statements for {FEW} and {MANY}");
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x57), &key(0x67), &url).expect("vault")
}

const LINE: u128 = 0x76a1;

/// Waiting phones `from..to` of `business`, all set by `member`, a minute apart.
async fn waiting(
    db: &mut PgConnection,
    (business, member): (Uuid, Uuid),
    (from, to): (usize, usize),
    at: Timestamp,
) {
    for n in from..to {
        let sql = "INSERT INTO businesses.staff_phone (id, business_id, linked_by, is_main, \
            linked_at, approved_at, number_set_at, number_set_by, number_end) \
            SELECT split_part($3, '=', 1)::uuid, $1, $2, false, $4, NULL, $4, $2, \
            split_part($3, '=', 2)";
        let line = format!("{}={:04}", id(LINE, n), 100 + n);
        seed(db, sql, (business, member, &line, at + mins(n))).await;
    }
}

/// How many times the phones page opened an address (SEC-047).
async fn opened(db: &mut PgConnection) -> i64 {
    let sql =
        "SELECT count(*) FROM ops.audit_log WHERE action = 'vault_read.server.phone_approval'";
    sqlx::query_scalar(sql).fetch_one(db).await.expect("count")
}

/// BIZ-033, SEC-047, L-1535: the owner's waiting phones take the same statements for 2 phones of
/// one teammate as for 25, open that teammate's address once a view, and still show it beside
/// every phone in order; a second teammate shows their own, and a removed one the fixed line.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn waiting_phones_open_each_teammates_address_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let now = Timestamp::now();
    let start = now - hours(48);
    let business = create_business(&mut db, false, start).await;
    let business = business.expect("business");
    let mailbox = |who: &str| format!("{who}.phones@example.com");
    let mut boxes = Vec::new();
    for who in ["owner", "first", "second"] {
        let made = mailbox_for(&mut db, &vault(), &mailbox(who)).await;
        boxes.push(made.expect("box"));
    }
    let boss = add_owner(&mut db, business, boxes[0], start).await;
    let boss = laftly_businesses::api::Acting {
        business,
        member: boss.expect("owner"),
    };
    let roles = Roles::new(true, true).expect("roles");
    let first = add_member(&mut db, boss, boxes[1], roles, start).await;
    let second = add_member(&mut db, boss, boxes[2], roles, start).await;
    let (first, second) = (first.expect("first"), second.expect("second"));
    let session = (Realm::Business, boss.member);
    let jar = start_session(
        &mut db,
        CookieJar::new(),
        session,
        BUSINESS_SESSION_LIFE,
        now,
    )
    .await;
    let jar = jar.expect("session");
    let bound = "INSERT INTO portals.business_session (session_id, business_id) \
        SELECT id, $2 FROM portals.session WHERE actor_id = $1 AND $3::text IS NOT NULL \
        AND $4::timestamptz IS NOT NULL";
    seed(&mut db, bound, (boss.member, business, "", now)).await;
    let mut counted = Vec::new();
    for (from, to) in [(0, FEW), (FEW, MANY)] {
        waiting(&mut db, (business, first), (from, to), start).await;
        let before = opened(&mut db).await;
        let page = phones(&pool, &jar).await;
        counted.push(page.1);
        assert_eq!(opened(&mut db).await - before, 1, "one teammate, one read");
        let rows: Vec<&str> = page.0.split("<h2 id=\"phone-").skip(1).collect();
        assert_eq!(rows.len(), to);
        for (n, row) in rows.iter().enumerate() {
            assert!(row.contains(&format!("ending in {:04}", 100 + n)), "{row}");
            assert!(row.contains(&mailbox("first")), "{row}");
        }
    }
    assert_eq!(counted[0], counted[1], "statements for {FEW} and {MANY}");
    waiting(&mut db, (business, second), (MANY, MANY + 1), start).await;
    let gone = "UPDATE businesses.team_member SET removed_at = $4 WHERE id = $1 \
        AND $2::uuid IS NOT NULL AND $3::text IS NOT NULL";
    seed(&mut db, gone, (first, first, "", now)).await;
    let (page, _) = phones(&pool, &jar).await;
    assert!(!page.contains(&mailbox("first")) && page.contains(&mailbox("second")));
    assert_eq!(page.matches("someone on your team").count(), MANY);
}

/// The owner's phones page on a connection of its own, and the statements it took.
async fn phones(pool: &PgPool, jar: &CookieJar) -> (String, i64) {
    let one = one_connection(pool).await;
    let hooks: Hooks = (None, None, None, None);
    let parts = RouterParts::from(hooks).with_vault(Some(vault()));
    let app = build_router(one.clone(), Router::new(), parts);
    let page = get(&app, "/b/phones", jar).await;
    (page, executed(&one, "%").await)
}

/// CON-026, L-0109. Home and request links use the latest request, even if
/// closed. A tie follows request ID order and another contact is never consulted.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn latest_request_language_reads_one_row_for_her_alone(pool: PgPool) {
    use laftly_intake::api::latest_request_language;
    let mut db = pool.acquire().await.expect("db");
    let her = id(HOMEOWNER, 0);
    assert_eq!(latest_request_language(&mut db, her).await, Ok(None));
    her_history(&mut db, MANY).await;
    let read = "INSERT INTO intake.conversation (id, homeowner_id, language, first_inbox_id, \
        consent_template, consent_sent_at, opened_at, closed_at) SELECT $1, h.id, $3, \
        gen_random_uuid(), 'fake_consent', $4, $4, $4 FROM intake.homeowner h WHERE h.contact_id = $2";
    // A larger ID from an earlier day loses to both requests at the latest instant.
    seed(
        &mut db,
        read,
        (id(REQUEST, MANY + 2), her, "en", asked_at(1)),
    )
    .await;
    let tie = asked_at(MANY - 1);
    seed(&mut db, read, (id(REQUEST, MANY), her, "es", tie)).await;
    let other = id(HOMEOWNER, 1);
    sqlx::query("INSERT INTO intake.homeowner (contact_id, created_at) VALUES ($1, now())")
        .bind(other)
        .execute(&mut *db)
        .await
        .expect("other contact");
    seed(
        &mut db,
        read,
        (id(REQUEST, MANY + 1), other, "en", asked_at(MANY)),
    )
    .await;
    drop(db);
    let one = one_connection(&pool).await;
    let mut db = one.acquire().await.expect("db");
    let language = latest_request_language(&mut db, her)
        .await
        .expect("language");
    assert_eq!(language.as_deref(), Some("es"));
    drop(db);
    assert_eq!(executed(&one, "%FROM intake.conversation%").await, 1);
}
