//! The monthly intake accuracy report and the owner money view pages on PostgreSQL (OPS-040,
//! FEE-046, FEE-028; T434, D-3155, D-3753, D-3890, D-493).
//!
//! TD-OPS-16: `quotes::api::intake_report_ids` lists the month's cards that got no quote and the
//! "need more info" quotes (confirm-on-site ticked or the diagnostic-visit format count, one with
//! neither does not, a withdrawn one counts in neither list, D-3155); `jobs::api::report_facts`
//! gives each job's latest facts row by `seq`; `portals::api::intake_report_page` groups them by
//! category and question set and shows the latest stored golden-set run against the 90% target
//! setting. The money view page shows T210's four lines and the month's expenses; its expense
//! `POST` stores a good entry and refuses a bad one with nothing stored; the CSV is T210's.
//! Every ID, vendor and note is fake.

use std::collections::BTreeSet;

use jiff::Timestamp;
use jiff::civil::Date;
use laftly_catalog::api::{load_embedded, question_bank};
use laftly_core::api::{DEFAULT_GOLDEN_TARGET_PERCENT, Settings};
use laftly_integration::{executed, one_connection, set_app_role};
use laftly_jobs::api::{record_question_set, report_facts};
use laftly_payments::api::CSV_HEADER;
use laftly_portals::api::{
    ExpenseAnswer, ExpenseForm, OWNER_MONEY_ROUTE, intake_report_page, money_view_csv_file,
    money_view_page, post_expense,
};
use laftly_quotes::api::intake_report_ids;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// The pages' "now": Friday Nov 20, 2026, noon in Arizona.
const NOW: &str = "2026-11-20T19:00:00Z";

fn now() -> Timestamp {
    NOW.parse().expect("now")
}

fn november() -> Date {
    Date::new(2026, 11, 1).expect("date")
}

/// Runs one seeding statement with text arguments; the SQL casts each.
async fn seed(db: &mut PgConnection, sql: &'static str, args: &[&str]) {
    let mut q = sqlx::query(sql);
    for a in args {
        q = q.bind((*a).to_owned());
    }
    q.execute(db).await.expect("seed");
}

/// A job in `category` whose facts narrowed from `first` to `latest` job types, with one card sent
/// at `sent`; returns the job ID.
async fn job(db: &mut PgConnection, category: &str, types: (&str, &str), sent: &str) -> Uuid {
    let id = Uuid::new_v4().to_string();
    seed(
        db,
        "INSERT INTO jobs.job (id, status, created_at, status_at, timer_from)
         VALUES ($1::uuid, 'quotes_ready', $2::timestamptz, $2::timestamptz, $2::timestamptz)",
        &[&id, sent],
    )
    .await;
    for (seq, list) in [("1", types.0), ("2", types.1)] {
        seed(
            db,
            "INSERT INTO jobs.job_facts (job_id, seq, category, job_types, set_at)
             VALUES ($1::uuid, $2::int, $3, string_to_array($4, ','), $5::timestamptz)",
            &[&id, seq, category, list, sent],
        )
        .await;
    }
    seed(
        db,
        "INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at)
         VALUES ($1::uuid, gen_random_uuid(), false, $2::timestamptz)",
        &[&id, sent],
    )
    .await;
    id.parse().expect("uuid")
}

/// A quote by the card's business on `job`: `format`, the confirm-on-site box, withdrawn or not.
async fn quote(db: &mut PgConnection, job: Uuid, format: &str, on_site: &str, withdrawn: &str) {
    seed(
        db,
        "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, confirm_on_site,
           notes, original, ai_read, confirmed, received_at, withdrawn_at)
         SELECT job_id, business_id, $2, 10000, $3::bool, 'Fake note: need more info', 'Fake quote',
           false, true, sent_at + interval '1 hour',
           CASE WHEN $4::bool THEN sent_at + interval '2 hours' END
           FROM quotes.job_card WHERE job_id = $1::uuid",
        &[&job.to_string(), format, on_site, withdrawn],
    )
    .await;
}

/// The planted month: what each list must hold.
struct Planted {
    no_quote: Vec<Uuid>,
    more_info: Vec<Uuid>,
}

async fn plant(db: &mut PgConnection) -> Planted {
    load_embedded(db).await.expect("catalog");
    let at = "2026-11-05T17:00:00Z";
    let silent = job(db, "plumbing_repair", ("leak,drain", "leak"), at).await;
    let withdrawn = job(db, "plumbing_repair", ("drain", "drain"), at).await;
    quote(db, withdrawn, "firm", "true", "true").await;
    let ticked = job(db, "hvac_repair", ("no_cool", "no_cool"), at).await;
    quote(db, ticked, "firm", "true", "false").await;
    let visit = job(db, "hvac_repair", ("no_heat", "no_heat"), at).await;
    quote(db, visit, "diagnostic_visit", "false", "false").await;
    let plain = job(db, "hvac_repair", ("no_cool", "no_cool"), at).await;
    quote(db, plain, "firm", "false", "false").await;
    let october = job(
        db,
        "plumbing_repair",
        ("leak", "leak"),
        "2026-10-20T17:00:00Z",
    )
    .await;
    quote(db, october, "diagnostic_visit", "false", "false").await;
    job(
        db,
        "plumbing_repair",
        ("leak", "leak"),
        "2026-11-20T10:00:00Z",
    )
    .await;
    let bank = question_bank().expect("bank");
    for (category, jobs) in [
        ("plumbing_repair", [silent, withdrawn]),
        ("hvac_repair", [ticked, visit]),
    ] {
        for job in jobs {
            record_question_set(db, job, category, bank.sets[category].version)
                .await
                .expect("intake set");
        }
    }
    Planted {
        no_quote: vec![silent, withdrawn],
        more_info: vec![ticked, visit],
    }
}

async fn app_conn(pool: &PgPool) -> sqlx::pool::PoolConnection<sqlx::Postgres> {
    let mut conn = pool.acquire().await.expect("connection");
    set_app_role(&mut conn).await.expect("SET ROLE laftly_app");
    conn
}

/// TD-OPS-16: the readers list the right IDs, and the latest facts row by `seq` gives the types.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ops_16_the_readers_list_no_quote_cards_and_more_info_quotes(pool: PgPool) {
    let planted = plant(&mut pool.acquire().await.expect("connection")).await;
    let mut conn = app_conn(&pool).await;
    let start: Timestamp = "2026-11-01T07:00:00Z".parse().expect("start");
    let end: Timestamp = "2026-12-01T07:00:00Z".parse().expect("end");
    let ids = intake_report_ids(&mut conn, (start, end), now())
        .await
        .expect("ids");
    let set = |v: &[Uuid]| v.iter().copied().collect::<BTreeSet<Uuid>>();
    assert_eq!(ids.no_quote_jobs.len(), 2);
    assert_eq!(set(&ids.no_quote_jobs), set(&planted.no_quote));
    let more: Vec<Uuid> = ids.more_info.iter().map(|q| q.job).collect();
    assert_eq!((more.len(), set(&more)), (2, set(&planted.more_info)));
    let facts = report_facts(&mut conn, &planted.no_quote)
        .await
        .expect("facts");
    let first = &facts[&planted.no_quote[0]];
    assert_eq!(
        (first.category.as_str(), first.job_types.clone()),
        ("plumbing_repair", vec!["leak".to_owned()])
    );
}

/// TD-OPS-16, D-4858: a card sent in the last hours of a month with no quote is counted in its own
/// month once its 24 hours are over, never dropped at the month edge.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ops_16_a_card_at_the_month_edge_counts_in_its_own_month(pool: PgPool) {
    let late = job(
        &mut pool.acquire().await.expect("connection"),
        "plumbing_repair",
        ("leak", "leak"),
        "2026-11-01T01:00:00Z",
    )
    .await;
    let mut conn = app_conn(&pool).await;
    let start: Timestamp = "2026-10-01T07:00:00Z".parse().expect("start");
    let end: Timestamp = "2026-11-01T07:00:00Z".parse().expect("end");
    let ids = intake_report_ids(&mut conn, (start, end), now())
        .await
        .expect("ids");
    assert_eq!(ids.no_quote_jobs, vec![late]);
}

/// TD-OPS-16: the page groups by category and question set and shows the latest golden run.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ops_16_the_page_groups_by_category_and_question_set(pool: PgPool) {
    plant(&mut pool.acquire().await.expect("connection")).await;
    let mut conn = app_conn(&pool).await;
    let html = intake_report_page(&mut conn, november(), 90, now())
        .await
        .expect("page");
    let bank = question_bank().expect("bank");
    let set = |c: &str| format!("Version {}", bank.sets[c].version);
    let plumbing = format!(
        "<tr><th scope=\"row\">Plumbing repair</th><td>{}</td><td>drain, leak</td><td>2</td><td>0</td></tr>",
        set("plumbing_repair")
    );
    let hvac = format!(
        "<tr><th scope=\"row\">Heating and cooling repair</th><td>{}</td><td>no_cool, no_heat</td><td>0</td><td>2</td></tr>",
        set("hvac_repair")
    );
    assert!(html.contains(&plumbing), "{html}");
    assert!(html.contains(&hvac), "{html}");
    assert!(html.contains("checked yet. The goal is 90%."), "{html}");
}

/// OPS-040, L-0381: both metrics belong to the selected set even after a new
/// bank is loaded. Old jobs without a selection remain a separate, unknown group.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn historical_sets_keep_their_own_counts(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    load_embedded(&mut db).await.expect("catalog");
    let at = "2026-11-05T17:00:00Z";
    let category = "plumbing_repair";
    let mut jobs = Vec::new();
    for (version, kind) in [(Some(17), "leak"), (Some(18), "drain"), (None, "other")] {
        for more in [false, true] {
            let id = job(&mut db, category, ("leak,drain,other", kind), at).await;
            if more {
                quote(&mut db, id, "firm", "true", "false").await;
            }
            if let Some(v) = version {
                record_question_set(&mut db, id, category, v)
                    .await
                    .expect("first selection");
                jobs.push(id);
            }
        }
    }
    set_app_role(&mut db).await.expect("app");
    let before = intake_report_page(&mut db, november(), 90, now())
        .await
        .expect("page");
    for (label, kind) in [
        ("Version 17", "leak"),
        ("Version 18", "drain"),
        ("Unknown", "other"),
    ] {
        let row = format!(
            r#"<tr><th scope="row">Plumbing repair</th><td>{label}</td><td>{kind}</td><td>1</td><td>1</td></tr>"#
        );
        assert!(before.contains(&row), "{before}");
    }
    for id in jobs {
        record_question_set(&mut db, id, category, 19)
            .await
            .expect("replay with a later bank");
    }
    let after = intake_report_page(&mut db, november(), 90, now())
        .await
        .expect("page");
    assert_eq!(after, before);
}

/// TD-OPS-16, D-493: the latest stored run's share is shown against the target, not an older one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_ops_16_the_latest_golden_share_is_shown_against_the_target(pool: PgPool) {
    let mut seed_conn = pool.acquire().await.expect("connection");
    for (version, right, at) in [
        ("v-old", "50", "2026-11-01T10:00:00Z"),
        ("v-new", "93", "2026-11-10T10:00:00Z"),
    ] {
        seed(
            &mut seed_conn,
            "INSERT INTO intake.golden_result (catalog_version, rows_total, rows_right, ran_at)
             VALUES ($1, 100, $2::int, $3::timestamptz)",
            &[version, right, at],
        )
        .await;
    }
    let mut conn = app_conn(&pool).await;
    let met = intake_report_page(&mut conn, november(), 90, now())
        .await
        .expect("page");
    assert!(
        met.contains("93% of the sample requests") && met.contains("93 of 100"),
        "{met}"
    );
    assert!(
        met.contains("The goal is 90%.") && met.contains("That's on target."),
        "{met}"
    );
    assert!(!met.contains("50%"), "{met}");
    let below = intake_report_page(&mut conn, november(), 95, now())
        .await
        .expect("page");
    assert!(below.contains("That's short of the goal."), "{below}");
}

/// OPS-040: the target is a setting, 90 when unset, refused by name outside 1 to 100.
#[test]
fn the_golden_target_is_a_typed_setting() {
    let parse = |v: Option<&str>| {
        let mut pairs = vec![
            ("LAFTLY_APP_ENV".to_owned(), "dev".to_owned()),
            (
                "LAFTLY_DATABASE_URL".to_owned(),
                "postgres://fake@localhost/fake".to_owned(),
            ),
        ];
        pairs.extend(v.map(|d| ("LAFTLY_GOLDEN_TARGET_PERCENT".to_owned(), d.to_owned())));
        Settings::from_pairs(pairs)
    };
    assert_eq!(parse(None).expect("default").golden_target_percent(), 90);
    assert_eq!(DEFAULT_GOLDEN_TARGET_PERCENT, 90);
    assert_eq!(parse(Some("85")).expect("85").golden_target_percent(), 85);
    for bad in ["0", "101", "abc"] {
        let err = parse(Some(bad)).expect_err(bad).to_string();
        assert!(err.contains("LAFTLY_GOLDEN_TARGET_PERCENT"), "{err}");
    }
}

fn form(amount: &str) -> ExpenseForm {
    ExpenseForm {
        viewed_month: None,
        submission_id: Uuid::new_v4().to_string(),
        spent_on: "2026-11-04".to_owned(),
        vendor: "Fake Hosting Co".to_owned(),
        amount: amount.to_owned(),
        category: "Software".to_owned(),
        note: "Fake monthly plan".to_owned(),
    }
}

async fn expenses(pool: &PgPool) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM payments.expense")
        .fetch_one(pool)
        .await
        .expect("count")
}

/// FEE-046, FEE-028: a good entry is stored and shown with the four lines; no ledger row.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn fee_046_the_expense_post_stores_and_the_page_shows_it(pool: PgPool) {
    let answer = post_expense(
        &pool,
        Uuid::from_u128(988),
        &form("$1,234.5"),
        (860, "fake-csrf"),
        now(),
    )
    .await
    .expect("post");
    assert_eq!(
        answer,
        ExpenseAnswer::Added(format!("{OWNER_MONEY_ROUTE}?month=2026-11"))
    );
    let html = money_view_page(&pool, november(), 860, "fake-csrf")
        .await
        .expect("page");
    for want in [
        "Money, November 2026",
        "Fake Hosting Co",
        "$1234.50",
        "<dt>Left after tax and expenses</dt><dd>-$1234.50</dd>",
        "fake-csrf",
    ] {
        assert!(html.contains(want), "{want}: {html}");
    }
    let ledger: i64 = sqlx::query_scalar("SELECT count(*) FROM payments.ledger_entry")
        .fetch_one(&pool)
        .await
        .expect("ledger");
    assert_eq!((expenses(&pool).await, ledger), (1, 0));
    let csv = money_view_csv_file(&pool, november(), 860)
        .await
        .expect("csv");
    assert!(
        csv.starts_with(CSV_HEADER) && csv.contains("Fake Hosting Co"),
        "{csv}"
    );
}

/// FEE-046: a bad amount or a future date stores nothing and shows the field's error, values kept.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn fee_046_a_bad_entry_is_refused_with_its_error(pool: PgPool) {
    let ExpenseAnswer::Refused(html) = post_expense(
        &pool,
        Uuid::from_u128(988),
        &form("12.345"),
        (860, "t"),
        now(),
    )
    .await
    .expect("post") else {
        panic!("a bad amount was stored");
    };
    assert!(
        html.contains("id=\"error-summary\"") && html.contains("href=\"#amount\""),
        "{html}"
    );
    assert!(html.contains("value=\"Fake Hosting Co\""), "{html}");
    let mut late = form("10");
    late.spent_on = "2026-11-21".to_owned();
    let answer = post_expense(&pool, Uuid::from_u128(988), &late, (860, "t"), now())
        .await
        .expect("post");
    assert!(matches!(answer, ExpenseAnswer::Refused(ref h) if h.contains("href=\"#spent_on\"")));
    assert_eq!(expenses(&pool).await, 0);
}

/// FEE-046, L-0398: malformed dollar and thousands separators stay visible
/// for correction. None may become an expense at a different amount.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn fee_046_rejects_malformed_grouping_before_storing_an_expense(pool: PgPool) {
    for amount in ["1,2", "$$40", "$1,,200", "40,", "1.2,3", "1234,00"] {
        let answer = post_expense(
            &pool,
            Uuid::from_u128(988),
            &form(amount),
            (860, "t"),
            now(),
        )
        .await
        .expect("post");
        let ExpenseAnswer::Refused(html) = answer else {
            panic!("accepted malformed amount {amount}");
        };
        assert!(html.contains("href=\"#amount\""));
        assert!(html.contains(&format!("value=\"{amount}\"")));
    }
    assert_eq!(expenses(&pool).await, 0);
    let fixed = post_expense(
        &pool,
        Uuid::from_u128(988),
        &form("$1,000,000.00"),
        (860, "t"),
        now(),
    )
    .await
    .expect("corrected post");
    assert!(matches!(fixed, ExpenseAnswer::Added(_)));
    assert_eq!(expenses(&pool).await, 1);
    let amount: i64 = sqlx::query_scalar("SELECT amount_cents FROM payments.expense")
        .fetch_one(&pool)
        .await
        .expect("stored cents");
    assert_eq!(amount, 100_000_000);
}

/// L-0403: the displayed ledger month is independent of the date being entered.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn expense_validation_keeps_the_selected_month_until_success(pool: PgPool) {
    let owner = Uuid::from_u128(988);
    let basis = (860, "fake-csrf");
    let mut prior = form("9");
    prior.spent_on = "2026-10-03".to_owned();
    prior.vendor = "Fake October Vendor".to_owned();
    post_expense(&pool, owner, &prior, basis, now())
        .await
        .expect("seed");
    let mut entry = form("1.234");
    entry.viewed_month = Some("2026-10".to_owned());
    let answer = post_expense(&pool, owner, &entry, basis, now())
        .await
        .expect("bad amount");
    let ExpenseAnswer::Refused(html) = answer else {
        panic!("invalid amount accepted");
    };
    assert!(html.contains("Money, October 2026"));
    assert!(html.contains("<td>Fake October Vendor</td>"));
    assert!(html.contains(r#"name="viewed_month" value="2026-10""#));
    assert!(html.contains(r#"value="2026-11-04""#));
    assert!(html.contains(r#"value="1.234""#));
    assert!(html.contains(&entry.submission_id));
    assert_eq!(expenses(&pool).await, 1);
    entry.amount = "1.23".to_owned();
    let answer = post_expense(&pool, owner, &entry, basis, now())
        .await
        .expect("corrected");
    assert_eq!(
        answer,
        ExpenseAnswer::Added(format!("{OWNER_MONEY_ROUTE}?month=2026-11"))
    );
    assert_eq!(expenses(&pool).await, 2);
}

/// Legacy or unreadable month selectors use the current Arizona month on refusal.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn expense_validation_falls_back_for_an_unusable_month(pool: PgPool) {
    for month in [None, Some("bad"), Some("1999-12")] {
        let mut bad = form("abc");
        bad.viewed_month = month.map(str::to_owned);
        let answer = post_expense(&pool, Uuid::from_u128(988), &bad, (860, "t"), now())
            .await
            .expect("bad amount");
        assert!(matches!(answer, ExpenseAnswer::Refused(h) if h.contains("Money, November 2026")));
    }
    assert_eq!(expenses(&pool).await, 0);
}

/// FEE-046, L-0400. Combining a credit and refund can reach the smallest
/// signed balance without any individual entry exceeding the ledger limit.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn money_page_displays_the_minimum_signed_balance(pool: PgPool) {
    sqlx::query(
        "INSERT INTO payments.ledger_entry \
         (kind, business_id, job_id, amount_cents, stripe_id, idempotency_key, recorded_at) VALUES \
         ('credit', $1, NULL, 1, NULL, 'fake.credit', $2), \
         ('refund', $1, $3, $4, 're_FakeMax', 'fake.refund', $2)",
    )
    .bind(Uuid::new_v4())
    .bind(jiff_sqlx::Timestamp::from(now()))
    .bind(Uuid::new_v4())
    .bind(i64::MAX)
    .execute(&pool)
    .await
    .expect("ledger");
    let html = money_view_page(&pool, november(), 860, "fake-csrf")
        .await
        .expect("page");
    for label in ["Collected", "Left after tax and expenses"] {
        let line = format!("<dt>{label}</dt><dd>-$92233720368547758.08</dd>");
        assert!(html.contains(&line), "{html}");
    }
}

/// OPS-040, L-0373, L-0379 (D-7660): the report takes the same statements for 1 category as for
/// every category of the catalog, each named; a category the catalog does not hold shows its code.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l0373_the_report_takes_a_fixed_number_of_statements(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    load_embedded(&mut db).await.expect("catalog");
    let sql = "SELECT code, name FROM catalog.category ORDER BY code";
    let mut kinds: Vec<(String, String)> = sqlx::query_as(sql)
        .fetch_all(&mut *db)
        .await
        .expect("categories");
    assert!(kinds.len() > 25);
    kinds.push(("fake_gone_trade".to_owned(), "fake_gone_trade".to_owned()));
    kinds.sort();
    let at = "2026-11-05T17:00:00Z";
    let mut counted = Vec::new();
    for (from, to) in [(0, 1), (1, kinds.len())] {
        for (code, _) in &kinds[from..to] {
            job(&mut db, code, ("fake", "fake"), at).await;
        }
        let one = one_connection(&pool).await;
        let mut conn = one.acquire().await.expect("one");
        let html = intake_report_page(&mut conn, november(), 90, now()).await;
        let html = html.expect("page");
        drop(conn);
        counted.push(executed(&one, "%").await);
        let mut rest = html.as_str();
        for (code, name) in &kinds[..to] {
            let row = format!("<tr><th scope=\"row\">{name}</th>");
            let found = rest.find(&row);
            rest = &rest[found.unwrap_or_else(|| panic!("{code} in order: {html}"))..];
        }
    }
    assert_eq!(
        counted[0], counted[1],
        "statements for 1 and every category"
    );
}
