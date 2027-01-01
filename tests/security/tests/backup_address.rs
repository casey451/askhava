//! Each person's backup notice address: verified before it gets anything, then every notice that
//! person gets but account notices, the release only for the owner or "Confirm and billing", only
//! that person or the owner may change it and only with a fresh Verify code, the main address is
//! told and every change is audit-logged (TD-BIZ-19, TD-SEC-17: BIZ-043, SEC-024, SEC-038). All IDs
//! are fake.

use jiff::{SignedDuration, Timestamp};
use laftly_businesses::api::{
    ACTED_BY_ACTION, Acting, BACKUP_CHANGED_KIND, EmailCheckError, NoticePurpose, Roles,
    add_member, add_owner, backup_changed_words, confirm_backup, create, notice_addresses,
    record_step_up, remove_backup, remove_member, request_backup,
};
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const OWNER_BOX: Uuid = Uuid::from_u128(0xc1);
const BILLING_BOX: Uuid = Uuid::from_u128(0xc2);
const CARDS_BOX: Uuid = Uuid::from_u128(0xc3);
const OWNER_BACKUP: Uuid = Uuid::from_u128(0xd1);
const BILLING_BACKUP: Uuid = Uuid::from_u128(0xd2);
const CARDS_BACKUP: Uuid = Uuid::from_u128(0xd3);

fn secret() -> SecretString {
    SecretString::from("fake-backup-secret-for-tests-only-0123456789".to_owned())
}

fn at(secs: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000).expect("time") + SignedDuration::from_secs(secs)
}

/// The owner, a "Confirm and billing" member and a "Cards and quotes" member, each with a fresh
/// Verify code at 0.
async fn team(db: &mut PgConnection) -> [Acting; 3] {
    let business = create(db, false, at(0)).await.expect("business");
    let owner = add_owner(db, business, OWNER_BOX, at(0))
        .await
        .expect("owner");
    let owner = Acting {
        business,
        member: owner,
    };
    let mut people = vec![owner];
    for (mailbox, roles) in [(BILLING_BOX, (false, true)), (CARDS_BOX, (true, false))] {
        let roles = Roles::new(roles.0, roles.1).expect("roles");
        let member = add_member(db, owner, mailbox, roles, at(0)).await;
        people.push(Acting {
            business,
            member: member.expect("member"),
        });
    }
    for p in &people {
        record_step_up(db, *p, at(0)).await.expect("code");
    }
    [people[0], people[1], people[2]]
}

async fn audits(db: &mut PgConnection, action: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM ops.audit_log WHERE action = $1")
        .bind(action)
        .fetch_one(db)
        .await
        .expect("audit rows")
}

async fn told(db: &mut PgConnection, main: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE kind = $1 \
         AND payload->'to' = jsonb_build_array($2::text)",
    )
    .bind(BACKUP_CHANGED_KIND)
    .bind(main.to_string())
    .fetch_one(db)
    .await
    .expect("tasks")
}

async fn add(db: &mut PgConnection, by: Acting, mailbox: Uuid, t: i64) {
    let s = secret();
    let code = request_backup(db, &s, by, (by.member, mailbox), at(t)).await;
    let code = code.expect("code");
    let taken = confirm_backup(db, &s, (by.business, by.member), &code, at(t)).await;
    assert!(taken.expect("confirm"));
}

async fn to(db: &mut PgConnection, business: Uuid, purpose: NoticePurpose) -> Vec<Uuid> {
    notice_addresses(db, business, purpose)
        .await
        .expect("addresses")
}

/// TD-SEC-17 (SEC-038, D-492): a backup change with no Verify code in the last 5 minutes is
/// refused and logged; a 4-minute-old code works; at 5:01 it is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_17_a_backup_change_needs_a_code_from_the_last_five_minutes(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let [owner, ..] = team(&mut db).await;
    let change = (owner.member, OWNER_BACKUP);
    let late = request_backup(&mut db, &s, owner, change, at(301)).await;
    assert_eq!(late.err(), Some(EmailCheckError::NoFreshCode), "5:01");
    assert_eq!(audits(&mut db, "businesses.backup_change_refused").await, 1);
    let future = request_backup(&mut db, &s, owner, change, at(-1)).await;
    assert_eq!(future.err(), Some(EmailCheckError::NoFreshCode));
    let ok = request_backup(&mut db, &s, owner, change, at(240)).await;
    assert_eq!(ok.expect("4 minutes is fresh").len(), 6);
    let gone = remove_backup(&mut db, owner, owner.member, at(400)).await;
    assert_eq!(gone.err(), Some(EmailCheckError::NoFreshCode));
}

/// TD-BIZ-19 (BIZ-043): nothing until verified; then the owner's and "Confirm and billing"
/// backups get the pick at the same time as the main addresses, a "Cards and quotes" backup gets
/// cards but never a release, account notices go to the main address alone, and the main
/// address is told of the change, which is audit-logged.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_19_a_backup_gets_that_persons_notices_once_verified(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let [owner, billing, cards] = team(&mut db).await;
    let business = owner.business;
    let code = request_backup(&mut db, &s, owner, (owner.member, OWNER_BACKUP), at(10)).await;
    let code = code.expect("code");
    let picks = to(&mut db, business, NoticePurpose::PicksAndRelease).await;
    assert_eq!(
        picks,
        vec![OWNER_BOX, BILLING_BOX],
        "nothing before the code"
    );
    let wrong = if code == "000000" { "111111" } else { "000000" };
    let bad = confirm_backup(&mut db, &s, (business, owner.member), wrong, at(11)).await;
    assert!(!bad.expect("wrong code"));
    let ok = confirm_backup(&mut db, &s, (business, owner.member), &code, at(12)).await;
    assert!(ok.expect("right code"));
    add(&mut db, billing, BILLING_BACKUP, 20).await;
    add(&mut db, cards, CARDS_BACKUP, 30).await;
    let picks = to(&mut db, business, NoticePurpose::PicksAndRelease).await;
    assert_eq!(
        picks,
        vec![OWNER_BOX, OWNER_BACKUP, BILLING_BOX, BILLING_BACKUP]
    );
    assert!(
        !picks.contains(&CARDS_BACKUP),
        "no release to a Cards and quotes backup"
    );
    let card_list = to(&mut db, business, NoticePurpose::Cards).await;
    assert_eq!(
        card_list,
        vec![OWNER_BOX, OWNER_BACKUP, CARDS_BOX, CARDS_BACKUP]
    );
    let money = to(&mut db, business, NoticePurpose::Money).await;
    assert!(money.contains(&BILLING_BACKUP));
    let account = to(&mut db, business, NoticePurpose::Account).await;
    assert_eq!(
        account,
        vec![OWNER_BOX],
        "account notices go to the main address only"
    );
    assert_eq!(
        told(&mut db, OWNER_BOX).await,
        1,
        "the main address is told"
    );
    assert_eq!(audits(&mut db, "businesses.backup_changed").await, 3);
    let [subject, body] = backup_changed_words(false);
    assert!(subject.ends_with("Your backup address changed") && body.contains("reply"));
    assert!(backup_changed_words(true)[0].contains("respaldo"));
}

/// TD-BIZ-19 (BIZ-043, SEC-024): another member's session cannot add or change a person's backup
/// (refused and logged); the owner's can; a change keeps the old backup until the new is verified.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_19_only_that_person_or_the_owner_changes_it(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let [owner, billing, cards] = team(&mut db).await;
    let theirs = request_backup(&mut db, &s, cards, (billing.member, CARDS_BACKUP), at(1)).await;
    assert_eq!(theirs.err(), Some(EmailCheckError::NotAllowed));
    let remove = remove_backup(&mut db, cards, billing.member, at(1)).await;
    assert_eq!(remove.err(), Some(EmailCheckError::NotAllowed));
    assert_eq!(audits(&mut db, "businesses.backup_change_refused").await, 2);
    let code = request_backup(&mut db, &s, owner, (billing.member, BILLING_BACKUP), at(2)).await;
    let code = code.expect("code");
    let taken = confirm_backup(&mut db, &s, (owner.business, billing.member), &code, at(3)).await;
    assert!(taken.expect("owner's change"));
    let next = request_backup(&mut db, &s, billing, (billing.member, OWNER_BACKUP), at(4)).await;
    assert!(next.is_ok(), "a member changes their own backup");
    let picks = to(&mut db, owner.business, NoticePurpose::PicksAndRelease).await;
    assert!(
        picks.contains(&BILLING_BACKUP),
        "the old backup works until the new one is verified"
    );
    assert!(!picks.contains(&OWNER_BACKUP));
    assert_eq!(told(&mut db, BILLING_BOX).await, 1);
}

/// TD-BIZ-19 (BIZ-043, SEC-024): removing the backup or the member stops every notice to it; a
/// removal tells the main address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_19_removing_it_or_the_member_stops_it(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [owner, billing, cards] = team(&mut db).await;
    add(&mut db, owner, OWNER_BACKUP, 1).await;
    add(&mut db, billing, BILLING_BACKUP, 2).await;
    let removed = remove_backup(&mut db, owner, owner.member, at(3)).await;
    assert!(removed.expect("removed"));
    assert_eq!(told(&mut db, OWNER_BOX).await, 2, "added, then removed");
    assert_eq!(audits(&mut db, "businesses.backup_removed").await, 1);
    let again = remove_backup(&mut db, cards, cards.member, at(3)).await;
    assert!(!again.expect("nothing to remove"));
    remove_member(&mut db, owner, billing.member, at(4))
        .await
        .expect("remove");
    let picks = to(&mut db, owner.business, NoticePurpose::PicksAndRelease).await;
    assert_eq!(picks, vec![OWNER_BOX], "no backup of a removed member");
    let s = secret();
    let late = confirm_backup(
        &mut db,
        &s,
        (owner.business, billing.member),
        "123456",
        at(5),
    )
    .await;
    assert!(!late.expect("no open request"));
}

/// TD-BIZ-19 (BIZ-043): a backup may not be the person's own main address or any current
/// member's main address, so no notice lists one mailbox twice; nothing is stored.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_19_a_backup_is_never_a_main_address(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let [owner, billing, cards] = team(&mut db).await;
    for (by, mailbox) in [
        (owner, OWNER_BOX),
        (billing, OWNER_BOX),
        (cards, BILLING_BOX),
    ] {
        let r = request_backup(&mut db, &s, by, (by.member, mailbox), at(1)).await;
        assert_eq!(r.err(), Some(EmailCheckError::NotAllowed), "{mailbox}");
    }
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM businesses.backup_address")
        .fetch_one(&mut *db)
        .await
        .expect("rows");
    assert_eq!(rows, 0);
    let picks = to(&mut db, owner.business, NoticePurpose::PicksAndRelease).await;
    assert_eq!(picks, vec![OWNER_BOX, BILLING_BOX]);
}

/// Whether at least `n` connections to this test's database come to wait on a lock within five
/// seconds.
async fn lock_waiters(pool: &PgPool, n: i64) -> bool {
    for _ in 0..100 {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity \
             WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(pool)
        .await
        .expect("lock waiters");
        if waiting >= n {
            return true;
        }
        let nap = sqlx::query("SELECT pg_sleep(0.05)").execute(pool).await;
        nap.expect("pause");
    }
    false
}

/// TD-SEC-17 (SEC-038; Hermes L-2698): the SEC-038 check and the backup change it allows share
/// one transaction, so removing the acting member waits for the change already checked and never
/// lands between the check and the write. The pending backup row is held so the change stops at
/// its write; the removal must then queue behind it.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_17_a_member_removal_waits_for_their_checked_backup_change(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let [owner, billing, _] = team(&mut db).await;
    add(&mut db, billing, BILLING_BACKUP, 10).await;
    let mut hold = pool.begin().await.expect("holder");
    let row = sqlx::query(
        "SELECT id FROM businesses.backup_address WHERE member_id = $1 \
         AND removed_at IS NULL FOR UPDATE",
    );
    row.bind(billing.member)
        .execute(&mut *hold)
        .await
        .expect("hold the backup row");
    let p = pool.clone();
    let change = tokio::spawn(async move {
        let mut c = p.acquire().await.expect("conn");
        remove_backup(&mut c, billing, billing.member, at(20)).await
    });
    assert!(
        lock_waiters(&pool, 1).await,
        "the checked change waits at its write"
    );
    let p = pool.clone();
    let removal = tokio::spawn(async move {
        let mut c = p.acquire().await.expect("conn");
        remove_member(&mut c, owner, billing.member, at(20)).await
    });
    let queued = lock_waiters(&pool, 2).await;
    hold.commit().await.expect("release");
    let changed = change.await.expect("change task");
    removal.await.expect("removal task").expect("removed");
    assert!(queued, "the removal waits for the checked change");
    assert_eq!(changed, Ok(true), "the verified backup is removed");
}

/// BIZ-043, L-2706: an owner's request must wait for the target's own
/// uncommitted request, replace it, and leave only the second code pending.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn overlapping_backup_requests_leave_only_the_last_pending(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let [owner, billing, _] = team(&mut db).await;
    let mut first = pool.begin().await.expect("hold first request");
    let target = billing.member;
    request_backup(
        &mut first,
        &secret(),
        billing,
        (target, BILLING_BACKUP),
        at(1),
    )
    .await
    .expect("member request");
    let p = pool.clone();
    let next = tokio::spawn(async move {
        let mut conn = p.acquire().await.expect("second connection");
        request_backup(&mut conn, &secret(), owner, (target, OWNER_BACKUP), at(2)).await
    });
    let queued = lock_waiters(&pool, 1).await;
    first.commit().await.expect("release first request");
    let code = next.await.expect("owner task").expect("owner request");
    assert!(queued, "owner waited for the member");
    let pending: Vec<Uuid> = sqlx::query_scalar(
        "SELECT mailbox_id FROM businesses.backup_address WHERE member_id = $1 \
         AND removed_at IS NULL AND verified_at IS NULL",
    )
    .bind(target)
    .fetch_all(&mut *db)
    .await
    .expect("pending");
    assert_eq!(pending, [OWNER_BACKUP]);
    let person = (owner.business, target);
    let confirmed = confirm_backup(&mut db, &secret(), person, &code, at(3)).await;
    assert_eq!(confirmed, Ok(true));
    let picks = to(&mut db, owner.business, NoticePurpose::PicksAndRelease).await;
    assert_eq!(picks, [OWNER_BOX, BILLING_BOX, OWNER_BACKUP]);
}

/// TD-BIZ-19 (BIZ-043, SEC-024; Hermes L-2703): removing a backup still waiting for its code is
/// audit-logged on the person with the acting member, and emails nobody; with nothing to remove
/// no row is written.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_19_removing_a_waiting_backup_is_audit_logged(pool: PgPool) {
    let (s, mut db) = (secret(), pool.acquire().await.expect("db"));
    let [owner, billing, _] = team(&mut db).await;
    let asked = (billing.member, BILLING_BACKUP);
    let code = request_backup(&mut db, &s, billing, asked, at(1)).await;
    let code = code.expect("code");
    let acted = audits(&mut db, ACTED_BY_ACTION).await;
    let verified = remove_backup(&mut db, owner, billing.member, at(2)).await;
    assert_eq!(verified, Ok(false), "no verified backup went");
    let on_person: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM ops.audit_log WHERE action = 'businesses.backup_removed' \
         AND subject_id = $1",
    )
    .bind(billing.member)
    .fetch_one(&mut *db)
    .await
    .expect("audit rows");
    assert_eq!(on_person, 1);
    assert_eq!(audits(&mut db, ACTED_BY_ACTION).await, acted + 1);
    assert_eq!(told(&mut db, BILLING_BOX).await, 0, "nothing had changed");
    let at_once = (billing.business, billing.member);
    let late = confirm_backup(&mut db, &s, at_once, &code, at(3)).await;
    assert_eq!(late, Ok(false), "the request is gone");
    let again = remove_backup(&mut db, owner, billing.member, at(4)).await;
    assert_eq!(again, Ok(false));
    assert_eq!(audits(&mut db, "businesses.backup_removed").await, 1);
}

/// Asks for `mailbox` as `who`'s own backup at `t` and returns its code.
async fn ask(db: &mut PgConnection, who: Acting, mailbox: Uuid, t: i64) -> String {
    let asked = request_backup(db, &secret(), who, (who.member, mailbox), at(t)).await;
    asked.expect("asked")
}

/// Enters `code` for `who`'s own backup at `t`.
async fn enter(db: &mut PgConnection, who: Acting, code: &str, t: i64) -> bool {
    let to = (who.business, who.member);
    let taken = confirm_backup(db, &secret(), to, code, at(t)).await;
    taken.expect("read")
}

/// SEC-048, BIZ-040, BIZ-043, D-7645: a new code for the same backup keeps the wrong tries of the
/// earlier ones, also after a removal or another address in between; tries past the fifth never
/// lengthen the wait, which ends 30 minutes after the sends they were made on. A right code ends
/// the count, and another address has its own.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_19_a_new_backup_code_keeps_the_wrong_tries(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [owner, ..] = team(&mut db).await;
    let wrong = |right: &str| {
        if right == "000000" {
            "111111"
        } else {
            "000000"
        }
    };
    let first = ask(&mut db, owner, OWNER_BACKUP, 1).await;
    for _ in 0..4 {
        assert!(!enter(&mut db, owner, wrong(&first), 2).await);
    }
    let second = ask(&mut db, owner, OWNER_BACKUP, 3).await;
    assert!(!enter(&mut db, owner, wrong(&second), 4).await);
    assert!(
        !enter(&mut db, owner, &second, 5).await,
        "five wrong tries over two codes"
    );
    let gone = remove_backup(&mut db, owner, owner.member, at(6)).await;
    assert_eq!(gone, Ok(false));
    let third = ask(&mut db, owner, OWNER_BACKUP, 7).await;
    assert!(!enter(&mut db, owner, &third, 8).await, "after a removal");
    let other = ask(&mut db, owner, CARDS_BACKUP, 9).await;
    assert!(
        enter(&mut db, owner, &other, 10).await,
        "another address has its own count"
    );
    let fourth = ask(&mut db, owner, OWNER_BACKUP, 11).await;
    for _ in 0..6 {
        assert!(!enter(&mut db, owner, wrong(&fourth), 12).await);
    }

    record_step_up(&mut db, owner, at(1804))
        .await
        .expect("code");
    let later = ask(&mut db, owner, OWNER_BACKUP, 1805).await;
    for _ in 0..4 {
        assert!(!enter(&mut db, owner, wrong(&later), 1806).await);
    }
    assert!(
        enter(&mut db, owner, &later, 1807).await,
        "30 minutes after the sends the tries were made on"
    );
    let again = ask(&mut db, owner, OWNER_BACKUP, 1808).await;
    assert!(!enter(&mut db, owner, wrong(&again), 1809).await);
    assert!(
        enter(&mut db, owner, &again, 1810).await,
        "a right code ended the earlier count"
    );
}

/// SEC-048, BIZ-043, D-7645: a teammate confirming the same address ends only their own count, so
/// it gives nobody else's code more than five tries.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_19_a_teammates_right_code_ends_only_their_own_count(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let [_, billing, cards] = team(&mut db).await;
    let theirs = ask(&mut db, billing, BILLING_BACKUP, 1).await;
    let mine = ask(&mut db, cards, BILLING_BACKUP, 2).await;
    assert!(enter(&mut db, cards, &mine, 3).await, "the teammate's own");
    let wrong = if theirs == "000000" {
        "111111"
    } else {
        "000000"
    };
    for _ in 0..5 {
        assert!(!enter(&mut db, billing, wrong, 4).await);
    }
    assert!(!enter(&mut db, billing, &theirs, 5).await, "five were used");
}

/// BIZ-043, BIZ-042 (Hermes L-3315, review): a backup request takes the business row before the
/// member row, the order `record_alert_answer` takes them, so the two never deadlock.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_19_a_request_and_an_alert_answer_never_deadlock(pool: PgPool) {
    let mut db = pool.acquire().await.expect("db");
    let owner = team(&mut db).await[0];
    record_step_up(&mut db, owner, at(0)).await.expect("code");
    let mut answer = pool.begin().await.expect("the answer");
    sqlx::query("SELECT id FROM businesses.business WHERE id = $1 FOR UPDATE")
        .bind(owner.business)
        .execute(&mut *answer)
        .await
        .expect("the business row");
    let p = pool.clone();
    let asked = tokio::spawn(async move {
        let mut c = p.acquire().await.expect("conn");
        request_backup(
            &mut c,
            &secret(),
            owner,
            (owner.member, OWNER_BACKUP),
            at(1),
        )
        .await
    });
    assert!(lock_waiters(&pool, 1).await, "the request is under way");
    sqlx::query("SELECT id FROM businesses.team_member WHERE id = $1 FOR SHARE")
        .bind(owner.member)
        .execute(&mut *answer)
        .await
        .expect("the answer goes on");
    answer.commit().await.expect("answered");
    let code = asked.await.expect("task");
    assert!(code.is_ok(), "the request goes on: {:?}", code.err());
}
