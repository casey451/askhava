//! Action links that require a fresh step-up in the signed-in session (SEC-038).

use super::*;

/// TD-SEC-44, BIZ-051, SEC-026, D-5758: leaving uses up every unused link of the business without
/// pressing it, so a Hold or Confirm link nobody pressed is then the one not-found answer, never
/// "already used" nor the Confirm 303.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_a_link_cancelled_by_leaving_is_not_found(pool: PgPool) {
    let w = world(&pool).await;
    let answer = not_found(&w, &Method::POST).await;
    let pick = waiting_pick(&w).await;
    let hold = path_of(&live(&w, ActionKind::Hold, pick).await);
    let confirm = path_of(&live(&w, ActionKind::Confirm, pick).await);
    let jar = session_of(&w, w.mailbox).await;
    let now = Timestamp::now();
    let mut db = pool.acquire().await.expect("db");
    let owner = business_principal(&mut db, &jar, now).await.expect("read");
    let owner = owner.expect("the owner is signed in");
    let step = record_session_step_up(&mut db, owner_acting(&w), owner.session(), now).await;
    step.expect("code");
    leave(&mut db, &owner, (None, &NoCards), now)
        .await
        .expect("left");
    drop(db);
    for path in [hold, confirm] {
        assert!(!unused(&w, &path).await, "{path}: leaving used it up");
        let pressed = send(&w, (&Method::POST, &path, ""), Site::Own).await;
        assert_eq!(pressed, answer, "{path}: not the one not-found answer");
    }
}

/// TD-SEC-44, SEC-004, SEC-027, BIZ-038: the link's own person's live session needs no code
/// (303, link used, nothing sent); another person's link in that session, and their own once
/// "This inbox is shared" is on, get the code step and use nothing.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_sec_44_a_live_session_skips_the_code_unless_the_inbox_is_shared(pool: PgPool) {
    let (w, sends) = coded(&pool, true).await;
    let (member, jar) = signed_in(&w).await;
    let pick = Uuid::new_v4();
    let own = live_for(&w, (ActionKind::Confirm, pick), member).await;
    let (status, to, _) = landed(&w, &own, "", &jar).await;
    assert_eq!((status, to), (303, format!("/b/picks/{pick}/confirm")));
    assert!(!unused(&w, &own).await, "the press used the link");
    assert_eq!(sends.load(Ordering::SeqCst), 0, "no code inside a session");
    let owners = path_of(&live(&w, ActionKind::Confirm, pick).await);
    let other = act(&w, &owners, Site::Own, &jar).await;
    assert_eq!(
        other.status, 200,
        "another person's link asks for their code"
    );
    assert!(unused(&w, &owners).await && sends.load(Ordering::SeqCst) == 1);
    let (mut db, now) = (w.pool.acquire().await.expect("db"), Timestamp::now());
    let by = Acting {
        business: w.team.business,
        member,
    };
    let who = business_principal(&mut db, &jar, now).await;
    let who = who.expect("read").expect("signed in");
    let code = record_session_step_up(&mut db, by, who.session(), now);
    code.await.expect("step-up");
    let phone = CodeTo::Phone(SecretString::from("+19285550142"));
    let shared = set_inbox_shared(&mut db, &who, (true, &phone), now).await;
    shared.expect("shared");
    drop(db);
    let next = live_for(&w, (ActionKind::Confirm, Uuid::new_v4()), member).await;
    let asked = act(&w, &next, Site::Own, &jar).await;
    assert_eq!(
        asked.status, 200,
        "a shared inbox needs a fresh code (SEC-027)"
    );
    assert!(asked.text.contains(&CodeSent::Sent.line()[..30]));
    assert!(unused(&w, &next).await && sends.load(Ordering::SeqCst) == 2);
}

/// SEC-038: `member` (signed in as `jar`) passes a step-up code in that session now.
pub(super) async fn stepped_up(w: &World, member: Uuid, jar: &CookieJar) -> BusinessPrincipal {
    let (mut db, now) = (w.pool.acquire().await.expect("db"), Timestamp::now());
    let by = Acting {
        business: w.team.business,
        member,
    };
    let who = business_principal(&mut db, jar, now).await;
    let who = who.expect("read").expect("signed in");
    let code = record_session_step_up(&mut db, by, who.session(), now);
    code.await.expect("step-up");
    who
}

/// TD-SEC-80: `member` (signed in as `jar`) marks their inbox shared after a fresh step-up.
pub(super) async fn share_inbox(w: &World, member: Uuid, jar: &CookieJar) {
    let who = stepped_up(w, member, jar).await;
    let (mut db, now) = (w.pool.acquire().await.expect("db"), Timestamp::now());
    let phone = CodeTo::Phone(SecretString::from("+19285550142"));
    let shared = set_inbox_shared(&mut db, &who, (true, &phone), now).await;
    shared.expect("shared");
}
