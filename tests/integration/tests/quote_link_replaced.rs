//! Correcting a mistyped update address takes the page away from whoever got the link.
//! Requirements: TXT-018, SEC-037, SEC-042, INT-050, PICK-010. Decisions: D-7605, D-7610.
//!
//! Her links go to an update address before anyone confirms it. Replacing it with a different one
//! replaces the live link of all her jobs: the old one is a 404 for a stranger and a redirect for
//! her browser. "Text only" does the same while the address is unconfirmed. A first entry, the same
//! address again and leaving a confirmed one keep the link; an email still queued for the old address
//! is dropped. Fake data only.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_adapters::api::{AdapterError, Email, EmailAdapter, IdempotencyKey};
use laftly_core::api::{IdSecret, LinkKind, LinkToken, ManualClock, brand, link_token};
use laftly_intake::api::rules::{Inbound, Settings};
use laftly_intake::api::{
    JobStart, Opened, TextIn, begin_job, receive_text, store_web_update_address,
};
use laftly_jobs::api::quote_token::{issue, live_or_issue, resolve, revoke};
use laftly_jobs::api::{JobStatus, current, lock_for_quote_change, move_to};
use laftly_messaging::api::{
    DailyLimit, EmailError, EmailTo, MailboxKind, NewText, PostalAddress, Relation, UpdateChannel,
    queue_update_email, send_email, set_update_footer, update_channel,
};
use laftly_ops::api::Actor;
use laftly_portals::api::quote_page_routes_with;
use laftly_privacy::api::{
    NewContact, Vault, confirm_update_address, store_contact, update_status,
};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};
use tokio::task::JoinHandle;
use tower::ServiceExt;

const HOST: &str = "laftly.test";
const WRONG: &str = "choice=email&email=stranger%40mail.test";
const RIGHT: &str = "choice=email&email=pat%40mail.test";
const SENT: &str = "We sent a confirm link to that email.";

fn day() -> Timestamp {
    "2026-11-02T17:00:00Z".parse().expect("instant")
}

fn key() -> SecretString {
    SecretString::from("fake-id-secret-for-tests-00007605".to_owned())
}

fn secret() -> IdSecret {
    IdSecret::new(1, key()).expect("secret")
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x76), &key(0x05), &url).expect("vault")
}

/// A fake homeowner with one open job: her contact, the job and its link's token.
async fn open_job(db: &mut PgConnection) -> (Uuid, Uuid, LinkToken) {
    let new = NewContact {
        phone: Some(SecretString::from("+19285550176".to_owned())),
        ..NewContact::default()
    };
    let contact = store_contact(db, &vault(), &new).await.expect("contact");
    let (job, token) = job_for(db, contact, "my kitchen sink is leaking").await;
    (contact, job, token)
}

/// An open job on a new request of `contact`, and its link's token.
async fn job_for(db: &mut PgConnection, contact: Uuid, words: &str) -> (Uuid, LinkToken) {
    let msg = TextIn {
        inbox_id: Uuid::new_v4(),
        contact,
        inbound: Inbound {
            words,
            opt_out: false,
            help: false,
            emergency: false,
            ai_spanish: None,
        },
        received_at: day(),
    };
    let handled = receive_text(db, &key(), &msg, Settings::default()).await;
    let start = JobStart {
        conversation: handled.expect("open").conversation.expect("request"),
        words,
        emergency: false,
        trade: "plumbing",
        at: day(),
    };
    let Opened::Created(job) = begin_job(db, &start).await.expect("job") else {
        panic!("a new job");
    };
    let open = (JobStatus::Intake, JobStatus::Open);
    let moved = move_to(db, job, open, day(), Actor::System).await;
    assert!(moved.expect("open").applied().is_some());
    let token = issue(db, &secret(), job, day()).await.expect("token");
    (job, token)
}

/// What a route answered: status, redirect target and body.
struct Answer {
    status: u16,
    to: String,
    body: String,
}

/// A browser: its pre-session cookie and the CSRF token its forms carry.
struct Browser {
    cookie: String,
    csrf: String,
}

impl Browser {
    /// Opens `token`'s page with no cookie, as a new browser does.
    async fn new(pool: &PgPool, token: &LinkToken) -> Self {
        let request = Request::get(format!("/q/{}", token.as_str())).header(header::HOST, HOST);
        let response = send(pool, request.body(Body::empty()).expect("request")).await;
        let set = response.headers()[header::SET_COOKIE].to_str();
        let cookie = set.expect("ascii").split(';').next().expect("pair");
        let cookie = cookie.to_owned();
        let page = answer(response).await;
        assert_eq!(page.status, 200);
        let (_, rest) = page
            .body
            .split_once("name=\"csrf\" value=\"")
            .expect("csrf");
        let csrf = rest.split('"').next().expect("value").to_owned();
        Self { cookie, csrf }
    }

    async fn get(&self, pool: &PgPool, path: &str) -> Answer {
        let request = Request::get(path)
            .header(header::HOST, HOST)
            .header(header::COOKIE, &self.cookie)
            .body(Body::empty())
            .expect("request");
        answer(send(pool, request).await).await
    }

    /// Posts `form` to `/q/<token><tail>`.
    async fn post(&self, pool: &PgPool, token: &LinkToken, (tail, form): (&str, &str)) -> Answer {
        let request = Request::post(format!("/q/{}{tail}", token.as_str()))
            .header(header::HOST, HOST)
            .header(header::ORIGIN, format!("https://{HOST}"))
            .header("sec-fetch-site", "same-origin")
            .header(header::COOKIE, &self.cookie)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(format!("csrf={}&{form}", self.csrf)))
            .expect("request");
        answer(send(pool, request).await).await
    }

    /// Types an update address on `token`'s page.
    async fn choose(&self, pool: &PgPool, token: &LinkToken, form: &str) -> Answer {
        self.post(pool, token, ("/updates", form)).await
    }
}

async fn send(pool: &PgPool, request: Request<Body>) -> axum::response::Response {
    let clock = Arc::new(ManualClock::new(day()));
    quote_page_routes_with(pool.clone(), clock, Some((vault(), secret())))
        .oneshot(request)
        .await
        .expect("response")
}

async fn answer(response: axum::response::Response) -> Answer {
    let status = response.status().as_u16();
    let to = response.headers().get(header::LOCATION);
    let to = to.map_or("", |v| v.to_str().expect("ascii")).to_owned();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    let body = String::from_utf8(bytes.to_vec()).expect("utf8");
    Answer { status, to, body }
}

async fn live(db: &mut PgConnection, job: Uuid) -> LinkToken {
    live_or_issue(db, &secret(), job, day())
        .await
        .expect("live token")
}

fn path(token: &LinkToken) -> String {
    format!("/q/{}", token.as_str())
}

/// The correction: the old link is dead for a stranger's browser, who can't close the job or move
/// her updates; hers is sent to the page under the new link, whose forms carry it and confirm.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_corrected_address_shuts_the_stranger_out_and_not_her(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (contact, job, old) = open_job(&mut db).await;
    let her = Browser::new(&pool, &old).await;
    let stranger = Browser::new(&pool, &old).await;
    assert_eq!(her.choose(&pool, &old, WRONG).await.status, 200);
    let fixed = her.choose(&pool, &old, RIGHT).await;
    let new = live(&mut db, job).await;
    assert_ne!(new, old);
    assert_eq!((fixed.status, fixed.to), (303, path(&new)));
    assert_eq!(resolve(&mut db, &old).await, Ok(None));
    for (tail, form) in [
        ("/close", ""),
        ("/updates", WRONG),
        ("/updates", "choice=text"),
    ] {
        let refused = stranger.post(&pool, &old, (tail, form)).await;
        assert_eq!((refused.status, refused.to.as_str()), (404, ""), "{tail}");
        assert!(refused.body.is_empty(), "a bare 404");
    }
    assert_eq!(stranger.get(&pool, &path(&old)).await.status, 404);
    let status = current(&mut db, job).await.expect("job").status;
    assert_eq!(status.code(), "open", "the job was not closed");
    let page = her.get(&pool, &path(&new)).await;
    assert_eq!(page.status, 200);
    assert!(page.body.contains(SENT), "{}", page.body);
    assert!(page.body.contains(&format!("{}/updates\"", path(&new))));
    assert!(
        !page.body.contains(old.as_str()),
        "no form on the dead link"
    );
    let row = update_status(&mut db, contact).await.expect("status");
    let row = row.expect("an address");
    let confirm = link_token(&secret(), LinkKind::Action, row.row, &row.salt);
    let opened = format!("{}?confirm={}", path(&new), confirm.as_str());
    let opened = her.get(&pool, &opened).await;
    assert!(
        opened
            .body
            .contains(&format!("{}/updates/confirm\"", path(&new)))
    );
    let form = format!("confirm={}", confirm.as_str());
    let done = her.post(&pool, &new, ("/updates/confirm", &form)).await;
    assert!(
        done.body.contains("That email is confirmed"),
        "{}",
        done.body
    );
}

/// A second press, the back button and a stale tab send her browser on; once the link is shut off
/// or replaced on purpose, it is a 404 for her too.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn her_browser_is_sent_on_until_a_deliberate_shut_off(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, job, old) = open_job(&mut db).await;
    let her = Browser::new(&pool, &old).await;
    her.choose(&pool, &old, WRONG).await;
    her.choose(&pool, &old, RIGHT).await;
    let new = live(&mut db, job).await;
    let again = her.choose(&pool, &old, RIGHT).await;
    assert_eq!((again.status, again.to), (303, path(&new)));
    let back = her.get(&pool, &path(&old)).await;
    assert_eq!((back.status, back.to), (303, path(&new)));
    let close = her.post(&pool, &old, ("/close", "")).await;
    assert_eq!((close.status, close.to), (303, path(&new)));
    assert_eq!(live(&mut db, job).await, new, "one replacement only");
    issue(&mut db, &secret(), job, day()).await.expect("issue");
    for dead in [&old, &new] {
        assert_eq!(her.get(&pool, &path(dead)).await.status, 404);
    }
    assert_eq!(revoke(&mut db, job, day()).await, Ok(true));
    assert_eq!(her.get(&pool, &path(&old)).await.status, 404);
}

/// Two presses at the same moment make one replacement, and both land on her page.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_double_press_makes_one_replacement(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, job, old) = open_job(&mut db).await;
    let her = Browser::new(&pool, &old).await;
    her.choose(&pool, &old, WRONG).await;
    let (one, two) = tokio::join!(
        her.choose(&pool, &old, RIGHT),
        her.choose(&pool, &old, RIGHT)
    );
    let new = live(&mut db, job).await;
    for press in [one, two] {
        assert_eq!((press.status, press.to), (303, path(&new)));
    }
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs.quote_token WHERE job_id = $1")
        .bind(job)
        .fetch_one(&mut *db)
        .await
        .expect("rows");
    assert_eq!(rows, 2);
}

/// A first address and the same one again (any spacing or case) keep the link; so does going back to
/// text once the address is confirmed (D-7610).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_first_or_unchanged_address_keeps_the_link(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (contact, job, token) = open_job(&mut db).await;
    let her = Browser::new(&pool, &token).await;
    for form in [
        RIGHT,
        RIGHT,
        "choice=both&email=+Pat%40Mail.test",
        "choice=text",
        RIGHT,
    ] {
        if form == "choice=text" {
            confirm(&mut db, contact).await;
        }
        assert_eq!(her.choose(&pool, &token, form).await.status, 200, "{form}");
        assert_eq!(live(&mut db, job).await, token, "{form}");
    }
}

/// Her current address, confirmed as her press on "Confirm this email" does.
async fn confirm(db: &mut PgConnection, contact: Uuid) {
    let row = update_status(db, contact).await.expect("status");
    let row = row.expect("an address").row;
    let done = confirm_update_address(db, row, day()).await;
    assert!(done.expect("confirm"));
}

/// D-7610: "text only" over an address she never confirmed takes the page from whoever got the link
/// there; her browser is sent to the new one, and her updates go by text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_only_over_an_unconfirmed_address_shuts_the_stranger_out(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (contact, job, old) = open_job(&mut db).await;
    let her = Browser::new(&pool, &old).await;
    let stranger = Browser::new(&pool, &old).await;
    her.choose(&pool, &old, WRONG).await;
    let left = her.choose(&pool, &old, "choice=text").await;
    let new = live(&mut db, job).await;
    assert_ne!(new, old);
    assert_eq!((left.status, left.to), (303, path(&new)));
    let channel = update_channel(&mut db, contact).await;
    assert_eq!(channel.expect("channel"), UpdateChannel::Text);
    let refused = stranger.get(&pool, &path(&old)).await;
    assert_eq!((refused.status, refused.to.as_str()), (404, ""));
    assert_eq!(her.get(&pool, &path(&new)).await.status, 200);
}

/// D-7610: "text only" with no address, or over one she confirmed, keeps the link.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn text_only_with_nobody_to_shut_out_keeps_the_link(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (contact, job, token) = open_job(&mut db).await;
    let her = Browser::new(&pool, &token).await;
    for confirmed in [false, true] {
        if confirmed {
            her.choose(&pool, &token, RIGHT).await;
            confirm(&mut db, contact).await;
        }
        let page = her.choose(&pool, &token, "choice=text").await;
        assert_eq!(page.status, 200, "confirmed: {confirmed}");
        assert_eq!(live(&mut db, job).await, token, "confirmed: {confirmed}");
    }
}

/// The address is one per homeowner, so her other request's link, which it may have been sent too,
/// is replaced with it; another homeowner's is not.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn every_job_of_hers_gets_a_new_link(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (contact, _, first) = open_job(&mut db).await;
    sqlx::query("UPDATE intake.conversation SET closed_at = opened_at")
        .execute(&mut *db)
        .await
        .expect("fixture: her first request ended");
    let (_, second) = job_for(&mut db, contact, "my water heater is broken").await;
    let new = NewContact {
        phone: Some(SecretString::from("+19285550177".to_owned())),
        ..NewContact::default()
    };
    let other = store_contact(&mut db, &vault(), &new).await.expect("other");
    let (theirs, kept) = job_for(&mut db, other, "my toilet is leaking").await;
    let her = Browser::new(&pool, &second).await;
    her.choose(&pool, &second, WRONG).await;
    assert_eq!(her.choose(&pool, &second, RIGHT).await.status, 303);
    for dead in [&first, &second] {
        assert_eq!(resolve(&mut db, dead).await, Ok(None));
    }
    assert_eq!(resolve(&mut db, &kept).await, Ok(Some(theirs)));
}

/// The email provider stand-in: the addresses it was given.
#[derive(Clone, Default)]
struct Mail(Arc<Mutex<Vec<String>>>);

impl EmailAdapter for Mail {
    async fn send_email(
        &self,
        _: &IdempotencyKey,
        email: &Email<'_>,
    ) -> Result<String, AdapterError> {
        self.0.lock().expect("lock").push(email.to.to_owned());
        Ok("re_7605".to_owned())
    }
    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

/// Queues `template`'s update email for `job` with its live link; the row's ID.
async fn queue(db: &mut PgConnection, (contact, job): (Uuid, Uuid), template: &str) -> Uuid {
    let link = live(db, job).await;
    let page = format!("https://{}{}", brand().domain(), path(&link));
    let body = format!("Fake words. See them here: {page} Reply LIST.");
    let text = NewText {
        template_id: template,
        subject: &[job],
        recipient: contact,
        relation: Relation::OpenRequest,
        body: &body,
    };
    let queued = queue_update_email(db, &key(), &text).await.expect("queue");
    let (id, _) = queued.expect("an email");
    sqlx::query("UPDATE messaging.email_outbox SET queued_at = $1, not_before = $1 WHERE id = $2")
        .bind(day().to_sqlx())
        .bind(id)
        .execute(db)
        .await
        .expect("fixture: queue time");
    id
}

/// An email queued for the old address is never sent, to either address, and holds no live link;
/// the next one goes to the new address with the live link.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn nothing_queued_for_the_old_address_carries_a_live_link(pool: PgPool) {
    let postal = PostalAddress::new("PO Box 0760, Sample City, AZ 86400", MailboxKind::PoBox);
    set_update_footer(postal.expect("postal"));
    let mut db = pool.acquire().await.expect("db");
    let (contact, job, old) = open_job(&mut db).await;
    let her = Browser::new(&pool, &old).await;
    her.choose(&pool, &old, WRONG).await;
    let held = queue(&mut db, (contact, job), "first_quote").await;
    her.choose(&pool, &old, RIGHT).await;
    let new = live(&mut db, job).await;
    let next = queue(&mut db, (contact, job), "quote_update").await;
    for (id, has, lacks) in [(held, &old, &new), (next, &new, &old)] {
        let plain: String =
            sqlx::query_scalar("SELECT plain FROM messaging.email_outbox WHERE id = $1")
                .bind(id)
                .fetch_one(&mut *db)
                .await
                .expect("plain");
        assert!(plain.contains(has.as_str()) && !plain.contains(lacks.as_str()));
    }
    let (mail, vault, key) = (Mail::default(), vault(), key());
    let limit = DailyLimit::new(100, 90).expect("limit");
    let to = EmailTo::Homeowner(&vault);
    let dropped = send_email(&mut db, (&key, &mail, limit), held, to, day()).await;
    assert_eq!(dropped, Err(EmailError::NoAddress));
    send_email(&mut db, (&key, &mail, limit), next, to, day())
        .await
        .expect("sent");
    let sent = mail.0.lock().expect("lock").clone();
    assert_eq!(sent, ["pat@mail.test"]);
}

/// INT-050: the web chat's address choice follows the same rule; it has no page to send on, so the
/// link is revoked and the next message makes a new one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_web_chats_correction_revokes_the_link(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (contact, job, old) = open_job(&mut db).await;
    let mut dead = Vec::new();
    for (typed, kept) in [
        ("stranger@mail.test", true),
        ("Stranger@mail.test", true),
        ("pat@mail.test", false),
    ] {
        let before = live(&mut db, job).await;
        let channel = UpdateChannel::Email;
        let stored =
            store_web_update_address(&mut db, &vault(), contact, typed, channel, day()).await;
        assert!(stored.expect("stored"));
        let live = resolve(&mut db, &before).await.expect("resolve");
        assert_eq!(live.is_some(), kept, "{typed}");
        dead.push(before);
    }
    assert_eq!(dead[2], old);
    assert_ne!(live(&mut db, job).await, old);
}

/// Waits, up to 10 seconds, until a session in this test's database waits on a lock.
async fn until_waiting(pool: &PgPool) {
    for _ in 0..200 {
        let blocked: bool = sqlx::query_scalar(
            "SELECT count(*) > 0 FROM pg_stat_activity \
             WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(pool)
        .await
        .expect("activity");
        if blocked {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no session waited on a lock");
}

/// Her correction on `old`'s page, running on its own.
fn correcting(pool: &PgPool, her: Browser, old: &LinkToken) -> JoinHandle<Answer> {
    let (pool, old) = (pool.clone(), old.clone());
    tokio::spawn(async move { her.choose(&pool, &old, RIGHT).await })
}

/// The lock order: a quote update holds the job (`quote_update_step` does) and then takes its link
/// while she corrects her address. Both finish: the update sends the link it found, and then the
/// correction kills it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_quote_update_meanwhile_never_stops_her_correction(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, job, old) = open_job(&mut db).await;
    let her = Browser::new(&pool, &old).await;
    her.choose(&pool, &old, WRONG).await;
    let mut update = pool.begin().await.expect("tx");
    lock_for_quote_change(&mut update, job).await.expect("job");
    let correction = correcting(&pool, her, &old);
    until_waiting(&pool).await;
    let sent = live_or_issue(&mut update, &secret(), job, day()).await;
    assert_eq!(sent, Ok(old.clone()), "the update is not aborted");
    update.commit().await.expect("commit");
    let fixed = correction.await.expect("join");
    let new = live(&mut db, job).await;
    assert_eq!((fixed.status, fixed.to), (303, path(&new)));
    assert_eq!(resolve(&mut db, &old).await, Ok(None));
}

/// D-7412, D-7605: when the read for her new link fails, she gets the page's error, which she can
/// try again, never "not found" as if there were no link.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_failed_read_of_her_new_link_is_an_error_not_a_404(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, _, old) = open_job(&mut db).await;
    let her = Browser::new(&pool, &old).await;
    her.choose(&pool, &old, WRONG).await;
    her.choose(&pool, &old, RIGHT).await;
    sqlx::query("ALTER TABLE jobs.quote_token RENAME COLUMN issued_to TO gone")
        .execute(&mut *db)
        .await
        .expect("break the read");
    assert_eq!(her.get(&pool, &path(&old)).await.status, 500);
}

/// SEC-037: a revoke waits for a message in flight and shuts off the token it made, whether it
/// replaced one or was the job's first.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_revoke_waits_for_a_message_and_shuts_its_link_off(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (_, job, _) = open_job(&mut db).await;
    for first in [false, true] {
        if first {
            assert_eq!(revoke(&mut db, job, day()).await, Ok(false));
        }
        let mut other = pool.begin().await.expect("tx");
        let new = if first {
            live(&mut other, job).await
        } else {
            issue(&mut other, &secret(), job, day()).await.expect("new")
        };
        let revoker = pool.clone();
        let waiting = tokio::spawn(async move {
            let mut db = revoker.acquire().await.expect("db");
            revoke(&mut db, job, day()).await
        });
        until_waiting(&pool).await;
        other.commit().await.expect("commit");
        assert_eq!(waiting.await.expect("join"), Ok(true), "first: {first}");
        assert_eq!(resolve(&mut db, &new).await, Ok(None));
    }
}
