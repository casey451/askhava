//! The job's ZIP is read only from a property in the job's own town (CARD-024, INT-049, D-1521;
//! T444, D-3563 (b); related: TD-INT-38, the ZIP step's entry).
//!
//! The card uses both the exact property ID and its town. A later property
//! must not change the ZIP, even if both homes are in the same town.

use std::sync::atomic::{AtomicU64, Ordering};

use jiff::{SignedDuration, Timestamp};
use secrecy::SecretString;
use sqlx::types::Uuid;

use crate::api::{TextIn, conversation, receive_text};
use crate::cards_out::property_zip;
use crate::models;
use crate::rules::{Inbound, Settings};

type Db = sqlx::pool::PoolConnection<sqlx::Postgres>;

const OLDER: (&str, &str) = ("lake_havasu_city", "86403");
const NEWER: (&str, &str) = ("kingman", "86401");

/// A new fake ID for each call.
fn fresh() -> Uuid {
    static NEXT: AtomicU64 = AtomicU64::new(0x4440_0000);
    Uuid::from_u128(u128::from(NEXT.fetch_add(1, Ordering::Relaxed)))
}

/// A fake request whose homeowner has an older property in `OLDER`'s town and a newer one in
/// `NEWER`'s town; returns the request ID and each property ID.
async fn two_towns(db: &mut Db) -> (Uuid, Uuid, Uuid) {
    let contact = fresh();
    let at: Timestamp = "2026-11-02T17:00:00Z".parse().expect("instant");
    let first = TextIn {
        inbox_id: fresh(),
        contact,
        inbound: Inbound {
            words: "my sink is leaking",
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: at,
    };
    let secret = SecretString::from("test-only-id-secret-not-a-real-key".to_owned());
    let handled = receive_text(db, &secret, &first, Settings::default()).await;
    let id = handled.expect("open").conversation.expect("request");
    let row = conversation(db, id).await.expect("read").expect("row");
    let owner = (row.homeowner_id, contact);
    let older = models::insert_property(db, owner, OLDER, at + SignedDuration::from_mins(1))
        .await
        .expect("older property");
    let newer = models::insert_property(db, owner, NEWER, at + SignedDuration::from_mins(2))
        .await
        .expect("newer property");
    (id, older, newer)
}

/// CARD-024, D-1521 (INT-049): keyed by the older property's town, the older property's ZIP is
/// read, never the newer property's ZIP from another town.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn card_024_the_older_town_reads_its_own_zip(mut db: Db) {
    let (_, id, _) = two_towns(&mut db).await;
    let zip = property_zip(&mut db, id, OLDER.0).await.expect("zip");
    assert_eq!(zip.as_deref(), Some(OLDER.1));
}

/// CARD-024, D-1521 (INT-049): keyed by the newer property's town, the newer property's ZIP is
/// read.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn card_024_the_newer_town_reads_its_own_zip(mut db: Db) {
    let (_, _, id) = two_towns(&mut db).await;
    let zip = property_zip(&mut db, id, NEWER.0).await.expect("zip");
    assert_eq!(zip.as_deref(), Some(NEWER.1));
}

/// CARD-024, D-1521 (INT-049): a town with no property of the homeowner reads no ZIP.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn card_024_a_town_with_no_property_reads_no_zip(mut db: Db) {
    let (_, _, id) = two_towns(&mut db).await;
    let zip = property_zip(&mut db, id, "bullhead_city")
        .await
        .expect("zip");
    assert_eq!(zip, None);
}

/// L-1904: another, newer property in the same town cannot supply the card ZIP.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn linked_property_survives_a_newer_zip_in_the_same_town(mut db: Db) {
    let (request, older, _) = two_towns(&mut db).await;
    let row = conversation(&mut db, request)
        .await
        .expect("read")
        .expect("row");
    let at = row.opened_at + SignedDuration::from_mins(3);
    let key = older.simple().to_string();
    models::insert_plain(&mut db, request, ("zip_property", &key), at)
        .await
        .expect("link");
    models::insert_property(&mut db, (row.homeowner_id, fresh()), (OLDER.0, "86404"), at)
        .await
        .expect("newer property");
    let state = models::release_state(&mut db, request).await.expect("read");
    let id = state.property.expect("property");
    assert_eq!(id, older);
    let town = models::property_town(&mut db, id)
        .await
        .expect("town")
        .expect("stored");
    assert_eq!(town, OLDER.0);
    let zip = property_zip(&mut db, id, &town).await.expect("zip");
    assert_eq!(zip.as_deref(), Some(OLDER.1));
}
