//! TD-BIZ-57: the monthly missed-cards email run, `picks.missed_cards_email`, on a fresh
//! PostgreSQL database (T685; BIZ-044, BIZ-025, OPS-038; D-331, D-1994, D-4361, D-7247). Every
//! business, job, town, link and address is fake.

use std::sync::Arc;

use askhava_adapters::api::{AdapterError, Email, EmailAdapter, IdempotencyKey};
use askhava_businesses::api::{
    Acting, BusinessesError, Roles, add_member, add_owner, create, leave, missed_cards_email_on,
    set_missed_cards_email,
};
use askhava_core::api::{Claimed, brand};
use askhava_messaging::api::{
    Audience, DailyLimit, EmailSent, EmailTo, Language, MailboxKind, MissedSettings, MonthCards,
    Notice, PostalAddress, Recipient, next_reset, render_email, send_email,
};
use askhava_picks::api::{
    MISSED_CARDS_EMAIL_KIND, MISSED_CARDS_TEMPLATE, MissedCardsParts, missed_cards_line,
    run_missed_cards_email,
};
use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// 9 a.m. Arizona time (UTC-7) on November 1, 2026: the first of the month.
const FIRST: &str = "2026-11-01T16:00:00Z";
/// A rerun later the same Arizona day.
const FIRST_LATER: &str = "2026-11-02T06:30:00Z";
/// 11:30 p.m. Arizona time on October 31 (already November 1 in UTC): not the first in Arizona.
const EVE: &str = "2026-11-01T06:30:00Z";
/// November 2, 9 a.m. Arizona time.
const SECOND: &str = "2026-11-02T16:00:00Z";
/// A card time in October, Arizona time, whose 24-hour window is long over by November 1.
const OCTOBER: &str = "2026-10-15T17:00:00Z";
const FIX: &str = "https://fake.example.test/b/help";
const BACKUP: &str = "https://fake.example.test/b/addresses";

fn at(text: &str) -> Timestamp {
    text.parse().expect("time")
}

/// A provider that takes every email; the held email must never reach it.
struct Provider;

impl EmailAdapter for Provider {
    async fn send_email(&self, _: &IdempotencyKey, _: &Email<'_>) -> Result<String, AdapterError> {
        Ok("re_fake_1".to_owned())
    }
    async fn remove_suppression(&self, _: &IdempotencyKey, _: &str) -> Result<(), AdapterError> {
        Ok(())
    }
}

fn secret() -> SecretString {
    SecretString::from("fake-id-secret-for-tests-only-0685".to_owned())
}

/// Runs one seeding statement over `ids` (`$1`, a uuid array) and `text` (`$2`).
async fn seed(db: &mut PgConnection, sql: &'static str, ids: &[Uuid], text: &str) {
    let q = sqlx::query(sql).bind(ids).bind(text.to_owned());
    q.execute(db).await.expect("seed");
}

/// A closed job whose card went to `business` at `sent`, quoted by it when `quoted`.
async fn card(db: &mut PgConnection, business: Uuid, sent: &str, quoted: bool) {
    let ids = [Uuid::new_v4(), business];
    let job = "INSERT INTO jobs.job (id, status, created_at, status_at, timer_from) \
               VALUES (($1::uuid[])[1], $2, '2026-10-01T00:00Z', '2026-10-01T00:00Z', \
               '2026-10-01T00:00Z')";
    seed(db, job, &ids, "closed").await;
    let sent_card = "INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at) \
                     VALUES (($1::uuid[])[1], ($1::uuid[])[2], false, $2::timestamptz)";
    seed(db, sent_card, &ids, sent).await;
    if quoted {
        let sql = "INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, \
                   confirm_on_site, notes, original, ai_read, confirmed, received_at) VALUES \
                   (($1::uuid[])[1], ($1::uuid[])[2], 'firm', 10000, false, '', 'Fake quote', \
                   false, true, $2::timestamptz)";
        seed(db, sql, &ids, sent).await;
    }
}

/// An active business with an owner and a "Cards and quotes" member that got `got` cards in
/// October, `unquoted` of them never quoted: the business, the owner and member as acting, and
/// the owner's mailbox.
async fn business(db: &mut PgConnection, got: u32, unquoted: u32) -> (Uuid, [Acting; 2], Uuid) {
    let start = at("2026-09-01T00:00:00Z");
    let id = create(db, false, start).await.expect("business");
    let active = "UPDATE businesses.business SET status = $2 WHERE id = ($1::uuid[])[1]";
    seed(db, active, &[id], "active").await;
    let mailbox = Uuid::new_v4();
    let owner = add_owner(db, id, mailbox, start).await.expect("owner");
    let owner = Acting {
        business: id,
        member: owner,
    };
    let roles = Roles::new(true, false).expect("roles");
    let member = add_member(db, owner, Uuid::new_v4(), roles, start).await;
    let member = Acting {
        business: id,
        member: member.expect("member"),
    };
    for n in 0..got {
        card(db, id, OCTOBER, n >= unquoted).await;
    }
    (id, [owner, member], mailbox)
}

/// One run of the handler at `when`, with the footer postal line set.
async fn run(pool: &PgPool, when: &str) {
    let postal = PostalAddress::new("PO Box 0000, Fake Town, AZ 86403", MailboxKind::PoBox);
    let parts = Arc::new(MissedCardsParts {
        secret: secret(),
        postal: Some(postal.expect("postal")),
        settings: MissedSettings::default(),
        fix_link: FIX.to_owned(),
        backup_link: BACKUP.to_owned(),
    });
    let task = Claimed {
        id: 1,
        kind: MISSED_CARDS_EMAIL_KIND.to_owned(),
        payload: serde_json::json!({}),
        attempts: 1,
    };
    let done = run_missed_cards_email(pool.clone(), parts, task, at(when)).await;
    done.expect("run");
}

/// Every stored missed-cards email: row, mailbox, subject, plain part and class.
async fn emails(db: &mut PgConnection) -> Vec<(Uuid, Uuid, String, String, String)> {
    let sql = "SELECT id, recipient_id, subject, plain, class FROM messaging.email_outbox \
               WHERE template_id = $1 ORDER BY queued_at, id";
    let q = sqlx::query_as(sql).bind(MISSED_CARDS_TEMPLATE);
    q.fetch_all(db).await.expect("emails")
}

fn filled(text: &str) -> String {
    brand().fill(text, false).expect("the brand fills")
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_biz_57_six_and_three_gets_one_email_six_and_two_or_two_cards_none(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (_, _, due) = business(&mut db, 6, 3).await;
    business(&mut db, 6, 2).await;
    business(&mut db, 2, 2).await;

    run(&pool, FIRST).await;
    run(&pool, FIRST_LATER).await;
    let sent = emails(&mut db).await;
    assert_eq!(
        sent.len(),
        1,
        "one email, once, to the 6-and-3 business only"
    );
    let (_, to, subject, plain, class) = &sent[0];
    assert_eq!(*to, due, "to the owner's sign-in mailbox");
    assert_eq!(class, "bulk", "it waits above the limit (OPS-038)");
    assert_eq!(
        *subject,
        filled("{brand_short}: 3 of your 6 job requests closed before you quoted")
    );
    let line = filled(&format!(
        "{{brand_short}}: Last month you got 6 job requests and quoted 3. 3 closed before you \
         quoted. If our emails land in Spam or Promotions, this 1-minute fix moves them to your \
         inbox: {FIX}. Or add a second address: {BACKUP}."
    ));
    assert!(plain.contains(&line), "the spec's sentence word for word");
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_biz_57_the_owners_switch_off_sends_none_and_only_the_owner_can_switch(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (id, [owner, member], _) = business(&mut db, 6, 3).await;
    assert_eq!(
        missed_cards_email_on(&mut db, id).await,
        Ok(true),
        "on by default"
    );
    let refused = set_missed_cards_email(&mut db, member, false).await;
    assert_eq!(
        refused,
        Err(BusinessesError::Refused),
        "a member cannot switch it"
    );
    assert_eq!(missed_cards_email_on(&mut db, id).await, Ok(true));
    set_missed_cards_email(&mut db, owner, false)
        .await
        .expect("owner switches off");
    assert_eq!(missed_cards_email_on(&mut db, id).await, Ok(false));
    run(&pool, FIRST).await;
    assert!(emails(&mut db).await.is_empty(), "switched off: none");

    set_missed_cards_email(&mut db, owner, true)
        .await
        .expect("owner switches on");
    run(&pool, FIRST_LATER).await;
    assert_eq!(emails(&mut db).await.len(), 1, "switched back on: it goes");
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_biz_57_a_business_that_left_last_month_gets_none(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (gone, [owner, _], _) = business(&mut db, 6, 3).await;
    let (_, _, stays) = business(&mut db, 6, 3).await;
    leave(&mut db, gone, at("2026-10-20T17:00:00Z"))
        .await
        .expect("leaves");
    assert_eq!(missed_cards_email_on(&mut db, gone).await, Ok(false));
    let refused = set_missed_cards_email(&mut db, owner, true).await;
    assert_eq!(
        refused,
        Err(BusinessesError::Refused),
        "no switch write after leaving"
    );

    run(&pool, FIRST).await;
    let sent = emails(&mut db).await;
    assert_eq!(sent.len(), 1, "leaving stops all notices (BIZ-051)");
    assert_eq!(sent[0].1, stays, "only the business that stayed");
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_biz_57_on_any_other_day_nothing_runs(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    business(&mut db, 6, 3).await;
    run(&pool, EVE).await;
    run(&pool, SECOND).await;
    assert!(
        emails(&mut db).await.is_empty(),
        "only on the Arizona first"
    );
    let queued: Vec<String> =
        sqlx::query_scalar("SELECT dedupe_key FROM core.task WHERE kind = $1 ORDER BY run_at")
            .bind(MISSED_CARDS_EMAIL_KIND)
            .fetch_all(&mut *db)
            .await
            .expect("tasks");
    let expected = [
        format!("{MISSED_CARDS_EMAIL_KIND}:2026-11-01"),
        format!("{MISSED_CARDS_EMAIL_KIND}:2026-11-03"),
    ];
    assert_eq!(queued, expected, "each run queues the next Arizona day's");
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_biz_57_above_90_percent_of_the_limit_it_waits_for_the_reset(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    business(&mut db, 6, 3).await;
    // OPS-038: 91 of the day's 100 emails already went.
    let earlier = "INSERT INTO messaging.email_outbox (idempotency_key, template_id, \
                   recipient_id, recipient_kind, subject_ids, class, status, not_before, \
                   queued_at, sent_at, provider_id) SELECT encode(sha256(n::text::bytea), 'hex'), \
                   'fake.sent', gen_random_uuid(), 'business', $1, 'notice', 'sent', \
                   $2::timestamptz, $2::timestamptz, $2::timestamptz, 're_fake' \
                   FROM generate_series(1, 91) n";
    seed(&mut db, earlier, &[], "2026-11-01T15:00:00Z").await;
    run(&pool, FIRST).await;
    let sent = emails(&mut db).await;
    assert_eq!((sent.len(), sent[0].4.as_str()), (1, "bulk"));

    let now = at("2026-11-01T16:01:00Z");
    let limit = DailyLimit::new(100, 90).expect("limit");
    let to = EmailTo::Business("fake.owner@example.test");
    let outcome = send_email(&mut db, (&secret(), &Provider, limit), sent[0].0, to, now).await;
    assert_eq!(outcome, Ok(EmailSent::Waiting(next_reset(now))));
    let status: String =
        sqlx::query_scalar("SELECT status FROM messaging.email_outbox WHERE id = $1")
            .bind(sent[0].0)
            .fetch_one(&mut *db)
            .await
            .expect("status");
    assert_eq!(status, "queued", "held, not sent: it goes after the reset");
}

/// A business with two October cards that ended unquoted plus one card per `(sent, quoted)`.
async fn two_missed_and(db: &mut PgConnection, more: &[(&str, bool)]) -> Uuid {
    let (id, _, mailbox) = business(db, 2, 2).await;
    for (sent, quoted) in more {
        card(db, id, sent, *quoted).await;
    }
    mailbox
}

/// Each business's email turns on one edge of last month's Arizona window (FIRST is 9 a.m. on
/// November 1 in Arizona): EVE (October 31, 11:30 p.m. Arizona) counts in October; 11:30 p.m.
/// on September 30 Arizona (October 1 in UTC) and September 30 midday do not; an October 31
/// card still inside its 24 hours at the run counts as got but not as ended without a quote.
#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn td_biz_57_last_month_is_the_arizona_month_and_a_card_ends_after_24_hours(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    // 2 of 3 ended: due only if EVE counts in October (a UTC month drops it to 2 cards).
    let due = two_missed_and(&mut db, &[(EVE, true)]).await;
    // 2 cards: due only if September 30, Arizona time, wrongly counts (UTC or all earlier).
    two_missed_and(&mut db, &[("2026-10-01T06:30:00Z", false)]).await;
    two_missed_and(&mut db, &[("2026-09-30T17:00:00Z", false)]).await;
    // 1 of 4 ended: due only if the card 20 hours old at the run counts as ended.
    let (open, _, _) = business(&mut db, 1, 1).await;
    for sent in [OCTOBER, OCTOBER] {
        card(&mut db, open, sent, true).await;
    }
    card(&mut db, open, "2026-10-31T20:00:00Z", false).await;

    run(&pool, FIRST).await;
    let sent = emails(&mut db).await;
    let to: Vec<Uuid> = sent.iter().map(|e| e.1).collect();
    assert_eq!(
        to,
        vec![due],
        "only the business whose third card was October 31, Arizona"
    );
    assert_eq!(
        sent[0].2,
        filled("{brand_short}: 2 of your 3 job requests closed before you quoted")
    );
}

#[test]
fn td_biz_57_the_spanish_email_has_its_own_subject_and_line() {
    let month = MonthCards {
        got: 6,
        quoted: 3,
        ended_unquoted: 3,
    };
    let line = missed_cards_line(month, (FIX, BACKUP), Language::Es);
    let postal = PostalAddress::new("PO Box 0000, Fake Town, AZ 86403", MailboxKind::PoBox);
    let to = Recipient {
        id: Uuid::new_v4(),
        audience: Audience::Business,
        language: Language::Es,
        manage_url: "https://fake.example.test/b",
    };
    let email = render_email(
        &postal.expect("postal"),
        &to,
        Notice::MissedCards {
            line: &line,
            missed: 3,
            got: 6,
        },
    );
    let email = email.expect("renders");
    let subject = brand().fill(
        "{brand_short}: 3 de sus 6 solicitudes de trabajo se cerraron antes de que cotizara",
        true,
    );
    assert_eq!(email.subject, subject.expect("the brand fills"));
    assert!(email.plain.starts_with(&line) && email.html.contains("lang=\"es\""));
}
