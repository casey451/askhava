//! The daily deliverability re-test run (TD-BIZ-55: BIZ-042; D-362, D-380, D-462, D-4361):
//! `businesses.deliverability_retests` re-tests a sample-pick Yes and an emergency-alert Yes once
//! they are 90 days old, one email per person and Yes, and a rerun queues nothing twice.
//! PostgreSQL; every ID and mailbox is fake.

use askhava_businesses::api::{
    Acting, EMERGENCY_TEST_KIND, RETEST_KIND, Roles, SAMPLE_PICK_KIND, add_member, add_owner,
    create, record_alert_answer, record_pick_alert, run_retests, send_emergency_test,
    set_emergency_emails,
};
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const OWNER_BOX: Uuid = Uuid::from_u128(0xf1);
const BILLING_BOX: Uuid = Uuid::from_u128(0xf2);
const DAY: i64 = 24 * 3600;

fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000).expect("time") + SignedDuration::from_secs(secs)
}

/// The owner and a "Confirm and billing" member of one business.
async fn team(db: &mut PgConnection) -> (Acting, Acting) {
    let business = create(db, false, at(0)).await.expect("business");
    let owner = add_owner(db, business, OWNER_BOX, at(0)).await;
    let owner = Acting {
        business,
        member: owner.expect("owner"),
    };
    let roles = Roles::new(false, true).expect("roles");
    let member = add_member(db, owner, BILLING_BOX, roles, at(0)).await;
    let member = Acting {
        business,
        member: member.expect("member"),
    };
    (owner, member)
}

/// `who` answers Yes to the sample pick and, after the test email, to the emergency alert at `when`.
async fn says_yes(db: &mut PgConnection, who: Acting, when: Timestamp) {
    record_pick_alert(db, who, true, when)
        .await
        .expect("pick yes");
    set_emergency_emails(db, who, true, when).await.expect("on");
    send_emergency_test(db, who, when).await.expect("test");
    record_alert_answer(db, who, true, when)
        .await
        .expect("alert yes");
}

/// How many `kind` emails were queued for `who` at or after `since`.
async fn emails(db: &mut PgConnection, kind: &str, who: Acting, since: Timestamp) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = $1 AND payload->>'member' = $2 \
         AND run_at >= $3",
    )
    .bind(kind)
    .bind(who.member.to_string())
    .bind(since.to_sqlx())
    .fetch_one(db)
    .await
    .expect("count")
}

/// TD-BIZ-55 (BIZ-042, D-4361): on the daily run a 90-day-old sample-pick Yes and emergency-alert
/// Yes each get one re-test email and an 89-day-old Yes none; a rerun queues nothing twice, and
/// each run queues the next day's run.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_biz_55_a_ninety_day_old_yes_gets_one_retest_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let (old, young) = team(&mut db).await;
    says_yes(&mut db, old, at(10)).await;
    says_yes(&mut db, young, at(10 + DAY)).await;
    let run = at(10 + 90 * DAY);
    run_retests(&pool, run).await.expect("run");
    for kind in [SAMPLE_PICK_KIND, EMERGENCY_TEST_KIND] {
        assert_eq!(emails(&mut db, kind, old, run).await, 1, "{kind}: 90 days");
        assert_eq!(
            emails(&mut db, kind, young, run).await,
            0,
            "{kind}: 89 days"
        );
    }
    run_retests(&pool, run).await.expect("same rerun");
    run_retests(&pool, run + SignedDuration::from_hours(1))
        .await
        .expect("later rerun");
    for kind in [SAMPLE_PICK_KIND, EMERGENCY_TEST_KIND] {
        assert_eq!(emails(&mut db, kind, old, run).await, 1, "{kind}: rerun");
        assert_eq!(emails(&mut db, kind, young, run).await, 0, "{kind}: rerun");
    }
    let next: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(RETEST_KIND)
        .fetch_one(&mut *db)
        .await
        .expect("next run");
    assert_eq!(next, 1, "one next-day run, however often it reran");
}

/// L-2873. A pick enqueue failure leaves its Yes due, while the emergency pass commits once.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn failed_pick_retries_without_repeating_emergency(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let (owner, _) = team(&mut db).await;
    says_yes(&mut db, owner, at(10)).await;
    sqlx::query(
        "ALTER TABLE core.task ADD CONSTRAINT fail_pick CHECK (kind <> 'businesses.sample_pick')",
    )
    .execute(&mut *db)
    .await
    .expect("reject pick");
    let run = at(10 + 90 * DAY);
    assert!(run_retests(&pool, run).await.is_err());
    assert_eq!(emails(&mut db, SAMPLE_PICK_KIND, owner, run).await, 0);
    assert_eq!(emails(&mut db, EMERGENCY_TEST_KIND, owner, run).await, 1);
    sqlx::query("ALTER TABLE core.task DROP CONSTRAINT fail_pick")
        .execute(&mut *db)
        .await
        .expect("allow pick");
    run_retests(&pool, run + SignedDuration::from_hours(1))
        .await
        .expect("retry");
    for kind in [SAMPLE_PICK_KIND, EMERGENCY_TEST_KIND] {
        assert_eq!(emails(&mut db, kind, owner, run).await, 1, "{kind}: retry");
    }
}

/// L-2873. The pick pass waits for a pending removal, then queues only active members.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn pending_removal_is_rechecked_before_pick_retest(pool: PgPool) {
    use askhava_businesses::api::{PICK_ALERT_YES_LIFE, queue_pick_retests, remove_member};

    let mut db = pool.acquire().await.expect("conn");
    let (owner, member) = team(&mut db).await;
    for person in [owner, member] {
        record_pick_alert(&mut db, person, true, at(10))
            .await
            .expect("yes");
    }
    let mut tx = pool.begin().await.expect("begin");
    remove_member(&mut tx, owner, member.member, at(20))
        .await
        .expect("remove");
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *db)
        .await
        .expect("pid");
    let run = at(10 + 90 * DAY);
    let commit_after_wait = async {
        while !sqlx::query_scalar::<_, bool>("SELECT pg_backend_pid() = ANY(pg_blocking_pids($1))")
            .bind(pid)
            .fetch_one(&mut *tx)
            .await
            .expect("blocked")
        {
            tokio::task::yield_now().await;
        }
        tx.commit().await.expect("commit removal");
    };
    let (_, count) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(
            commit_after_wait,
            queue_pick_retests(&mut db, PICK_ALERT_YES_LIFE, run)
        )
    })
    .await
    .expect("wait for removal");
    assert_eq!(count.expect("retests"), 1);
    assert_eq!(emails(&mut db, SAMPLE_PICK_KIND, owner, run).await, 1);
    assert_eq!(emails(&mut db, SAMPLE_PICK_KIND, member, run).await, 0);
}

/// TD-BIZ-55, D-5008, L-2774. All three Yes answers expire, but only the
/// owner is still eligible for an emergency re-test when day 90 arrives.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn emergency_retests_require_current_confirming_members(pool: PgPool) {
    use askhava_businesses::api::{remove_member, set_roles};

    let mut db = pool.acquire().await.expect("conn");
    let (owner, former) = team(&mut db).await;
    let billing = Roles::new(false, true).expect("billing");
    let member = add_member(&mut db, owner, Uuid::from_u128(0xf3), billing, at(0)).await;
    let changed = Acting {
        business: owner.business,
        member: member.expect("member"),
    };
    let yes = at(10);
    for person in [owner, former, changed] {
        says_yes(&mut db, person, yes).await;
    }
    remove_member(&mut db, owner, former.member, at(DAY))
        .await
        .expect("remove");
    let cards = Roles::new(true, false).expect("cards");
    set_roles(&mut db, owner, changed.member, cards)
        .await
        .expect("lose billing");
    let run = at(10 + 90 * DAY);
    run_retests(&pool, run).await.expect("run");
    run_retests(&pool, run).await.expect("rerun");
    for (person, count, sent) in [(owner, 1, run), (former, 0, yes), (changed, 0, yes)] {
        assert_eq!(
            emails(&mut db, EMERGENCY_TEST_KIND, person, run).await,
            count
        );
        let expired: bool = sqlx::query_scalar(
            "SELECT yes_at IS NULL AND test_sent_at = $2 FROM businesses.emergency_switch \
             WHERE member_id = $1",
        )
        .bind(person.member)
        .bind(sent.to_sqlx())
        .fetch_one(&mut *db)
        .await
        .expect("switch");
        assert!(
            expired,
            "expected expiry and last test time for {}",
            person.member
        );
    }
}
