//! The Confirm page as its own route serves it to the picked business's owner (PICK-021), for
//! tests that read its words. No payment settings part is given, so the page takes no card and
//! Stripe is never called. Fake data only.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{
    AdapterError, AdapterMode, Charge, IdempotencyKey, PaymentIntent, PaymentsAdapter,
};
use laftly_businesses::api::add_owner;
use laftly_core::api::{ClientIpPolicy, ManualClock};
use laftly_payments::api::{
    IntentStripe, Releasable, ReleaseError, ReleaseSink, StripeAccount, StripeWebhook,
};
use laftly_portals::api::{
    ApprovalSecret, ConfirmRoute, CookieJar, Realm, SecretAnswer, confirm_routes, start_session,
};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

/// A Stripe that takes no call.
struct NoStripe;

impl PaymentsAdapter for NoStripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn create_payment_intent(
        &self,
        _: &IdempotencyKey,
        _: Charge<'_>,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn fetch_payment_intent(&self, _: &str) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn create_refund(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }
}

impl IntentStripe for NoStripe {
    async fn create_intent(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: u32,
        _: &str,
    ) -> Result<String, AdapterError> {
        Err(AdapterError::NotSent)
    }

    async fn confirm_intent(
        &self,
        _: &IdempotencyKey,
        _: &str,
        _: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        Err(AdapterError::NotSent)
    }
}

/// Reading the page releases nothing.
struct NoRelease;

impl ReleaseSink for NoRelease {
    async fn release(&self, _: Releasable) -> Result<(), ReleaseError> {
        panic!("a page load releases nothing");
    }
}

/// Reading the page confirms no payment.
struct NoPress;

impl ApprovalSecret for NoPress {
    fn confirm_keeping_secret<'a>(
        &'a self,
        _: &'a IdempotencyKey,
        _: &'a str,
        _: &'a str,
    ) -> SecretAnswer<'a> {
        panic!("a page load confirms no payment");
    }
}

/// A session at `at` for a new owner of a new business row `business`.
async fn owner_session(pool: &PgPool, business: Uuid, at: Timestamp) -> CookieJar {
    let mut db = pool.acquire().await.expect("db");
    sqlx::query(
        "INSERT INTO businesses.business (id, status, created_at, status_changed_at) \
         VALUES ($1, 'active', now(), now())",
    )
    .bind(business)
    .execute(&mut *db)
    .await
    .expect("business");
    let owner = add_owner(&mut db, business, Uuid::new_v4(), at).await;
    let login = (Realm::Business, owner.expect("owner"));
    let day = SignedDuration::from_hours(24);
    let jar = start_session(&mut db, CookieJar::new(), login, day, at).await;
    sqlx::query(
        "INSERT INTO portals.business_session (session_id, business_id) \
         SELECT id, $1 FROM portals.session WHERE actor_id = $2",
    )
    .bind(business)
    .bind(login.1)
    .execute(&mut *db)
    .await
    .expect("the session's business");
    jar.expect("session")
}

/// The Confirm page of `pick`, loaded at `at` by an owner of `business`, which has no row yet.
pub async fn confirm_page_served(
    pool: &PgPool,
    (business, pick): (Uuid, Uuid),
    at: Timestamp,
) -> String {
    let jar = owner_session(pool, business, at).await;
    let none: [(String, String); 0] = [];
    let hooks = StripeWebhook {
        pool: pool.clone(),
        stripe: NoStripe,
        secret: SecretString::from("whsec_fake"),
        account: StripeAccount {
            live: false,
            account: "acct_fake".to_owned(),
        },
        mode: AdapterMode::StandIn,
        stand_in_host: IpAddr::V4(Ipv4Addr::LOCALHOST),
        client_ip: ClientIpPolicy::from_pairs(none).expect("policy"),
        clock: Arc::new(ManualClock::new(at)),
        sink: NoRelease,
    };
    let app = confirm_routes(ConfirmRoute {
        hooks: Arc::new(hooks),
        settings: None,
        approval: Arc::new(NoPress),
    });
    let cookies: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let mut request = Request::get(format!("/b/picks/{pick}/confirm"))
        .header(header::HOST, "laftly.test")
        .header(header::COOKIE, cookies.join("; "))
        .body(Body::empty())
        .expect("request");
    let peer = SocketAddr::from(([203, 0, 113, 21], 40_000));
    request.extensions_mut().insert(ConnectInfo(peer));
    let response = app.oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    let page = String::from_utf8(bytes.to_vec()).expect("utf-8");
    assert_eq!(status, StatusCode::OK, "{page}");
    page.replace("&#39;", "'")
}
