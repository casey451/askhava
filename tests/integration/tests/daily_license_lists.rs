//! The worker's daily ROC and city license lists (TD-LIC-28: LIC-006, LIC-007, LIC-008, LIC-010,
//! LIC-039, CARD-015; T371, D-2704, D-2711, D-942).
//!
//! The `licensing.daily_lists` task runs through `run_daily_list` on an advanced clock over the
//! `file://` license source (`LicenseLists`) reading fixture lists named `roc` and `city` (D-2954),
//! with the active businesses from `businesses::api::active_license_numbers`, as the worker wires
//! them. Proves: the day's lists are recorded once and a re-run adds nothing; a list missing for
//! 12 hours raises the listed alert once, on the hourly re-run in the hour it falls due, and the
//! push alert once at 24 hours; while it fails each active business gets one lookup a day, at
//! least the throttle apart, never more than the batch cap a run, the rest on the next runs; a
//! list never recorded carries its failure start in the payload; the next good list ends the
//! failure; a start-up seed never clobbers a failing chain and restarts a dead one; lookups that
//! hang never lose the next run, the alerts or the cursor (D-3416); a list fetched before the run
//! hour is the previous day's. Fake data only: invented license numbers, no names, phones or
//! addresses.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use jiff::{SignedDuration, Timestamp};
use laftly_adapters::api::{AdapterError, LicenseLists, LicenseSource};
use laftly_businesses::api::{active_license_numbers, create, run_active_check};
use laftly_core::api::{
    Claimed, DEFAULT_MAX_ATTEMPTS, Lease, Outcome, SettingsError, WorkerId, claim, fail, finish,
};
use laftly_licensing::api::{
    ACTIVE_CHECK_KIND, ActiveLicenses, CITY_HEADER, DAILY_LISTS_KIND, DailyList, DailyListSettings,
    FailureLimits, ImportError, LIST_HOUR_KEY, LIST_RETRY_KEY, LOOKUP_BATCH_KEY, ListFailureAlert,
    ListRun, ROC_HEADER, check_license, latest_check_active, next_slot, run_daily_list,
    schedule_daily_lists,
};
use serde_json::json;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// The numbers of the three active businesses and of one still pending.
const ACTIVE: [&str; 3] = ["ROC937101", "ROC937102", "ROC937103"];
const PENDING: &str = "ROC937104";

/// The composition's active businesses, as `server` wires them.
struct Active;

impl ActiveLicenses for Active {
    async fn active_after(
        &self,
        conn: &mut PgConnection,
        after: Option<Uuid>,
        limit: u32,
    ) -> Result<Vec<(Uuid, String)>, ImportError> {
        let found = active_license_numbers(conn, after, limit).await;
        found.map_err(|_| ImportError::Database)
    }
}

/// The run's settings: a batch of 2 and a 100 ms throttle, the rest the defaults.
fn settings() -> DailyListSettings {
    let limits = FailureLimits {
        lookup_spacing: SignedDuration::from_millis(100),
        ..FailureLimits::default()
    };
    DailyListSettings {
        batch: 2,
        limits,
        ..DailyListSettings::default()
    }
}

fn at(s: &str) -> Timestamp {
    s.parse().expect("fake time")
}

fn hour(start: Timestamp, n: i64) -> Timestamp {
    start + SignedDuration::from_hours(n)
}

/// A fixture folder holding the ROC and city lists and a lookup answer per number (Suspended).
fn fixtures() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("t371-{}-{n}", std::process::id()));
    std::fs::create_dir_all(dir.join("lookup")).expect("fixture dir");
    let mut roc = format!("{ROC_HEADER}\n");
    for number in ACTIVE.iter().chain([&PENDING]) {
        roc.push_str(&format!("{number},R-11,Active,2015-01-01\n"));
        let answer = format!("{ROC_HEADER}\n{number},R-11,Suspended,\n");
        std::fs::write(dir.join("lookup").join(number), answer).expect("lookup fixture");
    }
    std::fs::write(dir.join("roc.keep"), &roc).expect("roc copy");
    std::fs::write(dir.join("roc"), roc).expect("roc fixture");
    let city = format!("{CITY_HEADER}\nCL-1001,Fake Pools,,,2019-01-01\nCL-1002,Fake Vents,,,\n");
    std::fs::write(dir.join("city"), city).expect("city fixture");
    dir
}

fn source(dir: &std::path::Path) -> LicenseLists {
    LicenseLists::new(&format!("file://{}", dir.display())).expect("file source")
}

/// Claims every list run due at `now`, runs it and finishes it, as the worker does; by list.
async fn run_due(pool: &PgPool, source: &LicenseLists, now: Timestamp) -> Vec<ListRun> {
    let owner = WorkerId::new(pool).await.expect("owner");
    let tasks = claim(pool, owner, now, Lease::WORKER.length, 10).await;
    let mut runs = Vec::new();
    for task in tasks.expect("claim") {
        assert_eq!(task.kind, DAILY_LISTS_KIND);
        let run = run_daily_list(pool, (source, &Active), &task, (now, settings())).await;
        runs.push(run.expect("run"));
        assert!(finish(pool, owner, &task, now).await.expect("finish"));
    }
    runs.sort_by_key(|run| run.list.name());
    runs
}

fn of(runs: &[ListRun], list: DailyList) -> Option<&ListRun> {
    runs.iter().find(|run| run.list == list)
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(pool)
        .await
        .expect("count")
}

/// Seeds the runs before 6 a.m. Arizona time on November 2 and records both lists at 6 a.m.
async fn first_day(pool: &PgPool, source: &LicenseLists) -> Timestamp {
    let mut conn = pool.acquire().await.expect("connection");
    for _ in 0..2 {
        let seeded = schedule_daily_lists(&mut conn, at("2026-11-02T12:00:00Z"), settings()).await;
        seeded.expect("seeded");
    }
    let six = at("2026-11-02T13:00:00Z");
    assert!(
        run_due(pool, source, six - SignedDuration::from_mins(1))
            .await
            .is_empty()
    );
    let runs = run_due(pool, source, six).await;
    assert_eq!(runs.len(), 2, "one run per list, seeded once");
    six
}

/// One business bound to `number` on the recorded ROC list, made active unless `pending`.
async fn bound(pool: &PgPool, number: &str, pending: bool, now: Timestamp) -> Uuid {
    let mut conn = pool.acquire().await.expect("connection");
    let id = create(&mut conn, false, now).await.expect("business");
    check_license(&mut conn, id, number).await.expect("checked");
    if !pending {
        sqlx::query("UPDATE businesses.business SET status = 'active' WHERE id = $1")
            .bind(id)
            .execute(&mut *conn)
            .await
            .expect("active");
    }
    id
}

/// TD-LIC-28: the day's ROC and city lists are recorded once, the next run is the next day's at
/// the run hour, and a second run for the same list date records nothing new.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_lic_28_the_days_lists_are_recorded_once(pool: PgPool) {
    let dir = fixtures();
    let lists = source(&dir);
    let six = first_day(&pool, &lists).await;
    let rows = "SELECT count(*) FROM licensing.agency_record";
    let (imports, recorded) = (
        count(&pool, "SELECT count(*) FROM licensing.list_import").await,
        count(&pool, rows).await,
    );
    assert_eq!((imports, recorded), (2, 4));
    let rerun = Claimed {
        id: 0,
        kind: DAILY_LISTS_KIND.to_owned(),
        payload: json!({"list": "roc"}),
        attempts: 1,
    };
    let later = hour(six, 3);
    let run = run_daily_list(&pool, (&lists, &Active), &rerun, (later, settings())).await;
    let run = run.expect("re-run");
    assert!(run.recorded.expect("recorded before").already_imported);
    assert_eq!(run.next_run, at("2026-11-03T13:00:00Z"));
    assert_eq!(count(&pool, rows).await, 4, "a re-run adds nothing");
    let queued = "SELECT count(*) FROM core.task WHERE kind = 'licensing.daily_lists' \
                  AND done_at IS NULL AND run_at = '2026-11-03T13:00:00Z'";
    assert_eq!(
        count(&pool, queued).await,
        2,
        "tomorrow's run once per list"
    );
}

/// Runs the hourly re-runs from `start` for `hours` hours; returns the ROC runs.
async fn hourly(pool: &PgPool, lists: &LicenseLists, start: Timestamp, hours: i64) -> Vec<ListRun> {
    let mut roc = Vec::new();
    for n in 0..hours {
        let now = hour(start, n);
        let began = Instant::now();
        let runs = run_due(pool, lists, now).await;
        let run = of(&runs, DailyList::Roc)
            .expect("the failing list runs every hour")
            .clone();
        assert!(run.recorded.is_none() && run.next_run == hour(now, 1));
        assert!(run.lookups <= 2, "never more than the batch cap a run");
        if run.lookups == 2 {
            let took = SignedDuration::try_from(began.elapsed()).expect("elapsed");
            assert!(took >= SignedDuration::from_millis(100), "the throttle");
        }
        roc.push(run);
    }
    roc
}

/// TD-LIC-28: a ROC list missing from 6 a.m. raises the listed alert once at 12 hours, in that
/// hour's re-run, and the push alert once at 24; each active business is looked up once a day in
/// capped, throttled batches and its status follows; the next good list ends the failure.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_lic_28_a_missing_list_alerts_once_and_looks_up_in_capped_batches(pool: PgPool) {
    let dir = fixtures();
    let lists = source(&dir);
    let six = first_day(&pool, &lists).await;
    let mut ids = Vec::new();
    for number in ACTIVE {
        ids.push(bound(&pool, number, false, six).await);
    }
    bound(&pool, PENDING, true, six).await;
    std::fs::remove_file(dir.join("roc")).expect("the list goes missing");
    let failing = hour(six, 24);
    let roc = hourly(&pool, &lists, failing, 25).await;
    let lookups: Vec<usize> = roc.iter().map(|run| run.lookups).collect();
    let mut want = vec![0; 25];
    (want[0], want[1], want[18], want[19]) = (2, 1, 2, 1);
    assert_eq!(
        lookups, want,
        "each active business once an Arizona day, the rest next run"
    );
    let raised: Vec<(usize, Vec<ListFailureAlert>)> = roc
        .iter()
        .enumerate()
        .filter(|(_, run)| !run.alerts.is_empty())
        .map(|(n, run)| (n, run.alerts.clone()))
        .collect();
    let (listed, still) = (ListFailureAlert::Listed, ListFailureAlert::StillFailing);
    assert_eq!(raised, [(12, vec![listed]), (24, vec![still])]);
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind LIKE 'licensing.list_%' \
                  AND severity = 'normal'";
    assert_eq!(count(&pool, alerts).await, 2, "each alert once, never high");
    let mut conn = pool.acquire().await.expect("connection");
    for id in ids {
        let active = latest_check_active(&mut conn, id).await.expect("check");
        assert_eq!(
            active,
            Some(false),
            "the lookup updated the verified status"
        );
    }
    assert_good_list_ends_the_failure(&pool, &lists, &dir, hour(failing, 25)).await;
}

/// The list is back at `now`: recorded, no alert, the next run daily; a miss the next morning
/// starts a new failure, whose listed alert waits 12 hours again.
async fn assert_good_list_ends_the_failure(
    pool: &PgPool,
    lists: &LicenseLists,
    dir: &std::path::Path,
    now: Timestamp,
) {
    std::fs::copy(dir.join("roc.keep"), dir.join("roc")).expect("the list is back");
    let runs = run_due(pool, lists, now).await;
    let run = of(&runs, DailyList::Roc).expect("the hourly re-run");
    assert!(!run.recorded.expect("recorded").already_imported);
    assert!(run.alerts.is_empty() && run.lookups == 0);
    let next = at("2026-11-05T13:00:00Z");
    assert_eq!(run.next_run, next, "daily again");
    std::fs::remove_file(dir.join("roc")).expect("missing again");
    let roc = hourly(pool, lists, next, 13).await;
    let raised: Vec<usize> = (0..13).filter(|&n| !roc[n].alerts.is_empty()).collect();
    assert_eq!(raised, [12], "a new failure counts from its own start");
    assert_eq!(roc[12].alerts, [ListFailureAlert::Listed]);
}

/// TD-LIC-28: a list never recorded carries its failure start in the payload: the listed alert
/// once at 12 hours, the push alert once at 24, and the recorded ROC list runs daily meanwhile; a
/// start-up seed every hour (a deploy) never lands on the chain's slots or drops its state (D-3416).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_lic_28_a_list_never_recorded_alerts_from_its_first_failure(pool: PgPool) {
    let dir = fixtures();
    std::fs::remove_file(dir.join("city")).expect("no city list yet");
    let lists = source(&dir);
    let mut conn = pool.acquire().await.expect("connection");
    let six = at("2026-11-02T13:00:00Z");
    schedule_daily_lists(&mut conn, hour(six, -1), settings())
        .await
        .expect("seeded");
    let mut raised = Vec::new();
    let mut roc_runs = 0;
    for n in 0..=24 {
        let deploy = schedule_daily_lists(&mut conn, hour(six, n), settings()).await;
        deploy.expect("a start-up seed beside the live chains");
        let runs = run_due(&pool, &lists, hour(six, n)).await;
        let city = of(&runs, DailyList::City).expect("the failing list runs every hour");
        assert!(
            city.recorded.is_none() && city.lookups == 0,
            "no city lookups"
        );
        if !city.alerts.is_empty() {
            raised.push((n, city.alerts.clone()));
        }
        roc_runs += usize::from(of(&runs, DailyList::Roc).is_some());
    }
    let (listed, still) = (ListFailureAlert::Listed, ListFailureAlert::StillFailing);
    assert_eq!(raised, [(12, vec![listed]), (24, vec![still])]);
    assert_eq!(roc_runs, 2, "the good list runs once a day");
}

/// L-1977: fractional times keep their nanoseconds when selecting the next retry slot, and exact
/// boundaries stay strictly future.
#[test]
fn l_1977_next_slot_keeps_fractional_nanoseconds() {
    let hours = SignedDuration::from_hours(1);
    let cases = [
        ("2026-11-02T11:59:59.5Z", "2026-11-02T12:00:00Z"),
        ("2026-11-02T12:00:00Z", "2026-11-02T13:00:00Z"),
        ("2026-11-02T12:59:59.5Z", "2026-11-02T13:00:00Z"),
        ("2026-11-02T13:00:00Z", "2026-11-02T14:00:00Z"),
        ("2026-11-02T13:00:00.000000001Z", "2026-11-02T14:00:00Z"),
    ];
    for (now, want) in cases {
        assert_eq!(next_slot(at(now), 6, hours), Some(at(want)), "now = {now}");
    }
}

/// TD-LIC-28: the run hour, the re-run cadence and the batch cap are settings, each refused by key
/// out of range; an empty or unknown key keeps the defaults.
#[test]
fn td_lic_28_the_run_settings_are_read_by_key() {
    let pairs = |list: &[(&str, &str)]| -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    };
    let read = |list: &[(&str, &str)]| DailyListSettings::from_pairs(pairs(list));
    let empty = [(LIST_HOUR_KEY, " "), ("LAFTLY_OTHER", "1")];
    assert_eq!(read(&empty), Ok(DailyListSettings::default()));
    let set = read(&[
        (LIST_HOUR_KEY, "5"),
        (LIST_RETRY_KEY, "30"),
        (LOOKUP_BATCH_KEY, "9"),
    ]);
    let set = set.expect("in range");
    assert_eq!(set.run_hour, 5);
    assert_eq!(set.retry_every, SignedDuration::from_mins(30));
    assert_eq!(set.batch, 9);
    for (key, bad) in [
        (LIST_HOUR_KEY, "24"),
        (LIST_RETRY_KEY, "4"),
        (LOOKUP_BATCH_KEY, "0"),
    ] {
        assert_eq!(read(&[(key, bad)]), Err(SettingsError::Invalid(key)));
    }
    assert_eq!(
        read(&[(LIST_RETRY_KEY, "soon")]),
        Err(SettingsError::Invalid(LIST_RETRY_KEY))
    );
}

/// LIC-039, L-1974: a retry that does not divide the day would break the one grid at midnight, so it
/// is refused; each accepted one gives slots a whole retry apart across midnight.
#[test]
fn a_retry_that_does_not_divide_the_day_is_refused() {
    let read = |minutes: i64| {
        let pair = (LIST_RETRY_KEY.to_owned(), minutes.to_string());
        DailyListSettings::from_pairs([pair])
    };
    for bad in [7, 11, 50, 500, 700] {
        assert_eq!(read(bad), Err(SettingsError::Invalid(LIST_RETRY_KEY)));
    }
    for good in [5, 45, 60, 480, 720] {
        let every = read(good).expect("divides the day").retry_every;
        let mut slot = at("2026-11-03T06:59:00Z");
        slot = next_slot(slot, 6, every).expect("slot");
        for _ in 0..3 {
            let next = next_slot(slot, 6, every).expect("slot");
            assert_eq!(next.duration_since(slot), every, "{good}");
            slot = next;
        }
    }
}

/// TD-LIC-28: a list with a changed header is a failing list; a retried run (same payload, its next
/// slot already queued) raises nothing twice; a payload naming no list is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_lic_28_a_refused_list_fails_and_a_retry_raises_nothing_twice(pool: PgPool) {
    let dir = fixtures();
    std::fs::write(dir.join("roc"), "number,kind\nROC937101,R-11\n").expect("changed layout");
    let lists = source(&dir);
    let now = at("2026-11-03T01:00:00Z");
    let task = |payload| Claimed {
        id: 0,
        kind: DAILY_LISTS_KIND.to_owned(),
        payload,
        attempts: 1,
    };
    let failing = task(json!({
        "list": "roc",
        "failing_since": "2026-11-02T13:00:00Z",
        "last_run": "2026-11-03T00:00:00Z",
    }));
    let mut alerts = Vec::new();
    for _ in 0..2 {
        let run = run_daily_list(&pool, (&lists, &Active), &failing, (now, settings())).await;
        let run = run.expect("a failing list is not a handler error");
        assert!(run.recorded.is_none());
        alerts.push(run.alerts);
    }
    assert_eq!(alerts, [vec![ListFailureAlert::Listed], vec![]]);
    let nothing = task(json!({"list": "state"}));
    let refused = run_daily_list(&pool, (&lists, &Active), &nothing, (now, settings())).await;
    assert!(refused.is_err(), "no such list");
    assert_eq!(
        count(&pool, "SELECT count(*) FROM licensing.list_import").await,
        0
    );
}

/// A license source whose lists come from the fixtures but whose live lookups never answer.
struct Hanging(LicenseLists);

impl LicenseSource for Hanging {
    async fn fetch_daily_list(&self, list: &str) -> Result<Vec<u8>, AdapterError> {
        self.0.fetch_daily_list(list).await
    }

    async fn lookup_license(&self, _number: &str) -> Result<Vec<u8>, AdapterError> {
        std::future::pending().await
    }
}

/// The queued ROC run due at `run_at`, as the worker would claim it.
async fn queued_roc(pool: &PgPool, run_at: Timestamp) -> Claimed {
    let payload: serde_json::Value = sqlx::query_scalar(
        "SELECT payload FROM core.task WHERE kind = 'licensing.daily_lists' AND done_at IS NULL \
         AND payload->>'list' = 'roc' AND run_at = $1::text::timestamptz",
    )
    .bind(run_at.to_string())
    .fetch_one(pool)
    .await
    .expect("the next ROC run is queued");
    Claimed {
        id: 0,
        kind: DAILY_LISTS_KIND.to_owned(),
        payload,
        attempts: 1,
    }
}

/// L-1985: after a successful import, checking another page must use only the database.
struct Offline;

impl LicenseSource for Offline {
    async fn fetch_daily_list(&self, _: &str) -> Result<Vec<u8>, AdapterError> {
        panic!("an imported list needs no second download")
    }

    async fn lookup_license(&self, _: &str) -> Result<Vec<u8>, AdapterError> {
        panic!("a recorded list needs no live fallback")
    }
}

async fn active_checks(pool: &PgPool, day: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(DISTINCT business_id) FROM licensing.license_check
         WHERE list_date = $1::text::date AND status = 'active'",
    )
    .bind(day)
    .fetch_one(pool)
    .await
    .expect("daily checks")
}

/// TD-LIC-28, LIC-007, LIC-039: with no budget one business is checked a run (L-1989); resume at the
/// second and third even when the source is down. A delayed copy of the same task on the next day must download a fresh list.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn recorded_roc_checks_resume_offline_until_rollover(pool: PgPool) {
    let lists = source(&fixtures());
    let six = first_day(&pool, &lists).await;
    for number in ACTIVE {
        bound(&pool, number, false, six).await;
    }
    let now = hour(six, 24);
    let start = queued_roc(&pool, now).await;
    let one_page = DailyListSettings {
        sweep_budget: SignedDuration::ZERO,
        ..settings()
    };
    let first = run_daily_list(&pool, (&lists, &Active), &start, (now, one_page))
        .await
        .expect("first check");
    assert_eq!(active_checks(&pool, "2026-11-03").await, 1);
    assert_eq!(first.next_run, hour(now, 1));
    let next = queued_roc(&pool, first.next_run).await;
    let offline = (&Offline, &Active);
    let second = run_daily_list(&pool, offline, &next, (first.next_run, one_page)).await;
    assert_eq!(second.expect("second check").next_run, hour(now, 2));
    assert_eq!(active_checks(&pool, "2026-11-03").await, 2);
    let next = queued_roc(&pool, hour(now, 2)).await;
    let done = run_daily_list(&pool, offline, &next, (hour(now, 2), one_page))
        .await
        .expect("local continuation");
    let stored = done.recorded.expect("existing ROC list");
    assert!(stored.already_imported);
    assert_eq!(stored.recorded, first.recorded.expect("import").recorded);
    assert_eq!(active_checks(&pool, "2026-11-03").await, 3);
    assert!(done.alerts.is_empty() && done.lookups == 0);
    assert_eq!(done.next_run, hour(now, 24));

    let fresh = run_daily_list(&pool, (&lists, &Active), &next, (done.next_run, settings()))
        .await
        .expect("new day");
    assert!(!fresh.recorded.expect("new import").already_imported);
    assert_eq!(active_checks(&pool, "2026-11-04").await, 3);
}

/// A license source whose list takes a while to come.
struct Slow(LicenseLists);

impl LicenseSource for Slow {
    async fn fetch_daily_list(&self, list: &str) -> Result<Vec<u8>, AdapterError> {
        tokio::time::sleep(std::time::Duration::from_millis(1_500)).await;
        self.0.fetch_daily_list(list).await
    }

    async fn lookup_license(&self, _: &str) -> Result<Vec<u8>, AdapterError> {
        panic!("a recorded list needs no live fallback")
    }
}

/// LIC-007, L-1989: the budget runs from the run's start, so a fetch that already spent it leaves one
/// check and a queued continuation, never a sweep the handler's timeout would cut.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_slow_fetch_counts_against_the_check_budget(pool: PgPool) {
    let lists = Slow(source(&fixtures()));
    let six = first_day(&pool, &lists.0).await;
    for number in ACTIVE {
        bound(&pool, number, false, six).await;
    }
    let now = hour(six, 24);
    let start = queued_roc(&pool, now).await;
    let budget = DailyListSettings {
        sweep_budget: SignedDuration::from_secs(1),
        ..settings()
    };
    let run = run_daily_list(&pool, (&lists, &Active), &start, (now, budget)).await;
    assert_eq!(run.expect("run").next_run, hour(now, 1));
    assert_eq!(active_checks(&pool, "2026-11-03").await, 1);
    let next = queued_roc(&pool, hour(now, 1)).await;
    assert!(next.payload["after"].is_string(), "the rest go on later");
}

/// LIC-007: a cursor without a matching import cannot skip businesses on a fresh download.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn missing_import_discards_the_check_cursor(pool: PgPool) {
    let lists = source(&fixtures());
    let six = first_day(&pool, &lists).await;
    let id = bound(&pool, ACTIVE[0], false, six).await;
    let now = hour(six, 24);
    let mut task = queued_roc(&pool, now).await;
    task.payload["after"] = json!(id);
    task.payload["swept_on"] = json!("2026-11-03");
    let run = run_daily_list(&pool, (&lists, &Active), &task, (now, settings()))
        .await
        .expect("download");
    assert!(!run.recorded.expect("new import").already_imported);
    let checks = "SELECT count(*) FROM licensing.license_check WHERE list_date = '2026-11-03'";
    assert_eq!(count(&pool, checks).await, 1);
}

/// TD-LIC-28, D-3416: lookups that hang past the handler's timeout lose nothing: the next run (with
/// the cursor past the batch) and the 12-hour alert are committed first; the retry raises nothing
/// and repeats no lookup; a run's lookups stop at its time budget.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_lic_28_hanging_lookups_never_lose_the_next_run_or_the_alerts(pool: PgPool) {
    let dir = fixtures();
    let lists = Hanging(source(&dir));
    let six = first_day(&pool, &lists.0).await;
    for number in ACTIVE {
        bound(&pool, number, false, six).await;
    }
    std::fs::remove_file(dir.join("roc")).expect("the list goes missing");
    let now = hour(six, 36);
    let task = Claimed {
        id: 0,
        kind: DAILY_LISTS_KIND.to_owned(),
        payload: json!({"list": "roc", "last_run": hour(six, 35).to_string()}),
        attempts: 1,
    };
    let run = run_daily_list(&pool, (&lists, &Active), &task, (now, settings()));
    let cut = tokio::time::timeout(std::time::Duration::from_secs(1), run).await;
    assert!(cut.is_err(), "the handler timed out in its lookups");
    let alerts = "SELECT count(*) FROM ops.alert WHERE kind = 'licensing.list_failing'";
    assert_eq!(
        count(&pool, alerts).await,
        1,
        "the 12-hour alert committed first"
    );
    let next = queued_roc(&pool, hour(now, 1)).await;
    assert!(
        next.payload["after"].is_string(),
        "the cursor is past the batch"
    );
    let budget = DailyListSettings {
        sweep_budget: SignedDuration::from_millis(300),
        ..settings()
    };
    let retry = run_daily_list(&pool, (&lists, &Active), &task, (now, budget)).await;
    let retry = retry.expect("the retry");
    assert!(
        retry.alerts.is_empty() && retry.lookups == 0,
        "nothing twice"
    );
    let later = (hour(now, 1), budget);
    let run = run_daily_list(&pool, (&lists, &Active), &next, later).await;
    let run = run.expect("lookups stop at the budget");
    assert_eq!((run.lookups, run.next_run), (0, hour(now, 2)));
    assert_eq!(count(&pool, alerts).await, 1);
}

/// Fixture lists whose first lookup needs a connection of its own from the run's pool and whose
/// second never answers.
struct Sharing(LicenseLists, PgPool, AtomicUsize);

impl LicenseSource for Sharing {
    async fn fetch_daily_list(&self, list: &str) -> Result<Vec<u8>, AdapterError> {
        self.0.fetch_daily_list(list).await
    }

    async fn lookup_license(&self, number: &str) -> Result<Vec<u8>, AdapterError> {
        if self.2.fetch_add(1, Ordering::SeqCst) > 0 {
            return std::future::pending().await;
        }
        let free = tokio::time::timeout(std::time::Duration::from_secs(1), self.1.acquire()).await;
        assert!(free.is_ok_and(|conn| conn.is_ok()), "the run holds none");
        self.0.lookup_license(number).await
    }
}

/// LIC-039, L-1995: the lookups hold no database connection while they wait, so a pool of one stays
/// free, and a run stopped at its budget still counts the lookup it finished.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn lookups_wait_without_a_connection_and_are_counted(pool: PgPool) {
    let dir = fixtures();
    let six = first_day(&pool, &source(&dir)).await;
    for number in ACTIVE {
        bound(&pool, number, false, six).await;
    }
    std::fs::remove_file(dir.join("roc")).expect("the list goes missing");
    let one = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("a pool of one");
    let lists = Sharing(source(&dir), one.clone(), AtomicUsize::new(0));
    let now = hour(six, 24);
    let task = queued_roc(&pool, now).await;
    let budget = DailyListSettings {
        sweep_budget: SignedDuration::from_secs(3),
        ..settings()
    };
    let run = run_daily_list(&one, (&lists, &Active), &task, (now, budget)).await;
    assert_eq!(run.expect("run").lookups, 1, "the finished one counts");
    let recorded = "SELECT count(*) FROM licensing.license_check WHERE status = 'inactive'";
    assert_eq!(count(&pool, recorded).await, 1);
}

/// TD-LIC-28, D-3416: a chain lost to a dead letter is seeded again at start-up (a live one is
/// not), and the seed's run, with no last run, raises the alert that fell due while it was lost.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_lic_28_a_dead_chain_is_seeded_again_and_alerts(pool: PgPool) {
    let dir = fixtures();
    let lists = source(&dir);
    let six = first_day(&pool, &lists).await;
    std::fs::remove_file(dir.join("roc")).expect("the list goes missing");
    let mut conn = pool.acquire().await.expect("connection");
    let tasks = "SELECT count(*) FROM core.task WHERE done_at IS NULL AND dead_at IS NULL";
    schedule_daily_lists(&mut conn, hour(six, 1), settings())
        .await
        .expect("seeded");
    assert_eq!(
        count(&pool, tasks).await,
        2,
        "the live chains are left alone"
    );
    sqlx::query("UPDATE core.task SET dead_at = now() WHERE done_at IS NULL")
        .execute(&pool)
        .await
        .expect("dead letters");
    schedule_daily_lists(&mut conn, hour(six, 40), settings())
        .await
        .expect("seeded again");
    assert_eq!(count(&pool, tasks).await, 2, "one new run per list");
    let runs = run_due(&pool, &lists, hour(six, 41)).await;
    let roc = of(&runs, DailyList::Roc).expect("the seeded run");
    assert_eq!(roc.alerts, [ListFailureAlert::Listed], "due at 36 hours");
}

/// TD-LIC-28, D-3416: a list that comes back between midnight and the run hour is recorded as the
/// previous day's, and the run hour's list is still recorded as its own day's.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_lic_28_a_list_back_before_the_run_hour_is_the_previous_days(pool: PgPool) {
    let dir = fixtures();
    let lists = source(&dir);
    let six = first_day(&pool, &lists).await;
    std::fs::remove_file(dir.join("roc")).expect("the list goes missing");
    hourly(&pool, &lists, hour(six, 24), 19).await;
    std::fs::copy(dir.join("roc.keep"), dir.join("roc")).expect("back at 1 a.m.");
    let one = run_due(&pool, &lists, hour(six, 43)).await;
    let back = of(&one, DailyList::Roc).expect("the hourly re-run");
    assert!(!back.recorded.as_ref().expect("recorded").already_imported);
    assert_eq!(back.next_run, hour(six, 48), "the run hour");
    let runs = run_due(&pool, &lists, hour(six, 48)).await;
    let today = of(&runs, DailyList::Roc).expect("the daily run");
    assert!(!today.recorded.as_ref().expect("recorded").already_imported);
    let days: String = sqlx::query_scalar(
        "SELECT string_agg(list_date::text, ',' ORDER BY list_date) FROM licensing.list_import \
         WHERE source = 'roc'",
    )
    .fetch_one(&pool)
    .await
    .expect("days");
    assert_eq!(days, "2026-11-02,2026-11-03,2026-11-04");
}

/// L-1988: the first business by ID rejects every new check. The others must still be visited.
async fn failed_business(pool: &PgPool, lists: &LicenseLists) -> (Timestamp, Uuid) {
    let six = first_day(pool, lists).await;
    for number in ACTIVE {
        bound(pool, number, false, six).await;
    }
    let first: Uuid = sqlx::query_scalar(
        "SELECT business_id FROM licensing.license_check ORDER BY business_id LIMIT 1",
    )
    .fetch_one(pool)
    .await
    .expect("first business");
    sqlx::raw_sql(
        "CREATE FUNCTION public.refuse_first() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
            IF NEW.business_id = (SELECT business_id FROM licensing.license_check
                                   ORDER BY business_id LIMIT 1) THEN
                RAISE EXCEPTION 'one check failed';
            END IF;
            RETURN NEW;
         END $$;
         CREATE TRIGGER refuse_first BEFORE INSERT ON licensing.license_check
           FOR EACH ROW EXECUTE FUNCTION public.refuse_first();",
    )
    .execute(pool)
    .await
    .expect("fault");
    let now = hour(six, 24);
    let start = queued_roc(pool, now).await;
    let runs = run_due(pool, lists, now).await;
    assert_eq!(
        of(&runs, DailyList::Roc).expect("roc").next_run,
        hour(now, 24)
    );
    run_daily_list(pool, (lists, &Active), &start, (now, settings()))
        .await
        .expect("replay");
    assert_eq!(active_checks(pool, "2026-11-03").await, 2);
    (now, first)
}

/// The only additional work due should be the failed business, identified by ID alone.
async fn retry_due(pool: &PgPool, owner: WorkerId, now: Timestamp, id: Uuid) -> Claimed {
    let mut tasks = claim(pool, owner, now, Lease::WORKER.length, 10)
        .await
        .expect("claim");
    assert_eq!(tasks.len(), 1);
    let task = tasks.pop().expect("retry");
    assert_eq!(task.kind, ACTIVE_CHECK_KIND);
    assert_eq!(task.payload, json!({"business": id}));
    task
}

/// L-1988: exhaust the isolated task. Without reseeding, tomorrow's daily chain survives
/// and checks the other businesses again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn active_check_exhaustion_keeps_the_daily_successor(pool: PgPool) {
    let lists = source(&fixtures());
    let (now, id) = failed_business(&pool, &lists).await;
    let owner = WorkerId::new(&pool).await.expect("worker");
    let mut due = now;
    for attempt in 1..=DEFAULT_MAX_ATTEMPTS {
        let task = retry_due(&pool, owner, due, id).await;
        let error = run_active_check(&pool, &task, due)
            .await
            .expect_err("persistent");
        let outcome = fail(&pool, owner, &task, due, error.0)
            .await
            .expect("failed");
        if attempt == DEFAULT_MAX_ATTEMPTS {
            assert_eq!(outcome, Outcome::Dead);
        } else {
            let Outcome::Retry(next) = outcome else {
                panic!("expected retry")
            };
            due = next;
        }
    }
    let pending = "SELECT count(*) FROM core.task WHERE kind = 'licensing.daily_lists'
                   AND payload->>'list' = 'roc' AND done_at IS NULL AND dead_at IS NULL";
    assert_eq!(count(&pool, pending).await, 1);
    let runs = run_due(&pool, &lists, hour(now, 24)).await;
    assert!(
        of(&runs, DailyList::Roc)
            .expect("tomorrow")
            .recorded
            .is_some()
    );
    assert_eq!(active_checks(&pool, "2026-11-04").await, 2);
    assert_eq!(count(&pool, pending).await, 1);
}

/// L-1988: the failed business catches up from the stored list exactly once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn active_check_recovers_once_without_refetch(pool: PgPool) {
    let (now, id) = failed_business(&pool, &source(&fixtures())).await;
    let owner = WorkerId::new(&pool).await.expect("worker");
    let task = retry_due(&pool, owner, now, id).await;
    sqlx::query("DROP TRIGGER refuse_first ON licensing.license_check")
        .execute(&pool)
        .await
        .expect("heal");
    for _ in 0..2 {
        run_active_check(&pool, &task, now).await.expect("retry");
    }
    let sql = "SELECT count(*) FROM licensing.license_check WHERE list_date = '2026-11-03'";
    assert_eq!(count(&pool, sql).await, 3);
    assert_eq!(active_checks(&pool, "2026-11-03").await, 3);
}

/// L-1988: even the first page read can fail. The next daily task already exists.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn active_page_failure_cannot_break_the_schedule(pool: PgPool) {
    struct BrokenPage;
    impl ActiveLicenses for BrokenPage {
        async fn active_after(
            &self,
            _: &mut PgConnection,
            _: Option<Uuid>,
            _: u32,
        ) -> Result<Vec<(Uuid, String)>, ImportError> {
            Err(ImportError::Database)
        }
    }

    let lists = source(&fixtures());
    let now = hour(first_day(&pool, &lists).await, 24);
    let start = queued_roc(&pool, now).await;
    let run = run_daily_list(&pool, (&lists, &BrokenPage), &start, (now, settings())).await;
    assert!(run.is_err());
    let next = queued_roc(&pool, hour(now, 24)).await;
    assert!(next.payload["after"].is_null());
    assert!(next.payload["failing_since"].is_null());
}

/// LIC-039, L-1981: a missing ROC list at 11 p.m. leaves one business for
/// midnight. Cover that tail first, then the whole earlier page exactly once.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn fallback_wraps_after_midnight_without_skipping_the_head(pool: PgPool) {
    let dir = fixtures();
    let lists = source(&dir);
    let six = first_day(&pool, &lists).await;
    let mut ids = Vec::new();
    for number in ACTIVE {
        ids.push(bound(&pool, number, false, six).await);
    }
    ids.sort_unstable();
    std::fs::remove_file(dir.join("roc")).expect("missing ROC list");
    let start = queued_roc(&pool, hour(six, 24)).await;
    let late = at("2026-11-04T06:00:00Z");
    let first = run_daily_list(&pool, (&lists, &Active), &start, (late, settings()))
        .await
        .expect("before midnight");
    assert_eq!(first.lookups, 2);
    let mut next = queued_roc(&pool, first.next_run).await;
    next.payload
        .as_object_mut()
        .expect("legacy")
        .remove("wrap_at");
    let midnight = hour(late, 1);
    for expected in [2, 0] {
        let run = run_daily_list(&pool, (&lists, &Active), &next, (midnight, settings()))
            .await
            .expect("midnight and replay");
        assert_eq!(run.lookups, expected);
    }
    let checked = fallback_checks(&pool).await;
    assert_eq!(checked, [ids[0], ids[2]], "the tail gets priority");
    for (n, expected) in [(1, 1), (2, 0)] {
        let now = hour(midnight, n);
        let task = queued_roc(&pool, now).await;
        let run = run_daily_list(&pool, (&lists, &Active), &task, (now, settings()))
            .await
            .expect("finish the head");
        assert_eq!(run.lookups, expected);
    }
    assert_eq!(fallback_checks(&pool).await, ids);
}

/// Every recorded lookup on the new Arizona day, including any duplicates.
async fn fallback_checks(pool: &PgPool) -> Vec<Uuid> {
    let seen = "SELECT business_id FROM licensing.license_check
                WHERE list_date = '2026-11-04' AND status = 'inactive' ORDER BY business_id";
    sqlx::query_scalar(seen).fetch_all(pool).await.expect("IDs")
}

/// L-2694: count active ID and check-history reads on this connection.
async fn page_reads(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar(
        "SELECT COALESCE(sum(generic_plans + custom_plans), 0)::bigint
         FROM pg_prepared_statements WHERE statement LIKE $1 OR statement LIKE $2",
    )
    .bind("SELECT id FROM businesses.business WHERE status%ORDER BY id LIMIT%")
    .bind("SELECT wanted.id%FROM licensing.license_check%")
    .fetch_one(db)
    .await
    .expect("page reads")
}

/// LIC-039, L-2694: the middle 128 active businesses have never been checked.
/// The caller stops between two matches on the same final page.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sparse_active_checks_resume_from_the_last_match(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let ids: Vec<_> = (1..=260).map(Uuid::from_u128).collect();
    sqlx::query(
        "INSERT INTO businesses.business (id, status, created_at, status_changed_at)
         SELECT id, CASE WHEN id = $2 THEN 'pending' ELSE 'active' END, now(), now()
         FROM unnest($1::uuid[]) AS businesses(id)",
    )
    .bind(&ids)
    .bind(ids[1])
    .execute(&mut *db)
    .await
    .expect("sparse businesses");
    sqlx::query(
        "INSERT INTO licensing.license_check
            (id, business_id, source, license_number, list_date, status, checked_at)
         SELECT check_id, business_id, 'roc', number, CURRENT_DATE, 'inactive', now()
         FROM unnest($1::uuid[], $2::uuid[], $3::text[]) AS checks(check_id, business_id, number)",
    )
    .bind(&ids[..5])
    .bind(&[ids[0], ids[1], ids[257], ids[257], ids[259]][..])
    .bind(&[ACTIVE[0], PENDING, "older", ACTIVE[1], ACTIVE[2]][..])
    .execute(&mut *db)
    .await
    .expect("tied check times");
    let empty = active_license_numbers(&mut db, None, 0)
        .await
        .expect("empty");
    assert!(empty.is_empty());
    assert_eq!(page_reads(&mut db).await, 0);
    let first = active_license_numbers(&mut db, None, 2)
        .await
        .expect("first");
    assert_eq!(
        first,
        [
            (ids[0], ACTIVE[0].to_owned()),
            (ids[257], ACTIVE[1].to_owned())
        ]
    );
    assert_eq!(page_reads(&mut db).await, 6, "two reads per 128 IDs");
    let next = active_license_numbers(&mut db, Some(ids[257]), 2)
        .await
        .expect("next");
    assert_eq!(next, [(ids[259], ACTIVE[2].to_owned())]);
    assert_eq!(page_reads(&mut db).await, 8);
}
