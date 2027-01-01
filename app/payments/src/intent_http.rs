//! Creates, lists and confirms PaymentIntents over the one HTTP Stripe client.
//!
//! It implements [`IntentStripe`] for `StripePayments`. Nothing here retries. A 402 from Stripe
//! stays a vendor error, which `confirm_and_pay` reads as a decline.
//! The client secret is dropped here on purpose: callers get only the IDs and the status, and the
//! Confirm route reads the secret itself when a bank must approve.
//! Requirements: FEE-014, FEE-016, FEE-036, FEE-047.

use jiff::Timestamp;
use laftly_adapters::api::{
    AdapterError, IdempotencyKey, ListedIntent, PaymentIntent, StripePayments,
};

use crate::charge::IntentStripe;

impl IntentStripe for StripePayments {
    async fn create_intent(
        &self,
        idempotency: &IdempotencyKey,
        customer: &str,
        amount_cents: u32,
        pick_id: &str,
    ) -> Result<String, AdapterError> {
        let made = self
            .create_unconfirmed_intent(idempotency, customer, amount_cents, pick_id)
            .await?;
        Ok(made.id)
    }

    async fn customer_intents(
        &self,
        customer: &str,
        since: Timestamp,
    ) -> Result<Vec<ListedIntent>, AdapterError> {
        self.list_customer_intents(customer, since.as_second())
            .await
    }

    async fn cancel_intent(&self, key: &IdempotencyKey, intent: &str) -> Result<(), AdapterError> {
        self.cancel_unconfirmed(key, intent).await
    }

    async fn confirm_intent(
        &self,
        idempotency: &IdempotencyKey,
        intent: &str,
        payment_method: &str,
    ) -> Result<PaymentIntent, AdapterError> {
        let answer = self
            .confirm_payment_intent(idempotency, intent, payment_method)
            .await?;
        Ok(answer.intent)
    }
}

#[cfg(test)]
mod tests {
    //! TD-FEE-44 from Rust: `impl IntentStripe for StripePayments` against
    //! `python3 -m stand_ins.server --port 0` (fake data only).

    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpStream;
    use std::process::{Child, ChildStdout, Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;

    use jiff::Timestamp;
    use laftly_adapters::api::{
        AdapterError, IdempotencyKey, ListedIntent, PaymentsAdapter, StripePayments,
    };
    use secrecy::{ExposeSecret, SecretString};

    use crate::charge::IntentStripe;

    /// How long TD-FEE-44 waits for the stand-in's listening line (the same 10 seconds as the other
    /// stand-in tests).
    const STAND_IN_READY: Duration = Duration::from_secs(10);

    /// The stand-in on the free port it bound itself, killed on drop.
    struct StandIn(Child, String);

    impl Drop for StandIn {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// Starts the stand-in with `--port 0` and reads the port from its "listening" line, so no
    /// other process can take the port between a look-up and the bind.
    fn stand_in() -> StandIn {
        let mut command = Command::new("python3");
        command
            .args(["-m", "stand_ins.server", "--port", "0"])
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        start_stand_in(command, STAND_IN_READY)
    }

    /// Spawns `command`, wraps the child at once, and reads the first stdout line under `within`.
    /// A timeout, EOF or malformed line kills and reaps the child; the panic names the stage.
    fn start_stand_in(mut command: Command, within: Duration) -> StandIn {
        let mut child = command
            .stdout(Stdio::piped())
            .spawn()
            .expect("stand-in startup spawn: python3 starts the stand-in");
        let stdout = take_stdout(&mut child);
        let mut server = StandIn(child, String::new());
        match listening_base(read_startup_line(stdout, within)) {
            Ok(base) => {
                server.1 = format!("{base}/stripe");
                server
            }
            Err(stage) => fail_startup(&mut server, &stage),
        }
    }

    /// Takes piped stdout, or kills the child and panics at the stdout stage.
    fn take_stdout(child: &mut Child) -> ChildStdout {
        match child.stdout.take() {
            Some(stdout) => stdout,
            None => {
                let _ = child.kill();
                let _ = child.wait();
                panic!("stand-in startup stdout: piped stdout missing");
            }
        }
    }

    /// Reads the first stdout line on a helper thread so a silent child cannot block past `within`.
    /// The thread then drains stdout so a later write cannot fill the pipe.
    fn read_startup_line(stdout: ChildStdout, within: Duration) -> Result<String, String> {
        let (sender, first_line) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            let read = reader.read_line(&mut line);
            let _ = sender.send(read.map(|n| (n, line)));
            let _ = std::io::copy(&mut reader, &mut std::io::sink());
        });
        match first_line.recv_timeout(within) {
            Ok(Ok((0, _))) => Err("read: ended without a listening line".to_owned()),
            Ok(Ok((_, line))) => Ok(line),
            Ok(Err(error)) => Err(format!("read: {error}")),
            Err(_) => Err(format!("deadline: no listening line within {within:?}")),
        }
    }

    /// Parses `stand-ins listening on <base>` or names the parse stage.
    fn listening_base(line: Result<String, String>) -> Result<String, String> {
        let line = line?;
        line.trim_end()
            .strip_prefix("stand-ins listening on ")
            .map(str::to_owned)
            .ok_or_else(|| format!("parse: malformed listening line {line:?}"))
    }

    /// Kills and reaps a child whose startup failed, then panics with the stage.
    fn fail_startup(server: &mut StandIn, stage: &str) -> ! {
        let _ = server.0.kill();
        let _ = server.0.wait();
        panic!("stand-in startup {stage}");
    }

    fn key(label: &str) -> IdempotencyKey {
        IdempotencyKey::derive(&SecretString::from("fake-id-secret"), "t260", &[label])
    }

    async fn opened(server: &StandIn, pick: &str) -> (StripePayments, String) {
        let stripe =
            StripePayments::new(&server.1, SecretString::from("sk_test_fake")).expect("client");
        let customer = stripe
            .create_customer(&key(&format!("{pick}-customer")), "biz-fake-1")
            .await
            .expect("customer");
        let intent = stripe
            .create_intent(&key(&format!("{pick}-intent")), &customer, 7500, pick)
            .await
            .expect("intent");
        (stripe, intent)
    }

    #[tokio::test]
    async fn unconfirmed_cancel_replays_without_a_charge() {
        let server = stand_in();
        let (stripe, id) = opened(&server, "pick-fake-cancel").await;
        for _ in 0..2 {
            stripe
                .cancel_intent(&key("cancel"), &id)
                .await
                .expect("canceled");
        }
        let found = stripe.fetch_payment_intent(&id).await.expect("read");
        assert_eq!(found.status, "canceled");
        assert!(found.latest_charge.is_none());
    }

    /// TD-FEE-44 (FEE-036, FEE-047): the intent is made unconfirmed with a client secret and
    /// charges nothing; the same key reaches the same intent.
    #[tokio::test]
    async fn td_fee_44_an_unconfirmed_intent_has_a_secret_and_no_charge() {
        let server = stand_in();
        let (stripe, intent) = opened(&server, "pick-fake-1").await;
        let customer = stripe
            .create_customer(&key("pick-fake-1-customer"), "biz-fake-1")
            .await
            .expect("customer");
        let made = stripe
            .create_unconfirmed_intent(&key("pick-fake-1-intent"), &customer, 7500, "pick-fake-1")
            .await
            .expect("replayed");
        assert_eq!(
            (made.id.as_str(), made.status.as_str()),
            (intent.as_str(), "requires_payment_method")
        );
        assert!(made.client_secret.expose_secret().starts_with(&intent));
        assert!(!format!("{made:?}").contains("_secret_"));
        let fetched = stripe.fetch_payment_intent(&intent).await.expect("fetch");
        assert_eq!(
            (fetched.status.as_str(), fetched.metadata.pick_id.as_str()),
            ("requires_payment_method", "pick-fake-1")
        );
        let refused = stripe
            .create_intent(&key("x"), "biz-fake-1", 7500, "pick-fake-1")
            .await;
        assert_eq!(refused, Err(AdapterError::InvalidId));
    }

    /// TD-FEE-44 (FEE-047): the customer's list names the intent, its pick and its fee.
    #[tokio::test]
    async fn td_fee_44_the_intent_is_found_in_the_customers_list() {
        let server = stand_in();
        let (stripe, intent) = opened(&server, "pick-fake-6").await;
        let fetched = stripe.fetch_payment_intent(&intent).await.expect("fetch");
        let listed = stripe
            .customer_intents(&fetched.customer, Timestamp::UNIX_EPOCH)
            .await
            .expect("list");
        let want = ListedIntent {
            id: intent,
            status: "requires_payment_method".to_owned(),
            amount: 7500,
            currency: "usd".to_owned(),
            pick_id: Some("pick-fake-6".to_owned()),
        };
        assert_eq!(listed, vec![want]);
    }

    /// TD-FEE-44 (FEE-016): the success card succeeds once per key; a repeat answers the same.
    #[tokio::test]
    async fn td_fee_44_the_success_card_succeeds_once_per_key() {
        let server = stand_in();
        let (stripe, intent) = opened(&server, "pick-fake-2").await;
        let paid = stripe
            .confirm_intent(&key("pick-fake-2-try1"), &intent, "pm_card_visa")
            .await
            .expect("paid");
        assert_eq!(
            (paid.status.as_str(), paid.amount, paid.id.as_str()),
            ("succeeded", 7500, intent.as_str())
        );
        let again = stripe
            .confirm_intent(&key("pick-fake-2-try1"), &intent, "pm_card_visa")
            .await
            .expect("replayed");
        assert_eq!(again, paid);
        let bad = stripe
            .confirm_intent(&key("y"), "ch_fake", "pm_card_visa")
            .await;
        assert_eq!(bad, Err(AdapterError::InvalidId));
    }

    /// TD-FEE-44 (FEE-016): the decline card is Stripe's 402; a new key then pays.
    #[tokio::test]
    async fn td_fee_44_the_decline_card_declines() {
        let server = stand_in();
        let (stripe, intent) = opened(&server, "pick-fake-3").await;
        let declined = stripe
            .confirm_intent(&key("pick-fake-3-try1"), &intent, "pm_card_chargeDeclined")
            .await;
        assert!(matches!(
            declined,
            Err(AdapterError::Vendor { status: 402, .. })
        ));
        let paid = stripe
            .confirm_intent(&key("pick-fake-3-try2"), &intent, "pm_card_visa")
            .await
            .expect("second try");
        assert_eq!(paid.status, "succeeded");
    }

    /// TD-FEE-44 (FEE-014): the 3-D Secure card answers `requires_action` with the client
    /// secret; the stand-in's bank approval then settles it as passed or failed.
    #[tokio::test]
    async fn td_fee_44_the_3ds_card_needs_the_bank_approval() {
        let server = stand_in();
        for (pick, result, settled) in [
            ("pick-fake-4", "pass", "succeeded"),
            ("pick-fake-5", "fail", "requires_payment_method"),
        ] {
            let (stripe, intent) = opened(&server, pick).await;
            let wants = stripe
                .confirm_payment_intent(
                    &key(&format!("{pick}-try1")),
                    &intent,
                    "pm_card_authenticationRequired",
                )
                .await
                .expect("requires action");
            assert_eq!(wants.intent.status, "requires_action");
            let secret = wants.client_secret.expect("secret for the approval");
            assert!(secret.expose_secret().starts_with(&intent));
            approve(&server, &intent, result);
            let after = stripe.fetch_payment_intent(&intent).await.expect("fetch");
            assert_eq!(after.status, settled);
        }
    }

    /// How long each step of [`approve`]'s request may take.
    const APPROVAL_LIMIT: Duration = Duration::from_secs(5);

    /// The bank's answer through the stand-in-only route (the browser's step in real Stripe),
    /// as one plain HTTP/1.1 request; the reply must be 200, within [`APPROVAL_LIMIT`].
    fn approve(server: &StandIn, intent: &str, result: &str) {
        let address = server
            .1
            .trim_start_matches("http://")
            .trim_end_matches("/stripe");
        let body = format!("result={result}");
        let request = format!(
            "POST /stripe/v1/payment_intents/{intent}/stand_in_authenticate HTTP/1.1\r\n\
             Host: {address}\r\nAuthorization: Bearer sk_test_fake\r\n\
             Content-Type: application/x-www-form-urlencoded\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let status = first_line_of(address, &request, APPROVAL_LIMIT)
            .unwrap_or_else(|step| panic!("the approval's {step}"));
        assert!(
            status.starts_with("HTTP/1.0 200") || status.starts_with("HTTP/1.1 200"),
            "{status}"
        );
    }

    /// The first line `address` answers `request` with; the step that failed or took over `limit`.
    fn first_line_of(address: &str, request: &str, limit: Duration) -> Result<String, String> {
        let address = address.parse().map_err(|e| format!("address: {e}"))?;
        let mut stream =
            TcpStream::connect_timeout(&address, limit).map_err(|e| format!("connect: {e}"))?;
        let limits = stream
            .set_read_timeout(Some(limit))
            .and_then(|()| stream.set_write_timeout(Some(limit)));
        limits.map_err(|e| format!("limits: {e}"))?;
        let sent = stream.write_all(request.as_bytes());
        sent.map_err(|e| format!("send: {e}"))?;
        let mut line = String::new();
        let read = BufReader::new(stream).read_line(&mut line);
        read.map_err(|e| format!("reply: {e}"))?;
        Ok(line)
    }

    /// TD-FEE-44: a stand-in that takes the approval and never answers fails the test
    /// within the limit, naming the step, instead of hanging the suite.
    #[test]
    fn td_fee_44_a_silent_approval_fails_bounded() {
        let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("listener");
        let address = silent.local_addr().expect("address").to_string();
        let (tell, done) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let limit = Duration::from_millis(200);
            let _ = tell.send(first_line_of(&address, "POST / HTTP/1.1\r\n\r\n", limit));
        });
        let read = done
            .recv_timeout(Duration::from_secs(5))
            .expect("the approval must end within its limit");
        let step = read.expect_err("no answer came");
        assert!(step.starts_with("reply: "), "{step}");
    }

    /// A dummy child that records its pid, then runs `rest`. Fake data only.
    fn dummy_child(pid_file: &std::path::Path, rest: &str) -> Command {
        let mut command = Command::new("python3");
        command.env("L0662_PID_FILE", pid_file).args([
            "-c",
            &format!(
                "import os,time; open(os.environ['L0662_PID_FILE'],'w').write(str(os.getpid())); {rest}"
            ),
        ]);
        command
    }

    fn temp_pid_file(label: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "l0662-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ))
    }

    fn wait_pid(path: &std::path::Path) -> u32 {
        (0..50)
            .find_map(|_| {
                std::thread::sleep(Duration::from_millis(20));
                let text = std::fs::read_to_string(path).unwrap_or_default();
                text.trim().parse().ok()
            })
            .expect("stand-in startup test: the child writes its pid")
    }

    fn pid_alive(pid: u32) -> bool {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }

    fn panic_text(payload: Box<dyn std::any::Any + Send>) -> String {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                payload
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_owned())
            })
            .unwrap_or_else(|| "non-string panic".to_owned())
    }

    /// Runs `start_stand_in` and returns the panic text, elapsed time and recorded pid.
    fn failed_start(command: Command, pid_file: &std::path::Path) -> (String, Duration, u32) {
        let started = std::time::Instant::now();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            start_stand_in(command, Duration::from_secs(1))
        }));
        let elapsed = started.elapsed();
        let payload = match panicked {
            Err(payload) => payload,
            Ok(_server) => panic!("startup must fail"),
        };
        (panic_text(payload), elapsed, wait_pid(pid_file))
    }

    /// TD-FEE-44: a live child that never prints a listening line fails within the
    /// deadline, and the child is killed and reaped.
    #[test]
    fn td_fee_44_silent_stand_in_start_fails_bounded() {
        let pid_file = temp_pid_file("silent");
        let command = dummy_child(&pid_file, "time.sleep(60)");
        let (message, elapsed, pid) = failed_start(command, &pid_file);
        let _ = std::fs::remove_file(&pid_file);
        assert!(message.contains("deadline:"), "{message}");
        assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
        assert!(!pid_alive(pid), "silent child {pid} still running");
    }

    /// TD-FEE-44: a child that prints a line other than the listening line fails at
    /// parse, and the child is killed and reaped.
    #[test]
    fn td_fee_44_malformed_stand_in_start_fails_bounded() {
        let pid_file = temp_pid_file("malformed");
        let command = dummy_child(
            &pid_file,
            "print('not-a-listening-line', flush=True); time.sleep(60)",
        );
        let (message, elapsed, pid) = failed_start(command, &pid_file);
        let _ = std::fs::remove_file(&pid_file);
        assert!(message.contains("parse:"), "{message}");
        assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
        assert!(!pid_alive(pid), "malformed child {pid} still running");
    }

    /// TD-FEE-44: ordinary startup still discovers the port the stand-in bound.
    #[test]
    fn td_fee_44_stand_in_discovers_its_bound_port() {
        let server = stand_in();
        let address = server
            .1
            .trim_start_matches("http://")
            .trim_end_matches("/stripe");
        assert!(server.1.starts_with("http://127.0.0.1:"), "{}", server.1);
        assert!(server.1.ends_with("/stripe"), "{}", server.1);
        TcpStream::connect(address).expect("ordinary stand-in accepts a connection");
    }
}
