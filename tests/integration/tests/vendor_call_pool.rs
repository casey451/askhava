//! D-2349, D-3041 (Hermes L-1815): a worker handler holds no pooled connection across a provider
//! call. The pool has one connection and the fake provider takes a connection from that same pool
//! inside its call, as a second request would; a handler that held its connection across the call
//! leaves the fake waiting until its acquire times out. Every ID is fake.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use askhava_core::api::Claimed;
use askhava_intake::api::{PICTURE_TEXT_KIND, PictureKeys, PictureSource, run_picture_text_at};
use jiff::Timestamp;
use secrecy::SecretString;
use serde_json::json;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use sqlx::types::Uuid;

/// A pool of one connection on `pool`'s database, giving up on a wait after two seconds.
async fn pool_of_one(pool: &PgPool) -> PgPool {
    PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_secs(2))
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("pool")
}

/// A provider whose discard takes a connection from the handler's own pool; counts the discards
/// that got one.
struct PoolMedia {
    pool: PgPool,
    reached: AtomicUsize,
}

impl PictureSource for PoolMedia {
    async fn discard(&self, _url: &str) -> bool {
        let held = self.pool.acquire().await;
        if held.is_ok() {
            self.reached.fetch_add(1, Ordering::SeqCst);
        }
        held.is_ok()
    }
}

/// L-1815 (INT-044, PRIV-014): a picture text for no open request is discarded at the provider
/// with no pooled connection held, so on a pool of one each discard gets a connection.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn a_picture_discard_holds_no_connection(pool: PgPool) {
    let one = pool_of_one(&pool).await;
    let keys = Arc::new(PictureKeys {
        source: PoolMedia {
            pool: one.clone(),
            reached: AtomicUsize::new(0),
        },
        secret: SecretString::from("fake-id-secret-vendor-call-pool"),
    });
    let task = Claimed {
        id: 1,
        kind: PICTURE_TEXT_KIND.to_owned(),
        payload: json!({ "inbox": Uuid::from_u128(0x1815).to_string(),
                         "message": "MM00000000000000000000000000001815",
                         "media": ["ME00000000000000000000000000000001",
                                   "ME00000000000000000000000000000002"] }),
        attempts: 1,
    };
    let now = Timestamp::from_second(1_793_000_000).expect("time");
    let ran = run_picture_text_at(one.clone(), Arc::clone(&keys), task, now);
    let ran = tokio::time::timeout(Duration::from_secs(20), ran).await;
    assert!(matches!(ran, Ok(Ok(()))), "the run finished");
    assert_eq!(keys.source.reached.load(Ordering::SeqCst), 2);
}
