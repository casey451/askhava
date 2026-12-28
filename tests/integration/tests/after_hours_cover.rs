//! TD-BIZ-47 (T369; BIZ-007, INT-033; D-2702, D-2711, D-3106): the sign-up after-hours answer
//! ticks only while someone covers, and a suspension lasts until a new Yes. A capability save
//! with after-hours yes and nobody covering leaves the tick false and says it was held back; with
//! an owner who has the switch on, a sent test and a current Yes it is ticked; suspend, untick,
//! re-tick leaves the business suspended and out of `covered_night_count` until a new Yes, and the
//! switch page then shows it as suspended, never as taking jobs (D-3239); the emergency-switch
//! page's after-hours step ticks once the owner's Yes is in and is refused before it, listing the
//! steps still missing. With `EMERGENCY_SWITCH_HTML_DIR` set,
//! `td_biz_47_write_pages_for_axe` writes the page with the box for
//! `tests/e2e/emergency_switch_after_hours.spec.ts`. Every ID and mailbox is fake.

use std::collections::BTreeSet;

use jiff::Timestamp;
use laftly_businesses::api::{
    AFTER_HOURS_OFF_KIND, Acting, Capability, CapabilityAnswers, Checks, EMERGENCY_YES_LIFE, Event,
    JobTypeChoice, Known, LargestJob, OFF_REMOVED, OFF_SUSPENDED, Roles, SwitchError, SwitchState,
    add_member, add_owner, apply, covered_night_count, create, record_alert_answer,
    save_capability, send_emergency_test, set_after_hours, set_emergency_emails, set_job_types,
    set_towns, suspend_after_hours, switch_state,
};
use laftly_integration::wait_for_lock_waiters;
use laftly_licensing::api::import_roc_list;
use laftly_ops::api::Actor;
use laftly_portals::api::{
    AfterHoursBox, SUSPENDED_LINE, SwitchStep, after_hours_line, emergency_switch_page_with_box,
    held_back_link, post_step,
};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const TOWN: &str = "lake_havasu_city";
const JOB_TYPE: (&str, &str) = ("hvac_repair", "AC not cooling");

fn az(time: &str) -> Timestamp {
    format!("2026-11-02T{time}-07:00").parse().expect("time")
}

/// Stores the catalog and an ROC list with one R-39 license, and answers what its holder is known
/// by, so [`JOB_TYPE`] may be ticked.
async fn r39_known(db: &mut PgConnection) -> Known<'static> {
    laftly_catalog::api::load_embedded(db)
        .await
        .expect("catalog stored");
    let list = "license_number,class,status,issued_on\nROC900039,R-39,Active,2014-02-03\n";
    import_roc_list(db, "2026-11-02".parse().expect("fake date"), list)
        .await
        .expect("ROC list");
    Known {
        roc_license: Some("ROC900039"),
        city_names: None,
    }
}

fn answers(after_hours: bool) -> CapabilityAnswers {
    CapabilityAnswers {
        ticked: vec![JobTypeChoice::new(JOB_TYPE.0, JOB_TYPE.1)],
        towns: vec![TOWN.to_owned()],
        capability: Capability {
            largest: LargestJob::NoLimit,
            recurring: true,
        },
        after_hours,
    }
}

/// An active business with an owner (mailbox `seed`) and a "Cards and quotes" member (`seed + 1`).
async fn business(db: &mut PgConnection, seed: u128) -> [Acting; 2] {
    let t = az("09:00:00");
    let b = create(db, false, t).await.expect("business");
    let owner = Acting {
        business: b,
        member: add_owner(db, b, Uuid::from_u128(seed), t)
            .await
            .expect("owner"),
    };
    let roles = Roles::new(true, false).expect("roles");
    let cards = add_member(db, owner, Uuid::from_u128(seed + 1), roles, t).await;
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    apply(db, b, Event::Checked(ok), Actor::System, t)
        .await
        .expect("active");
    [
        owner,
        Acting {
            business: b,
            member: cards.expect("member"),
        },
    ]
}

async fn serve_hvac(db: &mut PgConnection, b: Uuid) {
    let actor = Actor::Business(b);
    set_towns(db, b, &[TOWN], actor).await.expect("towns");
    let job = JobTypeChoice::new(JOB_TYPE.0, JOB_TYPE.1);
    let allowed: BTreeSet<_> = [job.clone()].into();
    set_job_types(db, b, &[job], &allowed, actor)
        .await
        .expect("job types");
}

/// `who` turns the switch on, sends the test and answers Yes at `at`.
async fn covers(db: &mut PgConnection, who: Acting, at: Timestamp) {
    set_emergency_emails(db, who, true, at).await.expect("on");
    send_emergency_test(db, who, at).await.expect("test");
    record_alert_answer(db, who, true, at).await.expect("yes");
}

async fn ticked(db: &mut PgConnection, b: Uuid) -> bool {
    sqlx::query_scalar("SELECT after_hours FROM businesses.business WHERE id = $1")
        .bind(b)
        .fetch_one(db)
        .await
        .expect("tick")
}

async fn night(db: &mut PgConnection, at: Timestamp) -> u32 {
    covered_night_count(db, (JOB_TYPE.0, TOWN), (at, EMERGENCY_YES_LIFE))
        .await
        .expect("count")
}

/// TD-BIZ-47 (BIZ-007, INT-033): a capability save with after-hours yes and nobody covering
/// leaves the tick false, says the answer was held back and links to the switch page.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_47_signup_yes_with_nobody_covering_is_held_back(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let [owner, _] = business(&mut db, 0x4700).await;
    let known = r39_known(&mut db).await;
    let b = owner.business;
    // This step owns the after-hours answer only. Even an unchanged write fires this trigger.
    sqlx::raw_sql(
        "CREATE FUNCTION reject_other_ticks() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'unexpected tick write'; END $$;
         CREATE TRIGGER unrelated_ticks BEFORE UPDATE OF overflow_on, speaks_spanish, insured
         ON businesses.business FOR EACH ROW EXECUTE FUNCTION reject_other_ticks()",
    )
    .execute(&mut *db)
    .await
    .expect("guard unrelated ticks");
    let saved = save_capability(
        &mut db,
        b,
        known,
        &answers(true),
        (Actor::System, az("10:00:00")),
    )
    .await
    .expect("saved");
    assert!(saved.after_hours_held);
    assert!(!ticked(&mut db, b).await);
    assert_eq!(night(&mut db, az("23:00:00")).await, 0);
    assert_eq!(
        held_back_link(saved.after_hours_held),
        Some(("/b/emergency-emails", "Emergency emails at any hour"))
    );
    let no = save_capability(
        &mut db,
        b,
        known,
        &answers(false),
        (Actor::System, az("10:01:00")),
    )
    .await;
    assert!(!no.expect("saved").after_hours_held);
    assert_eq!(held_back_link(false), None);
}

/// TD-BIZ-47 (BIZ-007): with an owner who has the switch on, a sent test and a current Yes, the
/// sign-up's after-hours yes is ticked and the business counts at night.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_47_signup_yes_with_a_covering_owner_ticks(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let [owner, _] = business(&mut db, 0x4710).await;
    let known = r39_known(&mut db).await;
    let b = owner.business;
    covers(&mut db, owner, az("10:00:00")).await;
    let saved = save_capability(
        &mut db,
        b,
        known,
        &answers(true),
        (Actor::System, az("10:05:00")),
    )
    .await
    .expect("saved");
    assert!(!saved.after_hours_held);
    assert!(ticked(&mut db, b).await);
    assert_eq!(night(&mut db, az("23:00:00")).await, 1);
    let no = save_capability(
        &mut db,
        b,
        known,
        &answers(false),
        (Actor::System, az("10:10:00")),
    )
    .await;
    assert!(!no.expect("saved").after_hours_held);
    assert!(!ticked(&mut db, b).await, "a later no unticks");
}

/// TD-BIZ-47 (BIZ-007, INT-033, D-2008): suspend, untick, re-tick leaves the business suspended
/// and out of the night count until a new Yes, after which it counts.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_47_untick_and_retick_keeps_a_suspension_until_a_new_yes(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let [owner, _] = business(&mut db, 0x4720).await;
    let b = owner.business;
    serve_hvac(&mut db, b).await;
    covers(&mut db, owner, az("10:00:00")).await;
    let t = (az("10:00:00"), EMERGENCY_YES_LIFE);
    set_after_hours(&mut db, b, true, t).await.expect("tick");
    assert_eq!(night(&mut db, az("23:00:00")).await, 1);
    assert!(
        suspend_after_hours(&mut db, b, az("23:30:00"))
            .await
            .expect("suspend")
    );
    set_after_hours(&mut db, b, false, t).await.expect("untick");
    set_after_hours(&mut db, b, true, t).await.expect("re-tick");
    assert!(ticked(&mut db, b).await);
    assert_eq!(night(&mut db, az("23:40:00")).await, 0, "still suspended");
    record_alert_answer(&mut db, owner, true, az("23:45:00"))
        .await
        .expect("new yes");
    assert_eq!(night(&mut db, az("23:50:00")).await, 1);
}

/// BIZ-007: an active owner with a tested switch and a ticked business.
async fn covered_owner(db: &mut PgConnection) -> Acting {
    let [owner, _] = business(db, 0x4773).await;
    serve_hvac(db, owner.business).await;
    let now = az("10:00:00");
    covers(db, owner, now).await;
    set_after_hours(db, owner.business, true, (now, EMERGENCY_YES_LIFE))
        .await
        .expect("tick");
    owner
}

/// BIZ-007, L-2773: force the business update to fail after the switch write.
/// Yes, No and switch-off must each leave the original answer and business intact.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_after_hours_update_rolls_back_switch_and_answer(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let owner = covered_owner(&mut db).await;
    suspend_after_hours(&mut db, owner.business, az("23:30:00"))
        .await
        .expect("suspend");
    sqlx::query(
        "ALTER TABLE businesses.business ADD CONSTRAINT keep_suspended
         CHECK (after_hours AND after_hours_suspended_at IS NOT NULL)",
    )
    .execute(&mut *db)
    .await
    .expect("refuse a change");
    let now = az("23:40:00");
    for step in [
        SwitchStep::Answer(true),
        SwitchStep::Answer(false),
        SwitchStep::Switch(false),
    ] {
        let result = post_step(&mut db, owner, (step, "tok"), now).await;
        assert_eq!(result, Err(SwitchError::Database));
        let original: bool = sqlx::query_scalar(
            "SELECT switch_on AND test_sent_at IS NOT NULL AND yes_at IS NOT DISTINCT FROM $2
             FROM businesses.emergency_switch WHERE member_id = $1",
        )
        .bind(owner.member)
        .bind(jiff_sqlx::Timestamp::from(az("10:00:00")))
        .fetch_one(&mut *db)
        .await
        .expect("answer");
        assert!(original);
        assert!(ticked(&mut db, owner.business).await);
        assert_eq!(night(&mut db, now).await, 0);
    }
}

/// The removal audit and the alert to the owner must be committed together.
async fn removal_effects(db: &mut PgConnection, owner: Acting) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM ops.audit_log WHERE subject_id = $1
                  AND action = 'businesses.after_hours_removed'),
                (SELECT count(*) FROM core.task WHERE kind = $2
                  AND payload->>'business' = $1::uuid::text
                  AND payload->>'member' = $3::uuid::text AND payload->>'reason' = $4)",
    )
    .bind(owner.business)
    .bind(AFTER_HOURS_OFF_KIND)
    .bind(owner.member)
    .bind(OFF_REMOVED)
    .fetch_one(db)
    .await
    .expect("removal audit and owner notice")
}

/// L-0336, BIZ-007: failure at the last write must roll back the switch, tick and audit.
/// Retrying from the page removes cover once, even when the owner repeats the POST.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_owner_notice_rolls_back_last_switch_off(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let owner = covered_owner(&mut db).await;
    let step = (SwitchStep::Switch(false), "tok");
    let at = (az("23:00:00"), EMERGENCY_YES_LIFE);
    let before = switch_state(&mut db, owner, at).await.expect("switch");
    assert!(before.on && before.test_sent && before.yes_current);
    sqlx::query(
        "ALTER TABLE core.task ADD CONSTRAINT refuse_notice
         CHECK (kind <> 'businesses.after_hours_off')",
    )
    .execute(&mut *db)
    .await
    .expect("block owner notification");
    let failed = post_step(&mut db, owner, step, at.0).await;
    assert_eq!(failed, Err(SwitchError::Database));
    assert_eq!(switch_state(&mut db, owner, at).await, Ok(before));
    assert!(ticked(&mut db, owner.business).await);
    assert_eq!(night(&mut db, at.0).await, 1);
    assert_eq!(removal_effects(&mut db, owner).await, (0, 0));

    sqlx::query("ALTER TABLE core.task DROP CONSTRAINT refuse_notice")
        .execute(&mut *db)
        .await
        .expect("allow owner notification");
    for now in [az("23:01:00"), az("23:02:00")] {
        post_step(&mut db, owner, step, now)
            .await
            .expect("switch off");
        assert_eq!(
            switch_state(&mut db, owner, (now, at.1)).await,
            Ok(SwitchState::default())
        );
        assert!(!ticked(&mut db, owner.business).await);
        assert_eq!(night(&mut db, now).await, 0);
        assert_eq!(removal_effects(&mut db, owner).await, (1, 1));
    }
}

/// BIZ-007, INT-033: a Yes waiting on a later suspension cannot clear it.
/// Only a subsequent qualifying Yes restores the count.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn delayed_yes_cannot_clear_a_newer_suspension(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let owner = covered_owner(&mut db).await;
    let mut hold = pool.begin().await.expect("holder");
    assert!(
        suspend_after_hours(&mut hold, owner.business, az("23:30:00"))
            .await
            .expect("suspend")
    );
    let p = pool.clone();
    let earlier = tokio::spawn(async move {
        let mut c = p.acquire().await.expect("connection");
        record_alert_answer(&mut c, owner, true, az("23:29:00")).await
    });
    assert!(wait_for_lock_waiters(&pool, 1).await);
    hold.commit().await.expect("commit suspension");
    earlier.await.expect("worker").expect("earlier answer");
    assert_eq!(night(&mut db, az("23:30:00")).await, 0);
    record_alert_answer(&mut db, owner, true, az("23:30:00"))
        .await
        .expect("same timestamp is not later");
    assert_eq!(night(&mut db, az("23:31:00")).await, 0);
    record_alert_answer(&mut db, owner, true, az("23:32:00"))
        .await
        .expect("new answer");
    assert_eq!(night(&mut db, az("23:33:00")).await, 1);
}

/// BIZ-007, BIZ-042: a subsequent No waits for the qualifying Yes and removes
/// the last covering answer and tick together.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn no_after_a_qualifying_yes_removes_the_last_cover(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let owner = covered_owner(&mut db).await;
    suspend_after_hours(&mut db, owner.business, az("23:30:00"))
        .await
        .expect("suspend");
    let mut hold = pool.begin().await.expect("holder");
    record_alert_answer(&mut hold, owner, true, az("23:31:00"))
        .await
        .expect("new answer");
    let p = pool.clone();
    let no = tokio::spawn(async move {
        let mut c = p.acquire().await.expect("connection");
        record_alert_answer(&mut c, owner, false, az("23:32:00")).await
    });
    assert!(wait_for_lock_waiters(&pool, 1).await);
    hold.commit().await.expect("commit answer");
    no.await.expect("worker").expect("no");
    let now = az("23:33:00");
    let state = switch_state(&mut db, owner, (now, EMERGENCY_YES_LIFE))
        .await
        .expect("state");
    assert!(state.on && state.test_sent && !state.yes_current);
    assert!(!ticked(&mut db, owner.business).await);
    assert_eq!(night(&mut db, now).await, 0);
}

/// TD-BIZ-47 (BIZ-007): the switch page's after-hours step is refused before the owner's Yes,
/// listing the steps still missing, and ticks once it is in; a "Cards and quotes" member gets no
/// box and is refused.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_47_switch_page_ticks_only_after_the_owners_yes(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let [owner, cards] = business(&mut db, 0x4730).await;
    let (b, t) = (owner.business, az("10:00:00"));
    let first = post_step(&mut db, owner, (SwitchStep::Switch(true), "tok"), t).await;
    assert!(first.expect("on").contains(&after_hours_line()));
    let tick = (SwitchStep::AfterHours(true), "tok");
    let refused = post_step(&mut db, owner, tick, t).await.expect("page");
    assert!(refused.contains(r#"id="after-hours-refused""#));
    assert!(refused.contains("Send a test emergency email."));
    assert!(!refused.contains("Turn on emergency emails at any hour."));
    assert!(!ticked(&mut db, b).await);
    post_step(&mut db, owner, (SwitchStep::SendTest, "tok"), t)
        .await
        .expect("test");
    post_step(&mut db, owner, (SwitchStep::Answer(true), "tok"), t)
        .await
        .expect("yes");
    let on = post_step(&mut db, owner, tick, t).await.expect("page");
    assert!(!on.contains(r#"id="after-hours-refused""#));
    assert!(on.contains(r#"value="after_hours_off""#));
    assert!(ticked(&mut db, b).await);
    let other = post_step(&mut db, cards, (SwitchStep::Switch(true), "tok"), t).await;
    assert!(!other.expect("page").contains(r#"id="after-hours-title""#));
    let denied = post_step(&mut db, cards, (SwitchStep::AfterHours(false), "tok"), t).await;
    assert_eq!(denied, Err(SwitchError::NotAllowed));
    assert!(ticked(&mut db, b).await);
    let off = post_step(&mut db, owner, (SwitchStep::AfterHours(false), "tok"), t).await;
    assert!(off.expect("page").contains(r#"value="after_hours_on""#));
    assert!(!ticked(&mut db, b).await);
    assert_eq!(
        SwitchStep::from_form("after_hours_on"),
        Some(SwitchStep::AfterHours(true))
    );
    assert_eq!(
        SwitchStep::from_form("after_hours_off"),
        Some(SwitchStep::AfterHours(false))
    );
}

/// TD-BIZ-47 (BIZ-007, INT-033, D-3239): a suspended business that is still ticked sees the
/// suspended line on the switch page, never that it is taking emergency jobs at night; a new Yes
/// ends the suspension and the page says it is taking them again.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_47_switch_page_says_a_suspended_business_is_not_taking_jobs(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let [owner, _] = business(&mut db, 0x4740).await;
    let (b, t) = (owner.business, az("10:00:00"));
    covers(&mut db, owner, t).await;
    let tick = (SwitchStep::AfterHours(true), "tok");
    let on = post_step(&mut db, owner, tick, t).await.expect("page");
    assert!(on.contains(r#"id="after-hours-on""#));
    assert!(!on.contains(SUSPENDED_LINE));
    assert!(
        suspend_after_hours(&mut db, b, az("23:30:00"))
            .await
            .expect("suspend")
    );
    let page = post_step(&mut db, owner, (SwitchStep::Switch(true), "tok"), t).await;
    let page = page.expect("page");
    assert!(ticked(&mut db, b).await);
    assert!(page.contains(r#"id="after-hours-suspended""#));
    assert!(page.contains(SUSPENDED_LINE));
    assert!(!page.contains(r#"id="after-hours-on""#));
    assert!(!page.contains("You're taking emergency jobs"));
    let yes = (SwitchStep::Answer(true), "tok");
    let again = post_step(&mut db, owner, yes, az("23:45:00")).await;
    let again = again.expect("page");
    assert!(again.contains(r#"id="after-hours-on""#));
    assert!(!again.contains(SUSPENDED_LINE));
}

/// The e2e axe scan's pages: written only when `EMERGENCY_SWITCH_HTML_DIR` is set.
#[test]
fn td_biz_47_write_pages_for_axe() {
    let Some(dir) = std::env::var_os("EMERGENCY_SWITCH_HTML_DIR") else {
        return;
    };
    let fresh = SwitchState {
        on: true,
        test_sent: false,
        yes_current: false,
    };
    let done = SwitchState {
        on: true,
        test_sent: true,
        yes_current: true,
    };
    let pages = [
        ("unticked", done, AfterHoursBox::default()),
        (
            "ticked",
            done,
            AfterHoursBox {
                ticked: true,
                refused: false,
                suspended: false,
            },
        ),
        (
            "suspended",
            done,
            AfterHoursBox {
                ticked: true,
                refused: false,
                suspended: true,
            },
        ),
        (
            "refused",
            fresh,
            AfterHoursBox {
                ticked: false,
                refused: true,
                suspended: false,
            },
        ),
    ];
    for (name, state, after_hours) in pages {
        let html =
            emergency_switch_page_with_box(state, (false, false), Some(after_hours), "fake-csrf")
                .expect("page renders");
        let path = std::path::Path::new(&dir).join(format!("{name}.html"));
        std::fs::write(path, html).expect("page written");
    }
}

/// TD-BIZ-47 (BIZ-007; Hermes L-2768): a tick racing the only covering member's switch-off never
/// leaves the business ticked with nobody covering. The business row is held while the tick
/// starts and the owner turns the switch off; once it is released the tick is refused, or the
/// switch-off's recheck removes it and queues the owner's email.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_47_a_tick_racing_the_last_switch_off_leaves_no_uncovered_tick(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    let [owner, _] = business(&mut db, 0x4730).await;
    let b = owner.business;
    serve_hvac(&mut db, b).await;
    covers(&mut db, owner, az("10:00:00")).await;
    let mut hold = pool.begin().await.expect("holder");
    let lock = sqlx::query("SELECT id FROM businesses.business WHERE id = $1 FOR UPDATE");
    lock.bind(b)
        .execute(&mut *hold)
        .await
        .expect("hold the row");
    let p = pool.clone();
    let tick = tokio::spawn(async move {
        let mut c = p.acquire().await.expect("conn");
        let t = (az("10:05:00"), EMERGENCY_YES_LIFE);
        set_after_hours(&mut c, b, true, t).await
    });
    assert!(
        wait_for_lock_waiters(&pool, 1).await,
        "the tick waits on the row"
    );
    let p = pool.clone();
    let off = tokio::spawn(async move {
        let mut c = p.acquire().await.expect("conn");
        set_emergency_emails(&mut c, owner, false, az("10:05:00")).await
    });
    let _ = wait_for_lock_waiters(&pool, 2).await;
    hold.commit().await.expect("release");
    let ticked_ok = tick.await.expect("tick task");
    off.await.expect("off task").expect("switch off");
    let emails: i64 = sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = $1")
        .bind(AFTER_HOURS_OFF_KIND)
        .fetch_one(&pool)
        .await
        .expect("emails");
    assert!(!ticked(&mut db, b).await, "no tick with nobody covering");
    assert!(
        ticked_ok == Err(SwitchError::NoCover) || emails == 1,
        "refused, or removed with the owner's email: {ticked_ok:?}, {emails} emails"
    );
}

/// BIZ-007 (Hermes L-2766): a suspension and the removal of the tick in the same second are two
/// events, so the owner gets both emails, each with its own reason.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_suspension_and_a_removal_in_one_second_send_both_emails(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let owner = covered_owner(&mut db).await;
    let now = az("23:30:00");
    let suspended = suspend_after_hours(&mut db, owner.business, now).await;
    assert!(suspended.expect("suspend"));
    set_emergency_emails(&mut db, owner, false, now)
        .await
        .expect("switch off");
    let reasons: Vec<String> =
        sqlx::query_scalar("SELECT payload->>'reason' FROM core.task WHERE kind = $1 ORDER BY id")
            .bind(AFTER_HOURS_OFF_KIND)
            .fetch_all(&mut *db)
            .await
            .expect("tasks");
    assert_eq!(reasons, [OFF_SUSPENDED, OFF_REMOVED]);
}
