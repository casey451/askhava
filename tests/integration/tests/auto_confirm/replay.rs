//! A recorded attempt takes precedence over eligibility for a new one (PICK-048, FEE-016).
use super::*;

async fn ready(pool: PgPool) -> World {
    let w = world(pool).await;
    file_answer(&w.pool, true, at(4)).await;
    w.tick(w.who.member, FEE, CARD).await;
    w
}

async fn change_card(w: &World) {
    let mut db = w.pool.acquire().await.expect("db");
    save(&mut db, w.who.business, "pm_FakeT209New", at(90)).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn decline_is_repaired_after_the_answer_is_withdrawn(pool: PgPool) {
    let w = ready(pool).await;
    let stripe = FakeStripe::new(declined);
    let fallback = AutoConfirmed::Tried(OffSessionOutcome::FellBack);
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, fallback);
    let calls = stripe.calls();
    sqlx::query(
        "UPDATE payments.pay_timer SET ended_at = NULL WHERE pick_id = $1 AND kind = 'card-fix'",
    )
    .bind(w.pick)
    .execute(&w.pool)
    .await
    .expect("legacy timer");
    file_answer(&w.pool, false, at(50)).await;
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, fallback);
    let mut db = w.pool.acquire().await.expect("db");
    assert_eq!(
        card_fix_window(&mut db, w.pick).await.expect("window"),
        CardFixWindow::Closed
    );
    assert_eq!(stripe.calls(), calls);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn saved_success_survives_a_card_change(pool: PgPool) {
    let w = ready(pool).await;
    let stripe = FakeStripe::new(succeeded);
    let paid = AutoConfirmed::Tried(OffSessionOutcome::Charged("pi_FakeT209".to_owned()));
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, paid);
    let calls = stripe.calls();
    change_card(&w).await;
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, paid);
    assert_eq!(stripe.calls(), calls);
    assert_eq!(w.void_notices().await, 0);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn manual_decline_keeps_its_window_and_blocks_an_automatic_attempt(pool: PgPool) {
    let w = ready(pool).await;
    let mut stripe = FakeStripe::new(succeeded);
    stripe.press = Some(declined);
    let manual = confirm_and_pay(&w.pool, &stripe, &secret(), &w.press(), at(55)).await;
    assert!(matches!(manual, Ok(ChargeOutcome::Declined(_))));
    let calls = stripe.calls();
    let again = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(again, AutoConfirmed::Tried(OffSessionOutcome::FellBack));
    assert_eq!(stripe.calls(), calls);
    let mut db = w.pool.acquire().await.expect("db");
    assert!(matches!(
        card_fix_window(&mut db, w.pick).await,
        Ok(CardFixWindow::Running(_))
    ));
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pending_attempt_is_read_without_reconfirming_after_a_card_change(pool: PgPool) {
    let w = ready(pool).await;
    let mut stripe = FakeStripe::new(|| Err(AdapterError::OutcomeUnknown));
    let pending = AutoConfirmed::Tried(OffSessionOutcome::Undecided);
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, pending);
    let calls = stripe.calls();
    change_card(&w).await;
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, pending);
    stripe.answer = succeeded;
    let settled = w.run(&stripe, PickProof::PageCode).await;
    assert_eq!(
        settled,
        AutoConfirmed::Tried(OffSessionOutcome::Charged("pi_FakeT209".to_owned()))
    );
    assert_eq!(stripe.calls(), calls);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn pending_manual_confirm_blocks_an_automatic_attempt(pool: PgPool) {
    let w = ready(pool).await;
    let mut stripe = FakeStripe::new(|| Err(AdapterError::OutcomeUnknown));
    stripe.press = Some(|| Err(AdapterError::OutcomeUnknown));
    let manual = confirm_and_pay(&w.pool, &stripe, &secret(), &w.press(), at(55)).await;
    assert_eq!(manual, Ok(ChargeOutcome::Pending));
    let calls = stripe.calls();
    let pending = AutoConfirmed::Tried(OffSessionOutcome::Undecided);
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, pending);
    stripe.answer = || intent("processing");
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, pending);
    assert_eq!(stripe.calls(), calls);
}

/// A manual success is terminal, even when no automatic attempt was made.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_paid_manual_press_never_falls_back_to_confirm(pool: PgPool) {
    let w = ready(pool).await;
    let mut stripe = FakeStripe::new(|| panic!("a recorded success needs no provider read"));
    stripe.press = Some(succeeded);
    let manual = confirm_and_pay(&w.pool, &stripe, &secret(), &w.press(), at(55)).await;
    assert_eq!(
        manual,
        Ok(ChargeOutcome::Succeeded("pi_FakeT209".to_owned()))
    );
    let calls = stripe.calls();
    let paid = AutoConfirmed::Tried(OffSessionOutcome::Charged("pi_FakeT209".to_owned()));
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, paid);
    assert_eq!(stripe.calls(), calls);
    assert_eq!(w.count(REPAIR_NOTICES).await, 0);
}

/// A manual attempt can be the first press or follow an automatic decline.
async fn settle_manual(w: World, mut stripe: FakeStripe) {
    stripe.press = Some(|| Err(AdapterError::OutcomeUnknown));
    let manual = confirm_and_pay(&w.pool, &stripe, &secret(), &w.press(), at(60)).await;
    assert_eq!(manual, Ok(ChargeOutcome::Pending));
    let calls = stripe.calls();
    stripe.answer = || intent("processing");
    let pending = AutoConfirmed::Tried(OffSessionOutcome::Undecided);
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, pending);
    stripe.answer = succeeded;
    let paid = AutoConfirmed::Tried(OffSessionOutcome::Charged("pi_FakeT209".to_owned()));
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, paid);
    stripe.answer = || panic!("a settled payment needs no provider read");
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, paid);
    assert_eq!(stripe.calls(), calls);
    assert_eq!(w.count(REPAIR_NOTICES).await, 0);
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn replay_recognizes_a_manual_payment_settled_by_stripe(pool: PgPool) {
    settle_manual(ready(pool).await, FakeStripe::new(succeeded)).await;
}

#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_automatic_decline_cannot_mask_a_newer_manual_payment(pool: PgPool) {
    let w = ready(pool).await;
    let stripe = FakeStripe::new(declined);
    let fallback = AutoConfirmed::Tried(OffSessionOutcome::FellBack);
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, fallback);
    settle_manual(w, stripe).await;
}

/// PICK-048, FEE-016. Both callers saw no attempt. The first gets its create response
/// only after the second has found the same intent, confirmed it and recorded the decline.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_decline_before_the_intent_lock_falls_back_for_both_callers(pool: PgPool) {
    let w = ready(pool).await;
    let mut stripe = FakeStripe::new(declined);
    stripe.delayed = Some(DelayedIntent {
        pick: w.pick,
        created: tokio::sync::Notify::new(),
        release: tokio::sync::Notify::new(),
    });
    let delay = stripe.delayed.as_ref().expect("delayed create");
    let first = w.run(&stripe, PickProof::PageCode);
    tokio::pin!(first);
    tokio::select! {
        () = delay.created.notified() => {},
        _ = &mut first => panic!("first caller never reached intent creation"),
    }
    let fallback = AutoConfirmed::Tried(OffSessionOutcome::FellBack);
    assert_eq!(w.run(&stripe, PickProof::PageCode).await, fallback);
    delay.release.notify_one();
    assert_eq!(first.await, fallback);
    assert_eq!(
        stripe.calls(),
        [
            "create 7500".to_owned(),
            format!("off_session {} pi_FakeT209 {CARD}", key(w.pick, 1))
        ]
    );
    assert_eq!(w.count(REPAIR_NOTICES).await, 0);
}
