//! TD-SEC-31 at the route (SEC-039, SEC-049); the database cases of the release are in
//! `tests/integration/tests/confirm_and_pay.rs`, those of the dispatch
//! `tests/integration/tests/stripe_webhook_dispatch.rs` (TD-FEE-43). Fake data only.
use std::sync::Mutex;

use axum::body::Body;
use axum::http::Request;
use hmac::{Hmac, KeyInit, Mac};
use laftly_adapters::api::StripePayments;
use laftly_core::api::ManualClock;
use sha2::Sha256;
use tower::ServiceExt;

use super::*;

const SECRET: &str = "whsec_fake_signing_secret_for_tests";
const STAND_IN: [u8; 4] = [127, 0, 0, 1];

#[derive(Default)]
struct Recorded(Mutex<Vec<Uuid>>);

impl ReleaseSink for Arc<Recorded> {
    async fn release(&self, cleared: Releasable) -> Result<(), ReleaseError> {
        self.0
            .lock()
            .map_err(|_| ReleaseError::Database)?
            .push(cleared.pick());
        Ok(())
    }
}

fn hooks(
    mode: AdapterMode,
    live: bool,
    sink: Arc<Recorded>,
) -> Arc<StripeWebhook<StripePayments, Arc<Recorded>>> {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_secs(1))
        .connect_lazy("postgres://fake@127.0.0.1:1/none")
        .expect("a lazy pool");
    let stripe = StripePayments::new("http://127.0.0.1:1", SecretString::from("sk_test_fake"))
        .expect("a client");
    let none: [(String, String); 0] = [];
    Arc::new(StripeWebhook {
        pool,
        stripe,
        secret: SecretString::from(SECRET),
        account: StripeAccount {
            live,
            account: "acct_fake".to_owned(),
        },
        mode,
        stand_in_host: IpAddr::from(STAND_IN),
        client_ip: ClientIpPolicy::from_pairs(none).expect("default policy"),
        clock: Arc::new(ManualClock::new(
            jiff::Timestamp::from_second(1_800_000_000).expect("time"),
        )),
        sink,
    })
}

fn event(kind: &str, livemode: bool) -> String {
    format!(
        r#"{{"id":"evt_fake1","type":"{kind}","livemode":{livemode},"data":{{"object":{{"id":"pi_fake1","metadata":{{"pick_id":"{}"}}}}}}}}"#,
        Uuid::nil()
    )
}

fn signed(body: &str, secret: &str) -> String {
    let stamp = "1800000000";
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(secret.as_bytes()).expect("key");
    mac.update(format!("{stamp}.{body}").as_bytes());
    let sig: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("t={stamp},v1={sig}")
}

async fn post(
    hooks: Arc<StripeWebhook<StripePayments, Arc<Recorded>>>,
    from: [u8; 4],
    body: String,
    signature: String,
) -> StatusCode {
    post_with(hooks, from, &[], body, signature).await
}

async fn post_with(
    hooks: Arc<StripeWebhook<StripePayments, Arc<Recorded>>>,
    from: [u8; 4],
    extra: &[(&str, String)],
    body: String,
    signature: String,
) -> StatusCode {
    let mut builder = Request::post(STRIPE_WEBHOOK_PATH).header("stripe-signature", signature);
    for (name, value) in extra {
        builder = builder.header(*name, value);
    }
    let mut request = builder.body(Body::from(body)).expect("a request");
    let peer = SocketAddr::from((from, 443));
    request.extensions_mut().insert(ConnectInfo(peer));
    let reply = stripe_webhook_routes(hooks)
        .oneshot(request)
        .await
        .expect("an answer");
    reply.status()
}

#[tokio::test]
async fn td_sec_31_a_forged_signature_gets_403() {
    let sink = Arc::new(Recorded::default());
    let body = event(SUCCEEDED_EVENT, false);
    let forged = signed(&body, "whsec_someone_else");
    let status = post(
        hooks(AdapterMode::StandIn, false, sink.clone()),
        STAND_IN,
        body,
        forged,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(sink.0.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn td_sec_31_stand_in_mode_takes_only_the_stand_ins_host() {
    let sink = Arc::new(Recorded::default());
    let body = event("charge.updated", false);
    let sig = signed(&body, SECRET);
    let hooks = hooks(AdapterMode::StandIn, false, sink.clone());
    let other = post(hooks.clone(), [10, 0, 0, 9], body.clone(), sig.clone()).await;
    assert_eq!(other, StatusCode::FORBIDDEN);
    let stand_in = post(hooks, STAND_IN, body, sig).await;
    assert_eq!(stand_in, StatusCode::OK);
    assert!(sink.0.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn td_sec_31_sandbox_refuses_an_address_off_stripes_list() {
    let sink = Arc::new(Recorded::default());
    let body = event(SUCCEEDED_EVENT, false);
    let sig = signed(&body, SECRET);
    let status = post(
        hooks(AdapterMode::Sandbox, false, sink.clone()),
        [203, 0, 113, 7],
        body,
        sig,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(sink.0.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn td_sec_31_sandbox_reads_only_the_edge_header_never_a_forwarded_or_cloudflare_one() {
    let sink = Arc::new(Recorded::default());
    let hooks = hooks(AdapterMode::Sandbox, false, sink.clone());
    let stripe_ip = laftly_adapters::api::webhook_source_list()
        .first()
        .expect("the committed Stripe list")
        .to_string();
    let body = event("charge.updated", false);
    let sig = signed(&body, SECRET);
    let off_list = [203, 0, 113, 7];
    for name in ["x-forwarded-for", "cf-connecting-ip", "forwarded"] {
        let forged = [(name, stripe_ip.clone())];
        let status = post_with(hooks.clone(), off_list, &forged, body.clone(), sig.clone());
        assert_eq!(status.await, StatusCode::FORBIDDEN, "{name} is never read");
    }
    let edge = [("x-real-ip", "203.0.113.8".to_owned())];
    let status = post_with(hooks.clone(), off_list, &edge, body.clone(), sig.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "an off-list edge address");
    let edge = [("x-real-ip", stripe_ip)];
    let status = post_with(hooks, off_list, &edge, body, sig).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "the edge header, which Railway overwrites"
    );
    assert!(sink.0.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn td_sec_31_a_test_mode_event_at_the_live_endpoint_builds_no_proof() {
    let sink = Arc::new(Recorded::default());
    let body = event(SUCCEEDED_EVENT, false);
    let sig = signed(&body, SECRET);
    let status = post(
        hooks(AdapterMode::StandIn, true, sink.clone()),
        STAND_IN,
        body,
        sig,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "acknowledged, so Stripe stops resending"
    );
    assert!(
        sink.0.lock().expect("lock").is_empty(),
        "no release from a test-mode event"
    );
}

/// SEC-017: this lazy pool fails at the first read, the event lookup, so it shows only
/// that an unreachable database asks Stripe to resend. The failed pick read itself is
/// `td_fee_25_a_success_whose_pick_store_is_down_is_resent_not_released` in
/// `tests/integration/tests/stripe_webhook_dispatch.rs`.
#[tokio::test]
async fn a_success_with_no_database_is_resent_not_released() {
    let sink = Arc::new(Recorded::default());
    let body = event(SUCCEEDED_EVENT, false);
    let sig = signed(&body, SECRET);
    let status = post(
        hooks(AdapterMode::StandIn, false, sink.clone()),
        STAND_IN,
        body,
        sig,
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(sink.0.lock().expect("lock").is_empty());
}

/// A success with no readable pick is never acknowledged unread: it goes to the
/// database, so with none reachable Stripe is asked to resend; nothing is released. This lazy
/// pool fails at the first read, so the recording itself is guarded by `td_fee_53` in
/// `tests/integration/tests/stripe_webhook_dispatch.rs`.
#[tokio::test]
async fn an_event_without_a_pick_releases_nothing_and_reaches_the_database() {
    let sink = Arc::new(Recorded::default());
    let body = r#"{"id":"evt_fake2","type":"payment_intent.succeeded","livemode":false,"data":{"object":{"id":"pi_fake2","metadata":{"pick_id":"not-a-pick"}}}}"#.to_owned();
    let sig = signed(&body, SECRET);
    let status = post(
        hooks(AdapterMode::StandIn, false, sink.clone()),
        STAND_IN,
        body,
        sig,
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(sink.0.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn td_fee_43_an_event_nothing_acts_on_never_reaches_the_database() {
    let sink = Arc::new(Recorded::default());
    let hooks = hooks(AdapterMode::StandIn, false, sink.clone());
    let object = r#"{"id":"re_Fake1","status":"succeeded"}"#;
    let bodies = [
        format!(r#"{{"id":"evt_fake3","type":"refund.updated","livemode":false,"account":"acct_other","data":{{"object":{object}}}}}"#),
        format!(r#"{{"id":"evt_bad-id","type":"refund.updated","livemode":false,"data":{{"object":{object}}}}}"#),
        r#"{"id":"evt_fake4","type":"customer.created","livemode":false,"data":{"object":{"id":"cus_Fake1"}}}"#.to_owned(),
    ];
    for body in bodies {
        let sig = signed(&body, SECRET);
        let status = post(hooks.clone(), STAND_IN, body, sig).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "acknowledged before any database read"
        );
    }
    assert!(sink.0.lock().expect("lock").is_empty());
}
