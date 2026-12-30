//! INT-023: check the approved card before a quote exists, even if nobody matches.
use super::*;
use laftly_intake::api::{JobText, JobTextKeys, JobTextSkip, JobTextStep, job_text_step};

async fn count(db: &mut PgConnection, request: Uuid) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM ops.alert WHERE subject_id=$1 AND kind LIKE 'intake.call_back%'",
    )
    .bind(request)
    .fetch_one(db)
    .await
    .unwrap()
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn approved_card_replay_and_first_quote_share_one_alert(pool: PgPool) {
    let mut db = setup(&pool).await;
    for (phone, matched) in [("+19995550181", false), ("+19995550182", true)] {
        if matched {
            business(&mut db, 1, Shape::default()).await;
        }
        let r = request(&mut db, phone, ts(DAY)).await;
        let card = store(&mut db, r, r.job, false).await;
        show(&mut db, r, &card, ts(DAY)).await;
        send_word(&mut db, r, later(DAY, 1)).await;
        let digest = card_digest(card.text());
        let ids = (r.conversation, r.job, digest.as_str());
        for minute in [2, 3] {
            let sent = send_approved(&mut db, &keys(), ids, later(DAY, minute))
                .await
                .unwrap();
            assert!(matches!(sent, CardsSent::Sent { text: None, .. }));
            assert_eq!(count(&mut db, r.conversation).await, 1);
        }
        if matched {
            let keys = JobTextKeys::new(
                laftly_core::api::IdSecret::new(1, secret()).unwrap(),
                secret(),
                vault(),
            );
            let notice = JobText {
                job: r.job,
                version: current(&mut db, r.job).await.unwrap().version,
                template: "first_quote",
                values: serde_json::json!({}),
            };
            assert_eq!(
                job_text_step(&mut db, &keys, &notice, later(DAY, 4))
                    .await
                    .unwrap(),
                JobTextStep::Skipped(JobTextSkip::NotTextable)
            );
            assert_eq!(count(&mut db, r.conversation).await, 1);
        }
    }
}
