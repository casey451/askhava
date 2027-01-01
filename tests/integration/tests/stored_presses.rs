//! A press that is already stored is never answered as failed (CON-035, SEC-043; Hermes L-0110,
//! L-0164): what comes after the commit may fail, and the person still sees that it worked.
//!
//! The composition root is compiled in place, as `session_sweep.rs` does (D-736). Fake data only.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx as _;
use laftly_core::api::Settings;
use laftly_messaging::api::texts_on;
use laftly_portals::api::{
    CookieJar, Realm, SESSION_COOKIE, TEXTS_OFF_LINE, csrf_token, start_session,
};
use laftly_privacy::api::{NewContact, Vault, store_contact};
use secrecy::SecretString;
use sqlx::PgPool;
use sqlx::types::Uuid;
use tower::ServiceExt;

/// The composition root, `app/server/src/lib.rs`, with its modules, compiled into this test crate.
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the router is built here")]
mod server;
use server::*;

const PHONE: &str = "+19285550111";

fn vault_key(byte: u8) -> String {
    format!("1:{}", STANDARD.encode([byte; 32]))
}

fn vault() -> Vault {
    let key = |b: u8| SecretString::from(vault_key(b));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Vault::new(&key(0x51), &key(0x52), &url).expect("vault")
}

/// The assembled router with the vault, over `pool`.
fn app(pool: &PgPool) -> Router {
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev".to_owned()),
        (
            "LAFTLY_DATABASE_URL",
            "postgres://fake@127.0.0.1:1/none".into(),
        ),
        ("LAFTLY_PUBLIC_BASE_URL", "https://laftly.example".into()),
        (
            "LAFTLY_ID_SECRET",
            "test-only-id-secret-not-a-real-key-0001".into(),
        ),
        ("LAFTLY_TWILIO_ACCOUNT_SID", format!("AC{}", "0".repeat(32))),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token".into()),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            format!("VA{}1", "0".repeat(31)),
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "1".into()),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100".into()),
        ("VAULT_KEY", vault_key(0x51)),
        ("VAULT_INDEX_KEY", vault_key(0x52)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let hooks = webhooks(&settings, pool.clone(), pairs).expect("hooks");
    assert!(hooks.is_some(), "the vault is configured");
    let parts = RouterParts::from((hooks, None, None, None));
    build_router(pool.clone(), Router::new(), parts)
}

/// A browser's jar with a `realm` session on `actor`.
async fn signed_in(pool: &PgPool, realm: Realm, actor: Uuid) -> CookieJar {
    let mut db = pool.acquire().await.expect("db");
    let life = SignedDuration::from_hours(12);
    let login = (realm, actor);
    let jar = start_session(&mut db, CookieJar::new(), login, life, Timestamp::now()).await;
    jar.expect("session")
}

/// Presses the button at `path`: the status, the cookies set and the page.
async fn press(app: &Router, path: &str, jar: &CookieJar) -> (StatusCode, String, String) {
    let cookies: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let request = Request::post(path)
        .header(header::HOST, "laftly.test")
        .header("sec-fetch-site", "same-origin")
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(format!(
            "csrf={}",
            csrf_token(jar).expect("token")
        )))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("answer");
    let status = response.status();
    let set: Vec<String> = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect();
    let body = to_bytes(response.into_body(), 1 << 20).await.expect("body");
    (
        status,
        set.join("\n"),
        String::from_utf8_lossy(&body).into_owned(),
    )
}

/// L-0110 (CON-035, PRIV-021): her texts are off once the switch is stored; when her home cannot be
/// read after it, she still gets the on-screen confirmation, not an error page.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn texts_off_is_confirmed_when_her_home_cannot_be_read(pool: PgPool) {
    let app = app(&pool);
    let mut db = pool.acquire().await.expect("db");
    let new = NewContact {
        phone: Some(SecretString::from(PHONE.to_owned())),
        ..NewContact::default()
    };
    let her = store_contact(&mut db, &vault(), &new)
        .await
        .expect("contact");
    drop(db);
    let jar = signed_in(&pool, Realm::Homeowner, her).await;
    sqlx::query("ALTER TABLE intake.conversation RENAME TO conversation_away_for_test")
        .execute(&pool)
        .await
        .expect("her requests cannot be read");
    let (status, _, page) = press(&app, "/h/texts-off", &jar).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert!(page.contains(TEXTS_OFF_LINE), "{page}");
    let mut db = pool.acquire().await.expect("db");
    assert_eq!(texts_on(&mut db, &vault(), PHONE).await, Ok(false));
}

/// L-0164 (SEC-043): once "Sign out everywhere" is stored, a database that fails right after cannot
/// turn it into an error: the owner goes to the sign-in page with the cookie cleared.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sign_out_everywhere_clears_the_cookie_whatever_comes_after(pool: PgPool) {
    let app = app(&pool);
    let jar = signed_in(&pool, Realm::Owner, Uuid::new_v4()).await;
    sqlx::query(
        "INSERT INTO portals.owner_session (session_id, last_seen_at, factor_at) \
         SELECT id, $1, $1 FROM portals.session WHERE realm = 'owner'",
    )
    .bind(Timestamp::now().to_sqlx())
    .execute(&pool)
    .await
    .expect("owner session");
    for statement in [
        "CREATE SEQUENCE public.l0164_deletes",
        "CREATE FUNCTION public.l0164_once() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN \
         IF nextval('public.l0164_deletes') > 1 THEN RAISE EXCEPTION 'l0164 second delete'; \
         END IF; RETURN NULL; END $$",
        "CREATE TRIGGER l0164_once AFTER DELETE ON portals.session \
         FOR EACH STATEMENT EXECUTE FUNCTION public.l0164_once()",
    ] {
        sqlx::query(statement)
            .execute(&pool)
            .await
            .expect("only one delete works");
    }
    let (status, set, _) = press(&app, "/owner/sign-out-everywhere", &jar).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let cleared = format!("{SESSION_COOKIE}=;");
    assert!(set.contains(&cleared) && set.contains("Max-Age=0"), "{set}");
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM portals.session")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(left, 0, "every session ended");
}
