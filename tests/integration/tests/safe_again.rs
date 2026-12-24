//! The text that asks again for SAFE while a 911 text's hold waits (TD-INT-69; INT-004, INT-005,
//! INT-025, CON-021, TXT-002, QH-004, D-7635), through the route's entry, `receive_raw_reply`.
//!
//! The first reply that is neither SAFE nor a new hazard gets it, whichever path took the reply; it goes
//! once per hold, a second time only for a bare "ok" or "yes", never for a hazard, an opt-out or a
//! request that may not be texted, and never twice for one reply. Fake IDs, keys and words only.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    Handled, RawReply, Reply, SAFE_AGAIN_TEMPLATE, TextIn, note_help, receive_raw_reply,
};
use laftly_privacy::api::Vault;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

const SPANISH_ON: Settings = Settings {
    spanish_conversations_on: true,
    safety_call_on: false,
};
const EN: &str = "Laftly: We can't send help. If anyone is in danger, call 911. Your request waits \
                  until you reply SAFE.";
const ES: &str = "Laftly: No podemos enviar ayuda. Si alguien está en peligro, llame al 911. Su \
                  solicitud espera hasta que responda SEGURO.";
const WAITS: &str = "SELECT count(*) FROM intake.emergency_event e JOIN intake.conversation c \
                     ON c.id = e.conversation_id JOIN intake.homeowner h ON h.id = c.homeowner_id \
                     WHERE h.contact_id = $1 AND e.text_queued_at IS NOT NULL AND e.safe_at IS NULL";

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x69), &key(0x6a), &url).expect("vault")
}

/// 11 p.m. in Arizona and `minute` minutes, inside quiet hours.
fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T23:00:00-07:00".parse().expect("time");
    start + SignedDuration::from_mins(minute)
}

/// `words` from fake contact `her` at `minute`; the minute makes the message's ID.
async fn post(db: &mut PgConnection, her: u128, words: &str, minute: i64) -> Reply {
    post_as(db, her, (words, false), minute).await
}

async fn post_as(
    db: &mut PgConnection,
    her: u128,
    (words, opt_out): (&str, bool),
    minute: i64,
) -> Reply {
    let msg = TextIn {
        inbox_id: Uuid::from_u128((her << 32) + u128::from(minute.unsigned_abs())),
        contact: Uuid::from_u128(her),
        inbound: Inbound {
            words,
            opt_out,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at(minute),
    };
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let (raw, vault) = (SecretString::from(words.to_owned()), vault());
    let keys = RawReply {
        raw: &raw,
        vault: &vault,
    };
    receive_raw_reply(db, &secret, (&msg, keys), (SPANISH_ON, &[]))
        .await
        .expect("reply")
}

/// Every time she was asked again, oldest first: the body and until when it may go at any hour.
async fn asked(db: &mut PgConnection, her: u128) -> Vec<(String, Option<Timestamp>)> {
    let rows: Vec<(String, Option<jiff_sqlx::Timestamp>)> = sqlx::query_as(
        "SELECT body, quiet_exempt_until FROM messaging.outbox WHERE recipient_id = $1 \
         AND template_id = $2 ORDER BY quiet_exempt_until",
    )
    .bind(Uuid::from_u128(her))
    .bind(SAFE_AGAIN_TEMPLATE)
    .fetch_all(db)
    .await
    .expect("texts");
    let time =
        |(body, until): (String, Option<jiff_sqlx::Timestamp>)| (body, until.map(|t| t.to_jiff()));
    rows.into_iter().map(time).collect()
}

async fn count(db: &mut PgConnection, sql: &'static str, her: u128) -> i64 {
    sqlx::query_scalar(sql)
        .bind(Uuid::from_u128(her))
        .fetch_one(db)
        .await
        .expect(sql)
}

/// TD-INT-69: once per hold, listed among the reply's texts, exempt from quiet hours for 15 minutes
/// from her own text; the hold still waits, SAFE ends it, and a new hazard's hold may ask again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_69_the_first_unclear_reply_is_asked_again_once(mut db: Db) {
    let her = 0x6901;
    post(&mut db, her, "I smell gas in the kitchen", 0).await;
    assert!(
        asked(&mut db, her).await.is_empty(),
        "never with the 911 text"
    );
    let reply = post(&mut db, her, "I'm ok but my son isn't", 1).await;
    let Reply::Handled(Handled { texts, .. }) = reply else {
        panic!("handled, got {reply:?}");
    };
    let listed: Vec<_> = texts.iter().map(|q| q.template).collect();
    assert_eq!(listed, [SAFE_AGAIN_TEMPLATE]);
    let once = vec![(EN.to_owned(), Some(at(16)))];
    assert_eq!(asked(&mut db, her).await, once);
    post(&mut db, her, "he is upstairs", 2).await;
    post(&mut db, her, "86403", 3).await;
    assert_eq!(asked(&mut db, her).await, once);
    assert_eq!(count(&mut db, WAITS, her).await, 1);
    post(&mut db, her, "we're safe", 4).await;
    assert_eq!(count(&mut db, WAITS, her).await, 0);
    post(&mut db, her, "86403", 5).await;
    assert_eq!(asked(&mut db, her).await, once, "no hold, no asking");
    post(&mut db, her, "I smell gas again", 6).await;
    post(&mut db, her, "my son is in there", 7).await;
    assert_eq!(asked(&mut db, her).await.len(), 2, "a new hold");
}

/// TD-INT-69: a bare "ok" or "yes" keeps the hold and gets the text, also as the answer to it, but
/// never a third time.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_69_a_bare_ok_is_asked_twice_at_most(mut db: Db) {
    let her = 0x6902;
    post(&mut db, her, "I smell gas in the kitchen", 0).await;
    for (minute, words, texts) in [
        (1, "ok", 1),
        (2, "my mom is upstairs", 1),
        (3, "yes thanks", 2),
        (4, "ok", 2),
        (5, "yes", 2),
    ] {
        post(&mut db, her, words, minute).await;
        assert_eq!(asked(&mut db, her).await.len(), texts, "{words}");
    }
    assert_eq!(count(&mut db, WAITS, her).await, 1);
}

/// TD-INT-69: the same reply handled twice sends the text once, a bare "ok" too.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_69_a_retry_sends_nothing_more(mut db: Db) {
    let her = 0x6903;
    post(&mut db, her, "I smell gas in the kitchen", 0).await;
    for _ in 0..3 {
        post(&mut db, her, "ok", 1).await;
    }
    assert_eq!(asked(&mut db, her).await.len(), 1);
}

/// Waits until a connection to this test's database waits on a lock.
async fn blocked(db: &mut PgConnection) {
    for _ in 0..200 {
        let waits: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM pg_stat_activity WHERE datname = current_database() \
             AND wait_event_type = 'Lock')",
        )
        .fetch_one(&mut *db)
        .await
        .expect("activity");
        if waits {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the second text never waited");
}

/// TD-INT-69: a second text that waits on the lock while the first one's hazard is stored is asked too,
/// in an open request and when the hazard is the text that opens it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_69_a_text_that_raced_the_hazard_is_asked(pool: PgPool) {
    for (her, opened) in [(0x6909, true), (0x690a, false)] {
        let mut watch = pool.acquire().await.expect("db");
        if opened {
            post(&mut watch, her, "my kitchen sink is leaking", 0).await;
        }
        let mut hazard = pool.begin().await.expect("tx");
        post(&mut hazard, her, "now I smell gas", 1).await;
        let other = pool.clone();
        let second = tokio::spawn(async move {
            let mut db = other.acquire().await.expect("db");
            post(&mut db, her, "my son is upstairs", 2).await;
        });
        blocked(&mut watch).await;
        hazard.commit().await.expect("commit");
        second.await.expect("second text");
        assert_eq!(count(&mut watch, WAITS, her).await, 1, "opened: {opened}");
        assert_eq!(asked(&mut watch, her).await.len(), 1, "opened: {opened}");
    }
}

/// TD-INT-69: a new hazard or an alarm question inside the hold is not asked again, and uses nothing up.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_69_a_hazard_or_a_beep_is_not_asked(mut db: Db) {
    let her = 0x6904;
    post(&mut db, her, "I smell gas in the kitchen", 0).await;
    post(&mut db, her, "now there is smoke too", 1).await;
    post(&mut db, her, "my CO alarm is beeping", 2).await;
    assert!(asked(&mut db, her).await.is_empty());
    post(&mut db, her, "1", 3).await;
    assert_eq!(asked(&mut db, her).await.len(), 1);
}

/// TD-INT-69 (TXT-002, TXT-003): a Spanish request is asked in Spanish.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_69_a_spanish_request_is_asked_in_spanish(mut db: Db) {
    let her = 0x6905;
    post(&mut db, her, "Hola, huele a gas en mi cocina", 0).await;
    post(&mut db, her, "estoy bien pero mi hijo no", 1).await;
    let bodies: Vec<String> = asked(&mut db, her).await.into_iter().map(|r| r.0).collect();
    assert_eq!(bodies, [ES]);
    post(&mut db, her, "SEGURO", 2).await;
    assert_eq!(count(&mut db, WAITS, her).await, 0);
}

/// TD-INT-69 (CON-008, CON-021): an opt-out gets nothing, nor does a request with no text consent of
/// its own.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_69_no_text_without_consent(mut db: Db) {
    let (stopped, refused) = (0x6906, 0x6907);
    post(&mut db, stopped, "I smell gas in the kitchen", 0).await;
    post_as(&mut db, stopped, ("STOP", true), 1).await;
    assert!(asked(&mut db, stopped).await.is_empty());
    post(&mut db, refused, "I smell gas in the kitchen", 0).await;
    sqlx::query("ALTER TABLE intake.consent_record DISABLE TRIGGER USER")
        .execute(&mut *db)
        .await
        .expect("fixture");
    sqlx::query("DELETE FROM intake.consent_record")
        .execute(&mut *db)
        .await
        .expect("no consent");
    post(&mut db, refused, "my son is upstairs", 1).await;
    assert!(asked(&mut db, refused).await.is_empty());
    assert_eq!(count(&mut db, WAITS, refused).await, 1);
}

/// TD-INT-69 (OPS-036, CON-034): after HELP her words open a help request, and she is still asked for
/// SAFE; SAFE itself ends the hold, never a help request.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_69_after_help_safe_still_counts(mut db: Db) {
    let her = 0x6908;
    post(&mut db, her, "I smell gas in the kitchen", 0).await;
    note_help(&mut db, Uuid::from_u128(her), at(1))
        .await
        .expect("HELP");
    let reply = post(&mut db, her, "my son is upstairs", 2).await;
    assert!(matches!(reply, Reply::HelpRequest(_)), "{reply:?}");
    assert_eq!(asked(&mut db, her).await.len(), 1);
    let reply = post(&mut db, her, "SAFE", 3).await;
    assert!(matches!(reply, Reply::Handled(_)), "{reply:?}");
    assert_eq!(count(&mut db, WAITS, her).await, 0);
}
