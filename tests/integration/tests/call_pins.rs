//! TD-CALL-13 (CALL-003, CALL-004, CALL-025; D-1684, D-1685, D-1755, D-2091 to D-2095): stored,
//! random PINs unique among a number's open lines, and the stored per-day PIN-try count, on
//! PostgreSQL. Fake numbers (555-01xx and the 500-555 test range), fake CallSids and IDs only.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_adapters::api::{MaskedPool, TwilioConfig};
use laftly_calls::api::{
    Attestation, CallsError, Connected, IncomingCall, JobPin, PIN_ALERT, POOL_ALERT, VoiceCall,
    VoiceKeys, VoiceReply, assign_number, caller_digest, stored_pin, voice_turn,
};
use laftly_core::api::Settings;
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const NUMBER: &str = "+15005550100";
const STRANGER: &str = "+19285550163";
/// 10:00 Arizona.
const DAY: &str = "2026-11-02T17:00:00Z";
/// 00:00 Arizona the next day.
const NEXT_DAY: &str = "2026-11-03T07:00:00Z";

fn ts(at: &str) -> Timestamp {
    at.parse().expect("instant")
}

/// A pool of one fake number, so every line shares it.
fn one_number_pool() -> MaskedPool {
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", NUMBER),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    TwilioConfig::from_settings(&settings, pairs)
        .expect("pool")
        .pool()
        .clone()
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x71), &key(0x72), &url).expect("vault")
}

fn secret() -> SecretString {
    SecretString::from("test-only-id-secret-not-a-real-key-0000".to_owned())
}

async fn new_line(db: &mut PgConnection, pool: &MaskedPool) -> Result<Uuid, CallsError> {
    let job = Connected {
        job: Uuid::new_v4(),
        homeowner: Uuid::new_v4(),
        business: Uuid::new_v4(),
    };
    Ok(assign_number(db, pool, job, ts(DAY)).await?.id())
}

async fn count(db: &mut PgConnection, sql: &'static str, bind: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(bind)
        .fetch_one(db)
        .await
        .expect("count")
}

/// A PIN none of `pins` is.
fn other_than(pins: &[JobPin]) -> JobPin {
    (0..10_000_u16)
        .map(|n| format!("{n:04}"))
        .filter_map(|p| JobPin::parse(&p))
        .find(|p| !pins.contains(p))
        .expect("a free PIN")
}

/// One wrong-PIN turn from `caller` on call `sid` at `at`.
async fn wrong_try(
    db: &mut PgConnection,
    dialed: (&MaskedPool, JobPin),
    (sid, caller): (&str, &str),
    at: Timestamp,
) -> VoiceReply {
    turn(db, dialed, (sid, caller, 1), at).await.expect("turn")
}

/// Try `try_no` of call `sid` from `caller` with `pin` at `at`.
async fn turn(
    db: &mut PgConnection,
    (pool, pin): (&MaskedPool, JobPin),
    (sid, caller, try_no): (&str, &str, u8),
    at: Timestamp,
) -> Result<VoiceReply, CallsError> {
    let caller = SecretString::from(caller.to_owned());
    let keys = VoiceKeys {
        id_secret: &secret(),
        version: 1,
        pool: pool.numbers(),
    };
    let call = VoiceCall {
        call: IncomingCall {
            pool_number: NUMBER,
            caller: &caller,
        },
        call_sid: sid,
        attestation: Attestation::A,
        try_no,
        entered: Some(pin),
    };
    voice_turn(db, &vault(), &keys, &call, at).await
}

fn sid(n: u32) -> String {
    format!("CA{n:032}")
}

async fn tries(db: &mut PgConnection) -> Vec<i16> {
    sqlx::query_scalar("SELECT tries FROM calls.pin_try ORDER BY az_day")
        .fetch_all(db)
        .await
        .expect("tries")
}

/// Every caller's count, smallest first.
async fn tries_by_size(db: &mut PgConnection) -> Vec<i16> {
    let mut all = tries(db).await;
    all.sort_unstable();
    all
}

/// TD-CALL-13 (CALL-003, CALL-004, D-1755): 500 lines on one pool number get stored PINs unique
/// among its open lines, and a known line ID does not give its PIN (no arithmetic relation).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_call_13_five_hundred_lines_get_unique_stored_pins(db: PgPool) {
    let mut db = db.acquire().await.expect("connection");
    let pool = one_number_pool();
    let (mut pins, mut derived) = (Vec::new(), 0);
    for _ in 0..500 {
        let line = new_line(&mut db, &pool).await.expect("line");
        let pin = stored_pin(&mut db, line).await.expect("read").expect("pin");
        let id_digits = format!("{:04}", line.as_u128() % 10_000);
        derived += usize::from(pin.digits() == id_digits);
        pins.push(pin.digits());
    }
    let mut unique = pins.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 500);
    assert!(
        derived < 5,
        "{derived} of 500 PINs equal the ID's last digits"
    );
}

/// TD-CALL-13 (CALL-003, CALL-017, D-1755): when every PIN of the number is held by an open line,
/// the bounded retries are used up, the pool alert is raised and no line is stored.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_call_13_a_used_up_retry_raises_the_pool_alert(db: PgPool) {
    let mut db = db.acquire().await.expect("connection");
    sqlx::query(
        "INSERT INTO calls.number_pool (job_id, homeowner_id, business_id, pool_number, shared, \
         pin, assigned_at) SELECT gen_random_uuid(), gen_random_uuid(), gen_random_uuid(), $1, \
         true, lpad(n::text, 4, '0'), now() FROM generate_series(0, 9999) AS n",
    )
    .bind(NUMBER)
    .execute(&mut *db)
    .await
    .expect("every PIN held");
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = $1";
    let before = count(&mut db, alerts, POOL_ALERT).await;
    let refused = new_line(&mut db, &one_number_pool()).await;
    assert_eq!(refused, Err(CallsError::NoFreePin));
    assert_eq!(count(&mut db, alerts, POOL_ALERT).await, before + 1);
    let lines = "SELECT count(*) FROM calls.number_pool WHERE pool_number = $1";
    assert_eq!(count(&mut db, lines, NUMBER).await, 10_000);
}

/// TD-CALL-13 (CALL-025, D-1685): 12 wrong tries from one number on separate connections at once
/// never pass 6 that day and raise one alert; the same CallSid and digits again are not another
/// try; the count holds after a restart and starts again at Arizona midnight.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_call_13_twelve_wrong_tries_at_once_never_pass_six(db: PgPool) {
    let pool = one_number_pool();
    let mut conn = db.acquire().await.expect("connection");
    let line = new_line(&mut conn, &pool).await.expect("line");
    let pin = stored_pin(&mut conn, line)
        .await
        .expect("read")
        .expect("pin");
    let wrong = other_than(&[pin]);
    drop(conn);
    let runs = (0..12).map(|n| {
        let (db, pool) = (db.clone(), pool.clone());
        tokio::spawn(async move {
            let mut conn = db.acquire().await.expect("connection");
            let reply = wrong_try(&mut conn, (&pool, wrong), (&sid(n), STRANGER), ts(DAY)).await;
            matches!(reply, VoiceReply::Dial(_))
        })
    });
    let tasks: Vec<_> = runs.collect();
    for task in tasks {
        assert!(!task.await.expect("task"), "a wrong PIN connected");
    }
    let mut conn = db.acquire().await.expect("connection");
    assert_eq!(tries(&mut conn).await, [6]);
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = $1";
    assert_eq!(count(&mut conn, alerts, PIN_ALERT).await, 1);
    drop(conn);
    let mut restarted = db.acquire().await.expect("a new connection");
    let late = wrong_try(
        &mut restarted,
        (&pool, wrong),
        (&sid(99), STRANGER),
        ts(DAY),
    )
    .await;
    assert!(matches!(late, VoiceReply::HangUp));
    let next = wrong_try(
        &mut restarted,
        (&pool, wrong),
        (&sid(98), STRANGER),
        ts(NEXT_DAY),
    )
    .await;
    assert!(matches!(next, VoiceReply::AskPin));
    assert_eq!(tries(&mut restarted).await, [6, 1]);
}

/// TD-CALL-13 (CALL-025): the day is Arizona's, not UTC's. 23:30Z and 00:30Z the next UTC date
/// are both March 1 in Arizona (16:30 and 17:30), as is 06:59:59Z (23:59:59); 07:00:00Z is
/// Arizona midnight, March 2, so the count starts again there and not at UTC midnight.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_call_13_the_try_count_follows_the_arizona_day(db: PgPool) {
    let mut db = db.acquire().await.expect("connection");
    let pool = one_number_pool();
    let line = new_line(&mut db, &pool).await.expect("line");
    let pin = stored_pin(&mut db, line).await.expect("read").expect("pin");
    let wrong = other_than(&[pin]);
    let instants = [
        "2026-03-01T23:30:00Z",
        "2026-03-02T00:30:00Z",
        "2026-03-02T06:59:59Z",
        "2026-03-02T07:00:00Z",
    ];
    for (n, at) in (10..).zip(instants) {
        let reply = wrong_try(&mut db, (&pool, wrong), (&sid(n), STRANGER), ts(at)).await;
        assert!(matches!(reply, VoiceReply::AskPin), "try at {at}");
    }
    assert_eq!(tries(&mut db).await, [3, 1]);
    let days: Vec<String> =
        sqlx::query_scalar("SELECT az_day::text FROM calls.pin_try ORDER BY az_day")
            .fetch_all(&mut *db)
            .await
            .expect("days");
    assert_eq!(days, ["2026-03-01", "2026-03-02"]);
}

/// TD-CALL-13 (CALL-025, SEC-017): a repeated callback with the same CallSid and digits is not
/// another try; the right stored PIN connects nothing it should not and counts nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_call_13_the_same_callsid_and_digits_are_not_another_try(db: PgPool) {
    let mut db = db.acquire().await.expect("connection");
    let pool = one_number_pool();
    let line = new_line(&mut db, &pool).await.expect("line");
    let pin = stored_pin(&mut db, line).await.expect("read").expect("pin");
    let wrong = other_than(&[pin]);
    for _ in 0..3 {
        let reply = wrong_try(&mut db, (&pool, wrong), (&sid(1), STRANGER), ts(DAY)).await;
        assert!(matches!(reply, VoiceReply::AskPin));
    }
    assert_eq!(tries(&mut db).await, [1]);
    let calls = "SELECT count(*) FROM calls.pin_call WHERE call_sid = $1";
    assert_eq!(count(&mut db, calls, &sid(1)).await, 1);
    let digest = "SELECT count(*) FROM calls.pin_try WHERE encode(caller_digest, 'escape') LIKE $1";
    assert_eq!(count(&mut db, digest, "%5550163%").await, 0);
}

/// An open line whose homeowner has a phone in the vault, so its PIN really dials; its PIN.
async fn dialable_line(db: &mut PgConnection, pool: &MaskedPool) -> JobPin {
    let new = NewContact {
        phone: Some(SecretString::from("+19285550164".to_owned())),
        ..NewContact::default()
    };
    let job = Connected {
        job: Uuid::new_v4(),
        homeowner: store_contact(db, &vault(), &new).await.expect("contact"),
        business: Uuid::new_v4(),
    };
    let line = assign_number(db, pool, job, ts(DAY)).await.expect("line");
    let pin = stored_pin(db, line.id()).await.expect("read");
    pin.expect("pin")
}

/// Waits (10 seconds at most) until `n` connections of this database wait for a lock or `done`.
async fn until_waiting(db: &mut PgConnection, n: i64, done: impl Fn() -> bool) {
    for _ in 0..200 {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity \
             WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(&mut *db)
        .await
        .expect("waiting");
        if waiting >= n || done() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("no {n} waiting turns");
}

/// CALL-025, D-2092, L-2390: a caller ID that is no phone number shares the one anonymous count,
/// one with a country code starting with 0 too, so changing it gives no fresh tries; real numbers
/// keep a count each.
#[test]
fn td_call_13_a_malformed_caller_id_shares_the_anonymous_count() {
    let digest = |from: &str| caller_digest(&secret(), 1, &SecretString::from(from.to_owned()));
    let anonymous = digest("anonymous");
    for from in [
        "+01234567",
        "+00000000000",
        "+0019285550163",
        "+1",
        "",
        "Restricted",
    ] {
        assert_eq!(digest(from), anonymous, "{from}");
    }
    assert_ne!(digest(STRANGER), anonymous);
    assert_ne!(digest(STRANGER), digest("+19285550164"));
}

/// TD-CALL-13, CALL-025, D-7639, L-2398: seven calls from one number at once, six wrong PINs and
/// then the right one: the first is held before it can finish, so all seven are under way together.
/// Six PINs are compared; the seventh call is refused with its PIN unread, never dialed.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_call_13_seven_calls_at_once_compare_six_pins(db: PgPool) {
    let wide = sqlx::postgres::PgPoolOptions::new()
        .max_connections(10)
        .connect_with((*db.connect_options()).clone())
        .await
        .expect("pool");
    let pool = one_number_pool();
    let mut conn = wide.acquire().await.expect("connection");
    let right = dialable_line(&mut conn, &pool).await;
    let wrong = other_than(&[right]);
    let mut held = wide.begin().await.expect("holder");
    sqlx::query("LOCK TABLE calls.pin_call IN SHARE MODE")
        .execute(&mut *held)
        .await
        .expect("hold every try's record");
    let mut calls = Vec::new();
    for n in 1..=7_u32 {
        let (wide, pool) = (wide.clone(), pool.clone());
        let pin = if n == 7 { right } else { wrong };
        calls.push(tokio::spawn(async move {
            let mut conn = wide.acquire().await.expect("connection");
            turn(&mut conn, (&pool, pin), (&sid(n), STRANGER, 1), ts(DAY)).await
        }));
        let last = calls.last().expect("a call");
        until_waiting(&mut conn, i64::from(n), || last.is_finished()).await;
    }
    held.commit().await.expect("release");
    let mut hung_up = 0;
    for call in calls {
        match call.await.expect("task").expect("turn") {
            VoiceReply::HangUp => hung_up += 1,
            VoiceReply::AskPin => {}
            _ => panic!("a seventh PIN was compared and connected"),
        }
    }
    assert_eq!(hung_up, 2, "the sixth wrong try and the refused call");
    assert_eq!(tries(&mut conn).await, [6]);
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = $1";
    assert_eq!(count(&mut conn, alerts, PIN_ALERT).await, 1);
    let call = sid(8);
    let next = (&*call, STRANGER, 1);
    let day_after = turn(&mut conn, (&pool, right), next, ts(NEXT_DAY)).await;
    assert!(matches!(day_after, Ok(VoiceReply::Dial(_))));
}

/// TD-CALL-13, CALL-025, D-7639, L-2395: when the abuse alert cannot be written, the try that
/// raises it is not kept either, so the same turn again hangs up and raises the one alert. A right
/// PIN at that step gets the same error, so no guess learns anything; once alerts work again it
/// dials and raises none.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_call_13_a_failed_alert_keeps_no_counted_try(db: PgPool) {
    let mut db = db.acquire().await.expect("connection");
    let pool = one_number_pool();
    let right = dialable_line(&mut db, &pool).await;
    let wrong = other_than(&[right]);
    for try_no in 1..=2 {
        let reply = turn(
            &mut db,
            (&pool, wrong),
            (&sid(1), STRANGER, try_no),
            ts(DAY),
        )
        .await;
        assert!(matches!(reply, Ok(VoiceReply::AskPin)));
    }
    let busy = "+19285550165";
    for n in 11..=15 {
        wrong_try(&mut db, (&pool, wrong), (&sid(n), busy), ts(DAY)).await;
    }
    sqlx::query("ALTER TABLE ops.alert RENAME TO alert_l2395")
        .execute(&mut *db)
        .await
        .expect("break the alerts");
    let call = sid(1);
    let third = (&*call, STRANGER, 3);
    let failed = turn(&mut db, (&pool, wrong), third, ts(DAY)).await;
    assert!(matches!(failed, Err(CallsError::Ops)));
    let guessed = turn(&mut db, (&pool, right), third, ts(DAY)).await;
    assert!(
        matches!(guessed, Err(CallsError::Ops)),
        "a right PIN tells no more"
    );
    let sixth = sid(16);
    let guessed = turn(&mut db, (&pool, right), (&sixth, busy, 1), ts(DAY)).await;
    assert!(
        matches!(guessed, Err(CallsError::Ops)),
        "nor at the day's sixth"
    );
    let rows = "SELECT count(*) FROM calls.pin_call WHERE call_sid = $1";
    assert_eq!(count(&mut db, rows, &sid(1)).await, 2);
    assert_eq!(tries_by_size(&mut db).await, [2, 5]);
    sqlx::query("ALTER TABLE ops.alert_l2395 RENAME TO alert")
        .execute(&mut *db)
        .await
        .expect("mend the alerts");
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = $1";
    let other = sid(2);
    let dials = turn(&mut db, (&pool, right), (&other, STRANGER, 3), ts(DAY)).await;
    assert!(matches!(dials, Ok(VoiceReply::Dial(_))));
    assert_eq!(count(&mut db, alerts, PIN_ALERT).await, 0, "a right PIN");
    assert_eq!(tries_by_size(&mut db).await, [2, 5]);
    for _ in 0..2 {
        let again = turn(&mut db, (&pool, wrong), third, ts(DAY)).await;
        assert!(matches!(again, Ok(VoiceReply::HangUp)));
    }
    assert_eq!(tries_by_size(&mut db).await, [3, 5]);
    assert_eq!(count(&mut db, alerts, PIN_ALERT).await, 1);
}
