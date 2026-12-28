//! JOB-010, CARD-023: exercise the signed carrier route, persisted card and checked photo handler.

use super::{
    ADDRESS, DOOR, at, fixture, holders, linked, release_with, request, route_texts, run_pictures,
    secret, setup,
};
use jiff_sqlx::ToSqlx;
use laftly_core::api::IdSecret;
use laftly_intake::api::{
    JobText, JobTextKeys, JobTextStep, job_text_step, later_details, later_photos,
};
use laftly_jobs::api::{JobStatus, current, job_number, move_to};
use laftly_ops::api::Actor;
use serde_json::{Value, json};
use sqlx::{PgPool, types::Uuid};

/// A real signed intake, approval and release. Move to the timer's destination
/// and run its text handler, leaving the carrier handoff under the test's control.
async fn ready(pool: &PgPool) -> (fixture::Kit, Uuid) {
    let mut conn = pool.acquire().await.expect("db").detach();
    setup(&mut conn, &[DOOR]).await;
    let mut kit = fixture::make_kit(pool, conn, 783, false).await;
    let steps = [
        "my front door is sticking badly",
        "86403",
        "2",
        "door repair",
        "1",
        "not sure",
        "it sticks at the top",
        "no",
        ADDRESS,
        "SEND",
    ];
    route_texts(&kit, &steps, 0).await;
    let req = request(&mut kit.db, kit.her).await;
    let job = linked(&mut kit.db, req, "job.handyman.none").await;
    release_with(pool, fixture::vault).await;
    assert_eq!(holders(&mut kit.db, job).await.len(), 1);
    let step = (JobStatus::Open, JobStatus::NoQuotesYet);
    assert!(
        move_to(&mut kit.db, job, step, at(1860), Actor::System)
            .await
            .expect("timer")
            .applied()
            .is_some()
    );
    let number = job_number(&mut kit.db, job).await.expect("number");
    let version = current(&mut kit.db, job).await.expect("job").version;
    let text = JobText {
        job,
        version,
        template: "no_quotes_yet",
        values: json!({"job":number}),
    };
    let keys = JobTextKeys::new(
        IdSecret::new(1, secret()).expect("link"),
        secret(),
        fixture::vault(),
    );
    let queued = job_text_step(&mut kit.db, &keys, &text, at(1860))
        .await
        .expect("prompt");
    assert!(matches!(queued, JobTextStep::Queued(_)));
    (kit, job)
}

/// Simulate a successful handoff while leaving unrelated messages queued.
async fn delivered(kit: &fixture::Kit, template: &str, minute: i64) {
    let n = sqlx::query("UPDATE messaging.outbox SET status='sent',sent_at=$3,body=NULL,provider_sid=$4 WHERE recipient_id=$1 AND template_id=$2 AND status='queued'")
        .bind(kit.her).bind(template).bind(at(minute).to_sqlx()).bind(format!("SM{minute:032x}"))
        .execute(&kit.pool).await.expect("carrier handoff").rows_affected();
    assert_eq!(n, 1, "{template}");
}

/// No cancellation on a queued notice, and one explicit close after the handoff.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn close_needs_a_sent_prompt(pool: PgPool) {
    let (mut kit, job) = ready(&pool).await;
    route_texts(&kit, &["3"], 1861).await;
    assert!(
        current(&mut kit.db, job)
            .await
            .expect("still open")
            .status
            .awaits_details()
    );
    delivered(&kit, "no_quotes_yet", 1862).await;
    route_texts(&kit, &["3"], 1863).await;
    assert_eq!(
        current(&mut kit.db, job).await.expect("job").status.code(),
        "cancelled"
    );
    assert_eq!(fixture::texts(&kit, "job_closed").await, 1);
}

/// Waiting consumes the prompt without moving or restarting the job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn wait_retires_the_menu(pool: PgPool) {
    let (mut kit, job) = ready(&pool).await;
    let before = current(&mut kit.db, job).await.expect("job");
    delivered(&kit, "no_quotes_yet", 1861).await;
    route_texts(&kit, &["2", "3"], 1862).await;
    assert_eq!(fixture::texts(&kit, "details_wait").await, 1);
    let after = current(&mut kit.db, job).await.expect("job");
    assert!(after.status.awaits_details());
    assert_eq!(before.timer_from, after.timer_from);
    assert_eq!(before.timer_version, after.timer_version);
}

async fn notices(pool: &PgPool) -> Vec<Value> {
    sqlx::query_scalar("SELECT payload FROM core.task WHERE kind='messaging.business_notice' AND payload->>'template'='job_details_notice'")
        .fetch_all(pool).await.expect("email tasks")
}

/// Only the follow-up appears. The email task names the original business and carries no words.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn follow_up_text_and_recipients(pool: PgPool) {
    let (mut kit, job) = ready(&pool).await;
    delivered(&kit, "no_quotes_yet", 1861).await;
    route_texts(&kit, &["1"], 1862).await;
    assert!(
        later_details(&mut kit.db, job)
            .await
            .expect("not yet")
            .is_empty()
    );
    delivered(&kit, "details_ask", 1863).await;
    route_texts(&kit, &["the bottom hinge squeaks", "3"], 1864).await;
    let kept = later_details(&mut kit.db, job).await.expect("addition");
    assert_eq!(kept.len(), 1);
    assert!(kept[0].contains("bottom hinge") && !kept[0].contains("front door"));
    let mail = notices(&pool).await;
    assert_eq!(mail.len(), 1);
    let business = holders(&mut kit.db, job).await[0];
    assert_eq!(mail[0]["business"], json!(business));
    assert_eq!(mail[0]["texts"], json!([]));
    assert!(!mail[0].to_string().contains("hinge"));
    assert!(
        current(&mut kit.db, job)
            .await
            .expect("job")
            .status
            .awaits_details()
    );
}

/// A photo must be explicitly confirmed even when requested from the no-quotes menu.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn later_picture_waits_for_yes(pool: PgPool) {
    let (mut kit, job) = ready(&pool).await;
    delivered(&kit, "no_quotes_yet", 1861).await;
    route_texts(&kit, &["1"], 1862).await;
    delivered(&kit, "details_ask", 1863).await;
    let (message, media) = (fixture::mm(3030), fixture::me(3030));
    let url = fixture::media_url(&message, &media);
    let posted = fixture::picture(&kit, (&message, ""), &[&url], 1864).await;
    assert_eq!(posted.as_u16(), 200);
    kit.serve(&media, fixture::png(640, 480));
    run_pictures(&kit, 1865).await;
    assert!(
        later_photos(&mut kit.db, job)
            .await
            .expect("unconfirmed")
            .is_empty()
    );
    assert!(notices(&pool).await.is_empty());
    delivered(&kit, "photo_check", 1866).await;
    route_texts(&kit, &["YES"], 1867).await;
    assert_eq!(
        later_photos(&mut kit.db, job)
            .await
            .expect("confirmed")
            .len(),
        1
    );
    assert_eq!(notices(&pool).await.len(), 1);
}
