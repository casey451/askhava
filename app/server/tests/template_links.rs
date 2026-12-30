//! Every link a page template holds leads somewhere (BIZ-038, WEB-014).
//!
//! The templates of `portals` and `site` are read as written. A fixed address (`/terms#x`) must
//! match a `GET` row marked `yes` in `docs/architecture.md` section 13, whose rows
//! `route_wiring.rs` proves are served; a form's or button's address the same for its method. An
//! address with a template value (`/q/{{ token }}`) matches where that value fills one whole
//! segment. A fixed `#anchor` must be an `id` on the page it names: the template and those it
//! extends or includes, or the page the assembled router answers with. A `/static/` address must
//! be answered; a `.js` one, which `npm run build` makes, must have its `.ts` source. An address
//! that is one template value (`{{ route }}`) is not checked here: the tests of its own page
//! follow it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use laftly_core::api::{MIGRATOR, Settings, TestControl};
use laftly_server::{RouterParts, build_router};
use sqlx::PgPool;
use tower::ServiceExt;

/// The architecture file, whose section 13 is the route table.
const ARCHITECTURE: &str = include_str!("../../../docs/architecture.md");
/// What a template value becomes, so a path holding one can be compared with a route.
const VALUE: &str = "{}";

/// Every page template by the relative name used in includes.
fn templates() -> BTreeMap<String, String> {
    let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut all = BTreeMap::new();
    for folder in ["portals/templates", "site/templates"] {
        collect_templates(&app.join(folder), "", &mut all);
    }
    all
}

/// Keep nested paths distinct and fail if one template would hide another.
fn collect_templates(folder: &Path, prefix: &str, all: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(folder).expect("a template folder") {
        let entry = entry.expect("an entry");
        let kind = entry.file_type().expect("a template entry type");
        let file = entry
            .file_name()
            .into_string()
            .expect("a UTF-8 template name");
        let name = format!("{prefix}{file}");
        if kind.is_dir() {
            collect_templates(&entry.path(), &format!("{name}/"), all);
        } else {
            assert!(kind.is_file(), "unexpected template entry {name}");
            let text = std::fs::read_to_string(entry.path()).expect("a template");
            let previous = all.insert(name.clone(), without_comments(&text));
            assert!(previous.is_none(), "duplicate template {name}");
        }
    }
}

/// `text` without its `{# ... #}` comments.
fn without_comments(text: &str) -> String {
    let mut parts = text.split("{#");
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |kept, part| {
        kept + part.split_once("#}").map_or("", |(_, after)| after)
    })
}

/// `raw` with each `{{ ... }}` as [`VALUE`].
fn with_values(raw: &str) -> String {
    let mut parts = raw.split("{{");
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |kept, part| {
        let after = part.split_once("}}").map_or("", |(_, after)| after);
        kept + VALUE + after
    })
}

/// The value of attribute `name` in the tag `tag`, template values as [`VALUE`].
fn attribute(tag: &str, name: &str) -> Option<String> {
    let (_, rest) = tag.split_once(&format!(" {name}=\""))?;
    rest.split_once('"').map(|(value, _)| value.to_owned())
}

/// Every address in `text` as (method, address), and every `id` it gives.
fn read(text: &str) -> (Vec<(&'static str, String)>, BTreeSet<String>) {
    let text = with_values(text);
    let (mut links, mut ids) = (Vec::new(), BTreeSet::new());
    for tag in text.split('<').skip(1).filter_map(|t| t.split('>').next()) {
        ids.extend(attribute(tag, "id"));
        let posts = attribute(tag, "method").is_some_and(|m| m.eq_ignore_ascii_case("post"));
        links.extend(attribute(tag, "href").map(|to| ("GET", to)));
        links.extend(attribute(tag, "src").map(|to| ("GET", to)));
        let method = if posts { "POST" } else { "GET" };
        links.extend(attribute(tag, "action").map(|to| (method, to)));
        links.extend(attribute(tag, "formaction").map(|to| ("POST", to)));
    }
    (links, ids)
}

/// The served routes of section 13 as (method, path).
fn routes() -> Vec<(&'static str, &'static str)> {
    let (_, section) = ARCHITECTURE
        .split_once("\n## 13. Routes\n")
        .expect("section 13");
    let rows = section.lines().take_while(|l| !l.starts_with("## "));
    rows.filter_map(|line| {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        match cells[..] {
            ["", method, path, _, "yes", ""] => Some((method, path)),
            _ => None,
        }
    })
    .collect()
}

/// Whether `path` is an address of `route`: equal but for the route's own `{...}` segments.
fn matches(route: &str, path: &str) -> bool {
    let (route, path): (Vec<_>, Vec<_>) = (route.split('/').collect(), path.split('/').collect());
    let same = |(r, p): (&&str, &&str)| r == p || (r.starts_with('{') && !p.is_empty());
    route.len() == path.len() && route.iter().zip(&path).all(same)
}

/// Whether an `id` as a template writes it gives `anchor`: the same, or the same around its one
/// template value (`time-{{ code }}` gives `time-8am`).
fn gives(id: &str, anchor: &str) -> bool {
    id.split_once(VALUE).map_or(id == anchor, |(start, end)| {
        !start.is_empty() && anchor.starts_with(start) && anchor.ends_with(end)
    })
}

/// Whether the script `/static/<crate>/<name>.js` has its source, `app/<crate>/static/<name>.ts`.
fn has_source(path: &str) -> bool {
    let name = path
        .strip_prefix("/static/")
        .and_then(|rest| rest.strip_suffix(".js"));
    name.and_then(|name| name.split_once('/'))
        .is_some_and(|(krate, name)| {
            let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
            app.join(format!("{krate}/static/{name}.ts")).is_file()
        })
}

/// The names of the templates `text` extends or includes.
fn parents(text: &str) -> impl Iterator<Item = &str> {
    let named = |word: &'static str| {
        let parts = text.split(word).skip(1);
        parts.filter_map(|rest| rest.trim_start().strip_prefix('"')?.split('"').next())
    };
    named("{% extends").chain(named("{% include"))
}

/// The `id`s on `name`'s page: its own and those of every template it extends or includes, and
/// of every template that extends or includes it.
fn page_ids(all: &BTreeMap<String, String>, name: &str) -> BTreeSet<String> {
    let mut seen = BTreeSet::from([name.to_owned()]);
    let mut left = vec![name.to_owned()];
    let mut ids = BTreeSet::new();
    while let Some(next) = left.pop() {
        let text = all.get(&next).map_or("", String::as_str);
        ids.extend(read(text).1);
        let up = parents(text).map(str::to_owned);
        let down = all.iter().filter(|(_, t)| parents(t).any(|p| p == next));
        let down: Vec<String> = down.map(|(other, _)| other.clone()).collect();
        for other in up.chain(down) {
            if seen.insert(other.clone()) {
                left.push(other);
            }
        }
    }
    ids
}

/// The assembled router over `pool`, with no optional part.
fn router(pool: PgPool) -> Router {
    let pairs: Vec<(String, String)> = [
        ("LAFTLY_APP_ENV", "dev"),
        ("LAFTLY_DATABASE_URL", "postgres://fake@127.0.0.1:1/none"),
        ("LAFTLY_PUBLIC_BASE_URL", "https://laftly.example"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let settings = Settings::from_pairs(pairs.clone()).expect("fake settings");
    let control = TestControl::from_settings(&settings, pairs).expect("test control");
    let parts = RouterParts::from((None, None, None, None));
    build_router(pool, control.router(), parts)
}

/// The page at `path`, or `None` when the answer is not a 200.
async fn page(app: &Router, path: &str) -> Option<String> {
    let request = Request::builder()
        .uri(path)
        .header(header::HOST, "laftly.example")
        .body(Body::empty())
        .expect("a request");
    let reply = app.clone().oneshot(request).await.expect("an answer");
    if reply.status() != StatusCode::OK {
        return None;
    }
    let body = to_bytes(reply.into_body(), usize::MAX).await.expect("body");
    Some(String::from_utf8_lossy(&body).into_owned())
}

/// Why the address `to` of `name` leads nowhere, or `None` when it leads somewhere.
async fn dead(
    app: &Router,
    all: &BTreeMap<String, String>,
    name: &str,
    (method, to): &(&'static str, String),
) -> Option<&'static str> {
    let (address, anchor) = to.split_once('#').map_or((&**to, ""), |(a, h)| (a, h));
    let path = address.split('?').next().unwrap_or_default();
    let fixed = !anchor.is_empty() && !anchor.contains(VALUE);
    if to.starts_with('#') {
        let here = page_ids(all, name).iter().any(|id| gives(id, anchor));
        return (fixed && !here).then_some("no such id here");
    }
    if !path.starts_with('/') {
        return None;
    }
    if path.starts_with("/static/") {
        let found = has_source(path) || page(app, path).await.is_some();
        return (!found).then_some("no such file");
    }
    if !routes()
        .iter()
        .any(|(m, route)| m == method && matches(route, path))
    {
        return Some("no such route");
    }
    if !fixed || path.contains(VALUE) {
        return None;
    }
    let shown = page(app, path).await.unwrap_or_default();
    let there = read(&shown).1.contains(anchor);
    (!there).then_some("no such id on that page")
}

/// BIZ-038, WEB-014: no page template holds an address inside the site that leads nowhere.
#[sqlx::test(migrator = "MIGRATOR")]
async fn every_internal_link_in_the_page_templates_leads_somewhere(pool: PgPool) {
    let app = router(pool);
    let all = templates();
    let (mut checked, mut problems) = (0, Vec::new());
    for (name, text) in &all {
        for link in read(text).0 {
            checked += 1;
            if let Some(why) = dead(&app, &all, name, &link).await {
                problems.push(format!("{name}: {} {}: {why}", link.0, link.1));
            }
        }
    }
    assert!(checked > 200, "only {checked} addresses read");
    assert!(problems.is_empty(), "dead links:\n{}", problems.join("\n"));
}

/// The checks tell a good address from a bad one.
#[test]
fn the_link_checks_tell_a_route_from_a_dead_address() {
    assert!(matches("/q/{token}", "/q/{}"));
    assert!(matches("/terms", "/terms"));
    assert!(!matches("/terms", "/terms/business"));
    assert!(!matches("/q/{token}", "/q/"));
    let (links, ids) = read("<p id=\"a\"><a href=\"/q/{{ t }}#b\">x</a>");
    assert_eq!(links, [("GET", "/q/{}#b".to_owned())]);
    assert!(ids.contains("a"));
    assert!(gives("time-{}", "time-8am") && gives("a", "a"));
    assert!(!gives("{}", "a") && !gives("a", "b"));
    assert!(has_source("/static/portals/passkey.js") && !has_source("/static/portals/none.js"));
    assert_eq!(without_comments("a{# <a href=\"/x\"> #}b"), "ab");
}

/// A page can link to an anchor supplied by a nested include.
#[test]
fn nested_templates_keep_their_include_paths() {
    let mut all = templates();
    let name = "partials/es_who_runs.html";
    let partial = all.get_mut(name).expect("the shared Spanish partial");
    partial.push_str(r#"<p id="partial-anchor"></p>"#);
    for page in ["help.html", "es_home.html"] {
        assert!(parents(&all[page]).any(|parent| parent == name));
        assert!(page_ids(&all, page).contains("partial-anchor"));
    }
}
