//! Checks the "Who runs Laftly" blocks: their links show only while the settings are set.
//!
//! The end-to-end tests run with one fixed environment, so they see only the unset case. This one
//! sets and unsets both settings and renders every page that has the block. No personal name may
//! ever show. Fake values only.
//! Requirements: WEB-021, WEB-022.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use laftly_core::api::{Settings, brand};
use sqlx::PgPool;
use tower::ServiceExt;

use crate::pages::{SitePages, page_routes};

/// A fake record link and license number; the license is found by its value alone.
const RECORD_URL: &str = "https://fake-record.example.test/llc-0000";
const LICENSE: &str = "FAKE-LIC-0000";

/// The pages that hold a "Who runs" block, each with the heading that opens it.
const PAGES: [(&str, &str); 4] = [
    ("/", "Who runs "),
    ("/business", "Who runs "),
    ("/es", "Quién opera "),
    ("/es/business", "Quién opera "),
];

/// The first words of every paragraph a "Who runs" block may hold (WEB-021, WEB-022): the run-by
/// line, each optional fact, the help email, the day-job line and the 911 note. Anything else (a
/// personal name, a photo caption) fails.
const LINE_STARTS: [&str; 14] = [
    "{brand} is run by ",
    "{brand} lo opera ",
    "Mailing address: ",
    "Dirección postal: ",
    "<a href=\"{record}\">",
    "Lake Havasu City business license: ",
    "Licencia comercial de Lake Havasu City: ",
    "Help email: ",
    "Correo de ayuda: ",
    "The owner has a full-time day job.",
    "El dueño tiene un trabajo de tiempo completo.",
    "{brand} isn't an emergency service",
    "{brand} no es un servicio de emergencias",
    "<a href=\"/\">This page in English</a>",
];

/// The site settings with the record link and license number `set` or left out.
fn pages(set: bool) -> SitePages {
    let mut pairs = vec![
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@localhost/fake"),
        ("LAFTLY_STORAGE_BASE_URL", "file:///tmp/fake-t161"),
        (
            "LAFTLY_ID_SECRET",
            "test-only-id-secret-for-t161-not-a-real-key",
        ),
    ];
    if set {
        pairs.push(("LAFTLY_LLC_RECORD_URL", RECORD_URL));
        pairs.push(("LAFTLY_CITY_BUSINESS_LICENSE_NUMBER", LICENSE));
    }
    let pairs = pairs.into_iter().map(|(k, v)| (k.to_owned(), v.to_owned()));
    SitePages::from_settings(&Settings::from_pairs(pairs).expect("settings"))
}

/// The page at `path` as the router serves it with `pages`.
async fn page(pool: &PgPool, pages: SitePages, path: &str) -> String {
    let request = Request::get(path).body(Body::empty()).expect("request");
    let response = page_routes(pool.clone(), pages)
        .oneshot(request)
        .await
        .expect("answer");
    assert_eq!(response.status(), StatusCode::OK, "{path}");
    let body = to_bytes(response.into_body(), 1 << 21).await.expect("body");
    String::from_utf8(body.to_vec()).expect("utf-8")
}

/// The "Who runs" block of `html`: from its heading to the next heading or the footer.
fn block<'a>(html: &'a str, heading: &str) -> &'a str {
    let start = html
        .find(&format!("<h2>{heading}"))
        .expect("who runs heading");
    let rest = &html[start + 4..];
    let end = ["<h2>", "<footer"]
        .iter()
        .filter_map(|marker| rest.find(marker))
        .min()
        .unwrap_or(rest.len());
    &rest[..end]
}

/// WEB-021, WEB-022, D-409: every paragraph of `block` opens with a known line, so no personal
/// name or photo is in it.
fn assert_no_personal_line(block: &str, path: &str) {
    let name = brand().display_name();
    let starts = LINE_STARTS.map(|s| s.replace("{brand}", name).replace("{record}", RECORD_URL));
    assert!(!block.contains("<img"), "{path}: a photo in the block");
    for paragraph in block.split("<p").skip(1) {
        let text = paragraph[paragraph.find('>').expect("tag end") + 1..].trim_start();
        assert!(
            starts.iter().any(|s| text.starts_with(s.as_str())),
            "{path}: an unexpected line in the block: {text}"
        );
    }
}

/// TD-WEB-10 (WEB-021, WEB-022, D-409): with both settings set, every "Who runs" block links the
/// record and shows the license number; with both unset, neither appears, nor the record line's
/// wording; no block holds a personal name or photo either way.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_web_10_record_link_and_license_follow_their_settings(pool: PgPool) {
    for set in [true, false] {
        for (path, heading) in PAGES {
            let html = page(&pool, pages(set), path).await;
            let block = block(&html, heading);
            let link = format!("<a href=\"{RECORD_URL}\">");
            assert_eq!(block.contains(&link), set, "{path} record link, set {set}");
            assert_eq!(block.contains(LICENSE), set, "{path} license, set {set}");
            assert_eq!(
                block.contains("Arizona Corporation Commission"),
                set,
                "{path} record line, set {set}"
            );
            assert_eq!(html.matches(LICENSE).count(), usize::from(set), "{path}");
            match path {
                "/" => assert!(block.contains("or someone hurt or trapped")),
                "/es" => assert!(block.contains("o a alguien herido o atrapado")),
                _ => {}
            }
            assert_no_personal_line(block, path);
        }
    }
}

/// WEB-022: both languages on Help use the same optional public facts as the home pages.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn bilingual_help_uses_the_configured_business_facts(pool: PgPool) {
    use crate::pages::help_routes_with;
    use laftly_core::api::Environment;
    for set in [true, false] {
        let app = help_routes_with(pool.clone(), Environment::Dev, &pages(set));
        let request = Request::get("/help").body(Body::empty()).expect("request");
        let reply = app.oneshot(request).await.expect("help");
        assert_eq!(reply.status(), StatusCode::OK);
        let body = to_bytes(reply.into_body(), 1 << 21).await.expect("body");
        let html = String::from_utf8(body.to_vec()).expect("utf-8");
        assert!(html.contains("no es contratista"));
        assert!(html.contains("ha revisado esta traducción"));
        assert!(html.contains(r#"class="section who" lang="es""#));
        for (heading, work, warning) in [
            (
                "Who runs ",
                "full-time day job",
                "or someone hurt or trapped",
            ),
            (
                "Quién opera ",
                "trabajo de tiempo completo",
                "o a alguien herido o atrapado",
            ),
        ] {
            let section = block(&html, heading).split("</section>").next().unwrap();
            assert!(section.contains(work) && section.contains(warning));
            assert_eq!(section.contains(RECORD_URL), set);
            assert_eq!(section.contains(LICENSE), set);
            assert_no_personal_line(section, "/help");
        }
    }
}
