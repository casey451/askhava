//! T490 (SEC-025, BIZ-040, CON-020, OPS-038; D-3750, D-3805, D-3882, D-4293): the email provider
//! passed to the worker's account mailers and the sign-up code sender, against PostgreSQL and a
//! local recording server shaped as the Resend stand-in (`POST <base>/emails`, 127.0.0.1 only).
//! The welcome sends one email to the owner's address read through `VaultAccountDirectory` (a
//! mailbox with no row reads `None`, `last4` is always `None`); a returned-address notice sends one
//! email per recipient through `PortalNoticeParts`, naming the gone address read before the
//! transaction; a sign-up code request sends one code email per admitted request and none past
//! the per-business cap; with no key in CI no provider is built and no welcome is marked sent.
//! Fake data only (`example` addresses, fake keys).

use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use axum::Router;
use axum::extract::State;
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_adapters::api::{AdapterError, Charge, IdempotencyKey, PaymentIntent, PaymentsAdapter};
use laftly_businesses::api::{
    AccountDirectory, Acting, Checks, Event, Returned, Roles, SenderLink, SignUpForm, TeamError,
    add_member, add_owner, apply, approve_phone, create, link_pending_phone, link_phone,
    mark_returned, may_get_cards, request_welcome, sign_up, verified_by_link, waiting_phones,
};
use laftly_core::api::{Clock, Lease, MIGRATOR, Settings, SystemClock, WorkerId, brand, claim};
use laftly_licensing::api::ClassMap;
use laftly_ops::api::{Actor, export_audit};
use laftly_picks::api::ConfirmSettings;
use laftly_privacy::api::{Vault, mailbox_for};
use laftly_server::account_directory::VaultAccountDirectory;
use laftly_server::business_signup::{
    SIGNUP_EMAIL_CODES_PER_BUSINESS, provider_mail, send_signup_code,
};
use laftly_server::email_provider::email_provider;
use laftly_server::{offdb_stream::OffDbStream, worker_registry};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

#[path = "support/clear_hour.rs"]
mod clear_hour;
use clear_hour::clear_of_the_hour;

const SECRET: &str = "test-only-id-secret-not-a-real-key-0001";
const API_KEY: &str = "re_stand_in_fake_key_0001";
const DB_URL: &str = "postgres://laftly_app@db.invalid/laftly";
const POSTAL: &str = "PO Box 1234, Faketown, AZ 00000";
const OWNER: &str = "owner@x.example";
const MEMBER: &str = "member@x.example";

/// Each email the recording server took: its recipient and plain text.
type Seen = Arc<Mutex<Vec<(String, String)>>>;

fn key(b: u8) -> String {
    format!("1:{}", STANDARD.encode([b; 32]))
}

fn vault() -> Vault {
    let url = SecretString::from(DB_URL.to_owned());
    Vault::new(&key(0x53).into(), &key(0x63).into(), &url).expect("vault")
}

fn sent(seen: &Seen) -> Vec<(String, String)> {
    seen.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// A recording server shaped as the Resend stand-in on 127.0.0.1; returns its base URL.
async fn recorder(seen: Seen) -> String {
    async fn emails(State(seen): State<Seen>, body: String) -> String {
        let email: serde_json::Value = serde_json::from_str(&body).expect("json");
        let field = |name: &str| email[name].as_str().unwrap_or_default().to_owned();
        let to = email["to"][0]
            .as_str()
            .map_or_else(|| field("to"), str::to_owned);
        let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.push((to, field("text")));
        format!("{{\"id\":\"re_fake_{}\"}}", seen.len())
    }
    let app = Router::new()
        .route("/resend/emails", post(emails))
        .with_state(seen);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let at = listener.local_addr().expect("address");
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{at}/resend")
}

/// Fake CI pairs with the recorder as the Resend base and, when `keyed`, a fake API key.
fn pairs(base: &str, keyed: bool) -> Vec<(String, String)> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("t490-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("storage dir");
    let storage = format!("file://{}", dir.display());
    let (seal, index) = (key(0x53), key(0x63));
    let mut all = vec![
        ("LAFTLY_APP_ENV", "ci"),
        ("LAFTLY_DATABASE_URL", DB_URL),
        ("LAFTLY_STORAGE_BASE_URL", storage.as_str()),
        ("LAFTLY_RESEND_DOMAIN", "testfake.example.com"),
        ("LAFTLY_RESEND_BASE_URL", base),
        ("LAFTLY_ID_SECRET", SECRET),
        ("LAFTLY_POSTAL_ADDRESS", POSTAL),
        ("VAULT_KEY", seal.as_str()),
        ("VAULT_INDEX_KEY", index.as_str()),
    ];
    if keyed {
        all.push(("LAFTLY_RESEND_API_KEY", API_KEY));
    }
    all.iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

/// The worker's registry as `worker.rs` builds it over `pairs`.
fn registry(pairs: Vec<(String, String)>) -> laftly_core::api::Registry {
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let stream = OffDbStream::from_settings(&settings, pairs.clone(), clock).expect("stream");
    let parts = (None, ConfirmSettings::default());
    worker_registry(&settings, stream, parts, pairs).expect("registry")
}

/// Claims and runs every due task once.
async fn run_due(pool: &PgPool, registry: &laftly_core::api::Registry) {
    let owner = WorkerId::new(pool).await.expect("owner");
    let tasks = claim(pool, owner, Timestamp::now(), Lease::WORKER.length, 10).await;
    for task in tasks.expect("claim") {
        let ran = registry
            .run(pool, &SystemClock, owner, task, Lease::WORKER)
            .await;
        ran.expect("ran");
    }
}

/// An active business with a verified owner at [`OWNER`] and member at [`MEMBER`], its welcome
/// requested and queued through the app's own code; returns the business and the member's mailbox.
async fn business(pool: &PgPool) -> (Uuid, Uuid) {
    let now = Timestamp::now();
    let mut db = pool.acquire().await.expect("db");
    let owner_box = mailbox_for(&mut db, &vault(), OWNER).await.expect("box");
    let business = create(&mut db, false, now).await.expect("business");
    let owner = add_owner(&mut db, business, owner_box, now).await;
    let member = owner.expect("owner");
    let acting = Acting { business, member };
    let member_box = mailbox_for(&mut db, &vault(), MEMBER).await.expect("box");
    let added = add_member(&mut db, acting, member_box, Roles::BOTH, now).await;
    let other = Acting {
        business,
        member: added.expect("member"),
    };
    for (by, mailbox) in [(acting, owner_box), (other, member_box)] {
        let verified = verified_by_link(&mut db, by, mailbox, now).await;
        verified.expect("verified");
    }
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    let active = apply(&mut db, business, Event::Checked(ok), Actor::System, now).await;
    active.expect("active");
    let queued = request_welcome(&mut db, business, now).await;
    assert!(queued.expect("welcome"), "welcome queued");
    (business, member_box)
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn the_welcome_goes_to_the_owner_address_read_through_the_vault(pool: PgPool) {
    let seen = Seen::default();
    let base = recorder(Arc::clone(&seen)).await;
    let registry = registry(pairs(&base, true));
    let (business, _) = business(&pool).await;
    run_due(&pool, &registry).await;
    let emails = sent(&seen);
    assert_eq!(emails.len(), 1, "one welcome email");
    assert_eq!(emails[0].0, OWNER, "to the owner's own address");
    let mut db = pool.acquire().await.expect("db");
    assert!(
        may_get_cards(&mut db, business).await.expect("read"),
        "marked sent"
    );
    let directory = VaultAccountDirectory::new(Arc::new(vault()));
    let none = directory.address(&mut db, Uuid::from_u128(0x7490)).await;
    assert!(none.expect("read").is_none(), "no mailbox row, no address");
    let last4 = directory
        .last4(&mut db, (business, Uuid::from_u128(0x7491)))
        .await;
    assert!(
        last4.expect("read").is_none(),
        "no phone digits are readable"
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_returned_notice_names_the_gone_address_once_per_recipient(pool: PgPool) {
    let seen = Seen::default();
    let base = recorder(Arc::clone(&seen)).await;
    let registry = registry(pairs(&base, true));
    let (business, member_box) = business(&pool).await;
    run_due(&pool, &registry).await;
    let mut db = pool.acquire().await.expect("db");
    let at = Timestamp::now();
    let marked = mark_returned(&mut db, (business, member_box), Returned::Hard, at).await;
    assert!(marked.expect("marked"), "returned");
    run_due(&pool, &registry).await;
    let emails = sent(&seen);
    assert_eq!(
        emails.len(),
        2,
        "the welcome, then one returned-address email"
    );
    assert_eq!(
        emails[1].0, OWNER,
        "to the owner, never the returned address"
    );
    assert!(emails[1].1.contains(MEMBER), "it names the gone address");
}

/// A sender directory that links nothing: the member's phone only waits for the owner.
struct NoSenders;

impl SenderLink for NoSenders {
    async fn link(
        &self,
        _: &mut PgConnection,
        _: (Uuid, Uuid),
        _: &SecretString,
    ) -> Result<(), TeamError> {
        Ok(())
    }
}

/// The number of `vault_read` audit rows so far.
async fn vault_reads(pool: &PgPool) -> usize {
    let mut db = pool.acquire().await.expect("db");
    let rows = export_audit(&mut db, 0, 1000).await.expect("export");
    rows.iter()
        .filter(|r| r.action.starts_with("vault_read"))
        .count()
}

/// A business with its owner at [`OWNER`] (verified) and a member at [`MEMBER`] who can confirm.
async fn owner_and_member(db: &mut PgConnection, now: Timestamp) -> (Acting, Acting) {
    let owner_box = mailbox_for(db, &vault(), OWNER).await.expect("box");
    let member_box = mailbox_for(db, &vault(), MEMBER).await.expect("box");
    let business = create(db, false, now).await.expect("business");
    let owner = add_owner(db, business, owner_box, now).await;
    let acting = Acting {
        business,
        member: owner.expect("owner"),
    };
    let verified = verified_by_link(db, acting, owner_box, now).await;
    verified.expect("verified");
    let added = add_member(db, acting, member_box, Roles::BOTH, now).await;
    let by = Acting {
        business,
        member: added.expect("member"),
    };
    (acting, by)
}

/// L-2868, D-7657 (BIZ-033, CALL-012, PRIV-002): a member's "Link this phone", which stores no
/// digit, sends the owner one email through the worker's own parts: who linked it, the business,
/// that it waits, and the Approve link. A repeat sends nothing.
#[sqlx::test(migrator = "MIGRATOR")]
async fn l2868_a_phone_linked_with_no_digits_is_emailed_to_the_owner(pool: PgPool) {
    let seen = Seen::default();
    let base = recorder(Arc::clone(&seen)).await;
    let registry = registry(pairs(&base, true));
    let now = Timestamp::now();
    let mut db = pool.acquire().await.expect("db");
    let (owner, by) = owner_and_member(&mut db, now).await;
    let linked = link_pending_phone(&mut db, by, now).await.expect("linked");
    let line = linked.expect("a phone").line;
    run_due(&pool, &registry).await;
    run_due(&pool, &registry).await;
    let emails = sent(&seen);
    assert_eq!(emails.len(), 1, "one email: {emails:?}");
    assert_eq!(emails[0].0, OWNER);
    let words = format!(
        "{MEMBER} linked a new phone to your business on {}. It works only after you approve it: \
         https://{}/b/a/approve/{line}/",
        brand().display_name(),
        brand().domain()
    );
    let text = emails[0].1.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(text.contains(&words), "{text}");
    let waiting = waiting_phones(&mut db, owner.business)
        .await
        .expect("waiting");
    assert_eq!(waiting[0].number_end, None, "no digit is stored");
}

/// D-4587, D-7657: a phone-linked email whose phone the owner decided meanwhile sends nothing and
/// reads no address: no mailbox is opened, so no `vault_read` audit row is written.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_phone_linked_email_no_longer_due_reads_no_address(pool: PgPool) {
    let seen = Seen::default();
    let base = recorder(Arc::clone(&seen)).await;
    let registry = registry(pairs(&base, true));
    let now = Timestamp::now();
    let mut db = pool.acquire().await.expect("db");
    let (owner, by) = owner_and_member(&mut db, now).await;
    let number = SecretString::from("928-555-0142".to_owned());
    let linked = link_phone(&mut db, &NoSenders, (by, false), &number, now).await;
    linked.expect("linked");
    let waiting = waiting_phones(&mut db, owner.business)
        .await
        .expect("waiting");
    let phone = (waiting[0].line, waiting[0].number_set_at);
    let approved = approve_phone(&mut db, owner, phone, now).await;
    approved.expect("approved");
    let before = vault_reads(&pool).await;
    run_due(&pool, &registry).await;
    assert_eq!(vault_reads(&pool).await, before, "no address was read");
    assert!(sent(&seen).is_empty(), "no email was sent");
}

/// A fake Stripe that makes customers only.
struct FakeStripe;

impl PaymentsAdapter for FakeStripe {
    async fn create_customer(&self, _: &IdempotencyKey, _: &str) -> Result<String, AdapterError> {
        Ok("cus_Fake1".to_owned())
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

/// A new pending business signed up with [`OWNER`]'s mailbox and one plumbing category.
async fn signed_up(pool: &PgPool, db: &mut PgConnection) -> Uuid {
    let mailbox = mailbox_for(db, &vault(), OWNER).await.expect("box");
    let cats = "categories:\n  - {id: plumbing_repair, enabled: true, launch_open: true, \
                job_types: [leak repair]}\n";
    let map = ClassMap::load("commercial_only: []\nclasses: []\n", cats).expect("catalog");
    let form = SignUpForm {
        categories: vec!["plumbing_repair".to_owned()],
        mailbox_id: Some(mailbox),
        heard_from: None,
        g_code: None,
    };
    let secret = SecretString::from(SECRET.to_owned());
    let up = sign_up(pool, (&FakeStripe, &secret), &map, &form, Timestamp::now()).await;
    up.expect("signed up").business
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_sign_up_code_email_per_admitted_request_and_none_past_the_cap(pool: PgPool) {
    clear_of_the_hour().await;
    let seen = Seen::default();
    let base = recorder(Arc::clone(&seen)).await;
    let mail = provider_mail(&pairs(&base, true)).expect("mail");
    let mut db = pool.acquire().await.expect("db");
    let business = signed_up(&pool, &mut db).await;
    drop(db);
    let secret = SecretString::from(SECRET.to_owned());
    let cap = usize::try_from(SIGNUP_EMAIL_CODES_PER_BUSINESS.max).expect("cap");
    for n in 1..=cap + 1 {
        let ip = IpAddr::V4(Ipv4Addr::new(203, 0, 113, u8::try_from(n).expect("n")));
        let parts = (&secret, &mail);
        let on = (&pool, pool.acquire().await.expect("db"));
        let done = send_signup_code(parts, on, business, (ip, Timestamp::now())).await;
        done.expect("sent or capped");
        assert_eq!(
            sent(&seen).len(),
            n.min(cap),
            "one email per admitted request"
        );
    }
    assert!(
        sent(&seen).iter().all(|(to, _)| to == OWNER),
        "only to the sign-up mailbox"
    );
}

/// SEC-014, BIZ-040, D-2206 (L-0058, L-0049): the sign-up code send counts its limits on the
/// route's own connection, so on a pool of one it is admitted and the code is emailed.
#[sqlx::test(migrator = "MIGRATOR")]
async fn a_sign_up_code_email_goes_on_a_pool_of_one(pool: PgPool) {
    let seen = Seen::default();
    let base = recorder(Arc::clone(&seen)).await;
    let mut db = pool.acquire().await.expect("db");
    let business = signed_up(&pool, &mut db).await;
    drop(db);
    let one = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(1))
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .expect("pool of one");
    let mail = provider_mail(&pairs(&base, true)).expect("mail");
    let secret = SecretString::from(SECRET.to_owned());
    let on = (&one, one.acquire().await.expect("db"));
    let ip = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7));
    let parts = (&secret, &mail);
    let done = send_signup_code(parts, on, business, (ip, Timestamp::now())).await;
    done.expect("sent");
    assert_eq!(sent(&seen).len(), 1, "the code is emailed on a pool of one");
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn no_key_in_ci_builds_no_provider_and_marks_no_welcome_sent(pool: PgPool) {
    let seen = Seen::default();
    let base = recorder(Arc::clone(&seen)).await;
    let pairs = pairs(&base, false);
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let built = email_provider(&settings, pairs.clone()).expect("no error in CI");
    assert!(built.is_none(), "no key: no provider");
    let registry = registry(pairs);
    let (business, _) = business(&pool).await;
    run_due(&pool, &registry).await;
    assert!(sent(&seen).is_empty(), "no email");
    let mut db = pool.acquire().await.expect("db");
    assert!(
        !may_get_cards(&mut db, business).await.expect("read"),
        "not marked sent"
    );
}
