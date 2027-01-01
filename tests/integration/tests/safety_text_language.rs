//! The INT-004 911 text's language through the database (INT-004, INT-037, TD-INT-67, D-7628): a
//! short Spanish 911-list message gets the Spanish text, a Spanish conversation keeps it whatever
//! the reply says, and the answer "2" to the INT-037 question follows the conversation. Fake IDs
//! and words only.

use jiff::{SignedDuration, Timestamp};
use laftly_intake::api::rules::{Check, Inbound, SAFETY_TEMPLATE, Settings, check};
use laftly_intake::api::{TextIn, receive_text};
use secrecy::SecretString;
use sqlx::types::Uuid;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

const SPANISH_ON: Settings = Settings {
    spanish_conversations_on: true,
    safety_call_on: false,
};

/// Homeowner `who`'s texts, a minute apart; the languages of the 911 texts they got, in order.
async fn languages(db: &mut Db, who: u128, words: &[&str], settings: Settings) -> Vec<String> {
    let start: Timestamp = "2026-11-03T17:00:00Z".parse().expect("time");
    let mut got = Vec::new();
    for (n, words) in (0_i64..).zip(words) {
        let msg = TextIn {
            inbox_id: Uuid::from_u128(0x67_0000 + who * 0x100 + u128::from(n.unsigned_abs())),
            contact: Uuid::from_u128(0x68_0000 + who),
            inbound: Inbound {
                words,
                opt_out: false,
                help: false,
                emergency: matches!(check(words, false), Check::Match(_)),
                ai_spanish: None,
            },
            received_at: start + SignedDuration::from_mins(n),
        };
        let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
        let handled = receive_text(db, &secret, &msg, settings)
            .await
            .expect("handled");
        for text in handled.texts {
            if text.template == SAFETY_TEMPLATE {
                got.push(
                    sqlx::query_scalar("SELECT language FROM messaging.outbox WHERE id = $1")
                        .bind(text.outbox_id)
                        .fetch_one(&mut **db)
                        .await
                        .expect("language"),
                );
            }
        }
    }
    got
}

/// TD-INT-67 (INT-004): the first text, with Spanish conversations off, as at launch.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_67_a_first_text_with_one_spanish_word(mut db: Db) {
    let off = Settings::default();
    for (who, (words, language)) in (1..).zip([
        ("huele a gas", "es"),
        ("fuga de gas", "es"),
        ("mi medidor de gas está silbando", "es"),
        ("I smell gas", "en"),
        ("gas smell at Fuego restaurant", "en"),
    ]) {
        assert_eq!(
            languages(&mut db, who, &[words], off).await,
            [language],
            "{words}"
        );
    }
}

/// TD-INT-67 (INT-004): a later reply in a Spanish conversation, and in an English one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_67_a_reply_follows_the_conversation(mut db: Db) {
    let spanish = "Hola, necesito un plomero";
    let english = "my kitchen sink is clogged";
    for (who, (first, reply, language)) in (1..).zip([
        (spanish, "I smell gas", "es"),
        (spanish, "huele a gas", "es"),
        (english, "huele a gas", "es"),
        (english, "I smell gas", "en"),
    ]) {
        let got = languages(&mut db, who, &[first, reply], SPANISH_ON).await;
        assert_eq!(got, [language], "{first} / {reply}");
    }
}

/// TD-INT-67 (INT-037): "2" has no language of its own.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_int_67_the_beep_answer_follows_the_conversation(mut db: Db) {
    for (who, (first, beep, language)) in (1..).zip([
        ("Hola, necesito un plomero", "my CO alarm is beeping", "es"),
        ("my kitchen sink is clogged", "my CO alarm is beeping", "en"),
    ]) {
        assert_eq!(check(beep, false), Check::BeepQuestion);
        let got = languages(&mut db, who, &[first, beep, "2"], SPANISH_ON).await;
        assert_eq!(got, [language], "{first}");
    }
}
