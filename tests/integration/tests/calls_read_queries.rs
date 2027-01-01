//! Three reads take no more from the database when there is more in it: the trades the AI may
//! choose from (L-2565, AI-005), a pool number's assignment (L-2383, CALL-017) and a call bridged
//! again on its own line (L-2401, CALL-002); D-7653. sqlx reports each statement with the rows it
//! returned as an event on `sqlx::query`; [`Counted`] adds them up. Fake IDs and numbers only.

use std::fmt::Debug;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_adapters::api::{MaskedPool, TwilioConfig};
use laftly_ai::api::{OpenTrades, open_trades};
use laftly_calls::api::{
    Attestation, Connected, IncomingCall, VoiceCall, VoiceKeys, VoiceReply, assign_number,
    call_start_confirmed, voice_turn,
};
use laftly_catalog::api::{category, enabled_categories, load_embedded};
use laftly_core::api::Settings;
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sqlx::PgConnection;
use sqlx::types::Uuid;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

/// The statements run and the rows they returned.
#[derive(Default)]
struct Counts {
    statements: AtomicU64,
    rows: AtomicU64,
}

impl Counts {
    /// Statements and rows so far.
    fn now(&self) -> (u64, u64) {
        let read = |n: &AtomicU64| n.load(Ordering::SeqCst);
        (read(&self.statements), read(&self.rows))
    }
}

impl Visit for &Counts {
    fn record_u64(&mut self, field: &Field, value: u64) {
        if field.name() == "rows_returned" {
            self.rows.fetch_add(value, Ordering::SeqCst);
        }
    }

    fn record_debug(&mut self, _: &Field, _: &dyn Debug) {}
}

/// A subscriber that hears only sqlx's statements.
struct Counted(Arc<Counts>);

impl Subscriber for Counted {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target() == "sqlx::query"
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        self.0.statements.fetch_add(1, Ordering::SeqCst);
        event.record(&mut &*self.0);
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

/// Counts this thread's statements until the guard is dropped; checked on a read of 3 rows. The
/// first read only makes sqlx's event known, so the rebuild lets this subscriber hear it.
async fn counted(db: &mut PgConnection) -> (Arc<Counts>, tracing::subscriber::DefaultGuard) {
    let counts = Arc::new(Counts::default());
    let guard = tracing::subscriber::set_default(Counted(Arc::clone(&counts)));
    let three = "SELECT generate_series(1, 3)";
    let read = sqlx::query(three).fetch_all(&mut *db).await;
    read.expect("three rows");
    tracing::callsite::rebuild_interest_cache();
    let (statements, rows) = counts.now();
    let read = sqlx::query(three).fetch_all(db).await;
    read.expect("three rows");
    assert_eq!(counts.now(), (statements + 1, rows + 3), "the count works");
    (counts, guard)
}

fn at() -> Timestamp {
    "2026-11-03T10:00:00-07:00".parse().expect("time")
}

/// A fake pool of 2 numbers.
fn pool() -> MaskedPool {
    let pairs = [
        ("LAFTLY_APP_ENV", "ci"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "test-only"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "2"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100,+15005550101"),
    ]
    .map(|(k, v)| (k.to_owned(), v.to_owned()));
    let settings = Settings::from_pairs(pairs.clone()).expect("ci settings");
    TwilioConfig::from_settings(&settings, pairs)
        .expect("config")
        .pool()
        .clone()
}

/// 200 open lines of strangers on `number`, with no PIN.
async fn crowd(db: &mut PgConnection, number: &str) {
    sqlx::query(
        "INSERT INTO calls.number_pool (job_id, homeowner_id, business_id, pool_number, shared, \
         assigned_at) SELECT gen_random_uuid(), gen_random_uuid(), gen_random_uuid(), $1, false, \
         now() FROM generate_series(1, 200)",
    )
    .bind(number)
    .execute(db)
    .await
    .expect("lines");
}

fn stranger() -> Connected {
    Connected {
        job: Uuid::new_v4(),
        homeowner: Uuid::new_v4(),
        business: Uuid::new_v4(),
    }
}

/// L-2565: the open trades and all their job types come from one statement, and are what reading
/// each category by itself gives.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2565_the_open_trades_are_read_in_one_statement(mut db: Db) {
    load_embedded(&mut db).await.expect("catalog");
    let mut each = Vec::new();
    for code in enabled_categories(&mut db).await.expect("codes") {
        let one = category(&mut db, &code).await.expect("read").expect("one");
        let jobs: Vec<String> = one.job_types.into_iter().map(|j| j.name).collect();
        each.push((one.code, jobs));
    }
    assert!(each.len() > 10, "a full catalog");
    let (counts, _guard) = counted(&mut db).await;
    let before = counts.now().0;
    let trades = open_trades(&mut db).await.expect("trades");
    assert_eq!(counts.now().0 - before, 1);
    assert_eq!(trades, OpenTrades::new(each));
}

/// L-2383: an assignment among 400 open lines reads one row for each of the 2 pool numbers and a
/// few of its own, not the lines.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2383_an_assignment_reads_no_line_of_another_job(mut db: Db) {
    let pool = pool();
    for number in pool.numbers() {
        crowd(&mut db, number.as_str()).await;
    }
    let (counts, _guard) = counted(&mut db).await;
    let before = counts.now().1;
    assign_number(&mut db, &pool, stranger(), at())
        .await
        .expect("line");
    let rows = counts.now().1 - before;
    assert!(rows < 20, "{rows} rows");
}

/// L-2401: a started call bridged again on a number with 200 other lines reads its own line only.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2401_a_bridge_reads_its_own_line_only(mut db: Db) {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    let vault = Vault::new(&key(0x71), &key(0x72), &url).expect("vault");
    let new = NewContact {
        phone: Some(SecretString::from("+19285550186".to_owned())),
        ..NewContact::default()
    };
    let homeowner = store_contact(&mut db, &vault, &new).await.expect("contact");
    let pool = pool();
    let job = Connected {
        homeowner,
        ..stranger()
    };
    let line = assign_number(&mut db, &pool, job, at())
        .await
        .expect("line");
    crowd(&mut db, line.number().as_str()).await;
    let (sid, leg) = (format!("CA{:032}", 41), format!("CA{:032}", 42));
    call_start_confirmed(&mut db, line.id(), &sid, &leg, at())
        .await
        .expect("start");
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let caller = SecretString::from("+19285550187".to_owned());
    let keys = VoiceKeys {
        id_secret: &secret,
        version: 1,
        pool: pool.numbers(),
    };
    let call = VoiceCall {
        call: IncomingCall {
            pool_number: line.number().as_str(),
            caller: &caller,
        },
        call_sid: &sid,
        attestation: Attestation::A,
        try_no: 0,
        entered: None,
    };
    let (counts, _guard) = counted(&mut db).await;
    let before = counts.now().1;
    let reply = voice_turn(&mut db, &vault, &keys, &call, at()).await;
    assert!(matches!(reply, Ok(VoiceReply::Dial(_))));
    let rows = counts.now().1 - before;
    assert!(rows < 20, "{rows} rows");
}
