//! Sample picks on sent cards. Share the job-page sign-in and card fixtures.
//! Requirements: BIZ-042, SEC-019, SEC-026.

use super::{
    CookieJar, Method, PgPool, Reply, Router, SignInAddress, Timestamp, Uuid, answer, carded,
    job_router, open_page, owner, request, sign_in, sign_request,
};

/// BIZ-042: the card was displayed and sent, in addition to assigning its recipient.
async fn mark_sent(pool: &PgPool, job: Uuid) {
    let text = "AC not cooling";
    let sql = "INSERT INTO quotes.shown_card (request_id, job_id, digest, card_text, town, place,
               photo_ids, category, candidates, emergency, recorded_at, sent_at) VALUES
               (gen_random_uuid(), $1, $2, $3, 'Fake Town', 'house', '{}', 'hvac_repair',
               '{AC not cooling}', false, now(), now())";
    sqlx::query(sql)
        .bind(job)
        .bind(laftly_quotes::api::card_digest(text))
        .bind(text)
        .execute(pool)
        .await
        .expect("card sent");
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn assigned_but_unsent_card_does_not_allow_sample(pool: PgPool) {
    let (business, jar) = owner(&pool).await;
    let (_, n) = carded(&pool, business).await;
    let app = job_router(&pool);
    assert_eq!(
        sample_post(&app, &jar, n, "step=send_pick").await.status,
        404
    );
    assert_eq!(queued(&pool).await, 0);
}

/// BIZ-042: a signed-in member presses a button on the sample screen.
async fn sample_post(app: &Router, jar: &CookieJar, number: i64, action: &str) -> Reply {
    let csrf = laftly_portals::api::csrf_token(jar).expect("csrf");
    let path = format!("/b/jobs/{number}/sample-pick");
    let form = format!("csrf={csrf}&app=gmail&{action}");
    answer(app, sign_request(&Method::POST, &path, jar, form)).await
}

async fn queued(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.task WHERE kind = 'businesses.sample_pick'")
        .fetch_one(pool)
        .await
        .expect("sample count")
}

async fn yes_recorded(pool: &PgPool) -> bool {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM businesses.email_check WHERE pick_alert_yes_at IS NOT NULL)",
    )
    .fetch_one(pool)
    .await
    .expect("alert answer")
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn sample_offer_preserves_card_and_only_submitting_queues_mail(pool: PgPool) {
    let (business, jar) = owner(&pool).await;
    let (job, n) = carded(&pool, business).await;
    mark_sent(&pool, job).await;
    let app = job_router(&pool);
    let path = format!("/b/jobs/{n}/sample-pick");
    assert_eq!(open_page(&app, "9999999", &jar).await.status, 404);
    let first = open_page(&app, &n.to_string(), &jar).await;
    assert_eq!(first.status, 200);
    assert!(first.text.contains(&path));
    assert!(first.text.contains("Your quote"));
    let second = open_page(&app, &n.to_string(), &jar).await;
    assert!(!second.text.contains(&path));
    let screen = answer(&app, request(&format!("{path}?app=gmail"), &jar)).await;
    assert!(!screen.text.contains("Did your phone alert you?"));
    assert!(screen.text.contains(&format!("Back to job {n}")));
    assert_eq!(
        sample_post(&app, &jar, n + 1, "step=send_pick")
            .await
            .status,
        404
    );
    assert_eq!(
        sample_post(&app, &jar, n, "step=send_pick&alert=yes")
            .await
            .status,
        400
    );
    assert_eq!(queued(&pool).await, 0);
    assert_eq!(sample_post(&app, &jar, n, "alert=yes").await.status, 400);
    assert!(!yes_recorded(&pool).await);
    check_answers(&pool, &app, &jar, n).await;
}

async fn check_answers(pool: &PgPool, app: &Router, jar: &CookieJar, n: i64) {
    let sent = sample_post(app, jar, n, "step=send_pick").await;
    assert!(sent.text.contains("Your sample pick is queued"));
    assert_eq!(queued(pool).await, 1);
    assert!(sent.text.contains("Did your phone alert you?"));
    let second = sent
        .text
        .split_once(r#"name="queued" value=""#)
        .expect("queued field")
        .1
        .split('"')
        .next()
        .expect("time");
    let yes = sample_post(app, jar, n, &format!("alert=yes&queued={second}")).await;
    assert_eq!(yes.location, Some(format!("/b/jobs/{n}")));
    assert!(yes_recorded(pool).await);
    let no = sample_post(app, jar, n, &format!("alert=no&queued={second}")).await;
    assert!(no.text.contains("Give our emails their own alert"));
    assert!(!yes_recorded(pool).await);
    assert_eq!(queued(pool).await, 1);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn cards_only_member_cannot_request_or_answer_a_sample(pool: PgPool) {
    use laftly_businesses::api::{Acting, Roles, add_member};
    let (business, _) = owner(&pool).await;
    let (job, n) = carded(&pool, business).await;
    mark_sent(&pool, job).await;
    let member = sqlx::query_scalar("SELECT id FROM businesses.team_member WHERE is_owner")
        .fetch_one(&pool)
        .await
        .expect("owner");
    let mailbox = Uuid::new_v4();
    let roles = Roles::new(true, false).expect("cards");
    let mut db = pool.acquire().await.expect("db");
    add_member(
        &mut db,
        Acting { business, member },
        mailbox,
        roles,
        Timestamp::now(),
    )
    .await
    .expect("member");
    drop(db);
    let jar = sign_in(&pool, SignInAddress { business, mailbox }).await;
    let app = job_router(&pool);
    let card = open_page(&app, &n.to_string(), &jar).await;
    assert_eq!(card.status, 200);
    assert!(!card.text.contains("Send a sample pick"));
    assert_eq!(
        open_page(&app, &format!("{n}/sample-pick"), &jar)
            .await
            .status,
        404
    );
    for action in ["step=send_pick", "alert=yes"] {
        assert_eq!(sample_post(&app, &jar, n, action).await.status, 404);
    }
    assert_eq!(queued(&pool).await, 0);
    assert!(!yes_recorded(&pool).await);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn failed_render_leaves_the_first_offer_available(pool: PgPool) {
    use laftly_portals::api::{business_principal, with_sample_offer};
    let (_, jar) = owner(&pool).await;
    let mut db = pool.acquire().await.expect("connection");
    let now = Timestamp::now();
    let who = business_principal(&mut db, &jar, now)
        .await
        .expect("session")
        .expect("owner");
    let failed = with_sample_offer(&mut db, &who, now, |first| {
        assert!(first);
        Err("render")
    })
    .await;
    assert_eq!(failed, Err("render"));
    for expected in [true, false] {
        let shown = with_sample_offer(&mut db, &who, now, |first| {
            assert_eq!(first, expected);
            Ok(String::new())
        })
        .await;
        assert!(shown.is_ok());
    }
}
