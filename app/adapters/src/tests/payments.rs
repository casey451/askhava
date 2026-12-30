//! The two Confirm-page calls against a one-request scripted vendor that records the
//! request (FEE-014); fake data only.

#[path = "../payments/tests/reconciliation.rs"]
mod reconciliation;

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use secrecy::{ExposeSecret, SecretString};

use super::{Charge, ChargeList, PaymentIntent, PaymentsAdapter, StripePayments, ThreeDs};
use crate::base::{AdapterError, IdempotencyKey};

/// Stops the one-request vendor thread and joins it when the test ends.
struct ScriptedGuard {
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl ScriptedGuard {
    /// Signals shutdown and joins the worker if it ends within `limit`.
    fn finish_within(&mut self, limit: Duration) -> bool {
        self.stop.store(true, Ordering::SeqCst);
        let started = Instant::now();
        while started.elapsed() < limit && !self.worker_finished() {
            thread::sleep(Duration::from_millis(5));
        }
        self.worker_finished() && self.join_worker()
    }

    fn worker_finished(&self) -> bool {
        self.worker.as_ref().is_none_or(JoinHandle::is_finished)
    }

    fn join_worker(&mut self) -> bool {
        match self.worker.take() {
            Some(worker) => worker.join().is_ok(),
            None => true,
        }
    }
}

impl Drop for ScriptedGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.join_worker();
    }
}

/// A client for a vendor that answers one request with `answer` and hands back the request
/// line, headers and body it received. Hold the guard until the test ends so a no-request
/// path still stops the worker.
fn scripted(answer: &'static str) -> (StripePayments, Receiver<String>, ScriptedGuard) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    listener.set_nonblocking(true).expect("nonblocking");
    let port = listener.local_addr().expect("address").port();
    let (send, got) = std::sync::mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let worker_stop = Arc::clone(&stop);
    let worker = thread::spawn(move || serve_one(listener, answer, send, &worker_stop));
    let base = format!("http://127.0.0.1:{port}/stripe");
    let stripe = StripePayments::new(&base, SecretString::from("sk_test_fake")).expect("client");
    (
        stripe,
        got,
        ScriptedGuard {
            stop,
            worker: Some(worker),
        },
    )
}

/// Answers one request, or exits when `stop` is set before a client connects.
fn serve_one(listener: TcpListener, answer: &'static str, send: Sender<String>, stop: &AtomicBool) {
    let Some(stream) = accept_until_stop(&listener, stop) else {
        return;
    };
    stream.set_nonblocking(false).expect("blocking");
    let mut reader = BufReader::new(stream);
    let request = read_request(&mut reader);
    let reply = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{answer}",
        answer.len()
    );
    let _ = reader.into_inner().write_all(reply.as_bytes());
    let _ = send.send(request);
}

/// Waits for one connection, polling so a shutdown flag can interrupt accept.
fn accept_until_stop(listener: &TcpListener, stop: &AtomicBool) -> Option<TcpStream> {
    loop {
        if stop.load(Ordering::SeqCst) {
            return None;
        }
        match listener.accept() {
            Ok((stream, _)) => return Some(stream),
            Err(err) if err.kind() == ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(5));
            }
            Err(err) if err.kind() == ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

/// One request's line, headers and body (read up to its `Content-Length`).
fn read_request(reader: &mut BufReader<TcpStream>) -> String {
    let (mut head, mut line) = (String::new(), String::new());
    while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
        head.push_str(&line);
        line.clear();
    }
    let length = head
        .lines()
        .find_map(|h| {
            h.to_ascii_lowercase()
                .strip_prefix("content-length:")?
                .trim()
                .parse()
                .ok()
        })
        .unwrap_or(0);
    let mut body = vec![0; length];
    reader.read_exact(&mut body).expect("body");
    head + &String::from_utf8_lossy(&body)
}

fn key(label: &str) -> IdempotencyKey {
    IdempotencyKey::derive(&SecretString::from("fake-id-secret"), "t260", &[label])
}

const MADE: &str =
    r#"{"id":"pi_fake1","status":"requires_payment_method","client_secret":"fake-cs"}"#;

/// FEE-014: the unconfirmed create posts `confirm=false` and `card` as the only
/// method type, and wraps the secret.
#[tokio::test]
async fn the_unconfirmed_intent_asks_for_cards_only() {
    let (stripe, got, _hold) = scripted(MADE);
    let made = stripe
        .create_unconfirmed_intent(&key("pick-fake-1-intent"), "cus_fake1", 7500, "pick-fake-1")
        .await
        .expect("made");
    assert_eq!(made.client_secret.expose_secret(), "fake-cs");
    let request = got.recv().expect("request");
    assert!(
        request.starts_with("POST /stripe/v1/payment_intents "),
        "{request}"
    );
    assert!(request.contains("confirm=false"), "{request}");
    assert!(
        request.contains("payment_method_types%5B%5D=card"),
        "{request}"
    );
}

/// An unconfirmed create's answer without a `client_secret` is [`AdapterError::Decode`].
#[tokio::test]
async fn an_intent_without_a_client_secret_is_a_decode_error() {
    let (stripe, _got, _hold) = scripted(r#"{"id":"pi_fake1","status":"requires_payment_method"}"#);
    let made = stripe
        .create_unconfirmed_intent(&key("pick-fake-1-intent"), "cus_fake1", 7500, "pick-fake-1")
        .await;
    assert!(matches!(made, Err(AdapterError::Decode)));
}

/// SEC-032: a card that is not `pm_…` is refused before any request.
#[tokio::test]
async fn a_card_not_pm_is_refused_unsent() {
    let stripe = StripePayments::new(
        "http://127.0.0.1:9/stripe",
        SecretString::from("sk_test_fake"),
    )
    .expect("client");
    for card in ["", "pm_", "card_fake1", "pm_a.b"] {
        let got = stripe
            .confirm_payment_intent(&key("pick-fake-1-try1"), "pi_fake1", card)
            .await;
        assert!(matches!(got, Err(AdapterError::InvalidId)), "{card:?}");
    }
}

/// FEE-014: the confirm hands back the secret only for `requires_action`.
#[tokio::test]
async fn the_secret_is_dropped_unless_the_bank_must_approve() {
    let answer = r#"{"id":"pi_fake1","status":"succeeded","amount":7500,"currency":"usd","customer":"cus_fake1","metadata":{"pick_id":"pick-fake-1"},"client_secret":"fake-cs"}"#;
    let (stripe, got, _hold) = scripted(answer);
    let paid = stripe
        .confirm_payment_intent(&key("pick-fake-1-try1"), "pi_fake1", "pm_card_visa")
        .await
        .expect("paid");
    assert_eq!(paid.intent.status, "succeeded");
    assert!(paid.client_secret.is_none());
    let request = got.recv().expect("request");
    assert!(request.starts_with("POST /stripe/v1/payment_intents/pi_fake1/confirm "));
    assert!(request.contains("payment_method=pm_card_visa"), "{request}");
}

/// FEE-050: only `authenticated` is authenticated; every other result, no 3-D Secure,
/// a missing or unexpanded `latest_charge` and a card-less method are not.
#[test]
fn only_an_authenticated_result_reads_as_authenticated() {
    let charge = |card: &str| {
        format!(r#"{{"latest_charge":{{"payment_method_details":{{"card":{card}}}}}}}"#)
    };
    let result = |r: &str| charge(&format!(r#"{{"three_d_secure":{{"result":"{r}"}}}}"#));
    assert_eq!(read(&result("authenticated")), ThreeDs::Authenticated);
    let others = [
        "attempt_acknowledged",
        "exempted",
        "failed",
        "not_supported",
        "processing_error",
    ];
    let mut not = others.map(result).to_vec();
    not.extend([
        charge(r#"{"three_d_secure":null}"#),
        charge("{}"),
        r#"{"latest_charge":"ch_fake1"}"#.to_owned(),
        r#"{"latest_charge":null}"#.to_owned(),
        "{}".to_owned(),
        r#"{"latest_charge":{"payment_method_details":{"type":"us_bank_account"}}}"#.to_owned(),
    ]);
    for body in not {
        assert_eq!(read(&body), ThreeDs::NotAuthenticated, "{body}");
    }
}

fn read(body: &str) -> ThreeDs {
    ThreeDs::of_intent(&serde_json::from_str(body).expect("json"))
}

/// FEE-050: the read asks `expand[]=latest_charge` on a GET with no key, and refuses
/// an ID not `pi_…` unsent.
#[tokio::test]
async fn the_three_ds_read_expands_the_latest_charge() {
    let answer = r#"{"id":"pi_fake1","latest_charge":{"payment_method_details":{"card":{"three_d_secure":{"result":"authenticated"}}}}}"#;
    let (stripe, got, _hold) = scripted(answer);
    let read = stripe.fetch_three_ds("pi_fake1").await.expect("read");
    assert_eq!(read, ThreeDs::Authenticated);
    let request = got.recv().expect("request");
    assert!(
        request.starts_with("GET /stripe/v1/payment_intents/pi_fake1?expand%5B%5D=latest_charge "),
        "{request}"
    );
    assert!(!request.to_ascii_lowercase().contains("idempotency-key"));
    let refused = stripe.fetch_three_ds("ch_fake1").await;
    assert!(matches!(refused, Err(AdapterError::InvalidId)));
}

/// TD-FEE-61 (FEE-029, FEE-051): the page read sends the filter, limit, cursor and expand,
/// keeps only succeeded charges with their fee and refund, and takes the next cursor from
/// the last charge listed.
#[tokio::test]
async fn td_fee_61_the_charge_page_keeps_succeeded_charges_and_the_cursor() {
    let answer = r#"{"object":"list","has_more":true,"data":[
        {"id":"ch_fake1","status":"succeeded","payment_intent":"pi_fake1","amount":7500,
         "amount_refunded":0,"disputed":false,"metadata":{"pick_id":"pick-fake-1"},
         "balance_transaction":{"id":"txn_fake1","fee":248}},
        {"id":"ch_fake2","status":"failed","payment_intent":"pi_fake2","amount":2500,
         "amount_refunded":0,"balance_transaction":null}]}"#;
    let (stripe, got, _hold) = scripted(answer);
    let page = stripe
        .list_charge_page(-5, Some("ch_fake0"), 500)
        .await
        .expect("page");
    let request = got.recv().expect("request");
    assert!(
        request.starts_with(
            "GET /stripe/v1/charges?created%5Bgte%5D=0&limit=100\
             &expand%5B%5D=data.balance_transaction&starting_after=ch_fake0 "
        ),
        "{request}"
    );
    assert_eq!(page.next.as_deref(), Some("ch_fake2"));
    assert_eq!(page.charges.len(), 1);
    let charge = &page.charges[0];
    assert_eq!(
        (
            charge.pick_id.as_deref(),
            charge.amount,
            charge.amount_refunded
        ),
        (Some("pick-fake-1"), 7500, 0)
    );
    assert_eq!(charge.balance_transaction, Some(("txn_fake1".into(), 248)));
    assert_eq!(charge.dispute, None);
    let refused = stripe.list_charge_page(0, Some("pi_fake1"), 10).await;
    assert!(matches!(refused, Err(AdapterError::InvalidId)));
}

/// A `py_…` last item is a cursor like a `ch_…` one, so the next page is read.
#[tokio::test]
async fn a_py_cursor_is_sent_as_the_next_page() {
    let (stripe, got, _hold) = scripted(r#"{"object":"list","has_more":false,"data":[]}"#);
    let page = stripe
        .list_charge_page(0, Some("py_fake1"), 10)
        .await
        .expect("page");
    let request = got.recv().expect("request");
    assert!(request.contains("&starting_after=py_fake1 "), "{request}");
    assert_eq!(
        page,
        ChargeList {
            charges: vec![],
            next: None
        }
    );
}

/// FEE-029: the one-charge read retrieves by ID with the transaction expanded;
/// a charge that has not succeeded is none, and a non-charge ID is refused unsent.
#[tokio::test]
async fn the_charge_read_expands_the_transaction_and_keeps_only_succeeded() {
    let (stripe, got, _hold) = scripted(
        r#"{"id":"ch_fake3","status":"failed","payment_intent":"pi_fake3","amount":2500,
            "amount_refunded":0,"balance_transaction":null}"#,
    );
    assert_eq!(stripe.fetch_charge("ch_fake3").await.expect("read"), None);
    let request = got.recv().expect("request");
    assert!(
        request.starts_with("GET /stripe/v1/charges/ch_fake3?expand%5B%5D=balance_transaction "),
        "{request}"
    );
    let refused = stripe.fetch_charge("pi_fake3").await;
    assert!(matches!(refused, Err(AdapterError::InvalidId)));
}

/// Only a matching dispute on the expected intent can authorize another POST.
#[tokio::test]
async fn evidence_state_checks_the_dispute_and_intent_before_the_count() {
    use super::EvidenceState;

    let list = r#"{"has_more":false,"data":[
        {"id":"dp_other","payment_intent":"pi_test","status":"under_review",
         "evidence_details":{"submission_count":1}},
        {"id":"dp_test","payment_intent":"pi_test","status":"needs_response",
         "evidence_details":{"has_evidence":true,"submission_count":0}},
        {"id":"dp_closed","payment_intent":"pi_test","status":"lost",
         "evidence_details":{"submission_count":0}}]}"#;
    for (id, intent, expected) in [
        ("dp_test", "pi_test", Ok(EvidenceState::Open)),
        ("dp_other", "pi_test", Ok(EvidenceState::Submitted)),
        ("dp_closed", "pi_test", Ok(EvidenceState::Closed)),
        ("dp_test", "pi_other", Err(AdapterError::Decode)),
        ("dp_missing", "pi_test", Err(AdapterError::Decode)),
    ] {
        let (stripe, got, _hold) = scripted(list);
        assert_eq!(stripe.dispute_evidence_state(id, intent).await, expected);
        let request = got.recv().expect("status read");
        assert!(request.starts_with("GET /stripe/v1/disputes?"));
        assert!(request.contains(&format!("payment_intent={intent}")));
    }
}

/// TD-FEE-61 (FEE-027): the evidence submit posts only the evidence fields and
/// `submit=true` under the key.
#[tokio::test]
async fn td_fee_61_the_evidence_submit_posts_submit_true_with_the_key() {
    let (stripe, got, _hold) = scripted(r#"{"id":"dp_fake1","status":"under_review"}"#);
    let form = [
        ("evidence[uncategorized_text]", "fake record".to_owned()),
        ("submit", "false".to_owned()),
        ("metadata[x]", "dropped".to_owned()),
    ];
    stripe
        .submit_dispute_evidence(&key("dp-fake1"), "dp_fake1", &form)
        .await
        .expect("submitted");
    let request = got.recv().expect("request");
    assert!(
        request.starts_with("POST /stripe/v1/disputes/dp_fake1 "),
        "{request}"
    );
    assert!(request.to_ascii_lowercase().contains("idempotency-key:"));
    assert!(
        request.ends_with("evidence%5Buncategorized_text%5D=fake+record&submit=true"),
        "{request}"
    );
    let refused = stripe
        .submit_dispute_evidence(&key("x"), "ch_fake1", &form)
        .await;
    assert!(matches!(refused, Err(AdapterError::InvalidId)));
}

/// A stand-in shaped PaymentIntent body, `latest_charge` given as raw JSON or left out.
fn intent_body(status: &str, latest_charge: Option<&str>) -> String {
    let charge = latest_charge.map_or(String::new(), |c| format!(r#","latest_charge":{c}"#));
    format!(
        r#"{{"id":"pi_fake66","object":"payment_intent","status":"{status}","amount":7500,"currency":"usd","customer":"cus_fake66","metadata":{{"pick_id":"pick-fake-66"}}{charge}}}"#
    )
}

/// TD-FEE-66 (FEE-042, SEC-030): a succeeded intent decodes with its `ch_` charge
/// ID; Stripe's `null` on an unpaid intent and a body without the field decode to `None`.
#[test]
fn td_fee_66_the_intent_decodes_its_latest_charge() {
    let decode = |body: String| serde_json::from_str::<PaymentIntent>(&body).expect("decodes");
    let paid = decode(intent_body("succeeded", Some(r#""ch_fake66""#)));
    assert_eq!(paid.latest_charge.as_deref(), Some("ch_fake66"));
    let unpaid = decode(intent_body("requires_payment_method", Some("null")));
    assert_eq!(unpaid.latest_charge, None);
    let without = decode(intent_body("requires_payment_method", None));
    assert_eq!(without.latest_charge, None);
    assert_eq!(without.id, "pi_fake66");
}

/// TD-SEC-70 (FEE-048, FEE-014): the saving confirm posts
/// `setup_future_usage=off_session` and hands back the answer's `pm_…`, which `Debug` hides.
#[tokio::test]
async fn td_sec_70_the_saving_confirm_asks_for_off_session_use() {
    let answer = r#"{"id":"pi_fake1","status":"succeeded","amount":7500,"currency":"usd","customer":"cus_fake1","metadata":{"pick_id":"pick-fake-1"},"payment_method":"pm_fake_answered","latest_charge":"ch_fake1"}"#;
    let (stripe, got, _hold) = scripted(answer);
    let paid = stripe
        .confirm_payment_intent_saving(&key("pick-fake-1-try1"), "pi_fake1", "pm_card_visa")
        .await
        .expect("paid");
    assert_eq!(paid.payment_method.as_deref(), Some("pm_fake_answered"));
    assert!(!format!("{paid:?}").contains("pm_fake_answered"));
    let request = got.recv().expect("request");
    assert!(
        request.contains("setup_future_usage=off_session"),
        "{request}"
    );
    assert!(request.contains("payment_method=pm_card_visa"), "{request}");
}

/// TD-SEC-70 (FEE-014): a charge's card facts come from its `payment_method_details`.
#[tokio::test]
async fn td_sec_70_the_charge_read_gives_type_brand_and_last_four() {
    let answer = r#"{"id":"ch_fake1","object":"charge","payment_method_details":{"type":"card","card":{"brand":"visa","last4":"4242"}}}"#;
    let (stripe, got, _hold) = scripted(answer);
    let facts = stripe.fetch_card_facts("ch_fake1").await.expect("facts");
    assert_eq!(
        (
            facts.method_type.as_str(),
            facts.brand.as_str(),
            facts.last4.as_str()
        ),
        ("card", "visa", "4242")
    );
    let request = got.recv().expect("request");
    assert!(
        request.starts_with("GET /stripe/v1/charges/ch_fake1 "),
        "{request}"
    );
}

/// TD-FEE-08 (FEE-011): the read keeps Stripe's card fingerprint, secret in `Debug`;
/// a blank or missing one is `None`.
#[tokio::test]
async fn td_fee_08_the_card_read_keeps_the_fingerprint_secret() {
    let answer = r#"{"id":"pm_fake7","type":"card","card":{"brand":"visa","last4":"4242","fingerprint":"fakeFp929"}}"#;
    let (stripe, _got, _hold) = scripted(answer);
    let read = stripe.fetch_card_read("pm_fake7").await.expect("read");
    let fingerprint = read.fingerprint.as_ref().expect("fingerprint");
    assert_eq!(
        secrecy::ExposeSecret::expose_secret(fingerprint),
        "fakeFp929"
    );
    assert!(!format!("{read:?}").contains("fakeFp929"));
    let blank = r#"{"id":"pm_fake8","type":"card","card":{"brand":"visa","last4":"4242","fingerprint":" "}}"#;
    let (stripe, _got, _hold) = scripted(blank);
    let read = stripe.fetch_card_read("pm_fake8").await.expect("read");
    assert!(read.fingerprint.is_none());
    let (stripe, _got, _hold) = scripted(r#"{"id":"pm_fake9","type":"us_bank_account"}"#);
    let read = stripe.fetch_card_read("pm_fake9").await.expect("read");
    assert!(read.fingerprint.is_none());
}

/// TD-SEC-70 (FEE-014): a bank debit reads as its own type with no brand or last four.
#[tokio::test]
async fn td_sec_70_a_non_card_method_has_no_card_facts() {
    let (stripe, got, _hold) = scripted(r#"{"id":"pm_fake2","type":"us_bank_account"}"#);
    let facts = stripe.fetch_card_facts("pm_fake2").await.expect("facts");
    assert_eq!(facts.method_type, "us_bank_account");
    assert_eq!((facts.brand.as_str(), facts.last4.as_str()), ("", ""));
    let request = got.recv().expect("request");
    assert!(
        request.starts_with("GET /stripe/v1/payment_methods/pm_fake2 "),
        "{request}"
    );
    let refused = stripe.fetch_card_facts("pi_fake2").await;
    assert!(matches!(refused, Err(AdapterError::InvalidId)));
}

/// TD-SEC-70 (FEE-048): the $0 save creates and confirms an off-session SetupIntent.
#[tokio::test]
async fn td_sec_70_the_zero_save_posts_an_off_session_setup_intent() {
    let answer = r#"{"id":"seti_fake1","status":"succeeded","payment_method":"pm_fake3"}"#;
    let (stripe, got, _hold) = scripted(answer);
    let form = [("customer", "cus_fake1"), ("usage", "off_session")];
    let set = stripe
        .set_up_card(&key("pick-fake-1-save"), &form, "pm_card_visa")
        .await
        .expect("set up");
    assert_eq!(set.status, "succeeded");
    assert!(!format!("{set:?}").contains("pm_fake3"));
    let request = got.recv().expect("request");
    assert!(
        request.starts_with("POST /stripe/v1/setup_intents "),
        "{request}"
    );
    for field in [
        "usage=off_session",
        "confirm=true",
        "payment_method=pm_card_visa",
    ] {
        assert!(request.contains(field), "{request}");
    }
}

/// TD-SEC-70 (FEE-014): a bad intent, card or method ID is refused before anything is
/// sent; a `py_` charge read is allowed.
#[tokio::test]
async fn td_sec_70_bad_ids_send_nothing() {
    let (stripe, got, _hold) = scripted(
        r#"{"id":"py_fake4","payment_method_details":{"type":"card","card":{"brand":"mastercard","last4":"4444"}}}"#,
    );
    let k = key("pick-fake-4-try1");
    for (intent, card) in [("ch_fake4", "pm_card_visa"), ("pi_fake4", "card_fake4")] {
        let saving = stripe.confirm_payment_intent_saving(&k, intent, card).await;
        assert!(matches!(saving, Err(AdapterError::InvalidId)));
    }
    let form = [("usage", "off_session")];
    let set = stripe.set_up_card(&k, &form, "card_fake4").await;
    assert!(matches!(set, Err(AdapterError::InvalidId)));
    assert!(matches!(
        stripe.fetch_card_facts("").await,
        Err(AdapterError::InvalidId)
    ));
    let facts = stripe.fetch_card_facts("py_fake4").await.expect("facts");
    assert_eq!(
        (facts.brand.as_str(), facts.last4.as_str()),
        ("mastercard", "4444")
    );
    let request = got.recv().expect("only the py_ read was sent");
    assert!(
        request.starts_with("GET /stripe/v1/charges/py_fake4 "),
        "{request}"
    );
}

/// TD-SEC-70 (FEE-014): a saving confirm the bank must approve keeps the client secret,
/// and `Debug` shows neither it nor the `pm_…`.
#[tokio::test]
async fn td_sec_70_a_saving_confirm_needing_approval_hides_its_secrets() {
    let answer = r#"{"id":"pi_fake5","status":"requires_action","amount":7500,"currency":"usd","customer":"cus_fake5","metadata":{"pick_id":"pick-fake-5"},"payment_method":"pm_fake_held","client_secret":"pi_fake5_secret_fake","latest_charge":null}"#;
    let (stripe, _got, _hold) = scripted(answer);
    let held = stripe
        .confirm_payment_intent_saving(&key("pick-fake-5-try1"), "pi_fake5", "pm_card_visa")
        .await
        .expect("held");
    assert!(held.client_secret.is_some());
    let shown = format!("{held:?}");
    assert!(!shown.contains("pm_fake_held"), "{shown}");
    assert!(!shown.contains("secret_fake"), "{shown}");
}

/// TD-SEC-70 (FEE-048): a payment-method read of a card gives its brand and last four,
/// and a SetupIntent the bank must approve reads as `requires_action` with no ID shown.
#[tokio::test]
async fn td_sec_70_a_card_method_read_and_a_held_set_up() {
    let (stripe, _got, _hold) =
        scripted(r#"{"id":"pm_fake6","type":"card","card":{"brand":"visa","last4":"1881"}}"#);
    let facts = stripe.fetch_card_facts("pm_fake6").await.expect("facts");
    assert_eq!(facts.method_type, "card");
    assert_eq!(
        (facts.brand.as_str(), facts.last4.as_str()),
        ("visa", "1881")
    );
    let (stripe, _got, _hold) = scripted(r#"{"id":"seti_fake6","status":"requires_action"}"#);
    let form = [("usage", "off_session")];
    let set = stripe
        .set_up_card(&key("pick-fake-6-save"), &form, "pm_card_visa")
        .await
        .expect("held");
    assert_eq!(set.status, "requires_action");
    assert_eq!(set.payment_method, None);
    assert!(format!("{set:?}").contains("requires_action"));
}

/// SEC-018, PRIV-016: a create, charge or refund with an ID of the wrong kind is refused
/// before anything reaches Stripe. The unused scripted worker then stops.
#[tokio::test]
async fn wrong_kind_ids_reach_no_vendor() {
    let (stripe, got, mut hold) = scripted("{}");
    let k = key("pick-fake-7-try1");
    let unconfirmed = stripe.create_unconfirmed_intent(&k, "pm_fake7", 7500, "pick-fake-7");
    assert!(matches!(unconfirmed.await, Err(AdapterError::InvalidId)));
    let charge = |customer, payment_method| Charge {
        customer,
        payment_method,
        amount_cents: 7500,
        pick_id: "pick-fake-7",
    };
    for (customer, method) in [("pm_fake7", "pm_fake7"), ("cus_fake7", "cus_fake7")] {
        let made = stripe
            .create_payment_intent(&k, charge(customer, method))
            .await;
        assert!(matches!(made, Err(AdapterError::InvalidId)));
    }
    let refund = stripe.send_refund(&k, "ch_fake7").await;
    assert!(matches!(refund, Err(AdapterError::InvalidId)));
    let read = stripe.read_refund("pi_fake7").await;
    assert!(matches!(read, Err(AdapterError::InvalidId)));
    assert!(got.try_recv().is_err(), "nothing was sent");
    assert!(
        hold.finish_within(Duration::from_secs(2)),
        "scripted worker still running"
    );
    assert!(got.try_recv().is_err(), "shutdown recorded no request");
}
