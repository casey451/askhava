//! D-5997 (b), T873: `hold_911`'s text path on a request whose `Request` text the guard
//! refuses (no consent record; `reply_step`'s own guard keeps the route from reaching it, so
//! the case calls it directly). Fake data only.

use laftly_ops::api::{alert_open, audited};
use secrecy::SecretString;
use sqlx::types::Uuid;

use super::pairs::{decode_pairs, replace_pairs, stored_pairs};
use super::timing::hold_911;
use super::trade_questions::{keep_held_words, step_words};
use crate::models::IntakeError;

thread_local! {
    /// Catalog label reads made by [`super::pairs::catalog_labels`] on this test thread (L-1786).
    pub(super) static CATALOG_LABEL_READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn pair_rows(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter()
        .map(|(trade, choice)| ((*trade).to_owned(), (*choice).to_owned()))
        .collect()
}

async fn decoded(db: &mut Db, rows: &[(&str, &str)]) -> (Vec<(String, String)>, u32) {
    CATALOG_LABEL_READS.with(|n| n.set(0));
    let got = decode_pairs(db, pair_rows(rows)).await.expect("decode");
    (got, CATALOG_LABEL_READS.with(std::cell::Cell::get))
}

/// TD-INT-22 (INT-049, AI-028, LIC-017, D-7601): her held description and this turn's reply as
/// one text, neither twice; a reply with no letter outside the scrubber's mark adds nothing.
#[test]
fn td_int_22_her_description_and_reply_are_one_text() {
    for (held, reply, text) in [
        ("", "movers", "movers"),
        ("", "", ""),
        ("bees in the wall", "", "bees in the wall"),
        ("bees in the wall", "2 [removed]", "bees in the wall"),
        (
            "bees in the wall",
            "a big nest",
            "bees in the wall a big nest",
        ),
        (
            "bees in the wall",
            "bees in the wall a nest",
            "bees in the wall a nest",
        ),
    ] {
        assert_eq!(step_words(held, reply), text, "{held} + {reply}");
    }
}

/// L-1786, D-4618: catalog-only fallback labels decode in stored order, licensed-only labels
/// stay, and each distinct fallback trade reads the catalog once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn decode_pairs_reads_catalog_labels_once_per_fallback_trade(mut db: Db) {
    laftly_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    let compiled_in = [
        ("handyman", "door_repair"),
        ("pool_repair", "gas_pool_heater"),
    ];
    let (compiled, reads) = decoded(&mut db, &compiled_in).await;
    assert_eq!(
        compiled,
        pair_rows(&[
            ("handyman", "door repair"),
            ("pool_repair", "gas pool heater")
        ])
    );
    assert_eq!(reads, 0);

    let fallback = [
        ("pool_repair", "pump_repair"),
        ("pool_repair", "filter_repair"),
        ("pool_repair", "pool_leak"),
        ("pool_repair", "equipment_replacement"),
        ("pool_repair", "gas_pool_heater"),
        ("pool_repair", "pump_repair"),
        ("pool_repair", "not_a_catalog_label"),
        ("pool_cleaning", "weekly_pool_service"),
        ("pool_cleaning", "chemical_balancing"),
        ("handyman", "door_repair"),
    ];
    let (pool, reads) = decoded(&mut db, &fallback).await;
    let expect = [
        ("pool_repair", "pump repair"),
        ("pool_repair", "filter repair"),
        ("pool_repair", "pool leak"),
        ("pool_repair", "equipment replacement"),
        ("pool_repair", "gas pool heater"),
        ("pool_cleaning", "weekly pool service"),
        ("pool_cleaning", "chemical balancing"),
        ("handyman", "door repair"),
    ];
    assert_eq!(pool, pair_rows(&expect));
    assert_eq!(reads, 2);
}

/// D-4602, D-105, D-7596: every enabled catalog pair, stored as a code as an AI reading's is,
/// reads back as itself and is then its trade's one candidate, whatever its label says alone
/// (the roof's "leak repair" is also plumbing's).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn every_catalog_pair_stays_its_trades_one_candidate(mut db: Db) {
    laftly_catalog::api::load_embedded(&mut db)
        .await
        .expect("catalog");
    let catalog = laftly_catalog::api::embedded().expect("catalog file");
    for category in catalog.categories.iter().filter(|c| c.enabled) {
        for label in &category.job_types {
            let pair = [(category.id.clone(), label.clone())];
            let code = super::label_code(&label.to_lowercase());
            let (read, _) = decoded(&mut db, &[(&category.id, &code)]).await;
            assert_eq!(read, pair);
            let found = super::pairs::rebuilt(&category.id, &read);
            assert_eq!(found.job_types, pair);
            assert_eq!(found.which_fits, None, "{pair:?}");
        }
    }
}

/// Same-clock replacements do not resurrect another job's old or boundary candidates.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn scoped_replacements_at_same_time(mut db: Db) {
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let msg = text(1, "my furnace");
    let id = on_text(&mut db, &secret, &msg, Settings::default())
        .await
        .expect("open")
        .conversation
        .expect("request");
    let at = msg.received_at;
    crate::models::insert_plain(&mut db, id, (super::TRADE_READING, "handyman"), at)
        .await
        .expect("first");
    crate::models::insert_plain(&mut db, id, (super::TRADE_READING, "hvac_repair"), at)
        .await
        .expect("second");
    let first = vec![
        ("handyman".to_owned(), "door repair".to_owned()),
        ("plumbing_repair".to_owned(), "leak repair".to_owned()),
    ];
    let second = vec![("hvac_repair".to_owned(), "AC not cooling".to_owned())];
    let replacement = vec![("handyman".to_owned(), "drywall patch".to_owned())];
    replace_pairs(&mut db, id, "handyman", &first, at)
        .await
        .expect("first set");
    replace_pairs(&mut db, id, "hvac_repair", &second, at)
        .await
        .expect("second set");
    assert_eq!(
        stored_pairs(&mut db, id, "handyman")
            .await
            .expect("unchanged first"),
        first
    );
    replace_pairs(&mut db, id, "handyman", &replacement, at)
        .await
        .expect("replace");
    assert_eq!(
        stored_pairs(&mut db, id, "handyman").await.expect("first"),
        replacement
    );
    assert_eq!(
        stored_pairs(&mut db, id, "hvac_repair")
            .await
            .expect("second"),
        second
    );
}
use crate::rules::{Inbound, Settings};
use crate::service::{TextIn, on_text, safe_hold};

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

fn text(inbox: u128, words: &str) -> TextIn<'_> {
    TextIn {
        inbox_id: Uuid::from_u128(inbox),
        contact: Uuid::from_u128(0x0873_0001),
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: "2026-11-02T18:00:00Z".parse().expect("time"),
    }
}

/// A refused INT-004 text never rolls the hold back: no text, the hold stamped 'none', its
/// audit row and the High call-back alert on her contact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_refused_smell_text_still_holds(mut db: Db) {
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let opened = on_text(
        &mut db,
        &secret,
        &text(1, "my furnace"),
        Settings::default(),
    )
    .await;
    let id = opened.expect("open").conversation.expect("request");
    let queued = hold_911(&mut db, &secret, (&text(2, "1"), id), 1).await;
    assert_eq!(queued.expect("held"), None);
    assert!(safe_hold(&mut db, id).await.expect("hold"));
    let got = sqlx::query_scalar!(
        "SELECT matched || ':' || warned_by FROM intake.emergency_event \
         WHERE conversation_id = $1",
        id
    )
    .fetch_all(&mut *db)
    .await
    .expect("events");
    assert_eq!(got, [Some("gas:none".to_owned())]);
    let her = ("privacy.contact", Uuid::from_u128(0x0873_0001));
    let alert = laftly_messaging::api::CALL_BACK_ALERT;
    assert!(alert_open(&mut db, alert, her).await.expect("alert"));
    let matched = ("intake.conversation", id);
    let audit = audited(&mut db, "intake.emergency_matched", matched).await;
    assert!(audit.expect("audit"));
}

/// L-1790, PRIV-008: a failed delete of the held first-text words is a database failure.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_failed_held_words_delete_is_a_database_error(mut db: Db) {
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let first = text(1, "my furnace");
    let opened = on_text(&mut db, &secret, &first, Settings::default()).await;
    let id = opened.expect("open").conversation.expect("request");
    sqlx::query(
        "INSERT INTO quotes.job_description (request_id, job_id, message_id, words, recorded_at) \
         VALUES ($1, $1, $2, 'my furnace', now())",
    )
    .bind(id)
    .bind(first.inbox_id)
    .execute(&mut *db)
    .await
    .expect("held words");
    sqlx::query("ALTER TABLE quotes.shown_card RENAME TO shown_card_away_for_test")
        .execute(&mut *db)
        .await
        .expect("fixture");
    let job = Uuid::from_u128(0x1790);
    let got = keep_held_words(&mut db, (id, job), first.received_at).await;
    assert!(matches!(got, Err(IntakeError::Database)), "{got:?}");
}
