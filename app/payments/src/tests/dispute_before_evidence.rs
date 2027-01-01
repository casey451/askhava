//! Checks that a money event is never dropped because the charge's evidence isn't stored yet.
//!
//! A dispute that comes too early answers 500 and raises one alert, however often Stripe sends it,
//! and is recorded once the evidence is there ([`DISPUTE_EARLY_ALERT`]). A dispute on a payment no
//! pick made answers 200. One test runs every such event through the real route.
//! Signed fake Stripe events on PostgreSQL. All IDs are fake.
//! Requirements: FEE-027, FEE-042, FEE-052, SEC-017.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use laftly_adapters::api::{AdapterMode, StripePayments};
use laftly_core::api::{ClientIpPolicy, ManualClock};
use secrecy::SecretString;
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

use crate::api::{
    DISPUTE_EARLY_ALERT, Releasable, ReleaseError, ReleaseSink, STRIPE_WEBHOOK_PATH, StripeAccount,
    StripeWebhook, stripe_webhook_routes,
};

const NOW: i64 = 1_794_500_000;
const SECRET: &str = "whsec_fake_l755_not_a_real_secret";
const STAND_IN: [u8; 4] = [127, 0, 0, 1];
const PICK: Uuid = Uuid::from_u128(0x755_0042);
const INTENT: &str = "pi_FakeL755";

/// A sink no event here may reach.
struct NoRelease;

impl ReleaseSink for NoRelease {
    async fn release(&self, _: Releasable) -> Result<(), ReleaseError> {
        panic!("nothing is released here")
    }
}

type Hooks = Arc<StripeWebhook<StripePayments, NoRelease>>;

fn hooks(pool: PgPool) -> Hooks {
    let stripe = StripePayments::new("http://127.0.0.1:1", SecretString::from("sk_test_fake"))
        .expect("a client");
    let none: [(String, String); 0] = [];
    Arc::new(StripeWebhook {
        pool,
        stripe,
        secret: SecretString::from(SECRET),
        account: StripeAccount {
            live: false,
            account: "acct_FakeL755".to_owned(),
        },
        mode: AdapterMode::StandIn,
        stand_in_host: IpAddr::from(STAND_IN),
        client_ip: ClientIpPolicy::from_pairs(none).expect("policy"),
        clock: Arc::new(ManualClock::new(Timestamp::from_second(NOW).expect("t"))),
        sink: NoRelease,
    })
}

/// Sends event `id` of `kind` about `object`, signed with the endpoint's secret.
async fn send(hooks: &Hooks, id: &str, kind: &str, object: Value) -> StatusCode {
    let body = json!({"id": id, "type": kind, "livemode": false, "data": {"object": object}});
    let body = body.to_string();
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(SECRET.as_bytes()).expect("key");
    mac.update(format!("{NOW}.{body}").as_bytes());
    let sig: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut request = Request::post(STRIPE_WEBHOOK_PATH)
        .header("stripe-signature", format!("t={NOW},v1={sig}"))
        .body(Body::from(body))
        .expect("request");
    let peer = SocketAddr::from((STAND_IN, 443));
    request.extensions_mut().insert(ConnectInfo(peer));
    let reply = stripe_webhook_routes(hooks.clone()).oneshot(request).await;
    reply.expect("answer").status()
}

fn dispute_object(intent: &str) -> Value {
    json!({"id": "dp_FakeL755", "object": "dispute", "amount": 7500, "payment_intent": intent,
        "evidence_details": {"due_by": NOW + 7 * 86_400}})
}

/// The pick's PaymentIntent of $75, with no attempt or evidence row yet.
async fn opened(pool: &PgPool) {
    sqlx::query!(
        "INSERT INTO payments.pick_intent (pick_id, business_id, job_id, amount_cents,
           stripe_intent_id, emergency, created_at) VALUES ($1, $1, $1, 7500, $2, false, now())",
        PICK,
        INTENT
    )
    .execute(pool)
    .await
    .expect("intent");
}

/// The pick's success stored at last: its succeeded attempt and evidence row.
async fn evidenced(pool: &PgPool) {
    sqlx::query!(
        "INSERT INTO payments.charge_attempt (pick_id, try_no, press_id, status, started_at,
           decided_at) VALUES ($1, 1, $1, 'succeeded', now(), now())",
        PICK
    )
    .execute(pool)
    .await
    .expect("attempt");
    sqlx::query!(
        "INSERT INTO payments.charge_evidence (pick_id, business_id, job_id, press_id, try_no,
           idempotency_label, stripe_customer_id, stripe_intent_id, amount_cents, pressed_at,
           charged_at) VALUES ($1, $1, $1, $1, 1, 'pick-' || $1::uuid::text || '-try1', 'cus_FakeL755',
           $2, 7500, now(), now())",
        PICK,
        INTENT
    )
    .execute(pool)
    .await
    .expect("evidence");
}

/// The open early-dispute alerts on the pick, counted through `query_to_xml`: a query macro here
/// names only the `payments` schema (SEC-029), as `server`'s tests read other schemas.
async fn early_alerts(pool: &PgPool) -> i64 {
    let sql = format!(
        "SELECT count(*) AS v FROM ops.alert WHERE kind = '{DISPUTE_EARLY_ALERT}' \
         AND subject_id = '{PICK}'"
    );
    let v = sqlx::query_scalar!(
        r#"SELECT coalesce((xpath('/row/v/text()', query_to_xml($1::text, false, true, '')))[1]::text, '') AS "v!""#,
        sql
    )
    .fetch_one(pool)
    .await
    .expect("alerts");
    v.parse().expect("count")
}

/// (disputes stored, Stripe event rows, open early-dispute alerts on the pick).
async fn stored(pool: &PgPool) -> (i64, i64, i64) {
    let row = sqlx::query!(
        r#"SELECT (SELECT count(*) FROM payments.dispute) AS "disputes!",
                  (SELECT count(*) FROM payments.webhook_event) AS "events!""#
    )
    .fetch_one(pool)
    .await
    .expect("state");
    (row.disputes, row.events, early_alerts(pool).await)
}

/// L-0755: a dispute before its pick's evidence row answers 500 with one alert however often it is
/// resent, then is recorded once when resent after the row exists.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_dispute_before_its_evidence_is_resent_not_dropped(pool: PgPool) {
    opened(&pool).await;
    let hooks = hooks(pool.clone());
    let created = "charge.dispute.created";
    for _ in 0..2 {
        let status = send(&hooks, "evt_FakeL755", created, dispute_object(INTENT)).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(stored(&pool).await, (0, 0, 1));
    }
    evidenced(&pool).await;
    let status = send(&hooks, "evt_FakeL755", created, dispute_object(INTENT)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stored(&pool).await, (1, 1, 1));
}

/// Control (D-1543): a dispute naming a PaymentIntent no pick holds changes nothing and is
/// acknowledged.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_dispute_on_a_charge_no_pick_made_is_acknowledged(pool: PgPool) {
    let hooks = hooks(pool.clone());
    let object = dispute_object("pi_FakeNoPick");
    let status = send(&hooks, "evt_FakeL755b", "charge.dispute.created", object).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stored(&pool).await, (0, 0, 0));
}

/// Class guard (D-2289): every money event that names the pick's PaymentIntent, or its dispute,
/// before the pick's evidence row answers 500 and commits no event row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn every_money_event_before_the_evidence_row_is_resent(pool: PgPool) {
    opened(&pool).await;
    let hooks = hooks(pool.clone());
    let events = [
        (
            "evt_FakeL755c",
            "charge.dispute.created",
            dispute_object(INTENT),
        ),
        (
            "evt_FakeL755d",
            "radar.early_fraud_warning.created",
            json!({"id": "issfr_FakeL755", "payment_intent": INTENT}),
        ),
        (
            "evt_FakeL755e",
            "charge.dispute.closed",
            json!({"id": "dp_FakeL755", "status": "won"}),
        ),
    ];
    for (id, kind, object) in events {
        let status = send(&hooks, id, kind, object).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{kind}");
    }
    let rows = sqlx::query_scalar!(r#"SELECT count(*) AS "rows!" FROM payments.webhook_event"#)
        .fetch_one(&pool)
        .await
        .expect("rows");
    assert_eq!(rows, 0);
}

/// FEE-027: an inquiry is neither an opening nor a chargeback reversal. Replayed
/// deliveries and a second update in the same state must leave refunds available.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn inquiry_updates_only_record_the_event_for_a_known_payment(pool: PgPool) {
    let hooks = hooks(pool.clone());
    let mut object = dispute_object(INTENT);
    object["status"] = json!("warning_needs_response");
    let created = "charge.dispute.created";
    let answer = send(&hooks, "evt_FirstInquiry", created, object).await;
    assert_eq!(answer, StatusCode::OK);
    assert_eq!(stored(&pool).await, (0, 0, 0));

    opened(&pool).await;
    evidenced(&pool).await;
    let updated = "charge.dispute.updated";
    for (index, (kind, status)) in [
        (created, "warning_needs_response"),
        (updated, "warning_under_review"),
        (updated, "warning_closed"),
        ("charge.dispute.closed", "warning_closed"),
    ]
    .into_iter()
    .enumerate()
    {
        let event = format!("evt_Inquiry{index}");
        let mut object = dispute_object(INTENT);
        object["status"] = json!(status);
        for _ in 0..2 {
            assert_eq!(
                send(&hooks, &event, kind, object.clone()).await,
                StatusCode::OK
            );
        }
    }
    assert_eq!(stored(&pool).await, (0, 4, 0));
    let mut db = pool.acquire().await.expect("db");
    assert!(
        !crate::disputes::charge_disputed(&mut db, PICK)
            .await
            .expect("refund check")
    );
}

/// FEE-027, FEE-050: a missing or unusable deadline blocks the refund but never
/// authorizes submission. The first usable deadline wins, even across a replay.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn escalation_gets_its_first_real_deadline_only_once(pool: PgPool) {
    use crate::disputes::{charge_disputed, disputes_of, list_disputes, mark_auto_submit};

    opened(&pool).await;
    evidenced(&pool).await;
    let hooks = hooks(pool.clone());
    let now = Timestamp::from_second(NOW).expect("clock");
    let mut db = pool.acquire().await.expect("db");
    let number = "dp_FakeL755";
    for (index, due) in [None, Some(0), Some(NOW - 1), Some(NOW)]
        .into_iter()
        .enumerate()
    {
        let mut object = dispute_object(INTENT);
        object["evidence_details"] = json!({"due_by": due});
        object["status"] = json!("needs_response");
        let event = format!("evt_Undated{index}");
        let answer = send(&hooks, &event, "charge.dispute.funds_withdrawn", object).await;
        assert_eq!(answer, StatusCode::OK);
        assert!(charge_disputed(&mut db, PICK).await.expect("refund check"));
        assert!(!mark_auto_submit(&mut db, number, now).await.expect("mark"));
        let open = list_disputes(&mut db, now).await.expect("open");
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].due_at, None);
        assert!(!open[0].auto_submit);
    }
    for (index, days) in [7, 9].into_iter().enumerate() {
        let mut object = dispute_object(INTENT);
        object["status"] = json!("under_review");
        object["evidence_details"] = json!({"due_by": NOW + days*86_400});
        let event = format!("evt_Dated{index}");
        let answer = send(&hooks, &event, "charge.dispute.updated", object).await;
        assert_eq!(answer, StatusCode::OK);
        let rows = disputes_of(&mut db, PICK).await.expect("disputes");
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].due_at,
            Timestamp::from_second(NOW + 7 * 86_400).ok()
        );
        assert_eq!(rows[0].amount_cents, 7500);
        assert_eq!(
            mark_auto_submit(&mut db, number, now).await.expect("mark"),
            index == 0
        );
    }
    assert_eq!(stored(&pool).await, (1, 6, 0));
}
