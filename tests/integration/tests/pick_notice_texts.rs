//! The pick notice's text recipients in the database (TXT-035, BIZ-036, BIZ-037; D-6764). Fake
//! IDs and data only; no phone number is stored, only opaque line IDs.
//!
//! With the stored business-texting switch on, a business that chose both gets a pick notice whose
//! `texts` lists the approved phones of its owner and its "Confirm and billing" member (never a
//! "Cards and quotes" member's, never a phone waiting for approval) and whose `to` is the email
//! list as before; an email-only business, or the switch off, gets an empty `texts`.

use askhava_businesses::api::{
    Acting, NoticeChannel, Roles, add_member, add_owner, create, set_notice_channel,
};
use askhava_core::api::{Claimed, Guarded};
use askhava_jobs::api::{JobStatus, move_to};
use askhava_messaging::api::{
    Audience, BusinessEligibility, file_business_eligibility, switch_off, switch_on,
};
use askhava_ops::api::Actor;
use askhava_picks::api::{BUSINESS_NOTICE_KIND, ConfirmSettings, run_pick_notice};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const NOON: &str = "2026-11-09T19:00:00Z";

fn at() -> Timestamp {
    NOON.parse().expect("time")
}

/// The people of one fake business: its ID and the owner's, billing member's and cards member's
/// (member ID, mailbox) pairs.
struct Team {
    business: Uuid,
    owner: (Uuid, Uuid),
    billing: (Uuid, Uuid),
    cards: (Uuid, Uuid),
}

async fn team(db: &mut PgConnection, seed: u128) -> Team {
    let business = create(db, false, at()).await.expect("business");
    let owner_box = Uuid::from_u128(seed + 1);
    let owner = add_owner(db, business, owner_box, at())
        .await
        .expect("owner");
    let by = Acting {
        business,
        member: owner,
    };
    let (billing_box, cards_box) = (Uuid::from_u128(seed + 2), Uuid::from_u128(seed + 3));
    let billing_roles = Roles::new(false, true).expect("roles");
    let billing = add_member(db, by, billing_box, billing_roles, at()).await;
    let cards_roles = Roles::new(true, false).expect("roles");
    let cards = add_member(db, by, cards_box, cards_roles, at()).await;
    Team {
        business,
        owner: (owner, owner_box),
        billing: (billing.expect("billing"), billing_box),
        cards: (cards.expect("cards"), cards_box),
    }
}

/// Links a phone for `by`, approved unless `approved` is false; returns its line ID.
async fn phone(db: &mut PgConnection, business: Uuid, by: Uuid, approved: bool) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO businesses.staff_phone (business_id, linked_by, linked_at, approved_at) \
         VALUES ($1, $2, now(), CASE WHEN $3 THEN now() END) RETURNING id",
    )
    .bind(business)
    .bind(by)
    .bind(approved)
    .fetch_one(db)
    .await
    .expect("phone")
}

/// Files a fake allowed provider answer, then turns the stored business switch on (TXT-035).
async fn switch_texting_on(db: &mut PgConnection) {
    let owner = Uuid::from_u128(0x579);
    let allowed = BusinessEligibility {
        answered_on: "2026-11-04".parse().expect("date"),
        reference: "FAKE-T579-CASE".to_owned(),
        answer: "FAKE-T579 answer text as received.".to_owned(),
        allowed: true,
        campaign_reference: "FAKE-T579-CAMPAIGN".to_owned(),
    };
    file_business_eligibility(db, owner, &allowed, at())
        .await
        .expect("filed");
    let switched = switch_on(db, Audience::Business, (owner, at())).await;
    assert!(switched.expect("switched"), "switch turned on");
}

/// Picks `business` on a fresh job waiting in Awaiting confirm, runs the pick notice and returns
/// the queued notice's payload.
async fn notice(pool: &PgPool, business: Uuid) -> Value {
    let mut db = pool.acquire().await.expect("conn");
    let job = askhava_jobs::api::create(&mut db, at(), false, Actor::System)
        .await
        .expect("job");
    for step in [
        (JobStatus::Intake, JobStatus::Open),
        (JobStatus::Open, JobStatus::QuotesReady),
        (JobStatus::QuotesReady, JobStatus::AwaitingConfirm),
    ] {
        let moved = move_to(&mut db, job, step, at(), Actor::System).await;
        assert!(matches!(moved, Ok(Guarded::Applied(()))), "move");
    }
    let pick: Uuid = sqlx::query_scalar(
        "INSERT INTO picks.pick (job_id, business_id, quote_number, channel, status, picked_at) \
         VALUES ($1, $2, 1, 'page', 'awaiting_confirm', $3) RETURNING id",
    )
    .bind(job)
    .bind(business)
    .bind(at().to_sqlx())
    .fetch_one(&mut *db)
    .await
    .expect("pick");
    let task = Claimed {
        id: 1,
        kind: String::new(),
        payload: json!({"pick": pick, "job": job, "business": business}),
        attempts: 1,
    };
    run_pick_notice(pool.clone(), ConfirmSettings::default(), task)
        .await
        .expect("notice");
    sqlx::query_scalar("SELECT payload FROM core.task WHERE kind = $1 AND payload->>'pick' = $2")
        .bind(BUSINESS_NOTICE_KIND)
        .bind(pick.to_string())
        .fetch_one(&mut *db)
        .await
        .expect("task")
}

/// A business that chose both, with an approved phone for each person and one waiting phone.
async fn both_business(db: &mut PgConnection, seed: u128) -> (Team, [Uuid; 3]) {
    let t = team(db, seed).await;
    let owner_phone = phone(db, t.business, t.owner.0, true).await;
    let billing_phone = phone(db, t.business, t.billing.0, true).await;
    let cards_phone = phone(db, t.business, t.cards.0, true).await;
    phone(db, t.business, t.billing.0, false).await;
    set_notice_channel(db, t.business, (NoticeChannel::Both, true), at())
        .await
        .expect("both");
    (t, [owner_phone, billing_phone, cards_phone])
}

/// TXT-035, BIZ-037, D-6764: switch on and both chosen, `texts` lists the owner's and the
/// billing member's approved phones only, and `to` stays the email list.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn switch_on_and_both_texts_owner_and_billing_phones(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    switch_texting_on(&mut db).await;
    let (t, [owner_phone, billing_phone, _]) = both_business(&mut db, 0x5790).await;
    let payload = notice(&pool, t.business).await;
    assert_eq!(payload["to"], json!([t.owner.1, t.billing.1]));
    assert_eq!(
        payload["texts"],
        json!([
            {"mailbox": t.owner.1, "phone": owner_phone},
            {"mailbox": t.billing.1, "phone": billing_phone},
        ])
    );
}

/// TXT-035, BIZ-036, D-6764: the same business with the stored switch off gets no text.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn switch_off_gives_empty_texts(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    switch_texting_on(&mut db).await;
    let (t, _) = both_business(&mut db, 0x57a0).await;
    let later = at() + jiff::SignedDuration::from_mins(1);
    let off = switch_off(&mut db, Audience::Business, (Uuid::from_u128(0x579), later)).await;
    assert!(off.expect("switched off"), "switch was on");
    let payload = notice(&pool, t.business).await;
    assert_eq!(payload["to"], json!([t.owner.1, t.billing.1]));
    assert_eq!(payload["texts"], json!([]));
}

/// BIZ-036, D-6764: an email-only business with approved phones gets no text, switch on.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn email_only_business_gives_empty_texts(pool: PgPool) {
    let mut db = pool.acquire().await.expect("conn");
    switch_texting_on(&mut db).await;
    let t = team(&mut db, 0x57b0).await;
    phone(&mut db, t.business, t.owner.0, true).await;
    phone(&mut db, t.business, t.billing.0, true).await;
    let payload = notice(&pool, t.business).await;
    assert_eq!(payload["to"], json!([t.owner.1, t.billing.1]));
    assert_eq!(payload["texts"], json!([]));
}
