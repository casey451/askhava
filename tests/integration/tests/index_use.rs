//! D-7670 (L-2658, L-3040, L-3107, L-3311, L-1277, SEC-048): each index of migration 0274
//! (its index), 0275 to 0280 and 0288 serves the statement it was made for.
//!
//! Each test fills the table with fake rows, takes the app's own statement from `.sqlx/` and asks
//! PostgreSQL for the plan it would keep for any arguments (`EXPLAIN (GENERIC_PLAN)`: a partial
//! index is used only when the statement's own words prove its condition). The plan must search the
//! index and never read the whole table, and with the index dropped it must do what it did before
//! (nearly always read the whole table), so the filled table is big enough to tell. Another test pins that `unfinished` and
//! `due_or_running` still answer as plain "starts with".

use std::path::Path;

use jiff::Timestamp;
use laftly_core::api::{NewTask, due_or_running, enqueue, unfinished};
use sqlx::{Connection, PgConnection, PgPool, Row};

/// One statement of the app and the index it must search.
struct Case {
    /// Words only that statement holds, whitespace joined.
    statement: &'static str,
    /// The table it must not read whole, without its schema.
    table: &'static str,
    /// The index, with its schema.
    index: &'static str,
    /// What the plan must search it by.
    by: &'static str,
    /// What the plan does without it.
    without: &'static str,
}

/// The app's one checked statement that holds `words`, whitespace joined.
fn statement(words: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.sqlx");
    let files = std::fs::read_dir(dir).expect(".sqlx");
    let mut found = files.filter_map(|file| {
        let text = std::fs::read_to_string(file.expect("file").path()).expect("text");
        let json: serde_json::Value = serde_json::from_str(&text).expect("json");
        let query = json["query"].as_str().expect("query");
        let query = query.split_whitespace().collect::<Vec<_>>().join(" ");
        query.contains(words).then_some(query)
    });
    let one = found.next().unwrap_or_else(|| panic!("none has {words}"));
    assert_eq!(found.next(), None, "more than one statement has {words}");
    one
}

/// The plan PostgreSQL keeps for `query` whatever its arguments.
async fn plan(db: &mut PgConnection, query: &str) -> String {
    let explain = format!("EXPLAIN (GENERIC_PLAN) {query}");
    let explain = sqlx::raw_sql(sqlx::AssertSqlSafe(explain));
    let rows = explain.fetch_all(db).await.expect("plan");
    let lines = rows.iter().map(|row| row.get::<String, _>(0));
    lines.collect::<Vec<_>>().join("\n")
}

/// Fills tables with `rows` (their foreign keys unchecked: only the plans matter) and measures them.
async fn fill(db: &mut PgConnection, rows: &[&'static str]) {
    let first = ["SET session_replication_role = replica"];
    let last = ["SET session_replication_role = DEFAULT", "ANALYZE"];
    for sql in first.iter().chain(rows).chain(&last).copied() {
        sqlx::query(sql).execute(&mut *db).await.expect(sql);
    }
}

/// `case`'s statement searches its index; without that index it does what it did before.
async fn searches(db: &mut PgConnection, case: &Case) {
    let query = statement(case.statement);
    let whole = format!("Seq Scan on {} ", case.table);
    let (_, name) = case.index.split_once('.').expect("schema.index");
    let with = plan(db, &query).await;
    assert!(with.contains(name), "{name} is not used:\n{with}");
    assert!(with.contains(case.by), "{name} by {}:\n{with}", case.by);
    assert!(!with.contains(&whole), "{name}, a whole read:\n{with}");
    let mut tx = db.begin().await.expect("begin");
    let drop = format!("DROP INDEX {}", case.index);
    let dropped = sqlx::query(sqlx::AssertSqlSafe(drop));
    dropped.execute(&mut *tx).await.expect("drop");
    let without = plan(&mut tx, &query).await;
    assert!(without.contains(case.without), "{name} gone:\n{without}");
    tx.rollback().await.expect("rollback");
}

/// L-2658 (PRIV-007, JOB-006): among many finished tasks and many of the kind still waiting, both
/// questions search one kind and one prefix.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2658_unfinished_tasks_are_found_by_kind_and_prefix(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let rows = "INSERT INTO core.task (kind, payload, run_at, dedupe_key, done_at)
        SELECT 'fake.kind_' || g % 20, '{}', now(), 'fake.kind_' || g % 20 || ':' || g,
          CASE WHEN g % 10 > 0 THEN now() END FROM generate_series(1, 30000) g";
    fill(&mut db, &[rows]).await;
    for (statement, without) in [
        (
            "done_at IS NULL AND starts_with(dedupe_key, $2)",
            "Seq Scan on task ",
        ),
        (
            "done_at IS NULL AND dead_at IS NULL AND starts_with(dedupe_key, $2)",
            "Index Scan using task_due_idx on task ",
        ),
    ] {
        let case = Case {
            statement,
            table: "task",
            index: "core.task_unfinished_idx",
            by: "Index Cond: ((kind = $1) AND (dedupe_key ~>=~ $2) AND (dedupe_key ~<~ ($2 ||",
            without,
        };
        searches(&mut db, &case).await;
    }
}

/// L-3040 (OPS-039, D-331): the month's cards for a business home page, and a window's jobs for the
/// scorecard, are found by the time the card went out.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3040_sent_cards_are_found_by_their_time(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let rows = "INSERT INTO quotes.shown_card (request_id, job_id, digest, card_text, town, place,
          photo_ids, category, candidates, emergency, recorded_at, sent_at)
        SELECT gen_random_uuid(), gen_random_uuid(), md5(g::text), 'Fake card', 'Fake Town',
          'house', '{}', 'plumbing', '{}', false, now() - g * interval '1 hour',
          CASE WHEN g % 4 > 0 THEN now() - g * interval '1 hour' END
        FROM generate_series(1, 20000) g";
    fill(&mut db, &[rows]).await;
    for (statement, by) in [
        (
            "WITH trades AS ( SELECT DISTINCT s.category FROM quotes.job_card c",
            "Index Cond: ((sent_at >= $2) AND (sent_at < $3))",
        ),
        (
            "FROM quotes.shown_card WHERE sent_at >= $1 AND sent_at < $2 GROUP BY category",
            "Index Cond: ((sent_at >= $1) AND (sent_at < $2))",
        ),
    ] {
        let case = Case {
            statement,
            table: "shown_card",
            index: "quotes.shown_card_sent_idx",
            by,
            without: "Seq Scan on shown_card ",
        };
        searches(&mut db, &case).await;
    }
}

/// L-3107 (BIZ-025, D-250): the month's moves out of Connected are found by their time, and a
/// business's releases by the business and those jobs.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3107_a_months_finishes_and_their_releases_are_found(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let moves = "INSERT INTO jobs.status_history (job_id, version, from_status, to_status, at)
        SELECT gen_random_uuid(), 1, CASE WHEN g % 6 = 0 THEN 'connected' ELSE 'open' END,
          'closed', now() - g * interval '1 hour' FROM generate_series(1, 30000) g";
    let releases = "INSERT INTO picks.release (pick_id, job_id, business_id, basis, released_at,
          contact_id, mail_chosen)
        SELECT gen_random_uuid(), gen_random_uuid(), md5((g % 100)::text)::uuid, 'paid', now(),
          gen_random_uuid(), false FROM generate_series(1, 20000) g";
    fill(&mut db, &[moves, releases]).await;
    let left = Case {
        statement: "WHERE from_status = 'connected' AND at >= $1 AND at < $2",
        table: "status_history",
        index: "jobs.status_history_left_connected_idx",
        by: "Index Cond: ((at >= $1) AND (at < $2))",
        without: "Seq Scan on status_history ",
    };
    searches(&mut db, &left).await;
    let mine = Case {
        statement: "FROM picks.release WHERE business_id = $1 AND job_id = ANY($2)",
        table: "release",
        index: "picks.release_business_idx",
        by: "Index Only Scan using release_business_idx",
        without: "Seq Scan on release ",
    };
    searches(&mut db, &mine).await;
}

/// L-3311 (PRIV-024): a key rotation's batch finds the addresses still under an older key, in the
/// index's own order, and never sorts or walks the ones already moved.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3311_addresses_under_an_old_key_are_found(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let conversation = "INSERT INTO privacy.conversation_email (id, contact_id, email, stored_at)
        SELECT gen_random_uuid(), gen_random_uuid(),
          CASE WHEN g % 200 = 0 THEN '\\x0001ff'::bytea ELSE '\\x0002ff'::bytea END, now()
        FROM generate_series(1, 20000) g";
    let update = "INSERT INTO privacy.update_email (id, contact_id, email, source, confirm_salt,
          stored_at)
        SELECT gen_random_uuid(), gen_random_uuid(),
          CASE WHEN g % 200 = 0 THEN '\\x0001ff'::bytea ELSE '\\x0002ff'::bytea END, 'web_chat',
          decode(md5(g::text), 'hex'), now() FROM generate_series(1, 20000) g";
    fill(&mut db, &[conversation, update]).await;
    for (statement, table, index, without) in [
        (
            "SELECT id FROM privacy.conversation_email WHERE key_version < $1",
            "conversation_email",
            "privacy.conversation_email_key_version_idx",
            "Seq Scan on conversation_email ",
        ),
        (
            "SELECT id FROM privacy.update_email WHERE key_version < $1",
            "update_email",
            "privacy.update_email_key_version_idx",
            "Seq Scan on update_email ",
        ),
    ] {
        let case = Case {
            statement,
            table,
            index,
            by: "Index Cond: (key_version < $1)",
            without,
        };
        searches(&mut db, &case).await;
        let kept = plan(&mut db, &crate::statement(statement)).await;
        assert!(!kept.contains("Sort"), "{index}:\n{kept}");
    }
}

/// D-7645 (SEC-048, BIZ-040): a mailbox's wrong tries are added up from its own requests,
/// replaced and removed ones too.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn d7645_a_mailboxes_backup_codes_are_found(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let rows = "INSERT INTO businesses.backup_address (business_id, member_id, mailbox_id,
          requested_by, sent_at, removed_at)
        SELECT md5((g % 500)::text)::uuid, gen_random_uuid(), md5((g % 1000)::text)::uuid,
          gen_random_uuid(), now() - g * interval '1 minute',
          CASE WHEN g % 3 > 0 THEN now() END FROM generate_series(1, 20000) g";
    fill(&mut db, &[rows]).await;
    let case = Case {
        statement: "SELECT COALESCE(sum(b.tries), 0)",
        table: "backup_address",
        index: "businesses.backup_address_mailbox_idx",
        by: "Index Cond: ((business_id = $1) AND (mailbox_id = $2) AND (sent_at >= $3))",
        without: "Seq Scan on backup_address ",
    };
    searches(&mut db, &case).await;
}

/// L-1277 (SEC-019, PRIV-007): a photo turn finds the other sessions of its request, and the
/// under-18 purge a contact's sessions.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l1277_web_chats_are_found_by_request_and_by_contact(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let sessions = "INSERT INTO intake.web_chat_session (key_digest, request_source, started_at,
          contact_id, conversation_id, verified_at, code_sent_at)
        SELECT sha256(convert_to(g::text, 'UTF8')), 'web', now(), gen_random_uuid(),
          CASE WHEN g % 2 = 0 THEN md5(g::text)::uuid END, now(), now()
        FROM generate_series(1, 20000) g";
    let requests = "INSERT INTO intake.conversation (id, homeowner_id, language, first_inbox_id,
          consent_template, consent_sent_at, opened_at)
        SELECT conversation_id, gen_random_uuid(), 'en', id, 'fake', now(), now()
        FROM intake.web_chat_session WHERE conversation_id IS NOT NULL";
    fill(&mut db, &[sessions, requests]).await;
    let photo = Case {
        statement: "AND NOT EXISTS (SELECT 1 FROM intake.web_chat_session other",
        table: "web_chat_session",
        index: "intake.web_chat_session_conversation_idx",
        by: "Index Scan using web_chat_session_conversation_idx on web_chat_session other",
        without: "Seq Scan on web_chat_session ",
    };
    searches(&mut db, &photo).await;
    let purge = Case {
        statement: "DELETE FROM intake.web_chat_session WHERE contact_id = $1",
        table: "web_chat_session",
        index: "intake.web_chat_session_contact_idx",
        by: "Index Cond: (contact_id = $1)",
        without: "Seq Scan on web_chat_session ",
    };
    searches(&mut db, &purge).await;
}

/// L-2658 (D-1839): the byte bounds change no answer: a prefix matches as plain text only, one
/// equal to the whole key too, whatever characters follow it, and never a key that sorts beside it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2658_a_prefix_is_still_plain_text(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    for key in ["fake:a%1", "fake:b_1", "fake:c\\1", "fake:ñ:1", "fake:d😀1"] {
        let mut task = NewTask::new("fake.kind", serde_json::json!({}), Timestamp::now());
        task.dedupe_key = Some(key.to_owned());
        enqueue(&mut db, &task).await.expect("task");
    }
    for (prefix, found) in [
        ("", true),
        ("fake:", true),
        ("fake:a%1", true),
        ("fake:a%", true),
        ("fake:%", false),
        ("fake:b_", true),
        ("fake:_", false),
        ("fake:c\\", true),
        ("fake:ñ", true),
        ("fake:n", false),
        ("fake:d", true),
        ("fake:d😀", true),
        ("fake:a%12", false),
        ("fake:e", false),
        ("Fake:", false),
    ] {
        let any = unfinished(&mut db, "fake.kind", prefix).await;
        assert_eq!(any.expect("read"), found, "unfinished {prefix}");
        let live = due_or_running(&mut db, "fake.kind", prefix).await;
        assert_eq!(live.expect("read"), found, "due {prefix}");
        let other = unfinished(&mut db, "fake.other", prefix).await;
        assert!(!other.expect("read"), "another kind, {prefix}");
    }
}

/// FEE-029, FEE-030: both per-charge reconciliation and page totals should find
/// matching Stripe IDs without scanning the ledger for every charge.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn reconciliation_finds_ledger_entries_by_stripe_id(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let rows = "INSERT INTO payments.ledger_entry
        (kind, business_id, job_id, amount_cents, stripe_id, idempotency_key)
        SELECT 'charge', gen_random_uuid(), gen_random_uuid(), 7500,
          'ch_Fake' || n, 'test.charge.' || n FROM generate_series(1, 20000) n";
    fill(&mut db, &[rows]).await;
    for statement in [
        "FROM payments.ledger_entry WHERE stripe_id IN ($1, $2)",
        "SELECT kind, amount_cents, stripe_id FROM payments.ledger_entry",
    ] {
        let case = Case {
            statement,
            table: "ledger_entry",
            index: "payments.ledger_entry_stripe_idx",
            by: "Index Cond: (stripe_id = ANY",
            without: "Seq Scan on ledger_entry ",
        };
        searches(&mut db, &case).await;
    }
}
