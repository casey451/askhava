//! Every documented route is served, and every route still to come names its task or explains the delay
//! (TD-SEC-41, T284, D-1868, D-2269 to D-2271).
//!
//! `docs/architecture.md` section 13 is compiled in: one row per method and path, `Wired` either
//! `yes`, `no: reason` or a queued task ID from `kit/tasks.json`. The router is the one
//! `build_router` builds with every optional part configured from fake values over a lazy pool
//! (no database is reached). Each row is probed with an extension method no route takes, sent as
//! a same-origin request: a matched path answers 405 with an `Allow` header naming the methods it
//! takes, the fallback answers 404, so a row reaches its route only when the answer is 405 and
//! `Allow` names the row's method. Route layers run before that 405, so a pending row counts as
//! reached on any other answer than the fallback 404 or a 405 whose `Allow` lacks its method (a
//! wired route whose layer answers 4xx still fails its row). A `yes` row must reach its route and
//! a pending row must not, so a route never merged into `build_router` fails here naming its row, and
//! the change that wires a route must update its row. A malformed row, a duplicate row or an
//! unknown task ID fails with the row quoted. A header other than
//! `| Method | Path | Module | Wired |` or a missing separator fails with that line quoted.
//! Fake values only.

use std::collections::HashSet;
use std::path::Path;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laftly_core::api::{MIGRATOR, Settings, TestControl};
use laftly_portals::api::{CookieJar, csrf_token, ensure_pre_session};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

/// The architecture file, whose section 13 is the route table.
const ARCHITECTURE: &str = include_str!("../../../docs/architecture.md");
/// The heading that opens the route table's section.
const SECTION: &str = "## 13. Routes";
/// The methods a row may name.
const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];
/// The fake host every probe names, so a same-origin request passes the cross-site refusal.
const HOST: &str = "laftly.example";

/// What a row says about its route.
#[derive(Debug, PartialEq, Eq)]
enum Wired {
    /// `build_router` serves it on `main` today.
    Yes,
    /// Why the route is missing, or the task that will wire it.
    Pending(String),
}

/// One checked row of the table.
#[derive(Debug)]
struct Row {
    line: String,
    method: Method,
    path: String,
    wired: Wired,
}

/// The text of section 13, up to the next `## ` heading or the end of the file.
fn section(doc: &str) -> &str {
    let start = doc
        .find(&format!("\n{SECTION}\n"))
        .expect("docs/architecture.md has section 13, Routes");
    let body = &doc[start + SECTION.len() + 2..];
    body.find("\n## ").map_or(body, |end| &body[..end])
}

/// The task graph, read at run time: `kit/tasks.json` is no Rust path rule's file, so it is not
/// compiled in (D-2271).
fn tasks_json() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../kit/tasks.json");
    std::fs::read_to_string(path).expect("kit/tasks.json is readable")
}

/// Every task ID in `kit/tasks.json`.
fn task_ids(json: &str) -> HashSet<String> {
    let graph: serde_json::Value = serde_json::from_str(json).expect("kit/tasks.json parses");
    graph["tasks"]
        .as_array()
        .expect("kit/tasks.json has a tasks list")
        .iter()
        .filter_map(|task| task["id"].as_str().map(str::to_owned))
        .collect()
}

/// A path the router could hold: a `/`, then segments with no space, no empty segment.
fn path_ok(path: &str) -> bool {
    path == "/"
        || (path.starts_with('/')
            && !path.ends_with('/')
            && path[1..]
                .split('/')
                .all(|seg| !seg.is_empty() && !seg.chars().any(|c| c.is_whitespace() || c == '|')))
}

/// Reject task numbers inside a reason, even ones with too few digits.
fn task_number(word: &str) -> bool {
    word.strip_prefix('T')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// A task ID: `T` and three or more digits.
fn task_shaped(cell: &str) -> bool {
    cell.len() >= 4 && task_number(cell)
}

/// One body line of the table checked against the row rules (the header and separator are
/// checked by `body_lines`).
fn parse_line(line: &str, tasks: &HashSet<String>) -> Result<Row, String> {
    let bad = |why: &str| Err(format!("{why}: {line:?}"));
    let Some(inner) = line
        .trim()
        .strip_prefix('|')
        .and_then(|l| l.strip_suffix('|'))
    else {
        return bad("malformed row (not opened and closed by |)");
    };
    let cells: Vec<&str> = inner.split('|').map(str::trim).collect();
    let [method, path, module, wired] = cells[..] else {
        return bad("malformed row (not 4 cells)");
    };
    let module_ok =
        !module.is_empty() && module.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    let wired = match wired {
        "yes" => Wired::Yes,
        id if task_shaped(id) && tasks.contains(id) => Wired::Pending(id.to_owned()),
        id if task_shaped(id) => {
            return bad(&format!("unknown task id {id} (not in kit/tasks.json)"));
        }
        reason
            if reason.strip_prefix("no: ").is_some_and(|why| {
                why.chars().any(char::is_alphabetic)
                    && !why.split(|c: char| !c.is_alphanumeric()).any(task_number)
            }) =>
        {
            Wired::Pending(reason.to_owned())
        }
        _ => return bad("malformed row (Wired is yes, no: reason or a task id)"),
    };
    if !METHODS.contains(&method) || !path_ok(path) || !module_ok {
        return bad("malformed row (method, path or module)");
    }
    let method = Method::from_bytes(method.as_bytes()).expect("a listed method");
    Ok(Row {
        line: line.to_owned(),
        method,
        path: path.to_owned(),
        wired,
    })
}

/// Whether `line` is the table's separator: `|`-bounded cells, each non-empty `-` and `:` only.
fn separator(line: &str) -> bool {
    let inner = line
        .trim()
        .strip_prefix('|')
        .and_then(|l| l.strip_suffix('|'));
    inner.is_some_and(|inner| {
        inner
            .split('|')
            .map(str::trim)
            .all(|c| !c.is_empty() && c.chars().all(|ch| "-:".contains(ch)))
    })
}

/// The table's header line, exactly.
const HEADER: &str = "| Method | Path | Module | Wired |";

/// The table's lines after its header and separator, or the problem with the line quoted: the
/// table opens at the first line opening with `|`, which must be `HEADER`, then a separator.
fn body_lines(table: &str) -> Result<std::str::Lines<'_>, String> {
    let start = match table.find("\n|") {
        _ if table.starts_with('|') => 0,
        found => found.map_or(table.len(), |at| at + 1),
    };
    let mut lines = table[start..].trim_end().lines();
    let header = lines.next().unwrap_or_default();
    if header.trim() != HEADER {
        return Err(format!("table header is not {HEADER:?}: {header:?}"));
    }
    let sep = lines.next().unwrap_or_default();
    if !separator(sep) {
        return Err(format!("table separator missing after the header: {sep:?}"));
    }
    Ok(lines)
}

/// Every row of the table, or every problem with the row quoted (a duplicate method and path too).
/// The table runs from the first line opening with `|` to the end of the section: its first line
/// is `HEADER`, then one separator (each checked, quoted when wrong); every later line, blank or
/// not, is a row.
fn parse_table(table: &str, tasks: &HashSet<String>) -> Result<Vec<Row>, Vec<String>> {
    let (mut rows, mut problems) = (Vec::new(), Vec::new());
    let mut seen = HashSet::new();
    for line in body_lines(table).map_err(|problem| vec![problem])? {
        match parse_line(line, tasks) {
            Err(problem) => problems.push(problem),
            Ok(row) if !seen.insert((row.method.clone(), row.path.clone())) => {
                problems.push(format!("duplicate row: {:?}", row.line));
            }
            Ok(row) => rows.push(row),
        }
    }
    if problems.is_empty() {
        Ok(rows)
    } else {
        Err(problems)
    }
}

/// A fake vault key pair value (`<version>:<base64 of 32 bytes>`).
fn vault_key(byte: u8) -> String {
    format!("1:{}", STANDARD.encode([byte; 32]))
}

/// Dev settings with every optional part configured: Twilio (text, voice, Verify, the masked
/// pool), the public base URL, the vault keys, `ID_SECRET` and the Stripe webhook. Fake values.
fn pairs() -> Vec<(String, String)> {
    let fixed = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        ("LAFTLY_PUBLIC_BASE_URL", "https://laftly.example"),
        (
            "LAFTLY_ID_SECRET",
            "test-only-id-secret-not-a-real-key-0001",
        ),
        (
            "LAFTLY_TWILIO_ACCOUNT_SID",
            "AC00000000000000000000000000000000",
        ),
        ("LAFTLY_TWILIO_AUTH_TOKEN", "fake_twilio_auth_token"),
        (
            "LAFTLY_TWILIO_VERIFY_SERVICE_SID",
            "VA00000000000000000000000000000001",
        ),
        ("LAFTLY_MASKED_POOL_SIZE", "1"),
        ("LAFTLY_MASKED_NUMBERS", "+15005550100"),
        ("LAFTLY_STRIPE_WEBHOOK_SECRET", "whsec_fake_value_0001"),
        ("LAFTLY_STRIPE_SECRET_KEY", "sk_test_fake_value_0001"),
        ("LAFTLY_STRIPE_ACCOUNT_ID", "acct_testfake"),
    ];
    let keys = [
        ("VAULT_KEY", vault_key(0x41)),
        ("VAULT_INDEX_KEY", vault_key(0x42)),
    ];
    fixed
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .chain(keys.into_iter().map(|(k, v)| (k.to_owned(), v)))
        .collect()
}

/// [`router_over`] a lazy pool.
fn router() -> Router {
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://fake@127.0.0.1:1/none")
        .expect("a lazy pool");
    router_over(pool)
}

/// The app's router as `main` builds it, every optional part `Some` (asserted), over `pool`.
fn router_over(pool: PgPool) -> Router {
    let pairs = pairs();
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let control = TestControl::from_settings(&settings, pairs.clone()).expect("test control");
    let webhooks = laftly_server::webhooks(&settings, pool.clone(), pairs.clone()).expect("hooks");
    let voice = laftly_server::voice_hooks(&settings, webhooks.as_ref(), pairs.clone())
        .expect("voice hooks");
    let pick_keys = laftly_server::pick_code_keys(&settings, pairs.clone()).expect("pick keys");
    let stripe =
        laftly_server::release_sink::stripe_webhook(&settings, pool.clone(), pairs.clone())
            .expect("stripe hooks");
    let all = webhooks.is_some() && voice.is_some() && pick_keys.is_some() && stripe.is_some();
    assert!(all, "every optional part of build_router is configured");
    let signin = laftly_server::business_signin::ServedSignIn::from_settings(
        &settings,
        pool.clone(),
        pairs.clone(),
    )
    .expect("sign-in part");
    let signup = laftly_server::business_signup::ServedSignUp::from_settings(pool.clone(), pairs)
        .expect("sign-up part");
    let parts = laftly_server::RouterParts::from((webhooks, voice, pick_keys, stripe))
        .with_sign_in(signin)
        .with_sign_up(signup);
    laftly_server::build_router(pool, control.router(), parts)
}

/// `path` with each `{name}` segment filled with a fake value.
fn concrete(path: &str) -> String {
    path.split('/')
        .map(|seg| {
            if seg.starts_with('{') {
                "probe-0001"
            } else {
                seg
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// What a same-origin `PROBE` request on `path` says about `method` there.
#[derive(Debug, PartialEq, Eq)]
enum Probe {
    /// 405 with `Allow` naming `method`: the route is served.
    Served,
    /// The fallback 404, or a 405 whose `Allow` lacks `method`: not served for `method`.
    Absent,
    /// Any other answer, such as a route layer's 4xx: the path is matched, the method unproven.
    Other,
}

/// Probes `method` on `path` with a same-origin `PROBE` request. Route layers run before the 405,
/// so a layer that answers first shows as `Other`; the fallback answers 404.
async fn probe(app: &Router, method: &Method, path: &str) -> Probe {
    let request = Request::builder()
        .method(Method::from_bytes(b"PROBE").expect("an extension method"))
        .uri(concrete(path))
        .header(header::HOST, HOST)
        .header(header::ORIGIN, format!("https://{HOST}"))
        .header("sec-fetch-site", "same-origin")
        .body(Body::empty())
        .expect("a probe request");
    let response = app.clone().oneshot(request).await.expect("an answer");
    let allow = response
        .headers()
        .get(header::ALLOW)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let named = allow.split(',').any(|m| m.trim() == method.as_str());
    match response.status() {
        StatusCode::METHOD_NOT_ALLOWED if named => Probe::Served,
        StatusCode::METHOD_NOT_ALLOWED | StatusCode::NOT_FOUND => Probe::Absent,
        _ => Probe::Other,
    }
}

/// TD-SEC-41: section 13 parses (no malformed or duplicate row, no unknown task ID), every `yes`
/// row reaches a route of the assembled router and every pending route must be absent.
/// Each failure names its row.
#[tokio::test]
async fn td_sec_41_yes_rows_are_served_and_task_rows_are_not() {
    let rows = parse_table(section(ARCHITECTURE), &task_ids(&tasks_json()))
        .unwrap_or_else(|problems| panic!("section 13 rows:\n{}", problems.join("\n")));
    assert!(
        rows.iter().any(|r| r.wired == Wired::Yes),
        "no row is marked yes"
    );
    let app = router();
    let mut problems = Vec::new();
    for row in &rows {
        let found = probe(&app, &row.method, &row.path).await;
        match (&row.wired, found) {
            (Wired::Yes, Probe::Absent | Probe::Other) => {
                problems.push(format!("marked yes, not served: {:?}", row.line));
            }
            (Wired::Pending(reason), Probe::Served | Probe::Other) => problems.push(format!(
                "served, still marked {reason} (mark it yes): {:?}",
                row.line
            )),
            _ => {}
        }
    }
    assert!(
        problems.is_empty(),
        "route wiring:\n{}",
        problems.join("\n")
    );
}

/// TD-SEC-41: the probe tells a matched route from the fallback: an unknown path, and a known
/// path under a method it does not take, are not reached.
#[tokio::test]
async fn td_sec_41_the_probe_tells_a_route_from_the_fallback() {
    let app = router();
    assert_eq!(probe(&app, &Method::GET, "/q/{token}").await, Probe::Served);
    assert_eq!(
        probe(&app, &Method::GET, "/no-such-route").await,
        Probe::Absent
    );
    assert_eq!(
        probe(&app, &Method::GET, "/webhooks/stripe").await,
        Probe::Absent
    );
}

/// The header and separator a test table opens with.
const HEAD: &str = "| Method | Path | Module | Wired |\n|---|---|---|---|\n";

/// TD-SEC-41: a table whose header is not `| Method | Path | Module | Wired |`, or whose header is
/// not followed by a separator, fails quoting the line, and its first row is not skipped as a header.
#[test]
fn td_sec_41_a_bad_header_or_separator_fails_with_the_line_quoted() {
    let tasks = HashSet::new();
    let row = "| GET | /f/{token} | portals | yes |";
    let cases = [
        (
            "| Method | Path | Wired | Module |\n|---|---|---|---|\n",
            "| Method | Path | Wired | Module |",
        ),
        (
            "| Method | Path | Module |\n|---|---|---|\n",
            "| Method | Path | Module |",
        ),
        ("", row),
        ("| Method | Path | Module | Wired |\n", row),
    ];
    for (head, quoted) in cases {
        let problems = parse_table(&format!("Text.\n\n{head}{row}\n"), &tasks).expect_err(head);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].contains(&format!("{quoted:?}")), "{problems:?}");
    }
    let rows = parse_table(&format!("Text.\n\n{HEAD}{row}\n"), &tasks).expect("a good table");
    assert_eq!(rows.len(), 1);
}

/// TD-SEC-41: a malformed row (an empty-cell row, a second header, a line not opened by `|`, a
/// blank line inside the table), a duplicate row and an unknown task ID fail with the row quoted.
#[test]
fn td_sec_41_a_bad_row_fails_with_the_row_quoted() {
    let tasks: HashSet<String> = ["T261".to_owned()].into_iter().collect();
    let direct = "| GET | /b | portals | no: waiting for translations |";
    assert_eq!(
        parse_table(&format!("{HEAD}{direct}"), &HashSet::new()).expect("a reason")[0].wired,
        Wired::Pending("no: waiting for translations".to_owned())
    );
    let cases = [
        "| GET | /b | portals | no: T9999 |",
        "| GET | /b | portals | no: see (T9999). |",
        "| GET | /b | portals | no: T12 |",
        "| GET | /b | portals | no: 123 |",
        "| GET | /b | portals | no:  |",
        "| GET | /q/{token} | portals |",
        "| FETCH | /q/{token} | portals | yes |",
        "| GET | q/{token} | portals | yes |",
        "| GET | /q/{token} | Portals | yes |",
        "| GET | /q/{token} | portals | maybe |",
        "| GET | /b/picks/{pick}/confirm | portals | T9999 |",
        "| GET | /q/{token} | portals | yes",
        "| | | | |",
        "| Method | Path | Module | Wired |",
        "GET /q/{token} portals yes",
        "",
    ];
    for case in cases {
        let row = "| GET | /f/{token} | portals | yes |";
        let table = format!("Text.\n\n{HEAD}{case}\n{row}\n");
        let problems = parse_table(&table, &tasks).expect_err(case);
        assert!(
            problems.iter().any(|p| p.contains(&format!("{case:?}"))),
            "{problems:?}"
        );
    }
    let unknown = format!("{HEAD}| GET | /b | portals | T9999 |");
    let unknown = parse_table(&unknown, &tasks).expect_err("unknown");
    assert!(unknown[0].contains("unknown task id T9999"), "{unknown:?}");
    let row = "| GET | /b/picks/{pick}/confirm | portals | T261 |";
    let problems = parse_table(&format!("{HEAD}{row}\n{row}\n"), &tasks).expect_err("duplicate");
    assert_eq!(problems, vec![format!("duplicate row: {row:?}")]);
}

/// Every served `POST` row a browser form reaches: all but the vendors' webhooks.
fn form_posts() -> Vec<String> {
    let rows = parse_table(section(ARCHITECTURE), &task_ids(&tasks_json())).expect("section 13");
    let posts: Vec<String> = rows
        .into_iter()
        .filter(|r| r.method == Method::POST && r.wired == Wired::Yes)
        .map(|r| r.path)
        .filter(|path| !path.starts_with("/webhooks/"))
        .collect();
    assert!(posts.len() > 60, "the form routes were found: {posts:?}");
    posts
}

/// `path` with each segment filled by a value its handler can read, so the form is reached.
fn filled(path: &str) -> String {
    let segment = |seg| match seg {
        "{token}" => "A".repeat(43),
        "{kind}" => "quote".to_owned(),
        "{answer}" => "yes".to_owned(),
        "{j}" => "1".to_owned(),
        seg if seg.starts_with('{') => "00000000-0000-4000-8000-000000000001".to_owned(),
        seg => seg.to_owned(),
    };
    path.split('/').map(segment).collect::<Vec<_>>().join("/")
}

/// A form `POST` of `body` to `path` with `jar`'s cookies, marked by the browser as from `site`.
async fn form_post(
    app: &Router,
    (path, site): (&str, &str),
    jar: &CookieJar,
    body: String,
) -> (StatusCode, bool, String) {
    let cookies: Vec<String> = jar
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect();
    let request = Request::post(filled(path))
        .header(header::HOST, HOST)
        .header("sec-fetch-site", site)
        .header(header::COOKIE, cookies.join("; "))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .expect("a form post");
    let response = app.clone().oneshot(request).await.expect("an answer");
    let status = response.status();
    let kept = response.headers().get(header::CACHE_CONTROL);
    let no_store = kept.is_some_and(|v| v == "no-store");
    let text = to_bytes(response.into_body(), 1 << 22).await.expect("body");
    (
        status,
        no_store,
        String::from_utf8_lossy(&text).into_owned(),
    )
}

/// SEC-034, SEC-042 (L-0158, L-3328): every form route's 403 for a cross-site post is `no-store`.
#[sqlx::test(migrator = "MIGRATOR")]
async fn sec_034_every_cross_site_refusal_is_no_store(pool: PgPool) {
    let app = router_over(pool);
    let mut problems = Vec::new();
    for path in form_posts() {
        let jar = CookieJar::new();
        let (status, no_store, _) =
            form_post(&app, (&path, "cross-site"), &jar, String::new()).await;
        if (status, no_store) != (StatusCode::FORBIDDEN, true) {
            problems.push(format!("{path}: {status}, no-store {no_store}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// SEC-010 (L-0015, L-0028, L-0029, L-0040): every form route refuses a post with two `csrf`
/// fields as it refuses any repeated field, both of them right; the same post with one, as a page
/// opened before a deploy sends it, is not refused for its token or that field. The photo post
/// takes multipart, so `web_chat_route.rs` has its case.
#[sqlx::test(migrator = "MIGRATOR")]
async fn sec_010_every_form_refuses_a_second_csrf_field(pool: PgPool) {
    let app = router_over(pool);
    let jar = ensure_pre_session(CookieJar::new()).expect("pre-session");
    let once = format!("csrf={}", csrf_token(&jar).expect("token"));
    let mut problems = Vec::new();
    // Behind the token check a sign-up step answers a browser with no sign-up its own bare 403.
    let own_403 = |path: &str| path.starts_with("/b/signup/");
    for path in form_posts().iter().filter(|p| *p != "/request/photos") {
        let to = (path.as_str(), "same-origin");
        let (one, _, _) = form_post(&app, to, &jar, once.clone()).await;
        let (two, _, twice) = form_post(&app, to, &jar, format!("{once}&{once}")).await;
        let refused = [StatusCode::BAD_REQUEST, StatusCode::UNPROCESSABLE_ENTITY].contains(&two);
        let for_it = one != two || twice.contains("field `csrf`");
        if !refused || !for_it || one == StatusCode::FORBIDDEN && !own_403(path) {
            problems.push(format!("{path}: once {one}, twice {two} {twice:.80}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
