//! Quiet-hour scheduling and immediate exceptions on retry (TD-TXT-35, QH-001).

use super::*;

/// TD-TXT-35 (QH-001, QH-006, D-2307): a first text whose retry runs at 22:00 Arizona time runs
/// only the opt-out and HELP steps and queues the rest for 08:00:00, which then queues her consent
/// reply; nothing is queued at night.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_35_a_retry_at_22_00_waits_for_8_a_m(pool: PgPool) {
    let (server, clock) = (stand_in(), clock_at("2026-11-13T04:55:00Z"));
    let route = hooks(&pool, &clock, SEAL);
    let sid = deliver_unreadable_sender(&route, server.1, "my tap drips").await;
    let id = inbox(&pool, &sid).await;
    let before = outbox_rows(&pool).await;
    clock.advance(SignedDuration::from_mins(5));
    let retry = worker(server.1, &clock, SEAL);
    run_due(&pool, &retry, &clock).await;
    assert_eq!(outbox_rows(&pool).await, before, "nothing queued at 22:00");
    let eight: Timestamp = "2026-11-13T15:00:00Z".parse().expect("08:00 Arizona");
    let held = format!("{RETRY_KIND}:{id}:held");
    let tasks = retries(&pool).await;
    assert!(
        tasks.iter().any(|t| t.0 == held && t.2 == eight && !t.3),
        "{tasks:?}"
    );
    clock.set(eight);
    run_due(&pool, &retry, &clock).await;
    // CON-031, INT-043 (D-4360): the consent text, then the ZIP question as its own text.
    assert_eq!(
        outbox_rows(&pool).await,
        before + 2,
        "her reply is queued at 08:00"
    );
    let consent: i64 =
        sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE template_id = 'consent'")
            .fetch_one(&pool)
            .await
            .expect("outbox");
    assert_eq!(consent, 1, "the reply is her consent text");
    assert!(retries(&pool).await.iter().all(|t| t.3));
}

/// TD-TXT-35 (CON-008, CON-018, CON-030, QH-001, QH-004, D-2307): a HELP and a STOP whose retries
/// run at 22:00 Arizona time are applied at once (the HELP reply is an any-hour text; Twilio sent
/// the STOP's one confirmation), and nothing is held for 8 a.m. or queued besides the HELP reply.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_35_a_help_or_stop_retried_at_22_00_runs_now_and_sends_nothing_else(pool: PgPool) {
    let (server, clock) = (stand_in(), clock_at("2026-11-13T04:55:00Z"));
    let route = hooks(&pool, &clock, SEAL);
    let help = deliver_unreadable_sender(&route, server.1, "HELP").await;
    let stop = deliver_unreadable_sender(&route, server.1, "STOP").await;
    let (help, stop) = (inbox(&pool, &help).await, inbox(&pool, &stop).await);
    let before = outbox_rows(&pool).await;
    clock.advance(SignedDuration::from_mins(5));
    run_due(&pool, &worker(server.1, &clock, SEAL), &clock).await;
    let replies = "SELECT count(*) FROM messaging.outbox WHERE template_id = 'help_reply' \
                   AND $1 = ANY(subject_ids)";
    assert_eq!(
        count(&pool, replies, help).await,
        1,
        "HELP answered at 22:00"
    );
    let listed = "SELECT count(*) FROM messaging.optout_event WHERE inbox_id = $1";
    assert_eq!(count(&pool, listed, stop).await, 1, "STOP applied at 22:00");
    assert_eq!(template_rows(&pool, "opt_out_confirmation").await, 0);
    assert_eq!(outbox_rows(&pool).await, before + 1, "only the HELP reply");
    let tasks = retries(&pool).await;
    assert!(
        tasks.iter().all(|t| t.3 && !t.0.ends_with(":held")),
        "{tasks:?}"
    );
}

/// TD-TXT-35 (QH-001, QH-004, INT-004, D-2307): an emergency text whose retry runs at 22:00
/// Arizona time runs every step at once (its 911 text is an any-hour text) and holds nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_35_an_emergency_retried_at_night_runs_every_step(pool: PgPool) {
    let (server, clock) = (stand_in(), clock_at("2026-11-13T04:55:00Z"));
    let route = hooks(&pool, &clock, SEAL);
    let sid = deliver_unreadable_sender(&route, server.1, "I smell gas in my kitchen").await;
    let id = inbox(&pool, &sid).await;
    let before = outbox_rows(&pool).await;
    clock.advance(SignedDuration::from_mins(5));
    run_due(&pool, &worker(server.1, &clock, SEAL), &clock).await;
    let events = "SELECT count(*) FROM intake.emergency_event WHERE inbox_id = $1";
    assert_eq!(
        count(&pool, events, id).await,
        1,
        "the emergency step ran at night"
    );
    assert!(
        outbox_rows(&pool).await > before,
        "its any-hour text is queued"
    );
    assert_eq!(handled(&pool, id).await, 1);
    let tasks = retries(&pool).await;
    assert!(
        tasks.iter().all(|t| t.3 && !t.0.ends_with(":held")),
        "{tasks:?}"
    );
}

/// QH-001, TXT-020 (Hermes L-0139): the retry reads the time again after its newer-row reads, so
/// a retry whose reads run past 8 p.m. Arizona queues nothing and is held for 8 a.m.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_35_a_retry_whose_reads_cross_8_p_m_waits_for_8_a_m(pool: PgPool) {
    let (server, clock) = (stand_in(), clock_at("2026-11-13T02:54:50Z"));
    let route = hooks(&pool, &clock, SEAL);
    let sid = deliver_unreadable_sender(&route, server.1, "my tap drips").await;
    let id = inbox(&pool, &sid).await;
    clock.advance(SignedDuration::from_mins(1));
    let other = sms_from(server.1, "+19285550182", "my fence leans").await;
    assert_eq!(post(&route, &other).await, StatusCode::OK);
    let before = outbox_rows(&pool).await;
    clock.set("2026-11-13T02:59:50Z".parse().expect("19:59:50 Arizona"));
    let slow = SignedDuration::from_secs(20);
    run_due(&pool, &slow_worker(server.1, &clock, SEAL, slow), &clock).await;
    assert_eq!(
        outbox_rows(&pool).await,
        before,
        "nothing queued past 8 p.m."
    );
    let eight: Timestamp = "2026-11-13T15:00:00Z".parse().expect("08:00 Arizona");
    let held = format!("{RETRY_KIND}:{id}:held");
    let tasks = retries(&pool).await;
    assert!(
        tasks.iter().any(|t| t.0 == held && t.2 == eight && !t.3),
        "{tasks:?}"
    );
}

/// L-2214, CON-022, QH-001: the retry uses the current clock for quiet hours
/// while the contact keeps the original receipt through the morning replay.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn retry_keeps_the_inbox_receipt_across_quiet_hours(pool: PgPool) {
    let (server, clock) = (stand_in(), clock_at("2026-11-13T04:55:00Z"));
    let route = hooks(&pool, &clock, SEAL);
    let sid = deliver_unreadable_sender(&route, server.1, "my tap drips").await;
    let id = inbox(&pool, &sid).await;
    let linked = "SELECT count(*) FROM messaging.inbox_contact WHERE inbox_id = $1";
    assert_eq!(count(&pool, linked, id).await, 0, "no initial contact");
    let original = "SELECT count(*) FROM messaging.inbox_contact c
        JOIN messaging.inbox i ON i.id = c.inbox_id
        WHERE i.id = $1 AND c.received_at = i.received_at
        AND i.received_at = '2026-11-13T04:55:00Z'::timestamptz";
    let retry = worker(server.1, &clock, SEAL);
    clock.advance(SignedDuration::from_mins(5));
    run_due(&pool, &retry, &clock).await;
    assert_eq!(count(&pool, original, id).await, 1, "first successful link");
    assert_eq!(template_rows(&pool, "consent").await, 0);
    clock.set("2026-11-13T15:00:00Z".parse().expect("08:00 Arizona"));
    run_due(&pool, &retry, &clock).await;
    assert_eq!(count(&pool, original, id).await, 1, "unchanged on replay");
    assert_eq!(template_rows(&pool, "consent").await, 1);
}
