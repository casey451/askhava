//! How often a rerun of the calls to Casey's phone dials again.
//! Requirements: OPS-028, OPS-035, SEC-018, JOB-006, PRIV-016. Decisions: D-7650 (Hermes L-2562),
//! D-7653 (L-2403).
//!
//! Twilio takes a repeated create as a new call, so a rerun of the task after an unknown outcome (a
//! timeout, a server fault, an answer that does not read, or a crash in the middle of the dial)
//! rings again. Proves, with a scripted voice client, that the alert call is then dialled once more
//! and never a third time, the bridge never; that a call known not to have been placed is made
//! again; and that a placed one never is. Fake data only.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laftly_adapters::api::{
    AdapterError, CallPlan, CallState, IdempotencyKey, PoolNumber, TwilioConfig, VoiceAdapter,
};
use laftly_calls::api::{
    CallsError, OwnerCall, OwnerDialer, SafetyCall, VoiceError, bridge_owner,
    place_owner_alert_call, safety_call_key,
};
use laftly_core::api::Settings;
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;

const ALERT: Uuid = Uuid::from_u128(0x7e57_2562_0001);
const SID: &str = "CA00000000000000000000000000002562";
const FACTS: (&str, Option<i64>) = ("messaging.paused_emergency", Some(7));

/// One dial's outcome; `None` never comes.
type Answer = Option<Result<(), AdapterError>>;

/// Answers each dial with the next scripted outcome and counts them.
struct Scripted(Mutex<(VecDeque<Answer>, usize)>);

impl Scripted {
    fn new(script: impl IntoIterator<Item = Answer>) -> Self {
        Self(Mutex::new((script.into_iter().collect(), 0)))
    }

    fn dials(&self) -> usize {
        self.0.lock().expect("dials").1
    }
}

impl VoiceAdapter for Scripted {
    async fn open_call(
        &self,
        _key: &IdempotencyKey,
        _to: &str,
        _caller_id: &PoolNumber,
        _plan: &CallPlan,
    ) -> Result<CallState, AdapterError> {
        let next = {
            let mut state = self.0.lock().expect("script");
            state.1 += 1;
            state.0.pop_front().expect("a dial too many")
        };
        let Some(answer) = next else {
            return std::future::pending().await;
        };
        answer.map(|()| CallState {
            sid: SID.to_owned(),
            status: "queued".to_owned(),
        })
    }

    async fn end_call(
        &self,
        _key: &IdempotencyKey,
        _call_sid: &str,
    ) -> Result<CallState, AdapterError> {
        Err(AdapterError::InvalidId)
    }
}

/// The one fake pool number.
fn pool_number() -> PoolNumber {
    let pairs = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake-auth-token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
    ]
    .map(|(k, v)| (k.to_owned(), v.to_owned()));
    let settings = Settings::from_pairs(pairs.clone()).expect("settings");
    let config = TwilioConfig::from_settings(&settings, pairs).expect("config");
    config.pool().numbers()[0].clone()
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly");
    Vault::new(&key(0x5a), &key(0x6a), &url).expect("vault")
}

/// What each run of one call's task does: `voice` scripted, the owner's phone and secret fake.
struct Calls {
    pool: PgPool,
    voice: Scripted,
    from: PoolNumber,
    phone: SecretString,
    secret: SecretString,
}

impl Calls {
    fn new(pool: &PgPool, script: impl IntoIterator<Item = Answer>) -> Self {
        Self {
            pool: pool.clone(),
            voice: Scripted::new(script),
            from: pool_number(),
            phone: SecretString::from("+19285550199"),
            secret: SecretString::from("fake-id-secret-for-tests-only-000000"),
        }
    }

    fn dialer(&self) -> OwnerDialer<'_, Scripted> {
        OwnerDialer {
            voice: &self.voice,
            secret: &self.secret,
            owner_phone: &self.phone,
            from: &self.from,
            public_base: "https://hooks.example.test",
        }
    }

    async fn alert(&self, alert: Uuid) -> Result<OwnerCall, VoiceError> {
        place_owner_alert_call(&self.pool, &self.dialer(), alert, FACTS).await
    }

    async fn bridge(&self, press: u128, contact: Uuid) -> Result<OwnerCall, VoiceError> {
        let ids = (ALERT, Uuid::from_u128(press), contact);
        bridge_owner(
            &self.pool,
            &vault(),
            &self.dialer(),
            ids,
            "Laftly: leave now.",
        )
        .await
    }
}

fn placed() -> Result<OwnerCall, VoiceError> {
    Ok(OwnerCall::Placed(SID.to_owned()))
}

const DONE: Result<OwnerCall, VoiceError> = Ok(OwnerCall::AlreadyPlaced);
const UNCONFIRMED: Result<OwnerCall, VoiceError> = Err(VoiceError::Unconfirmed);

fn vendor(status: u16) -> AdapterError {
    AdapterError::Vendor { status, code: None }
}

/// OPS-035: after an unknown outcome the alert call is dialled at most once more, whatever hid the
/// first outcome, and is never called done, so the task ends as a dead letter; each alert is counted
/// by itself.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_unknown_alert_call_is_dialled_once_more_and_never_again(pool: PgPool) {
    let unknown = [
        AdapterError::OutcomeUnknown,
        AdapterError::Decode,
        vendor(500),
        vendor(408),
    ];
    for (n, first) in unknown.into_iter().enumerate() {
        let again = Some(Err(AdapterError::OutcomeUnknown));
        let calls = Calls::new(&pool, [Some(Err(first)), again]);
        let alert = Uuid::from_u128(0x7e57_2562_0100 + n as u128);
        for want in [
            Err(VoiceError::Provider),
            Err(VoiceError::Provider),
            UNCONFIRMED,
            UNCONFIRMED,
        ] {
            assert_eq!(calls.alert(alert).await, want);
        }
        assert_eq!(calls.voice.dials(), 2);
    }
}

/// OPS-035: a placed alert call is never dialled again, first time or on the one redial.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_placed_alert_call_is_never_dialled_again(pool: PgPool) {
    let calls = Calls::new(&pool, [Some(Ok(()))]);
    assert_eq!(calls.alert(ALERT).await, placed());
    assert_eq!(calls.alert(ALERT).await, DONE);
    let other = Uuid::from_u128(0x7e57_2562_0002);
    let calls = Calls::new(
        &pool,
        [Some(Err(AdapterError::OutcomeUnknown)), Some(Ok(()))],
    );
    assert_eq!(calls.alert(other).await, Err(VoiceError::Provider));
    assert_eq!(calls.alert(other).await, placed());
    assert_eq!(calls.alert(other).await, DONE);
}

/// OPS-035: a call the provider never got or refused was not placed, so every rerun dials it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_alert_call_never_placed_is_dialled_until_it_is(pool: PgPool) {
    let unsent = [
        AdapterError::NotSent,
        vendor(400),
        AdapterError::BadConfig,
        vendor(429),
    ];
    let script = unsent.into_iter().map(|e| Some(Err(e)));
    let calls = Calls::new(&pool, script.chain([Some(Ok(()))]));
    for _ in 0..4 {
        assert_eq!(calls.alert(ALERT).await, Err(VoiceError::NotPlaced));
    }
    assert_eq!(calls.alert(ALERT).await, placed());
    assert_eq!(calls.voice.dials(), 5);
}

/// JOB-006: a run cut off in the middle of its dial (a crash, the handler's timeout) counts as an
/// unknown outcome for both calls.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_run_cut_off_in_its_dial_counts_as_unknown(pool: PgPool) {
    let contact = homeowner(&pool).await;
    let calls = Calls::new(&pool, [None, None, None]);
    let cut = Duration::from_secs(1);
    for _ in 0..2 {
        assert!(tokio::time::timeout(cut, calls.alert(ALERT)).await.is_err());
    }
    // Bounded, so a dial too many fails here and never hangs.
    let rerun = tokio::time::timeout(cut, calls.alert(ALERT)).await;
    assert_eq!(rerun.expect("no third dial"), UNCONFIRMED);
    assert!(
        tokio::time::timeout(cut, calls.bridge(1, contact))
            .await
            .is_err()
    );
    let rerun = tokio::time::timeout(cut, calls.bridge(1, contact)).await;
    assert_eq!(rerun.expect("no second dial"), UNCONFIRMED);
    assert_eq!(calls.voice.dials(), 3);
}

/// OPS-028: a bridge press is never dialled again after an unknown or a placed call; one known not
/// to have been placed is, and a new press is a new call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_bridge_press_never_rings_the_homeowner_twice(pool: PgPool) {
    let contact = homeowner(&pool).await;
    let script = [
        Some(Err(AdapterError::NotSent)),
        Some(Err(AdapterError::OutcomeUnknown)),
        Some(Ok(())),
    ];
    let calls = Calls::new(&pool, script);
    let runs = [
        (1, Err(VoiceError::NotPlaced)),
        (1, Err(VoiceError::Provider)),
        (1, UNCONFIRMED),
        (2, placed()),
        (2, DONE),
    ];
    for (press, want) in runs {
        assert_eq!(calls.bridge(press, contact).await, want, "press {press}");
    }
    assert_eq!(calls.voice.dials(), 3);
}

/// A homeowner with a fake phone in the vault.
async fn homeowner(pool: &PgPool) -> Uuid {
    let new = NewContact {
        phone: Some(SecretString::from("+19285550176")),
        ..NewContact::default()
    };
    let mut db = pool.acquire().await.expect("connection");
    store_contact(&mut db, &vault(), &new)
        .await
        .expect("contact")
}

/// OPS-028, CON-035, PRIV-016, L-2403: a homeowner's contact that cannot be read (here erased) is
/// named as that, not as a suppression-list or database fault, for the owner's bridge, which dials
/// nobody, and for the "9" of a safety call.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2403_an_unreadable_contact_is_named_as_one(pool: PgPool) {
    let erased = Uuid::from_u128(0x7e57_2403);
    let calls = Calls::new(&pool, []);
    let bridged = calls.bridge(9, erased).await;
    assert_eq!(bridged, Err(VoiceError::Calls(CallsError::Contact)));
    assert_eq!(calls.voice.dials(), 0);
    let at = "2026-11-03T17:00:00Z".parse().expect("time");
    let call = SafetyCall {
        contact: erased,
        message: Uuid::from_u128(0x7e57_2404),
        arrived_at: at,
        alert: ALERT,
    };
    let mut db = pool.acquire().await.expect("connection");
    let pressed = safety_call_key(&mut db, &vault(), &call, "9", at).await;
    assert_eq!(pressed, Err(CallsError::Contact));
}
