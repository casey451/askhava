//! L-0107 (CON-025, TXT-038; D-7402): the web chat's code step reads the typed number once, and
//! its `+1` and ten digits are both what finds or stores her contact and the only number the
//! Verify step is given, for the send and the check. Before, the vault lookup normalized the
//! number while Verify got it as typed. PostgreSQL, fake data only (fake numbers and keys).

use std::sync::{Mutex, PoisonError};

use jiff::{SignedDuration, Timestamp};
use laftly_messaging::api::Language;
use laftly_privacy::api::Vault;
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;

use crate::api::{
    ChatError, ChatIn, ChatSettings, Checked, CodeStep, chat_message, check_code, send_code,
    send_code_pooled, start_chat,
};
use crate::rules::Settings;

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

const RIGHT: &str = "246810";

/// A Verify step that keeps every number it is given; only [`RIGHT`] is right.
#[derive(Default)]
struct Recording(Mutex<Vec<String>>);

impl Recording {
    fn keep(&self, number: &SecretString) {
        let mut told = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        told.push(number.expose_secret().to_owned());
    }

    fn told(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl CodeStep for Recording {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, crate::api::ChatError> {
        Ok(true)
    }

    async fn send(&self, number: &SecretString, _key: &str) -> Result<(), ChatError> {
        self.keep(number);
        Ok(())
    }

    async fn check(&self, number: &SecretString, code: &str) -> Result<bool, ChatError> {
        self.keep(number);
        Ok(code == RIGHT)
    }
}

/// Fake test-only vault keys (base64 of 32 repeated bytes).
fn vault() -> Vault {
    let seal = SecretString::from("1:MTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTE=".to_owned());
    let index = SecretString::from("1:MjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjI=".to_owned());
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&seal, &index, &url).expect("vault")
}

fn at(minute: i64) -> Timestamp {
    let start: Timestamp = "2026-11-02T18:00:00Z".parse().expect("instant");
    start + SignedDuration::from_mins(minute)
}

/// One chat `n` that asks for a code to `typed` and checks the right one; whether it verified.
async fn verified(db: &mut Db, code: &Recording, (n, typed): (u8, &str)) -> bool {
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let (vault, key) = (
        vault(),
        SecretString::from(format!("fake-session-key-{n:02}")),
    );
    let minute = i64::from(n) * 10;
    start_chat(db, &key, None, at(minute)).await.expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(u128::from(n)),
        words: "my front door is sticking badly",
        received_at: at(minute + 1),
    };
    let chat = chat_message(db, &secret, &key, &first, Settings::default()).await;
    chat.expect("message");
    let number = SecretString::from(typed.to_owned());
    let sent = send_code(db, (&vault, code), &key, &number, at(minute + 2)).await;
    assert!(sent.expect("send"), "{typed}: a code was sent");
    let s = ChatSettings {
        language: Language::En,
        settings: Settings::default(),
        ip: None,
    };
    let parts = (&secret, &vault, code);
    let checked = check_code(db, parts, &key, (&number, RIGHT), (s, at(minute + 3))).await;
    matches!(checked.expect("check"), Checked::Verified(..))
}

/// L-0107: however she types her number, Verify sends to and checks `+1` and its ten digits.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn verify_gets_the_number_her_contact_was_found_by(mut db: Db) {
    let code = Recording::default();
    let typed = [
        "(928) 555-0177",
        "928.555.0177",
        "+9285550177",
        "928-555-0178",
    ];
    for (n, number) in (1u8..).zip(typed) {
        assert!(verified(&mut db, &code, (n, number)).await, "{number}");
    }
    let mut want = vec!["+19285550177".to_owned(); 6];
    want.extend(vec!["+19285550178".to_owned(); 2]);
    assert_eq!(code.told(), want);
}

/// A Verify step that takes a connection from the caller's own pool inside the send, as a second
/// request would; refuses the send when it gets none.
struct PoolStep(sqlx::PgPool);

impl CodeStep for PoolStep {
    /// This fake counts no send.
    async fn admit_send(
        &self,
        _: &mut sqlx::PgConnection,
        _: Option<sqlx::types::Uuid>,
        _: jiff::Timestamp,
    ) -> Result<bool, crate::api::ChatError> {
        Ok(true)
    }

    async fn send(&self, _number: &SecretString, _key: &str) -> Result<(), ChatError> {
        let held = self.0.acquire().await;
        held.map(drop).map_err(|_| ChatError::CodeStep)
    }

    async fn check(&self, _number: &SecretString, code: &str) -> Result<bool, ChatError> {
        Ok(code == RIGHT)
    }
}

/// L-2461 (CON-025, AVAIL-01, D-2349, D-3041): the web chat's code send for a request holds no
/// pooled connection while Verify sends, so on a pool of one connection the code goes.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_chat_code_send_holds_no_connection_across_verify(pool: sqlx::PgPool) {
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let key = SecretString::from("fake-session-key-pool".to_owned());
    let mut db = pool.acquire().await.expect("db");
    start_chat(&mut db, &key, None, at(0)).await.expect("start");
    let first = ChatIn {
        message_id: Uuid::from_u128(0x2461),
        words: "my front door is sticking badly",
        received_at: at(1),
    };
    let chat = chat_message(&mut db, &secret, &key, &first, Settings::default()).await;
    chat.expect("message");
    drop(db);
    let one = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(2))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("pool");
    let number = SecretString::from("(928) 555-0179".to_owned());
    let step = PoolStep(one.clone());
    let sent = send_code_pooled(&one, (&vault(), &step), &key, &number, at(2)).await;
    assert_eq!(sent, Ok(true));
}
