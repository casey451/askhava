//! Module-boundary architecture test, part 2: migrations and SQL (SEC-029; TD-SEC-10, TD-SEC-35, TD-SEC-36, D-491, D-492).
//!
//! Fails on a migration whose name is not `0NNN_<slug>.sql` or whose number is used twice (numbers
//! rise, gaps allowed); whose first line (second after `-- no-transaction`) does not read
//! `-- <module> (T###)` or `-- <module>: reason` for the schema the file touches (D-492); whose
//! stated task is missing from `kit/tasks.json`; or whose task precedes a lower-numbered file's task
//! (two tasks that may run in either order never fail, D-491). Fails on a `<module>.`, `SCHEMA x` or
//! `search_path` naming another module's schema, with a separate message for `REFERENCES` (`core`
//! may name `public`), in a migration or in a query macro's SQL under `app/`, with one exception
//! (TD-SEC-35, D-1632): a migration headed `core` whose every statement is exactly `ALTER DEFAULT
//! PRIVILEGES IN SCHEMA <schema>[, …] REVOKE <privilege>[, …] ON TABLES FROM laftly_app` (schemas
//! from `kit/layers.json`, table privileges only) may name other modules' schemas, as
//! `migrations/0110_schema_default_privileges.sql` does; any other statement in the file (a GRANT,
//! DDL, data, a `DO` block, `GRANT OPTION FOR`, `FOR ROLE`, another object kind or grantee) voids
//! it, and the file gets every finding it would without it. Fails on SQL outside the
//! query macros in `app/` (the function forms, `AssertSqlSafe`, `QueryBuilder`, `Executor`,
//! `query_unchecked!`, `copy_in_raw`/`copy_out_raw`, a glob or alias of `sqlx`, `self as`
//! included), found by a lexer scan; and on `migrate!` in `app/` with no root `migrations/` (D-600).
//! Fails on dynamic SQL, which builds a schema name at run time where no rule can see it
//! (TD-SEC-36, D-1677): a migration holding a `DO` statement (`do` first in a statement, so `ON
//! CONFLICT DO NOTHING` never counts), an `EXECUTE` not followed by `FUNCTION`, `PROCEDURE`, `ON`
//! or `,` (a trigger and the EXECUTE privilege are static), or a `format`/`quote_ident`/
//! `quote_literal`/`quote_nullable` call; or a query macro's SQL under `app/` holding `DO` or
//! `EXECUTE`. One finding per file, unless its path is in [`DYNAMIC_SQL_ALLOWED`] with a reason;
//! an entry whose file is gone or holds no dynamic SQL is itself a finding.
//! One logged exception to the schema rule (CON-022, D-3753, D-4418): a migration listed in
//! [`CROSS_SCHEMA_CALLS`] may call exactly its listed function of another module's schema
//! (`<schema>.<function>(`); any other name of that schema in the file, the same call in any other
//! file, and an entry whose file is gone or never makes the call are each still a finding.
//!
//! SQL is lexed with comments and `'…'` strings removed; unquoted names fold to lower case, quoted
//! names keep their case, and dollar-quoted bodies are scanned as SQL so a function body cannot hide
//! a reference. Each rule is proved by a planted violation under `CARGO_TARGET_TMPDIR` that gives
//! exactly one finding. The manifest checks are `architecture.rs` (T175).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The `sqlx` function forms that take SQL as a runtime value; as macros (`name!`) they are allowed.
#[rustfmt::skip]
const FN_FORMS: [&str; 6] = ["query", "query_as", "query_scalar", "query_with", "query_as_with", "query_scalar_with"];

/// Names that build or pass SQL outside the literal macros wherever they appear (SEC-029, D-491).
#[rustfmt::skip]
const ALWAYS_FORBIDDEN: [&str; 5] = ["AssertSqlSafe", "QueryBuilder", "raw_sql", "copy_in_raw", "copy_out_raw"];

/// The query macros whose SQL is scanned for other modules' schemas; `query_file*` read the file.
#[rustfmt::skip]
const QUERY_MACROS: [&str; 6] = ["query", "query_as", "query_scalar", "query_file", "query_file_as", "query_file_scalar"];

/// The table privileges a `core` default-privilege REVOKE may name (PostgreSQL `GRANT`; TD-SEC-35).
#[rustfmt::skip]
const TABLE_PRIVILEGES: [&str; 8] = ["select", "insert", "update", "delete", "truncate", "references", "trigger", "maintain"];

/// Functions whose call builds SQL text while a migration runs (TD-SEC-36, D-1677).
#[rustfmt::skip]
const SQL_BUILDERS: [&str; 4] = ["format", "quote_ident", "quote_literal", "quote_nullable"];

/// Tokens after `execute` that make it static: a trigger's `EXECUTE FUNCTION`/`PROCEDURE` and the
/// EXECUTE privilege in `GRANT`/`REVOKE` (TD-SEC-36, D-1677).
const STATIC_EXECUTE: [&str; 4] = ["function", "procedure", "on", ","];

/// The only files that may hold dynamic SQL, each with a one-line reason; an entry whose file is
/// gone or holds no dynamic SQL is itself a finding (TD-SEC-36, SEC-029, D-1677).
#[rustfmt::skip]
const DYNAMIC_SQL_ALLOWED: [(&str, &str); 1] = [
    ("migrations/0019_core_db_migrations.sql", "its `DO $guard$` block only raises an error when role laftly_app is missing and builds no SQL (T012)"),
];

/// The only cross-schema calls a migration may make: (file, call, reason). Each exempts that one
/// call in that one file and nothing else; an entry whose file is gone or never makes the call is
/// itself a finding (CON-022, D-3753, D-4418). A Rust call through another crate's `api` is no
/// cross-schema call and never needs an entry.
#[rustfmt::skip]
const CROSS_SCHEMA_CALLS: [(&str, &str, &str); 3] = [
    ("migrations/0196_intake_consent_purge.sql", "messaging.last_message_at(", "CON-022's five-year guard on consent records reads the number's last message, which only `messaging` holds; `intake` may call `messaging` (kit/layers.json; D-3753, T563)"),
    ("migrations/0270_intake_consent_event_clock.sql", "messaging.last_message_at(", "the same guard, in the function that replaces it and in the sweep's one decision (CON-022, D-7672)"),
    ("migrations/0270_intake_consent_event_clock.sql", "messaging.last_optout_event_at(", "the newest opt-out event is one of the dates the 5 years count from, and only `messaging` holds the opt-out events (CON-022, D-7672)"),
];

/// A cross-schema call list: (file, call, reason) triples (CON-022, D-3753).
type Calls<'a> = &'a [(&'a str, &'a str, &'a str)];

/// The module schemas (`kit/layers.json`) and the task graph (`kit/tasks.json`).
struct Plan {
    schemas: BTreeSet<String>,
    deps: BTreeMap<String, Vec<String>>,
}

/// One migration file: name, number, header (schema, task) and SQL tokens.
struct Migration {
    name: String,
    number: Option<u32>,
    header: Option<(String, Option<String>)>,
    tokens: Vec<String>,
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&read(path)).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn strs(v: &serde_json::Value) -> Vec<String> {
    let list = v.as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter()
        .filter_map(|s| s.as_str().map(String::from))
        .collect()
}

fn load_plan(root: &Path) -> Plan {
    let layers = json(&root.join("kit/layers.json"));
    let tasks = json(&root.join("kit/tasks.json"));
    let layer_list = layers["layers"].as_array().expect("layers is a list");
    let task_list = tasks["tasks"].as_array().expect("tasks is a list");
    Plan {
        schemas: layer_list.iter().flat_map(strs).collect(),
        deps: task_list
            .iter()
            .filter_map(|t| Some((t["id"].as_str()?.to_string(), strs(&t["deps"]))))
            .collect(),
    }
}

/// Every task `id` depends on, directly or through others.
fn ancestors(plan: &Plan, id: &str) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut todo = vec![id.to_string()];
    while let Some(next) = todo.pop() {
        for dep in plan.deps.get(&next).into_iter().flatten() {
            if seen.insert(dep.clone()) {
                todo.push(dep.clone());
            }
        }
    }
    seen
}

fn skip_line(c: &[char], i: usize) -> usize {
    c[i..]
        .iter()
        .position(|&ch| ch == '\n')
        .map_or(c.len(), |p| i + p)
}

/// Skips a nested `/* … */` comment starting at `i` (Rust and PostgreSQL both nest them).
fn skip_block(c: &[char], mut i: usize) -> usize {
    let mut depth = 0;
    while i < c.len() {
        let pair = (c[i], c.get(i + 1).copied().unwrap_or(' '));
        depth += i32::from(pair == ('/', '*')) - i32::from(pair == ('*', '/'));
        i += if matches!(pair, ('/', '*') | ('*', '/')) {
            2
        } else {
            1
        };
        if depth == 0 {
            return i;
        }
    }
    i
}

/// Reads a body after its opening `close` char; `\` escapes when `backslash`, a doubled `close`
/// stands for itself. Returns the body and the index after the closing char.
fn delimited(c: &[char], mut i: usize, close: char, backslash: bool) -> (String, usize) {
    let mut body = String::new();
    while i < c.len() {
        if backslash && c[i] == '\\' {
            body.extend(c.get(i + 1));
            i += 2;
        } else if c[i] == close && c.get(i + 1) == Some(&close) && !backslash {
            body.push(close);
            i += 2;
        } else if c[i] == close {
            return (body, i + 1);
        } else {
            body.push(c[i]);
            i += 1;
        }
    }
    (body, i)
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn word_end(c: &[char], i: usize) -> usize {
    c[i..]
        .iter()
        .position(|&ch| !(is_word(ch) || ch == '$'))
        .map_or(c.len(), |p| i + p)
}

/// A `$tag$` dollar-quote delimiter at `i`: its length, so the body after it is lexed as SQL.
fn dollar_tag(c: &[char], i: usize) -> Option<usize> {
    let rest = &c[i + 1..];
    let end = rest.iter().position(|&ch| !is_word(ch))?;
    let starts_ok = rest.first().is_none_or(|ch| !ch.is_ascii_digit());
    (rest[end] == '$' && starts_ok).then_some(end + 2)
}

/// Lexes the body after the `$tag$` at `i` on its own up to the matching close, so an odd
/// apostrophe inside cannot swallow the SQL after it; returns the index after the close (D-600).
fn dollar_body(c: &[char], i: usize, len: usize, out: &mut Vec<String>) -> usize {
    let tag = &c[i..i + len];
    let start = i + len;
    let close = (start..c.len()).find(|&k| c[k..].starts_with(tag));
    let body: String = c[start..close.unwrap_or(c.len())].iter().collect();
    out.extend(sql_tokens(&body));
    close.map_or(c.len(), |k| k + len)
}

fn sql_step(c: &[char], i: usize, out: &mut Vec<String>) -> usize {
    let next = c.get(i + 1).copied().unwrap_or(' ');
    match (c[i], next) {
        ('-', '-') => skip_line(c, i),
        ('/', '*') => skip_block(c, i),
        ('\'', _) => {
            let (body, end) = delimited(c, i + 1, '\'', false);
            out.push(format!("'{body}"));
            end
        }
        ('"', _) => {
            let (body, end) = delimited(c, i + 1, '"', false);
            out.push(body);
            end
        }
        ('$', _) => dollar_tag(c, i).map_or(i + 1, |len| dollar_body(c, i, len, out)),
        ('e' | 'E', '\'') => {
            let (body, end) = delimited(c, i + 2, '\'', true);
            out.push(format!("'{body}"));
            end
        }
        (ch, _) if is_word(ch) => {
            let end = word_end(c, i);
            out.push(c[i..end].iter().collect::<String>().to_lowercase());
            end
        }
        (ch, _) => {
            if !ch.is_whitespace() {
                out.push(ch.to_string());
            }
            i + 1
        }
    }
}

/// SQL as tokens: comments gone, unquoted names lower-cased, quoted names as written, string
/// literals kept as one token starting with `'` so no rule reads their words (D-600).
fn sql_tokens(sql: &str) -> Vec<String> {
    let c: Vec<char> = sql.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        i = sql_step(&c, i, &mut out);
    }
    out
}

/// A schema `own` may not name: another module's, or `public` unless `own` is `core`.
fn foreign(plan: &Plan, own: &str, name: &str) -> bool {
    let schema = plan.schemas.contains(name) || name == "public";
    schema && name != own && !(own == "core" && name == "public")
}

/// The names listed after `SCHEMA` or `search_path` (a quoted value split on commas).
fn listed_after(t: &[String], mut k: usize) -> Vec<String> {
    let skip = ["if", "not", "exists", "to", "="];
    while t.get(k).is_some_and(|s| skip.contains(&s.as_str())) {
        k += 1;
    }
    let mut out = Vec::new();
    while let Some(name) = t.get(k) {
        let names = name.strip_prefix('\'').unwrap_or(name).split(',');
        out.extend(names.map(|n| n.trim().to_string()));
        if t.get(k + 1).map(String::as_str) != Some(",") {
            break;
        }
        k += 2;
    }
    out
}

/// Every reference in `t` to another module's schema (Arch 4 rule 3, SEC-029, D-491).
fn schema_refs(plan: &Plan, own: &str, at: &str, t: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for (k, s) in t.iter().enumerate() {
        let dotted = t.get(k + 1).is_some_and(|n| n == ".") && foreign(plan, own, s);
        if dotted && k > 0 && t[k - 1] == "references" {
            out.push(format!("{at}: cross-schema foreign key `REFERENCES {s}.`"));
        } else if dotted {
            out.push(format!("{at}: `{s}.` names another module's schema"));
        }
        let listed = if s == "schema" || s == "search_path" {
            listed_after(t, k + 1)
        } else {
            Vec::new()
        };
        for name in listed.iter().filter(|n| foreign(plan, own, n)) {
            out.push(format!("{at}: `{s} {name}` names another module's schema"));
        }
    }
    out
}

/// `0NNN_<slug>.sql`: four digits, then a lower-case slug.
fn number(name: &str) -> Option<u32> {
    let (digits, slug) = name.strip_suffix(".sql")?.split_once('_')?;
    let slug_ok = !slug.is_empty()
        && slug
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_');
    let digits_ok = digits.len() == 4 && digits.chars().all(|ch| ch.is_ascii_digit());
    (slug_ok && digits_ok).then(|| digits.parse().ok())?
}

/// A schema with a task or a plain reason on line 1, or line 2 after `-- no-transaction` (D-491, D-492).
fn header(plan: &Plan, text: &str) -> Option<(String, Option<String>)> {
    let mut lines = text.lines();
    let mut line = lines.next()?;
    if line.trim_end() == "-- no-transaction" {
        line = lines.next()?;
    }
    let body = line.strip_prefix("-- ")?;
    if let Some((module, reason)) = body.split_once(": ")
        && plan.schemas.contains(module)
        && reason.chars().any(char::is_alphabetic)
        && !reason.split(|c: char| !c.is_alphanumeric()).any(|word| {
            word.strip_prefix('T')
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
    {
        return Some((module.to_owned(), None));
    }
    let (module, rest) = body.split_once(" (")?;
    let width = if rest.get(5..6) == Some(")") { 5 } else { 4 };
    let task = rest.get(..width)?;
    let task_ok = task.starts_with('T') && task[1..].chars().all(|ch| ch.is_ascii_digit());
    let closed = rest[width..].starts_with(')');
    (task_ok && closed && plan.schemas.contains(module))
        .then(|| (module.to_string(), Some(task.to_string())))
}

fn load_migrations(root: &Path, plan: &Plan) -> Vec<Migration> {
    let Ok(entries) = fs::read_dir(root.join("migrations")) else {
        return Vec::new();
    };
    let mut found: Vec<Migration> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().is_file())
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let text = read(&e.path());
            Migration {
                number: number(&name),
                header: header(plan, &text),
                tokens: sql_tokens(&text),
                name,
            }
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// Names, numbers, headers and owners of every migration (SEC-029, D-491).
fn check_files(plan: &Plan, files: &[Migration], out: &mut Vec<String>) {
    let mut used: BTreeMap<u32, usize> = BTreeMap::new();
    for m in files {
        let at = format!("migrations/{}", m.name);
        match m.number {
            Some(n) => *used.entry(n).or_default() += 1,
            None => out.push(format!("{at}: not named 0NNN_<slug>.sql")),
        }
        match &m.header {
            None => out.push(format!(
                "{at}: first line (second after `-- no-transaction`) must read `-- <module> (T###)` or `-- <module>: reason` naming a schema in kit/layers.json"
            )),
            Some((_, Some(task))) if !plan.deps.contains_key(task) => {
                out.push(format!("{at}: owner `{task}` is not in kit/tasks.json"));
            }
            Some(_) => {}
        }
    }
    for (n, count) in used.into_iter().filter(|&(_, count)| count > 1) {
        out.push(format!(
            "migrations: number {n:04} is used by {count} files"
        ));
    }
}

/// A higher number never belongs to an ancestor of a lower-numbered file's task, since a fresh
/// database runs files in number order (D-491); tasks that may run in either order never fail.
fn check_order(plan: &Plan, files: &[Migration], out: &mut Vec<String>) {
    let mut owned: Vec<(u32, &str, &str)> = files
        .iter()
        .filter_map(|m| Some((m.number?, m.header.as_ref()?.1.as_deref()?, m.name.as_str())))
        .filter(|(_, task, _)| plan.deps.contains_key(*task))
        .collect();
    owned.sort_unstable();
    for (i, (low, low_task, low_name)) in owned.iter().enumerate() {
        let before = ancestors(plan, low_task);
        for (high, high_task, high_name) in &owned[i + 1..] {
            if high > low && before.contains(*high_task) {
                out.push(format!(
                    "migrations/{high_name}: {high_task} is an ancestor of {low_task} but its number is higher than migrations/{low_name}"
                ));
            }
        }
    }
}

/// `t` without its leading `want` words, if it starts with exactly them.
fn after_words<'a>(t: &'a [String], want: &[&str]) -> Option<&'a [String]> {
    let head = t.get(..want.len())?;
    let same = head.iter().zip(want).all(|(have, w)| have == w);
    same.then(|| &t[want.len()..])
}

/// `t` without its leading `item[, item…]` list, if the list is non-empty and every item is `ok`.
fn after_list(t: &[String], ok: impl Fn(&str) -> bool) -> Option<&[String]> {
    let mut k = 0;
    loop {
        if !ok(t.get(k)?) {
            return None;
        }
        if t.get(k + 1).map(String::as_str) != Some(",") {
            return Some(&t[k + 1..]);
        }
        k += 2;
    }
}

/// One statement that is exactly `ALTER DEFAULT PRIVILEGES IN SCHEMA <schema>[, …] REVOKE
/// <privilege>[, …] ON TABLES FROM laftly_app`, each schema in `kit/layers.json` and each
/// privilege a table privilege; no `GRANT OPTION FOR`, `FOR ROLE`, other object kind or grantee
/// fits (TD-SEC-35, SEC-029, D-1632).
fn default_revoke(plan: &Plan, s: &[String]) -> bool {
    let rest = after_words(s, &["alter", "default", "privileges", "in", "schema"])
        .and_then(|r| after_list(r, |n| plan.schemas.contains(n)))
        .and_then(|r| after_words(r, &["revoke"]))
        .and_then(|r| after_list(r, |p| TABLE_PRIVILEGES.contains(&p)))
        .and_then(|r| after_words(r, &["on", "tables", "from", "laftly_app"]));
    rest.is_some_and(<[String]>::is_empty)
}

/// The one exception to Arch 4 rule 3 for migrations: a `core` file whose every statement (tokens
/// split on `;`) is a default-privilege REVOKE may name other modules' schemas, since it can only
/// take a default away; any other statement anywhere voids it for the whole file (TD-SEC-35,
/// D-1632).
fn core_revoke_only(plan: &Plan, own: &str, t: &[String]) -> bool {
    own == "core"
        && t.split(|s| s == ";")
            .filter(|s| !s.is_empty())
            .all(|s| default_revoke(plan, s))
}

/// Paths that hold dynamic SQL, each with the first construct found in it.
type Dynamic = BTreeMap<String, String>;

/// The first dynamic-SQL construct in `t`: a `DO` statement (first token of a statement), an
/// `EXECUTE` that runs a string, or (`builders`, migrations only) a `format`/`quote_*` call; a
/// schema name built at run time is invisible to [`schema_refs`] (TD-SEC-36, SEC-029, D-1677).
fn dynamic_sql(t: &[String], builders: bool) -> Option<String> {
    t.iter().enumerate().find_map(|(k, s)| {
        let next = t.get(k + 1).map_or("", String::as_str);
        match s.as_str() {
            "do" if k == 0 || t[k - 1] == ";" => Some("DO".to_string()),
            "execute" if !STATIC_EXECUTE.contains(&next) => Some("EXECUTE".to_string()),
            w if builders && next == "(" && SQL_BUILDERS.contains(&w) => Some(format!("{w}()")),
            _ => None,
        }
    })
}

/// Records the first dynamic-SQL construct of the file `at`, if any (TD-SEC-36, D-1677).
fn note_dynamic(dynamic: &mut Dynamic, at: &str, t: &[String], builders: bool) {
    if let Some(construct) = dynamic_sql(t, builders) {
        dynamic.entry(at.to_string()).or_insert(construct);
    }
}

/// One finding per file holding dynamic SQL that is not in `allowed`, and one per `allowed` entry
/// whose file is gone or holds no dynamic SQL, so the list cannot go stale (TD-SEC-36, D-1677).
fn check_dynamic(dynamic: &Dynamic, allowed: &[(&str, &str)], out: &mut Vec<String>) {
    for (at, construct) in dynamic {
        if !allowed.iter().any(|(path, _)| path == at) {
            out.push(format!(
                "{at}: dynamic SQL (`{construct}`) hides schema references from this check"
            ));
        }
    }
    for (path, _) in allowed
        .iter()
        .filter(|(path, _)| !dynamic.contains_key(*path))
    {
        out.push(format!(
            "{path}: listed in DYNAMIC_SQL_ALLOWED but the file is missing or holds no dynamic SQL"
        ));
    }
}

/// `t` with each call `calls` lets the file `at` make blanked out, so [`schema_refs`] does not see
/// it; each exempted entry is recorded in `used` (CON-022, D-3753).
fn exempt_calls(at: &str, t: &[String], calls: Calls, used: &mut BTreeSet<String>) -> Vec<String> {
    let mut out = t.to_vec();
    for (path, call, _) in calls.iter().filter(|(path, _, _)| *path == at) {
        let Some((schema, name)) = call.strip_suffix('(').and_then(|c| c.split_once('.')) else {
            continue;
        };
        for k in 0..t.len().saturating_sub(3) {
            if t[k] == schema && t[k + 1] == "." && t[k + 2] == name && t[k + 3] == "(" {
                out[k] = String::new();
                used.insert(format!("{path} {call}"));
            }
        }
    }
    out
}

/// One finding per [`CROSS_SCHEMA_CALLS`]-style entry whose file is gone or never makes its call,
/// so the list cannot go stale (CON-022, D-3753).
fn check_calls(calls: Calls, used: &BTreeSet<String>, out: &mut Vec<String>) {
    for (path, call, _) in calls {
        if !used.contains(&format!("{path} {call}")) {
            out.push(format!(
                "{path}: listed in CROSS_SCHEMA_CALLS but the file is missing or never calls `{call}`"
            ));
        }
    }
}

fn check_migrations(
    plan: &Plan,
    root: &Path,
    (dynamic, calls): (&mut Dynamic, Calls),
    out: &mut Vec<String>,
) {
    let files = load_migrations(root, plan);
    let mut used = BTreeSet::new();
    check_files(plan, &files, out);
    check_order(plan, &files, out);
    for m in &files {
        note_dynamic(dynamic, &format!("migrations/{}", m.name), &m.tokens, true);
        if let Some((own, _)) = &m.header {
            if core_revoke_only(plan, own, &m.tokens) {
                continue;
            }
            let at = format!("migrations/{}", m.name);
            let tokens = exempt_calls(&at, &m.tokens, calls, &mut used);
            out.extend(schema_refs(plan, own, &at, &tokens));
        }
    }
    check_calls(calls, &used, out);
}

fn skip_quote(c: &[char], i: usize) -> usize {
    if c.get(i + 1) == Some(&'\\') {
        let rest = c.get(i + 3..).unwrap_or_default();
        return rest
            .iter()
            .position(|&ch| ch == '\'')
            .map_or(c.len(), |p| i + 4 + p);
    }
    if c.get(i + 2) == Some(&'\'') {
        i + 3
    } else {
        i + 1
    }
}

/// A raw string body after `r###"`; returns the body and the index after the close.
fn raw_body(c: &[char], start: usize, hashes: usize) -> (String, usize) {
    let mut i = start;
    while i < c.len() {
        if c[i] == '"' && (1..=hashes).all(|k| c.get(i + k) == Some(&'#')) {
            return (c[start..i].iter().collect(), i + 1 + hashes);
        }
        i += 1;
    }
    (c[start..].iter().collect(), i)
}

fn rust_word(c: &[char], i: usize, out: &mut Vec<String>) -> usize {
    let end = c[i..]
        .iter()
        .position(|&ch| !is_word(ch))
        .map_or(c.len(), |p| i + p);
    let w: String = c[i..end].iter().collect();
    let hashes = c[end..].iter().take_while(|&&ch| ch == '#').count();
    let raw = matches!(w.as_str(), "r" | "br") && c.get(end + hashes) == Some(&'"');
    if raw {
        let (body, next) = raw_body(c, end + hashes + 1, hashes);
        out.push(format!("\"{body}"));
        return next;
    }
    match (w.as_str(), c.get(end).copied().unwrap_or(' ')) {
        ("b", '\'') => skip_quote(c, end),
        ("r", '#') => rust_word(c, end + 1, out),
        _ => {
            out.push(w);
            end
        }
    }
}

fn rust_step(c: &[char], i: usize, out: &mut Vec<String>) -> usize {
    match (c[i], c.get(i + 1).copied().unwrap_or(' ')) {
        ('/', '/') => skip_line(c, i),
        ('/', '*') => skip_block(c, i),
        ('"', _) => {
            let (body, end) = delimited(c, i + 1, '"', true);
            out.push(format!("\"{body}"));
            end
        }
        ('\'', _) => skip_quote(c, i),
        (ch, _) if is_word(ch) => rust_word(c, i, out),
        (ch, _) => {
            if !ch.is_whitespace() {
                out.push(ch.to_string());
            }
            i + 1
        }
    }
}

/// Rust source as tokens: comments gone, each string literal one token starting with `"`.
fn rust_tokens(src: &str) -> Vec<String> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        i = rust_step(&c, i, &mut out);
    }
    out
}

/// Token indices of the names in the path after the `sqlx` at `at`, `use` trees included.
fn sqlx_path(t: &[String], at: usize) -> Vec<usize> {
    let mut depth = 0;
    let mut found = Vec::new();
    for (k, s) in t.iter().enumerate().skip(at + 1) {
        match s.as_str() {
            "{" => depth += 1,
            "}" | "," if depth == 0 => break,
            "}" => depth -= 1,
            ":" | "," => {}
            w if w == "*" || w.starts_with(|ch: char| ch.is_alphabetic() || ch == '_') => {
                found.push(k);
            }
            _ => break,
        }
    }
    found
}

/// Whether the name at `k` reached through `sqlx::` runs SQL outside the macros.
fn forbidden_in_path(t: &[String], k: usize) -> bool {
    let name = t[k].as_str();
    let macro_call = t.get(k + 1).is_some_and(|s| s == "!");
    (FN_FORMS.contains(&name) && !macro_call) || name.contains("Executor") || name == "*"
}

fn forbidden_anywhere(name: &str) -> bool {
    ALWAYS_FORBIDDEN.contains(&name) || (name.starts_with("query") && name.ends_with("_unchecked"))
}

/// No SQL outside the literal query macros: the lexer finds the forms clippy cannot (SEC-029, D-491).
fn check_sql_forms(rel: &str, t: &[String], out: &mut Vec<String>) {
    let mut hits: BTreeSet<usize> = (0..t.len())
        .filter(|&k| forbidden_anywhere(&t[k]))
        .collect();
    for at in (0..t.len()).filter(|&k| t[k] == "sqlx") {
        let path = sqlx_path(t, at);
        let self_as = path
            .iter()
            .any(|&k| t[k] == "self" && t.get(k + 1).is_some_and(|s| s == "as"));
        if self_as || t.get(at + 1).is_some_and(|s| s == "as") {
            out.push(format!(
                "{rel}: `sqlx` renamed with `as` hides the SQL forms"
            ));
        }
        hits.extend(path.into_iter().filter(|&k| forbidden_in_path(t, k)));
    }
    for k in hits {
        out.push(format!("{rel}: SQL outside the query macros: `{}`", t[k]));
    }
}

/// The SQL of each query macro names only the crate's own schema (Arch 4 rule 3, SEC-029) and
/// holds no `DO` or `EXECUTE` (TD-SEC-36, D-1677; a `format(` there only formats a value).
fn check_query_schemas(
    plan: &Plan,
    dir: &Path,
    rel: &str,
    t: &[String],
    dynamic: &mut Dynamic,
    out: &mut Vec<String>,
) {
    let module = dir.file_name().unwrap_or_default().to_string_lossy();
    for k in 0..t.len().saturating_sub(2) {
        if !(QUERY_MACROS.contains(&t[k].as_str()) && t[k + 1] == "!")
            || !["(", "[", "{"].contains(&t[k + 2].as_str())
        {
            continue;
        }
        let Some(body) = t[k + 3..].iter().find_map(|s| s.strip_prefix('"')) else {
            continue;
        };
        let (at, sql) = if t[k].starts_with("query_file") {
            let path = dir.join(body);
            let at = format!("{}/{body}", rel.split("/src/").next().unwrap_or(rel));
            (at, fs::read_to_string(path).unwrap_or_default())
        } else {
            (rel.to_string(), body.to_string())
        };
        let tokens = sql_tokens(&sql);
        note_dynamic(dynamic, &at, &tokens, false);
        out.extend(schema_refs(plan, &module, &at, &tokens));
    }
}

fn rs_files(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.filter_map(Result::ok).map(|e| e.path()) {
        if path.is_dir() && path.file_name().is_some_and(|n| n != "target") {
            rs_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

/// The migration checks pass on no files, so a missing root `migrations/` folder fails once `app/`
/// embeds a migrator with `migrate!` (D-600).
fn check_migrator(rel: &str, t: &[String], out: &mut Vec<String>) {
    if t.windows(2).any(|w| w[0] == "migrate" && w[1] == "!") {
        out.push(format!(
            "{rel}: `migrate!` is used but there is no migrations/ folder at the repository root"
        ));
    }
}

fn check_app(plan: &Plan, root: &Path, dynamic: &mut Dynamic, out: &mut Vec<String>) {
    let no_migrations = !root.join("migrations").is_dir();
    let Ok(entries) = fs::read_dir(root.join("app")) else {
        return;
    };
    let mut crates: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    crates.sort();
    for dir in crates.iter().filter(|d| d.is_dir()) {
        let mut files = Vec::new();
        rs_files(dir, &mut files);
        files.sort();
        for path in files {
            let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy();
            let t = rust_tokens(&read(&path));
            check_sql_forms(&rel, &t, out);
            check_query_schemas(plan, dir, &rel, &t, dynamic, out);
            if no_migrations {
                check_migrator(&rel, &t, out);
            }
        }
    }
}

/// Every migration and SQL finding for the repository at `root`, with `allowed` the files that
/// may hold dynamic SQL and no cross-schema call allowed (SEC-029, D-491, TD-SEC-36).
fn check_repo(root: &Path, allowed: &[(&str, &str)]) -> Vec<String> {
    check_repo_calls(root, allowed, &[])
}

/// [`check_repo`] with `calls` the cross-schema calls allowed (CON-022, D-3753).
fn check_repo_calls(root: &Path, allowed: &[(&str, &str)], calls: Calls) -> Vec<String> {
    let plan = load_plan(root);
    let mut out = Vec::new();
    let mut dynamic = Dynamic::new();
    check_migrations(&plan, root, (&mut dynamic, calls), &mut out);
    check_app(&plan, root, &mut dynamic, &mut out);
    check_dynamic(&dynamic, allowed, &mut out);
    out
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

/// TD-SEC-10: the real migrations and `app/` sources have no finding.
#[test]
fn td_sec_10_migrations_and_sql_obey_the_rules() {
    let root = repo_root();
    assert!(load_plan(&root).deps.contains_key("T226"));
    assert!(DYNAMIC_SQL_ALLOWED.iter().all(|(_, why)| !why.is_empty()));
    assert!(CROSS_SCHEMA_CALLS.iter().all(|(_, _, why)| !why.is_empty()));
    assert_eq!(
        check_repo_calls(&root, &DYNAMIC_SQL_ALLOWED, &CROSS_SCHEMA_CALLS),
        Vec::<String>::new()
    );
}

const TASKS: &str = r#"{"tasks": [{"id": "T001", "deps": []}, {"id": "T002", "deps": ["T001"]}, {"id": "T003", "deps": []}, {"id": "T004", "deps": ["T001"]}]}"#;
const NEXT: &str = "migrations/0005_jobs_next.sql";
const JOBS_SRC: &str = "app/jobs/src/lib.rs";
/// T004's REVOKE-only `core` file (TD-SEC-35); last in number, and no other file's task needs T004.
const REVOKE_FILE: &str = "migrations/0006_core_defaults.sql";
/// The one finding a voided REVOKE-only file gives: its `picks` schema (TD-SEC-35, D-1632).
const REVOKE_FINDING: &str =
    "migrations/0006_core_defaults.sql: `schema picks` names another module's schema";
/// The allow list of a REVOKE case that holds a `DO` block (TD-SEC-36, D-1677).
const REVOKE_ALLOWED: [(&str, &str); 1] = [(REVOKE_FILE, "planted DO block (TD-SEC-35)")];

/// The clean scratch tree. `core` names `public`; T003 (`picks`) may run in either order with the
/// others; the words in comments, strings and a quoted column must not count; a dollar-quoted body
/// names only its own schema; the macros name only `jobs`; T004's `core` file names `picks` in
/// default-privilege REVOKEs only (D-491, D-492, TD-SEC-35).
#[rustfmt::skip]
const BASE: [(&str, &str); 8] = [
    ("kit/tasks.json", TASKS),
    ("migrations/0001_core_base.sql", "-- core (T001): lock down public\nREVOKE CREATE ON SCHEMA public FROM PUBLIC;\nCREATE SCHEMA IF NOT EXISTS core;\nCREATE TABLE core.task (id bigint);\n"),
    ("migrations/0002_jobs_job.sql", "-- no-transaction\n-- jobs (T002): jobs\nCREATE SCHEMA jobs;\nGRANT USAGE ON SCHEMA jobs TO laftly_app;\n-- picks.pick in a comment /* public.x */\nCREATE TABLE jobs.job (id bigint, note text DEFAULT 'picks.pick', \"quotes\" text, rate numeric DEFAULT 1.5);\nCREATE FUNCTION jobs.touch() RETURNS trigger AS $fn$ BEGIN RETURN NEW; END $fn$ LANGUAGE plpgsql SET search_path = jobs, pg_temp;\nSELECT E'it\\'s picks.x', $1;\n"),
    ("migrations/0004_picks_pick.sql", "-- picks (T003)\nCREATE TABLE picks.pick (id bigint);\n"),
    (JOBS_SRC, "//! raw_sql and picks.pick in a comment\nfn f(p: &sqlx::PgPool) -> sqlx::Result<()> {\n    let a = sqlx::query!(\"SELECT id FROM jobs.job WHERE note = 'picks.x'\");\n    let b = sqlx::query_as!(Job, r#\"SELECT \"id\" FROM jobs.job -- picks.pick\"#);\n    let c = sqlx::query_file!(\"queries/job.sql\");\n    let d = sqlx::query_file_as!(Job, \"queries/as.sql\");\n    let m = sqlx::migrate!(\"../../migrations\");\n    let s = \"sqlx::query(QueryBuilder)\";\n}\n"),
    ("app/jobs/queries/job.sql", "SELECT id FROM jobs.job\n"),
    ("app/jobs/queries/as.sql", "SELECT id FROM jobs.job\n"),
    (REVOKE_FILE, "-- core (T004): narrow defaults\nALTER DEFAULT PRIVILEGES IN SCHEMA core, picks REVOKE UPDATE, DELETE ON TABLES FROM laftly_app;\n-- a comment naming jobs.job\nalter default privileges in schema \"picks\"\n  revoke truncate on tables from laftly_app;\n"),
];

/// TD-SEC-35 (D-1632): T004's file rewritten with one thing that voids the exception (an added
/// GRANT, table DDL, data statement or `DO` block; another grantee, `GRANT OPTION FOR`, `FOR ROLE`,
/// another object kind, a schema not in `kit/layers.json`, a header other than `core`), so each
/// gives exactly [`REVOKE_FINDING`]. A case marked `true` holds a `DO` block and runs with its file
/// on its own allow list, so it proves only the exception (TD-SEC-36, D-1677).
#[rustfmt::skip]
const REVOKE_CASES: [(&str, bool, &str); 11] = [
    ("revoke_and_grant", false, "-- core (T004)\nALTER DEFAULT PRIVILEGES IN SCHEMA picks REVOKE UPDATE ON TABLES FROM laftly_app;\nGRANT SELECT ON core.task TO laftly_app;\n"),
    ("revoke_and_create_table", false, "-- core (T004)\nALTER DEFAULT PRIVILEGES IN SCHEMA picks REVOKE UPDATE ON TABLES FROM laftly_app;\nCREATE TABLE core.extra (id bigint);\n"),
    ("revoke_and_data", false, "-- core (T004)\nALTER DEFAULT PRIVILEGES IN SCHEMA picks REVOKE UPDATE ON TABLES FROM laftly_app;\nINSERT INTO core.task VALUES (1);\n"),
    ("revoke_and_do_block", true, "-- core (T004)\nALTER DEFAULT PRIVILEGES IN SCHEMA picks REVOKE UPDATE ON TABLES FROM laftly_app;\nDO $d$ BEGIN NULL; END $d$;\n"),
    ("revoke_inside_do", true, "-- core (T004)\nDO $d$ BEGIN ALTER DEFAULT PRIVILEGES IN SCHEMA picks REVOKE UPDATE ON TABLES FROM laftly_app; END $d$;\n"),
    ("revoke_other_role", false, "-- core (T004)\nALTER DEFAULT PRIVILEGES IN SCHEMA picks REVOKE UPDATE ON TABLES FROM laftly_migrate;\n"),
    ("revoke_grant_option", false, "-- core (T004)\nALTER DEFAULT PRIVILEGES IN SCHEMA picks REVOKE GRANT OPTION FOR UPDATE ON TABLES FROM laftly_app;\n"),
    ("revoke_for_role", false, "-- core (T004)\nALTER DEFAULT PRIVILEGES FOR ROLE laftly_migrate IN SCHEMA picks REVOKE UPDATE ON TABLES FROM laftly_app;\n"),
    ("revoke_sequences", false, "-- core (T004)\nALTER DEFAULT PRIVILEGES IN SCHEMA picks REVOKE USAGE ON SEQUENCES FROM laftly_app;\n"),
    ("revoke_unlisted_schema", false, "-- core (T004)\nALTER DEFAULT PRIVILEGES IN SCHEMA picks, scratch REVOKE UPDATE ON TABLES FROM laftly_app;\n"),
    ("revoke_other_module", false, "-- jobs (T004)\nALTER DEFAULT PRIVILEGES IN SCHEMA picks REVOKE UPDATE ON TABLES FROM laftly_app;\n"),
];

/// Planted violations: case, the file written over the clean tree, its text, and the one finding
/// it must give, a substring of the only finding (TD-SEC-10, SEC-029, D-491).
#[rustfmt::skip]
const CASES: [(&str, &str, &str, &str); 43] = [
    ("bad_name", "migrations/12_jobs.sql", "-- jobs (T002)\n", "migrations/12_jobs.sql: not named 0NNN_<slug>.sql"),
    ("up_down", "migrations/0005_jobs_x.up.sql", "-- jobs (T002)\n", "migrations/0005_jobs_x.up.sql: not named"),
    ("duplicate", "migrations/0002_jobs_more.sql", "-- jobs (T002)\n", "migrations: number 0002 is used by 2 files"),
    ("no_header", NEXT, "CREATE TABLE jobs.next (id bigint);\n", "migrations/0005_jobs_next.sql: first line"),
    ("header_line_three", NEXT, "-- no-transaction\n\n-- jobs (T002)\n", "migrations/0005_jobs_next.sql: first line"),
    ("header_not_schema", NEXT, "-- billing (T002)\n", "migrations/0005_jobs_next.sql: first line"),
    ("reason_unknown_schema", NEXT, "-- unknown: record a visit\n", "first line"),
    ("reason_empty", NEXT, "-- jobs:   \n", "first line"),
    ("reason_fake_task", NEXT, "-- jobs: see T999.\n", "first line"),
    ("reason_schema", NEXT, "-- jobs: read a visit\nSELECT id FROM picks.pick;\n", "names another module"),
    ("reason_number", "migrations/0002_jobs_visit.sql", "-- jobs: record a visit\n", "number 0002 is used by 2 files"),
    ("unknown_owner", NEXT, "-- jobs (T999)\n", "migrations/0005_jobs_next.sql: owner `T999` is not in kit/tasks.json"),
    ("ancestor_higher", "migrations/0005_core_late.sql", "-- core (T001)\nCREATE TABLE core.late (id bigint);\n", "migrations/0005_core_late.sql: T001 is an ancestor of T002 but its number is higher than migrations/0002_jobs_job.sql"),
    ("dotted", NEXT, "-- jobs (T002)\nSELECT id FROM picks.pick;\n", "migrations/0005_jobs_next.sql: `picks.` names another module's schema"),
    ("upper_case", NEXT, "-- jobs (T002)\nSELECT id FROM PICKS.Pick;\n", "`picks.` names another module's schema"),
    ("quoted_name", NEXT, "-- jobs (T002)\nSELECT id FROM \"picks\".pick;\n", "`picks.` names another module's schema"),
    ("dollar_body", NEXT, "-- jobs (T002)\nCREATE FUNCTION jobs.f() RETURNS bigint AS $$ SELECT count(*) FROM picks.pick $$ LANGUAGE sql;\n", "`picks.` names another module's schema"),
    ("foreign_key", NEXT, "-- jobs (T002)\nALTER TABLE jobs.job ADD COLUMN pick bigint REFERENCES picks.pick (id);\n", "cross-schema foreign key `REFERENCES picks.`"),
    ("schema_word", NEXT, "-- jobs (T002)\nGRANT USAGE ON SCHEMA jobs, picks TO laftly_app;\n", "`schema picks` names another module's schema"),
    ("public_outside_core", NEXT, "-- jobs (T002)\nCREATE TABLE public.next (id bigint);\n", "`public.` names another module's schema"),
    ("search_path", NEXT, "-- jobs (T002)\nSET search_path = 'jobs,picks';\n", "`search_path picks` names another module's schema"),
    ("dollar_odd_quote", NEXT, "-- jobs (T002)\nCREATE FUNCTION jobs.f() RETURNS text AS $q$ SELECT 'it $q$ LANGUAGE sql;\nSELECT id FROM picks.pick;\n", "`picks.` names another module's schema"),
    ("fn_form", JOBS_SRC, "fn f() { let q = sqlx::query(\"SELECT 1\"); }\n", "app/jobs/src/lib.rs: SQL outside the query macros: `query`"),
    ("fn_scalar", JOBS_SRC, "fn f() { let q = sqlx::query_scalar(\"SELECT 1\"); }\n", "SQL outside the query macros: `query_scalar`"),
    ("fn_with", JOBS_SRC, "fn f(a: A) { let q = sqlx::query_with(\"SELECT 1\", a); }\n", "SQL outside the query macros: `query_with`"),
    ("fn_as_with", JOBS_SRC, "fn f(a: A) { let q = sqlx::query_as_with::<_, Job, _>(\"SELECT 1\", a); }\n", "SQL outside the query macros: `query_as_with`"),
    ("use_query", JOBS_SRC, "use sqlx::query;\n", "SQL outside the query macros: `query`"),
    ("use_fn_form", JOBS_SRC, "use sqlx::{query_as, PgPool};\n", "SQL outside the query macros: `query_as`"),
    ("raw_sql", JOBS_SRC, "fn f(s: &str) { let q = raw_sql(s); }\n", "SQL outside the query macros: `raw_sql`"),
    ("assert_sql_safe", JOBS_SRC, "use sqlx::AssertSqlSafe;\n", "SQL outside the query macros: `AssertSqlSafe`"),
    ("query_builder", JOBS_SRC, "fn f() { let b = QueryBuilder::<Postgres>::new(\"SELECT \"); }\n", "SQL outside the query macros: `QueryBuilder`"),
    ("executor", JOBS_SRC, "use sqlx::{Executor as _, PgPool};\n", "SQL outside the query macros: `Executor`"),
    ("copy_in_raw", JOBS_SRC, "fn f(c: C) { c.copy_in_raw(\"COPY t FROM STDIN\"); }\n", "SQL outside the query macros: `copy_in_raw`"),
    ("copy_out_raw", JOBS_SRC, "fn f(c: C) { c.copy_out_raw(\"COPY t TO STDOUT\"); }\n", "SQL outside the query macros: `copy_out_raw`"),
    ("unchecked", JOBS_SRC, "fn f() { let r = sqlx::query_unchecked!(\"SELECT 1\"); }\n", "SQL outside the query macros: `query_unchecked`"),
    ("glob", JOBS_SRC, "use sqlx::prelude::*;\n", "SQL outside the query macros: `*`"),
    ("alias", JOBS_SRC, "use sqlx as db;\n", "app/jobs/src/lib.rs: `sqlx` renamed with `as`"),
    ("self_alias", JOBS_SRC, "use sqlx::{self as db};\n", "app/jobs/src/lib.rs: `sqlx` renamed with `as`"),
    ("macro_bracket", JOBS_SRC, "fn f() { let r = sqlx::query![\"SELECT id FROM picks.pick\"]; }\n", "app/jobs/src/lib.rs: `picks.` names another module's schema"),
    ("macro_brace", JOBS_SRC, "fn f() { let r = sqlx::query_as!{Job, \"SELECT id FROM picks.pick\"}; }\n", "app/jobs/src/lib.rs: `picks.` names another module's schema"),
    ("macro_inline", JOBS_SRC, "fn f() { let r = sqlx::query!(\"SELECT id FROM picks.pick\"); }\n", "app/jobs/src/lib.rs: `picks.` names another module's schema"),
    ("macro_schema", "app/jobs/queries/job.sql", "SELECT id FROM picks.pick\n", "app/jobs/queries/job.sql: `picks.` names another module's schema"),
    ("query_file_as", "app/jobs/queries/as.sql", "SELECT id FROM picks.pick\n", "app/jobs/queries/as.sql: `picks.` names another module's schema"),
];

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("a parent folder")).expect("create folder");
    fs::write(&path, content).expect("write planted file");
}

/// A clean scratch tree under `CARGO_TARGET_TMPDIR` with the real `kit/layers.json`.
fn plant(case: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("architecture_migrations")
        .join(case);
    if root.exists() {
        fs::remove_dir_all(&root).expect("clear the old plant");
    }
    write(
        &root,
        "kit/layers.json",
        &read(&repo_root().join("kit/layers.json")),
    );
    for (rel, content) in BASE {
        write(&root, rel, content);
    }
    root
}

/// Direct changes still have an owner and run through the same schema and SQL checks.
#[test]
fn migration_with_a_reason_needs_no_queued_task() {
    let root = plant("direct");
    write(
        &root,
        NEXT,
        "-- jobs: record a visit\nCREATE TABLE jobs.visit (id bigint);\n",
    );
    assert_eq!(check_repo(&root, &[]), Vec::<String>::new());
}

/// TD-SEC-10: the clean planted tree has no finding, so each case shows only its own.
#[test]
fn td_sec_10_clean_plant_passes() {
    assert_eq!(check_repo(&plant("clean"), &[]), Vec::<String>::new());
}

/// TD-SEC-10 (SEC-029, D-491): each planted violation gives exactly one finding, its own.
#[test]
fn td_sec_10_planted_violations_fail() {
    for (case, rel, content, want) in CASES {
        let root = plant(case);
        write(&root, rel, content);
        let findings = check_repo(&root, &[]);
        assert_eq!(findings.len(), 1, "{case}: one finding, got {findings:?}");
        assert!(
            findings[0].contains(want),
            "{case}: no {want:?} in {findings:?}"
        );
    }
}

/// TD-SEC-35 (SEC-029, D-1632): the real `core` file 0110 is REVOKE-only, and each planted way of
/// voiding the exception gives exactly the REVOKE's own cross-schema finding.
#[test]
fn td_sec_35_core_default_revoke_exception_is_narrow() {
    let root = repo_root();
    let real = sql_tokens(&read(
        &root.join("migrations/0110_schema_default_privileges.sql"),
    ));
    assert!(core_revoke_only(&load_plan(&root), "core", &real));
    for (case, do_block, content) in REVOKE_CASES {
        let root = plant(case);
        write(&root, REVOKE_FILE, content);
        let allowed: &[(&str, &str)] = if do_block { &REVOKE_ALLOWED } else { &[] };
        let findings = check_repo(&root, allowed);
        assert_eq!(findings, vec![REVOKE_FINDING.to_string()], "{case}");
    }
}

/// TD-SEC-10 (D-600): with `migrate!` in `app/` and no root `migrations/` folder, one finding.
#[test]
fn td_sec_10_missing_migrations_folder_fails() {
    let root = plant("no_migrations");
    fs::remove_dir_all(root.join("migrations")).expect("remove the planted migrations");
    let findings = check_repo(&root, &[]);
    assert_eq!(findings.len(), 1, "one finding, got {findings:?}");
    assert!(
        findings[0]
            .contains("app/jobs/src/lib.rs: `migrate!` is used but there is no migrations/ folder")
    );
}

/// An allow list naming the planted [`NEXT`] file (TD-SEC-36).
const NEXT_ALLOWED: [(&str, &str); 1] = [(NEXT, "planted (TD-SEC-36)")];
/// An allow list naming a migration that is not there (TD-SEC-36).
const GONE_ALLOWED: [(&str, &str); 1] = [("migrations/0009_jobs_gone.sql", "planted (TD-SEC-36)")];
/// The `DO` block that hid a schema from TD-SEC-10 in T250's third attempt (D-1677).
const DO_BLOCK: &str = "-- jobs (T002)\nDO $x$ BEGIN EXECUTE format('ALTER DEFAULT PRIVILEGES IN SCHEMA %I REVOKE UPDATE ON TABLES FROM laftly_app', 'picks'); END $x$;\n";

/// A plant's own dynamic-SQL allow list: (path, reason) pairs (TD-SEC-36).
type Allowed = &'static [(&'static str, &'static str)];

/// TD-SEC-36 plants that give exactly one finding: case, file, text, allow list, the finding.
#[rustfmt::skip]
const DYNAMIC_CASES: [(&str, &str, &str, Allowed, &str); 7] = [
    ("do_block", NEXT, DO_BLOCK, &[], "migrations/0005_jobs_next.sql: dynamic SQL (`DO`) hides schema references from this check"),
    ("function_execute", NEXT, "-- jobs (T002)\nCREATE FUNCTION jobs.f(nsp text) RETURNS void AS $fn$ BEGIN EXECUTE 'GRANT USAGE ON SCHEMA ' || nsp || ' TO laftly_app'; END $fn$ LANGUAGE plpgsql;\n", &[], "migrations/0005_jobs_next.sql: dynamic SQL (`EXECUTE`) hides"),
    ("format_built", NEXT, "-- jobs (T002)\nSELECT format('GRANT USAGE ON SCHEMA %I TO laftly_app', 'picks');\n", &[], "migrations/0005_jobs_next.sql: dynamic SQL (`format()`) hides"),
    ("reason_dynamic", NEXT, "-- jobs: record a visit\nSELECT format('GRANT USAGE ON SCHEMA %I TO laftly_app', 'picks');\n", &[], "migrations/0005_jobs_next.sql: dynamic SQL (`format()`) hides"),
    ("macro_execute", JOBS_SRC, "fn f() { let r = sqlx::query!(\"EXECUTE jobs_plan(1)\"); }\n", &[], "app/jobs/src/lib.rs: dynamic SQL (`EXECUTE`) hides"),
    ("stale_entry", NEXT, "-- jobs (T002)\nCREATE TABLE jobs.next (id bigint);\n", &NEXT_ALLOWED, "migrations/0005_jobs_next.sql: listed in DYNAMIC_SQL_ALLOWED but the file is missing or holds no dynamic SQL"),
    ("missing_entry", NEXT, "-- jobs (T002)\n", &GONE_ALLOWED, "migrations/0009_jobs_gone.sql: listed in DYNAMIC_SQL_ALLOWED but"),
];

/// TD-SEC-36 plants that give no finding: an allow-listed `DO` block, `ON CONFLICT DO NOTHING`, a
/// trigger's `EXECUTE FUNCTION`, the EXECUTE privilege, the words in a comment or string, and a
/// `format(` in a query macro.
#[rustfmt::skip]
const STATIC_CASES: [(&str, &str, &str, Allowed); 7] = [
    ("allowed_do", NEXT, DO_BLOCK, &NEXT_ALLOWED),
    ("on_conflict", NEXT, "-- jobs (T002)\nINSERT INTO jobs.job (id) VALUES (1) ON CONFLICT DO NOTHING;\n", &[]),
    ("trigger", NEXT, "-- jobs (T002)\nCREATE TRIGGER t AFTER INSERT ON jobs.job FOR EACH ROW EXECUTE FUNCTION jobs.touch();\n", &[]),
    ("grant_execute", NEXT, "-- jobs (T002)\nGRANT EXECUTE ON FUNCTION jobs.touch() TO laftly_app;\nREVOKE SELECT, EXECUTE ON FUNCTION jobs.touch() FROM PUBLIC;\n", &[]),
    ("words_hidden", NEXT, "-- jobs (T002)\n-- DO $x$ EXECUTE format(\nSELECT 'EXECUTE format(x)', \"note\" FROM jobs.job;\n", &[]),
    ("macro_on_conflict", JOBS_SRC, "fn f() { let r = sqlx::query!(\"INSERT INTO jobs.job (id) VALUES (1) ON CONFLICT (id) DO NOTHING\"); }\n", &[]),
    ("macro_format", JOBS_SRC, "fn f() { let r = sqlx::query!(\"SELECT format('%s', id) FROM jobs.job\"); }\n", &[]),
];

/// TD-SEC-36 (SEC-029, D-1677): each dynamic-SQL plant gives exactly its one finding, the real
/// allow list holds 0019, and each static plant gives none.
#[test]
fn td_sec_36_dynamic_sql_is_a_finding_unless_allow_listed() {
    assert_eq!(
        DYNAMIC_SQL_ALLOWED[0].0,
        "migrations/0019_core_db_migrations.sql"
    );
    for (case, rel, content, allowed, want) in DYNAMIC_CASES {
        let root = plant(case);
        write(&root, rel, content);
        let findings = check_repo(&root, allowed);
        assert_eq!(findings.len(), 1, "{case}: one finding, got {findings:?}");
        assert!(
            findings[0].contains(want),
            "{case}: no {want:?} in {findings:?}"
        );
    }
    for (case, rel, content, allowed) in STATIC_CASES {
        let root = plant(case);
        write(&root, rel, content);
        assert_eq!(check_repo(&root, allowed), Vec::<String>::new(), "{case}");
    }
}

/// An allow list letting the planted [`NEXT`] file call `picks.pick_count(` (CON-022, D-3753).
const NEXT_CALLS: [(&str, &str, &str); 1] = [(NEXT, "picks.pick_count(", "planted (T563)")];
/// The planted [`NEXT`] file making its one allowed call.
const NEXT_CALL: &str = "-- jobs (T002)\nSELECT picks.pick_count(1);\n";

/// The files one plant writes over the clean tree: (path, text) pairs.
type Files = &'static [(&'static str, &'static str)];

/// Cross-schema call plants that give exactly one finding: case, the files written, the finding.
#[rustfmt::skip]
const CALL_CASES: [(&str, Files, &str); 3] = [
    ("call_other_name", &[(NEXT, "-- jobs (T002)\nSELECT picks.pick_count(1);\nSELECT id FROM picks.pick;\n")], "migrations/0005_jobs_next.sql: `picks.` names another module's schema"),
    ("call_other_file", &[(NEXT, NEXT_CALL), (JOBS_SRC, "fn f() { let r = sqlx::query!(\"SELECT picks.pick_count(1)\"); }\n")], "app/jobs/src/lib.rs: `picks.` names another module's schema"),
    ("call_missing", &[(NEXT, "-- jobs (T002)\nCREATE TABLE jobs.next (id bigint);\n")], "migrations/0005_jobs_next.sql: listed in CROSS_SCHEMA_CALLS but the file is missing or never calls `picks.pick_count(`"),
];

/// CON-022 (D-3753, D-4418, T563): the real list has exactly its three entries (0270's two: D-7672); the listed call alone
/// gives no finding; another name of that schema in the file, the same call in another file and an
/// entry whose call is missing each give exactly one.
#[test]
fn td_sec_10_cross_schema_calls_are_exactly_the_listed_ones() {
    assert_eq!(
        CROSS_SCHEMA_CALLS.map(|(path, call, _)| (path, call)),
        [
            (
                "migrations/0196_intake_consent_purge.sql",
                "messaging.last_message_at("
            ),
            (
                "migrations/0270_intake_consent_event_clock.sql",
                "messaging.last_message_at("
            ),
            (
                "migrations/0270_intake_consent_event_clock.sql",
                "messaging.last_optout_event_at("
            ),
        ]
    );
    let root = plant("call_allowed");
    write(&root, NEXT, NEXT_CALL);
    assert_eq!(
        check_repo_calls(&root, &[], &NEXT_CALLS),
        Vec::<String>::new()
    );
    assert_eq!(
        check_repo(&root, &[]).len(),
        1,
        "unlisted, the call is a finding"
    );
    for (case, files, want) in CALL_CASES {
        let root = plant(case);
        for (rel, content) in files {
            write(&root, rel, content);
        }
        let findings = check_repo_calls(&root, &[], &NEXT_CALLS);
        assert_eq!(findings.len(), 1, "{case}: one finding, got {findings:?}");
        assert!(
            findings[0].contains(want),
            "{case}: no {want:?} in {findings:?}"
        );
    }
}

/// D-491, D-492: a header names a task of three or four digits; T10000 and T12 are refused.
#[test]
fn migration_header_reads_three_and_four_digit_task_ids() {
    let plan = load_plan(&repo_root());
    let owner = |text: &str| header(&plan, text).and_then(|(_, task)| task);
    assert_eq!(owner("-- core (T001): x"), Some("T001".to_string()));
    assert_eq!(owner("-- core (T999)"), Some("T999".to_string()));
    assert_eq!(owner("-- core (T1000): x"), Some("T1000".to_string()));
    assert_eq!(
        owner("-- no-transaction\n-- core (T1000)"),
        Some("T1000".to_string())
    );
    assert!(header(&plan, "-- core (T10000)").is_none());
    assert!(header(&plan, "-- core (T12)").is_none());
    assert_eq!(
        header(&plan, "-- no-transaction\n-- jobs: record a visit"),
        Some(("jobs".to_string(), None))
    );
}
