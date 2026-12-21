//! Leaving Ask Hava and the optional reason on a fresh database (TD-BIZ-32's leaving and reason
//! cases; BIZ-051, BIZ-054; D-446, D-463, D-491). Fake IDs, card IDs and wording only.
//!
//! A signed-in owner's business has a waiting pick on job A (her backup is quote 3), a waiting
//! pick on job B (no backup), two saved cards, a ledger row and an unused sign-in link. Leaving
//! without a fresh code changes nothing; with one it withdraws both quotes, moves pick A to the
//! backup, returns job B to Quotes ready, withdraws its quote on job C (past Confirm, so it cannot
//! come back if job C returns to Quotes ready), removes and detaches both cards, uses up the link,
//! ends the session and keeps the ledger row; a second, staying business keeps its card, session
//! and link. The reason is asked once with "Busy for a while"
//! first, on leaving or after the business's own pause past 14 days (never a pause by a rule), and
//! the answer changes nothing else.

use std::path::Path;
use std::sync::Mutex;

use askhava_adapters::api::AdapterError;
use askhava_businesses::api::{
    Acting, LeaveReason, ReasonAnswer, add_owner, create, pause_self, reason_asked,
    record_session_step_up,
};
use askhava_core::api::Guarded;
use askhava_jobs::api::{JobStatus, current, move_to, record_job_facts};
use askhava_ops::api::Actor;
use askhava_payments::api::{BusinessId, SavedCard, save_card, saved_card_of};
use askhava_picks::api::{Backup, PagePick, bind_backup, choose_backup, page_pick};
use askhava_portals::api::{
    BUSINESS_SESSION_LIFE, BusinessPrincipal, CardDetach, CookieJar, DETACH_KIND, LeaveError,
    LeaveScreen, Realm, business_principal, leave, leave_page, pause_reason, run_card_detach,
    start_session,
};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const DAY: &str = "2026-11-04T17:00:00Z";
const CARDS: [&str; 2] = ["pm_FakeLeave1", "pm_FakeLeave2"];
const STAY_CARD: &str = "pm_FakeStay1";

fn at(minutes: i64) -> Timestamp {
    DAY.parse::<Timestamp>().expect("instant") + SignedDuration::from_mins(minutes)
}

/// Records each card it is asked to detach, as stripe-mock's detach would answer.
#[derive(Default)]
struct FakeDetach(Mutex<Vec<String>>);

impl CardDetach for FakeDetach {
    fn detach(
        &self,
        payment_method: &str,
    ) -> impl Future<Output = Result<(), AdapterError>> + Send {
        self.0.lock().expect("lock").push(payment_method.to_owned());
        std::future::ready(Ok(()))
    }
}

/// Complete the first detach, then allow the test to drop the request before the second.
#[derive(Default)]
struct Interrupted {
    done: FakeDetach,
    second: tokio::sync::Notify,
}

impl CardDetach for Interrupted {
    async fn detach(&self, method: &str) -> Result<(), AdapterError> {
        if self.done.0.lock().expect("lock").is_empty() {
            return self.done.detach(method).await;
        }
        self.second.notify_one();
        std::future::pending().await
    }
}

async fn count(db: &mut PgConnection, sql: &'static str, id: Uuid) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(db)
        .await
        .expect("count")
}

/// A job in Quotes ready with confirmed quotes 1 (`first`'s), 2 and 3.
async fn quoted(db: &mut PgConnection, first: Uuid) -> Uuid {
    let job = askhava_jobs::api::create(db, at(0), false, Actor::System)
        .await
        .expect("job");
    askhava_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    let types = ["leak repair".to_owned()];
    record_job_facts(db, job, "plumbing_repair", &types)
        .await
        .expect("job facts");
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
    ] {
        let moved = move_to(db, job, step, at(0), Actor::System).await;
        assert!(matches!(moved, Ok(Guarded::Applied(()))), "move");
    }
    for (n, business) in [
        (1, first),
        (2, Uuid::from_u128(0x2282)),
        (3, Uuid::from_u128(0x2283)),
    ] {
        sqlx::query(
            "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, \
             confirm_on_site, notes, original, ai_read, confirmed, received_at) \
             VALUES ($1, $2, 'firm', 19000, false, '', 'Sample wording', false, true, $3)",
        )
        .bind(job)
        .bind(business)
        .bind(at(n).to_sqlx())
        .execute(&mut *db)
        .await
        .expect("quote");
    }
    job
}

/// A business, its owner's member ID, the owner's session cookie and principal.
async fn signed_in(db: &mut PgConnection, owner: u128) -> (Acting, CookieJar, BusinessPrincipal) {
    let business = create(db, false, at(0)).await.expect("business");
    let member = add_owner(db, business, Uuid::from_u128(owner), at(0))
        .await
        .expect("owner");
    let jar = start_session(
        db,
        CookieJar::new(),
        (Realm::Business, member),
        BUSINESS_SESSION_LIFE,
        at(0),
    )
    .await
    .expect("session");
    sqlx::query(
        "INSERT INTO portals.business_session (session_id, business_id) \
         SELECT id, $2 FROM portals.session WHERE actor_id = $1",
    )
    .bind(member)
    .bind(business)
    .execute(&mut *db)
    .await
    .expect("business session");
    let principal = business_principal(db, &jar, at(1)).await.expect("read");
    (
        Acting { business, member },
        jar,
        principal.expect("signed in"),
    )
}

/// Two saved cards, one ledger row and one unused sign-in link for `who`.
async fn money_and_links(db: &mut PgConnection, who: Acting, job: Uuid) {
    sqlx::query("INSERT INTO payments.customer (business_id, stripe_customer_id) VALUES ($1, $2)")
        .bind(who.business)
        .bind("cus_FakeT228")
        .execute(&mut *db)
        .await
        .expect("customer");
    for (n, pm) in CARDS.into_iter().enumerate() {
        let card = SavedCard::new(pm, "card", "visa", "4242").expect("card");
        let when = at(2 + i64::try_from(n).expect("small"));
        save_card(db, BusinessId(who.business), &card, when)
            .await
            .expect("saved");
    }
    sqlx::query(
        "INSERT INTO payments.ledger_entry (kind, business_id, job_id, amount_cents, stripe_id, \
         idempotency_key) VALUES ('charge', $1, $2, 2500, 'ch_FakeT228', 'fake.t228.charge')",
    )
    .bind(who.business)
    .bind(job)
    .execute(&mut *db)
    .await
    .expect("ledger");
    sqlx::query(
        "INSERT INTO portals.login_link (token_sha256, member_id, business_id, created_at, \
         expires_at) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(vec![7_u8; 32])
    .bind(who.member)
    .bind(who.business)
    .bind(at(8).to_sqlx())
    .bind(at(30).to_sqlx())
    .execute(&mut *db)
    .await
    .expect("link");
}

/// A second business that stays: signed in, one saved card and one unused sign-in link.
async fn staying(db: &mut PgConnection) -> (Acting, CookieJar) {
    let (stay, jar, _) = signed_in(db, 0x228d2).await;
    sqlx::query("INSERT INTO payments.customer (business_id, stripe_customer_id) VALUES ($1, $2)")
        .bind(stay.business)
        .bind("cus_FakeT228Stay")
        .execute(&mut *db)
        .await
        .expect("customer");
    let card = SavedCard::new(STAY_CARD, "card", "visa", "4242").expect("card");
    save_card(db, BusinessId(stay.business), &card, at(4))
        .await
        .expect("saved");
    sqlx::query(
        "INSERT INTO portals.login_link (token_sha256, member_id, business_id, created_at, \
         expires_at) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(vec![9_u8; 32])
    .bind(stay.member)
    .bind(stay.business)
    .bind(at(8).to_sqlx())
    .bind(at(30).to_sqlx())
    .execute(&mut *db)
    .await
    .expect("link");
    (stay, jar)
}

/// The staying business still has its saved card, its unused link and its session.
async fn untouched(db: &mut PgConnection, stay: Acting, jar: &CookieJar) {
    let saved = saved_card_of(db, BusinessId(stay.business))
        .await
        .expect("read");
    assert_eq!(saved.as_deref(), Some(STAY_CARD), "the other card stays");
    let links =
        "SELECT count(*) FROM portals.login_link WHERE business_id = $1 AND used_at IS NULL";
    assert_eq!(
        count(db, links, stay.business).await,
        1,
        "the other link stays"
    );
    let kept = business_principal(db, jar, at(12)).await.expect("read");
    assert!(kept.is_some(), "the other business stays signed in");
}

/// Job A with a waiting pick of `who` and her backup on quote 3; job B with a waiting pick and no
/// backup.
async fn picked(db: &mut PgConnection, who: Acting) -> (Uuid, Uuid, Uuid) {
    let (a, b) = (
        quoted(db, who.business).await,
        quoted(db, who.business).await,
    );
    let Ok(PagePick::Picked(pick)) = page_pick(db, (a, false), 1, Actor::System, at(7)).await
    else {
        panic!("pick A");
    };
    choose_backup(db, (a, 1), (Some(3), &[5; 32]), at(7))
        .await
        .expect("asked");
    bind_backup(db, pick, &[5; 32], at(7)).await.expect("bound");
    let Ok(PagePick::Picked(_)) = page_pick(db, (b, false), 1, Actor::System, at(7)).await else {
        panic!("pick B");
    };
    (a, b, pick)
}

/// Job C with `who`'s quote, already past Confirm (Payment pending).
async fn past_confirm(db: &mut PgConnection, who: Acting) -> Uuid {
    let job = quoted(db, who.business).await;
    sqlx::query("UPDATE jobs.job SET status = 'payment_pending' WHERE id = $1")
        .bind(job)
        .execute(&mut *db)
        .await
        .expect("past Confirm");
    job
}

/// Durable, unfinished per-card work after the request has gone away.
async fn detach_tasks(db: &mut PgConnection) -> Vec<serde_json::Value> {
    sqlx::query_scalar("SELECT payload FROM core.task WHERE kind = $1 AND done_at IS NULL")
        .bind(DETACH_KIND)
        .fetch_all(db)
        .await
        .expect("queued")
}

/// L-0213: after the request vanishes between cards, the worker skips the finished card,
/// detaches the other and does nothing on replay. The local departure stays committed.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn interrupted_leave_recovers_only_the_outstanding_card(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (who, jar, principal) = signed_in(&mut db, 0x228d1).await;
    let job = quoted(&mut db, who.business).await;
    money_and_links(&mut db, who, job).await;
    record_session_step_up(&mut db, who, principal.session(), at(10))
        .await
        .expect("code");
    let stripe = Interrupted::default();
    tokio::select! {
        result = leave(&mut db, &principal, (None, &stripe), at(11)) => panic!("{result:?}"),
        () = stripe.second.notified() => {}
    }
    assert_eq!(stripe.done.0.lock().expect("lock").len(), 1);
    assert!(
        saved_card_of(&mut db, BusinessId(who.business))
            .await
            .expect("card")
            .is_none()
    );
    assert!(
        business_principal(&mut db, &jar, at(12))
            .await
            .expect("session")
            .is_none()
    );
    let tasks = detach_tasks(&mut db).await;
    drop(db);
    assert_eq!(tasks.len(), 2);
    for payload in &tasks {
        assert!(!payload.to_string().contains("pm_"));
        for _ in 0..2 {
            run_card_detach(&pool, &stripe.done, payload)
                .await
                .expect("recover");
        }
    }
    let mut done = stripe.done.0.into_inner().expect("calls");
    done.sort();
    assert_eq!(done, CARDS.map(str::to_owned));
    let mut db = pool.acquire().await.expect("db");
    let reasons = "SELECT count(*) FROM businesses.leave_reason WHERE business_id = $1";
    assert_eq!(count(&mut db, reasons, who.business).await, 1);
}

/// TD-BIZ-32 (BIZ-051, PICK-047, PICK-051, SEC-038, D-446): leaving needs a fresh code, then
/// withdraws every quote (past Confirm too), moves the waiting picks, removes the cards, ends
/// sessions and links, and keeps the ledger; another business's card, session and link stay; a
/// second leave changes nothing.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_biz_32_leaving_withdraws_moves_removes_and_ends(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (who, jar, principal) = signed_in(&mut db, 0x228d1).await;
    let (a, b, pick) = picked(&mut db, who).await;
    let c = past_confirm(&mut db, who).await;
    money_and_links(&mut db, who, a).await;
    let (stay, stay_jar) = staying(&mut db).await;
    let stripe = FakeDetach::default();
    let early = leave(&mut db, &principal, (None, &stripe), at(10)).await;
    assert_eq!(early, Err(LeaveError::NeedsCode));
    assert!(
        !reason_asked(&mut db, who.business).await.expect("read"),
        "nothing changed"
    );
    let code = record_session_step_up(&mut db, who, principal.session(), at(10));
    code.await.expect("code");
    let answer = ReasonAnswer::parse("few_jobs", "ignored beside this choice");
    let left = leave(&mut db, &principal, (answer.as_ref(), &stripe), at(11))
        .await
        .expect("left");
    assert_eq!(left.picks.len(), 2, "{left:?}");
    assert!(
        left.picks
            .iter()
            .any(|p| matches!(p, (j, Backup::Moved(_)) if *j == a))
    );
    assert!(left.picks.contains(&(b, Backup::NoBackup)), "{left:?}");
    assert_eq!((left.quotes, left.cards, left.detach_failed), (3, 2, 0));
    assert_eq!(left.sessions, 1);
    assert_eq!(
        *stripe.0.lock().expect("lock"),
        CARDS.map(str::to_owned).to_vec()
    );
    let ended: Option<String> =
        sqlx::query_scalar("SELECT end_reason FROM picks.pick WHERE id = $1")
            .bind(pick)
            .fetch_one(&mut *db)
            .await
            .expect("pick");
    assert_eq!(ended.as_deref(), Some("ineligible"));
    let backup = "SELECT count(*) FROM picks.pick WHERE job_id = $1 AND quote_number = 3 \
                  AND status = 'awaiting_confirm'";
    assert_eq!(
        count(&mut db, backup, a).await,
        1,
        "the backup has the pick"
    );
    let status = current(&mut db, b).await.expect("job").status;
    assert_eq!(status.code(), "quotes_ready", "job B back to Quotes ready");
    let open = "SELECT count(*) FROM quotes.quote WHERE business_id = $1 AND withdrawn_at IS NULL";
    assert_eq!(
        count(&mut db, open, who.business).await,
        0,
        "quotes withdrawn"
    );
    let on_c = "SELECT count(*) FROM quotes.quote WHERE job_id = $1 AND withdrawn_at IS NOT NULL";
    assert_eq!(count(&mut db, on_c, c).await, 1, "past Confirm too");
    let saved = saved_card_of(&mut db, BusinessId(who.business))
        .await
        .expect("read");
    assert_eq!(saved, None, "no saved card left");
    let rows = "SELECT count(*) FROM payments.payment_method WHERE business_id = $1";
    assert_eq!(
        count(&mut db, rows, who.business).await,
        2,
        "card rows stay, marked removed"
    );
    let ledger = "SELECT count(*) FROM payments.ledger_entry WHERE business_id = $1";
    assert_eq!(
        count(&mut db, ledger, who.business).await,
        1,
        "ledger rows stay"
    );
    let links =
        "SELECT count(*) FROM portals.login_link WHERE business_id = $1 AND used_at IS NULL";
    assert_eq!(
        count(&mut db, links, who.business).await,
        0,
        "links used up"
    );
    let gone = business_principal(&mut db, &jar, at(12))
        .await
        .expect("read");
    assert!(gone.is_none(), "signed out");
    untouched(&mut db, stay, &stay_jar).await;
    let status = "SELECT count(*) FROM businesses.business WHERE id = $1 AND status = 'removed'";
    assert_eq!(count(&mut db, status, who.business).await, 1);
    let choice: Option<String> =
        sqlx::query_scalar("SELECT choice FROM businesses.leave_reason WHERE business_id = $1")
            .bind(who.business)
            .fetch_one(&mut *db)
            .await
            .expect("reason");
    assert_eq!(choice.as_deref(), Some("few_jobs"));
    let again = leave(&mut db, &principal, (None, &stripe), at(13)).await;
    assert_eq!(again, Err(LeaveError::AlreadyLeft));
}

/// TD-BIZ-32 (BIZ-054, D-463): the question lists the six choices, "Busy for a while" first with
/// the BUSY line, nothing preselected, one button; it is left off once asked; the box counts only
/// beside "Something else"; no choice is no answer.
#[test]
fn td_biz_32_the_reason_is_optional_with_busy_first() {
    let page = leave_page(LeaveScreen::Leave { ask: true }, "csrf-sample").expect("page");
    let mut last = 0;
    for reason in LeaveReason::ALL {
        let place = page
            .find(&format!(
                ">{}</label>",
                reason.label().replace('\'', "&#39;")
            ))
            .expect("listed");
        assert!(place > last, "{} in order", reason.label());
        last = place;
    }
    assert_eq!(LeaveReason::ALL[0].label(), "Busy for a while");
    assert!(
        page.contains("\"Busy for a number of days\""),
        "Busy points to BUSY"
    );
    assert!(!page.contains("checked"), "nothing preselected");
    assert_eq!(page.matches("<button").count(), 1);
    let asked = leave_page(LeaveScreen::Leave { ask: false }, "csrf-sample").expect("page");
    assert!(!asked.contains("name=\"reason\""), "asked once");
    assert_eq!(ReasonAnswer::parse("", "words"), None);
    assert_eq!(ReasonAnswer::parse("unknown", ""), None);
    let other = ReasonAnswer::parse("other", "  Moving away  ").expect("other");
    assert_eq!(other.choice(), LeaveReason::Other);
    assert_ne!(
        Some(other),
        ReasonAnswer::parse("other", ""),
        "the box is kept"
    );
    let fee = ReasonAnswer::parse("fee", "words");
    assert_eq!(
        fee,
        ReasonAnswer::parse("fee", ""),
        "the box only beside Something else"
    );
}

/// TD-BIZ-32 (BIZ-054): only the business's own pause asks, only after more than 14 days, once (a
/// pause for complaints never asks); the answer changes no status or pause, a later leave keeps
/// it, and no code but this task's reads it.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_biz_32_a_long_pause_asks_once_and_changes_nothing(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (who, _, principal) = signed_in(&mut db, 0x228d1).await;
    sqlx::query("UPDATE businesses.business SET status = 'active' WHERE id = $1")
        .bind(who.business)
        .execute(&mut *db)
        .await
        .expect("active");
    let active = pause_reason(&mut db, &principal, None, at(30 * 24 * 60)).await;
    assert_eq!(active, Ok(false), "an active business is not asked");
    let set = "UPDATE businesses.business SET status = $2, pause_reason = $3, \
               status_changed_at = $4 WHERE id = $1";
    for (status, reason) in [("paused", Some("complaints")), ("active", None)] {
        sqlx::query(set)
            .bind(who.business)
            .bind(status)
            .bind(reason)
            .bind(at(0).to_sqlx())
            .execute(&mut *db)
            .await
            .expect("status");
        let ruled = pause_reason(&mut db, &principal, None, at(30 * 24 * 60)).await;
        assert_eq!(ruled, Ok(false), "a pause by a rule, or none, is not asked");
    }
    pause_self(&mut db, who.business, at(0))
        .await
        .expect("paused");
    let busy = ReasonAnswer::parse("busy", "");
    let day = 24 * 60;
    let early = pause_reason(&mut db, &principal, busy.as_ref(), at(14 * day)).await;
    assert_eq!(early, Ok(false), "14 days exactly is not more than 14");
    let first = pause_reason(&mut db, &principal, busy.as_ref(), at(14 * day + 1)).await;
    assert_eq!(first, Ok(true));
    let second = pause_reason(&mut db, &principal, None, at(15 * day)).await;
    assert_eq!(second, Ok(false), "asked once");
    let state = "SELECT count(*) FROM businesses.business WHERE id = $1 \
                 AND status = 'paused' AND pause_reason = 'self'";
    assert_eq!(
        count(&mut db, state, who.business).await,
        1,
        "nothing else changed"
    );
    record_session_step_up(&mut db, who, principal.session(), at(15 * day))
        .await
        .expect("code");
    let fee = ReasonAnswer::parse("fee", "");
    leave(
        &mut db,
        &principal,
        (fee.as_ref(), &FakeDetach::default()),
        at(15 * day),
    )
    .await
    .expect("left");
    let kept = "SELECT count(*) FROM businesses.leave_reason WHERE business_id = $1 \
                AND choice = 'busy' AND asked_by = 'paused'";
    assert_eq!(
        count(&mut db, kept, who.business).await,
        1,
        "the first answer stays"
    );
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app");
    let readers = files_naming(&root, "leave_reason");
    assert_eq!(
        readers,
        ["businesses/src/leaving.rs"],
        "no routing or fee code reads it"
    );
}

/// The `.rs` files under `dir` whose text names `word`, relative to `dir`.
fn files_naming(dir: &Path, word: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        for entry in std::fs::read_dir(&next).expect("dir").flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs")
                && std::fs::read_to_string(&path).is_ok_and(|t| t.contains(word))
            {
                let rel = path.strip_prefix(dir).expect("under dir");
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out
}

/// L-2922: a sent card for a business without a quote yet.
async fn sent_card(db: &mut PgConnection, business: Uuid) -> Uuid {
    let job = askhava_jobs::api::create(db, at(0), false, Actor::System)
        .await
        .expect("create");
    let open = (JobStatus::Intake, JobStatus::Open);
    let moved = move_to(db, job, open, at(1), Actor::System)
        .await
        .expect("open");
    assert_eq!(moved, Guarded::Applied(()));
    sqlx::query(
        "INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at)
         VALUES ($1, $2, false, $3)",
    )
    .bind(job)
    .bind(business)
    .bind(at(2).to_sqlx())
    .execute(db)
    .await
    .expect("card");
    job
}

fn first_price() -> askhava_quotes::api::Quote {
    use askhava_quotes::api::{Format, Price, QuoteForm, QuoteRules, parse_quote};
    let form = QuoteForm {
        price: Price::Firm(32_500),
        notes: "Parts included.".to_owned(),
        original: "Parts included.".to_owned(),
        ai_read: false,
        earliest_visit: None,
    };
    let rules = QuoteRules {
        format: Format::Firm,
        construction_type: false,
        license: askhava_licensing::api::LicenseKind::None,
        handyman: false,
        certified: false,
    };
    parse_quote(form, &rules).expect("price")
}

/// Require a real wait on the first transaction, then release it. The second
/// operation must see its committed state before deciding whether to proceed.
async fn overlap<T>(
    mut first: sqlx::Transaction<'_, sqlx::Postgres>,
    second: impl Future<Output = T>,
) -> T {
    let release = async {
        let blocked = "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE NOT granted
                       AND pg_backend_pid() = ANY(pg_blocking_pids(pid)))";
        while !sqlx::query_scalar::<_, bool>(blocked)
            .fetch_one(&mut *first)
            .await
            .expect("observe wait")
        {
            tokio::task::yield_now().await;
        }
        first.commit().await.expect("commit first");
    };
    let ((), result) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(release, second)
    })
    .await
    .expect("second operation waited on first");
    result
}

/// BIZ-051, L-2922: departure must enumerate the just-committed first quote.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn first_quote_before_departure_is_withdrawn(pool: PgPool) {
    use askhava_quotes::api::{Submitted, submit_quote};
    let mut db = pool.acquire().await.expect("db");
    let (who, _, owner) = signed_in(&mut db, 0x2922).await;
    record_session_step_up(&mut db, who, owner.session(), at(10))
        .await
        .expect("code");
    let job = sent_card(&mut db, who.business).await;
    let ids = (job, who.business);
    let price = first_price();
    let mut tx = pool.begin().await.expect("submit");
    let saved = submit_quote(&mut tx, ids, &price, at(10))
        .await
        .expect("submit");
    assert_eq!(saved, Submitted::Saved);
    let stripe = FakeDetach::default();
    let left = overlap(tx, leave(&mut db, &owner, (None, &stripe), at(11)))
        .await
        .expect("leave");
    assert_eq!(left.quotes, 1);
    let edit = submit_quote(&mut db, ids, &price, at(12))
        .await
        .expect("edit");
    assert_eq!(edit, Submitted::NotTaking);
    let withdrawn =
        "SELECT count(*) FROM quotes.quote WHERE job_id = $1 AND withdrawn_at IS NOT NULL";
    assert_eq!(count(&mut db, withdrawn, job).await, 1);
}

/// BIZ-051, L-2922: after enumeration a waiting schedule save cannot create
/// a quote. This portal fixture has no saved cards to detach.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn departure_before_first_quote_refuses_the_save(pool: PgPool) {
    use askhava_quotes::api::{Saved, Submitted, save_quote};
    let mut db = pool.acquire().await.expect("db");
    let (who, _, owner) = signed_in(&mut db, 0x2923).await;
    record_session_step_up(&mut db, who, owner.session(), at(10))
        .await
        .expect("code");
    let job = sent_card(&mut db, who.business).await;
    let mut tx = pool.begin().await.expect("departure");
    let left = leave(&mut tx, &owner, (None, &FakeDetach::default()), at(11))
        .await
        .expect("leave");
    assert_eq!((left.quotes, left.cards), (0, 0));
    let price = first_price();
    let save = save_quote(&mut db, (job, who.business), &price, None, at(11));
    let result = overlap(tx, save).await.expect("save");
    assert_eq!(result, Saved::Stored(Submitted::NotTaking));
    let all = "SELECT count(*) FROM quotes.quote WHERE job_id = $1";
    assert_eq!(count(&mut db, all, job).await, 0);
}

/// BIZ-051, SEC-038, L-0212: a failed freshness read cannot tell the owner
/// to verify again. Roll back the simulated outage before checking state.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn leave_step_up_read_failure_is_a_database_error(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let (who, jar, principal) = signed_in(&mut db, 0x212).await;
    record_session_step_up(&mut db, who, principal.session(), at(10))
        .await
        .expect("code");
    let stripe = FakeDetach::default();
    let mut outage = pool.begin().await.expect("transaction");
    sqlx::query("ALTER TABLE businesses.team_member RENAME COLUMN step_up_session TO unavailable")
        .execute(&mut *outage)
        .await
        .expect("fail the step-up lookup");
    let result = leave(&mut outage, &principal, (None, &stripe), at(11)).await;
    assert_eq!(result, Err(LeaveError::Database));
    outage.rollback().await.expect("restore lookup");
    assert!(stripe.0.lock().expect("detaches").is_empty());
    assert!(!reason_asked(&mut db, who.business).await.expect("reason"));
    assert!(
        business_principal(&mut db, &jar, at(11))
            .await
            .expect("session")
            .is_some()
    );
}

/// Wait for this backend to block on the fixture's transaction.
async fn wait_for_lock(holder: &mut PgConnection, waiter: i32) {
    let sql = "SELECT pg_backend_pid() = ANY(pg_blocking_pids($1))";
    while !sqlx::query_scalar::<_, bool>(sql)
        .bind(waiter)
        .fetch_one(&mut *holder)
        .await
        .expect("lock wait")
    {
        tokio::task::yield_now().await;
    }
}

/// Wait for the other backend to block on our transaction before committing.
async fn commit_when_waiting(mut tx: sqlx::Transaction<'_, sqlx::Postgres>, waiter: i32) {
    tokio::time::timeout(
        std::time::Duration::from_secs(10),
        wait_for_lock(&mut tx, waiter),
    )
    .await
    .expect("the other operation waited for the business lock");
    tx.commit().await.expect("commit first operation");
}

/// L-0281: a waiting pick on the later job must not move its lock ahead
/// of the earlier quoted job during departure.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn departure_locks_quoted_jobs_in_order_before_ending_picks(pool: PgPool) {
    let mut db = pool.acquire().await.expect("departure");
    let (who, _, principal) = signed_in(&mut db, 0x281).await;
    let mut jobs = [
        quoted(&mut db, who.business).await,
        quoted(&mut db, who.business).await,
    ];
    jobs.sort_unstable();
    let [first, second] = jobs;
    let picked = page_pick(&mut db, (second, false), 1, Actor::System, at(7)).await;
    assert!(matches!(picked, Ok(PagePick::Picked(_))));
    record_session_step_up(&mut db, who, principal.session(), at(10))
        .await
        .expect("code");
    let waiter = writer_pid(&mut db).await;
    let mut gate = pool.begin().await.expect("gate");
    let lock = "SELECT id FROM jobs.job WHERE id = $1 FOR UPDATE NOWAIT";
    sqlx::query(lock)
        .bind(first)
        .fetch_one(&mut *gate)
        .await
        .expect("hold earlier job");
    let stripe = FakeDetach::default();
    let left = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        let departure = leave(&mut db, &principal, (None, &stripe), at(11));
        tokio::pin!(departure);
        tokio::select! {
            early = &mut departure => panic!("departure skipped the earlier job: {early:?}"),
            () = wait_for_lock(&mut gate, waiter) => {}
        }
        sqlx::query(lock)
            .bind(second)
            .fetch_one(&mut *gate)
            .await
            .expect("the later job must still be lockable");
        gate.commit().await.expect("release jobs");
        departure.await.expect("leave")
    })
    .await
    .expect("departure completed");
    assert_eq!(left.quotes, 2);
    assert_eq!(left.picks, vec![(second, Backup::NoBackup)]);
}

/// BIZ-054, L-0701: the first writer on the business row determines whether
/// the pause is still eligible when its one answer is recorded.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn pause_answer_serializes_with_resume(pool: PgPool) {
    use askhava_businesses::api::{AccountStatus, resume_self};

    let mut db = pool.acquire().await.expect("connection");
    let waiter = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *db)
        .await
        .expect("backend");
    let now = at(15 * 24 * 60);
    let answer = ReasonAnswer::parse("busy", "");
    for (owner, resume_first) in [(0x7011, true), (0x7012, false)] {
        let (who, _, principal) = signed_in(&mut db, owner).await;
        let id = who.business;
        sqlx::query("UPDATE businesses.business SET status = $2 WHERE id = $1")
            .bind(id)
            .bind(AccountStatus::Active.code())
            .execute(&mut *db)
            .await
            .expect("active");
        pause_self(&mut db, id, at(0)).await.expect("paused");
        let mut tx = pool.begin().await.expect("first writer");
        if resume_first {
            resume_self(&mut tx, id, now).await.expect("resume");
            let (saved, ()) = tokio::join!(
                pause_reason(&mut db, &principal, answer.as_ref(), now),
                commit_when_waiting(tx, waiter)
            );
            assert_eq!(saved, Ok(false));
        } else {
            let saved = pause_reason(&mut tx, &principal, answer.as_ref(), now).await;
            assert_eq!(saved, Ok(true));
            let (resumed, ()) = tokio::join!(
                resume_self(&mut db, id, now),
                commit_when_waiting(tx, waiter)
            );
            resumed.expect("resume after answer");
        }
        assert_eq!(reason_asked(&mut db, id).await, Ok(!resume_first));
    }
}

async fn writer_pid(db: &mut PgConnection) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(db)
        .await
        .expect("writer pid")
}

/// Hold both writers after reading the original status, then let one win.
async fn release_both(mut gate: sqlx::Transaction<'_, sqlx::Postgres>, writers: [i32; 2]) {
    let blocked = "SELECT cardinality(pg_blocking_pids($1)) > 0
                   AND cardinality(pg_blocking_pids($2)) > 0";
    while !sqlx::query_scalar::<_, bool>(blocked)
        .bind(writers[0])
        .bind(writers[1])
        .fetch_one(&mut *gate)
        .await
        .expect("observe both waiters")
    {
        tokio::task::yield_now().await;
    }
    gate.commit().await.expect("release writers");
}

/// L-0215, BIZ-051: simultaneous clicks after the pause question was already
/// answered give one removal and one repeat, with one detach per card.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn concurrent_leave_reports_already_left(pool: PgPool) {
    use askhava_businesses::api::{AskedBy, record_reason};

    let mut a = pool.acquire().await.expect("first");
    let mut b = pool.acquire().await.expect("second");
    let (who, _, principal) = signed_in(&mut a, 0x215).await;
    let job = quoted(&mut a, who.business).await;
    money_and_links(&mut a, who, job).await;
    record_reason(&mut a, who.business, (AskedBy::Paused, None), at(9))
        .await
        .expect("pause question");
    record_session_step_up(&mut a, who, principal.session(), at(10))
        .await
        .expect("code");
    let writers = [writer_pid(&mut a).await, writer_pid(&mut b).await];
    let mut gate = pool.begin().await.expect("gate");
    sqlx::query("SELECT id FROM businesses.business WHERE id = $1 FOR UPDATE")
        .bind(who.business)
        .fetch_one(&mut *gate)
        .await
        .expect("business lock");
    let stripe = FakeDetach::default();
    let (one, two, ()) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(
            leave(&mut a, &principal, (None, &stripe), at(11)),
            leave(&mut b, &principal, (None, &stripe), at(11)),
            release_both(gate, writers)
        )
    })
    .await
    .expect("both attempts completed");
    let left = match (one, two) {
        (Ok(left), Err(LeaveError::AlreadyLeft)) | (Err(LeaveError::AlreadyLeft), Ok(left)) => left,
        other => panic!("expected one removal and one repeat: {other:?}"),
    };
    assert_eq!(left.cards, 2);
    assert_eq!(
        *stripe.0.lock().expect("lock"),
        CARDS.map(str::to_owned).to_vec()
    );
    assert_eq!(detach_tasks(&mut a).await.len(), 2);
}

/// L-0215: a pause can win the same status race without removing the account.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn concurrent_leave_does_not_report_a_pause_as_removal(pool: PgPool) {
    use askhava_businesses::api::AccountStatus;

    let mut db = pool.acquire().await.expect("connection");
    let (who, _, principal) = signed_in(&mut db, 0x215a).await;
    sqlx::query("UPDATE businesses.business SET status = $2 WHERE id = $1")
        .bind(who.business)
        .bind(AccountStatus::Active.code())
        .execute(&mut *db)
        .await
        .expect("active");
    record_session_step_up(&mut db, who, principal.session(), at(10))
        .await
        .expect("code");
    let mut tx = pool.begin().await.expect("pause");
    pause_self(&mut tx, who.business, at(11))
        .await
        .expect("paused");
    let stripe = FakeDetach::default();
    let result = overlap(tx, leave(&mut db, &principal, (None, &stripe), at(11))).await;
    assert_eq!(result, Err(LeaveError::Database));
    assert_eq!(reason_asked(&mut db, who.business).await, Ok(false));
}

/// TD-BIZ-32 (BIZ-051, BIZ-054, L-2790): optional feedback cannot block departure.
/// Strip NUL before trimming and counting the characters kept beside "Something else".
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_biz_32_nul_in_optional_feedback_does_not_block_leaving(pool: PgPool) {
    use askhava_businesses::api::OTHER_MAX;

    let mut db = pool.acquire().await.expect("db");
    let stripe = FakeDetach::default();
    let tail = "é".repeat(OTHER_MAX - 2);
    for (id, feedback, expected) in [
        (0x2790, "\0".to_owned(), None),
        (
            0x2791,
            format!("\0  a\0b{tail}x"),
            Some(format!("ab{tail}")),
        ),
    ] {
        let (who, _, owner) = signed_in(&mut db, id).await;
        record_session_step_up(&mut db, who, owner.session(), at(10))
            .await
            .expect("code");
        let answer = ReasonAnswer::parse("other", &feedback).expect("other choice");
        leave(&mut db, &owner, (Some(&answer), &stripe), at(11))
            .await
            .expect("leave");
        let status =
            "SELECT count(*) FROM businesses.business WHERE id = $1 AND status = 'removed'";
        assert_eq!(count(&mut db, status, who.business).await, 1);
        let saved: (String, Option<String>) = sqlx::query_as(
            "SELECT choice, other_words FROM businesses.leave_reason WHERE business_id = $1",
        )
        .bind(who.business)
        .fetch_one(&mut *db)
        .await
        .expect("saved reason");
        assert_eq!(saved, ("other".to_owned(), expected));
    }
}
