//! Business notices by the business's chosen channels across `businesses`, `quotes`, `messaging`
//! and `core`'s task queue (TD-TXT-17, TD-TXT-18, TD-BIZ-14, TD-TXT-22, TD-PRIV-12; BIZ-019,
//! BIZ-036, BIZ-037, CARD-019, CARD-020, QH-005, TXT-014, TXT-035 to TXT-037, PRIV-027, PICK-024;
//! D-303, D-306 to D-308, D-491 to D-493, D-1715, D-1760, D-1761).
//!
//! Proves on a fresh database that a card goes to the owner and "Cards and quotes" members only,
//! by email while business texting is off, by text only to a phone with text consent read at send
//! time (else by email), that a night notice is held whole to 8 a.m., that the release and
//! card-fix emails carry a per-person signed sign-in link and no homeowner detail, that no
//! business text template can carry one, that a card email holds no image and one job-page link,
//! that the sent count leaves out a business whose card notice hard-bounced, and that both pick
//! notices carry the "Can't take it" line (TD-PICK-43, PICK-050). T994 (PICK-037, BIZ-043,
//! D-6494, D-6517): every pick email carries the recipient's own Confirm link and opens with
//! PICK-037's fee sentence; [`Minting`] mirrors the server composition's hook (the mailbox bound to
//! its member through `notice_mailboxes`, the link minted by `portals`), and the real hook
//! (`server::pick_email`) names the fee Confirm would charge: each stored tier, none for a fee-free
//! job type, a free first win or a repeat customer, writing nothing (D-6682). Fake data only.

use jiff::Timestamp;
use laftly_businesses::api::{
    Acting, ChannelError, Checks, ConsentChannel, Event, NoticeChannel, NoticePurpose, Roles,
    add_member, add_owner, apply, create, may_text, notice_addresses, notice_mailboxes,
    notice_recipients, record_consent, request_welcome, set_notice_channel, welcome_sent,
};
use laftly_core::api::{IdSecret, brand};
use laftly_messaging::api::{
    EmailError, LINK_LIFE, Language, Line, Lines, MailboxKind, NoticeOutcome, NoticeSender,
    NumberState, PickEmail, PickEmailAsk, SendChecks, SendingNumber, business_notice, held_until,
    render, sign_in_link,
};
use laftly_ops::api::Actor;
use laftly_quotes::api::{CardNotice, queue_card_notice, sent_count};
use secrecy::{ExposeSecret, SecretString};
use serde_json::{Value, json};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

const POSTAL: &str = "PO Box 0000, Lake Havasu City, AZ 86403";
/// Noon in Arizona (19:00 UTC), inside the window.
const NOON: &str = "2026-11-10T19:00:00Z";
const SENTINELS: [&str; 5] = [
    "Zelda Fakename",
    "123 Sentinel St",
    "zelda@example.invalid",
    "Onsite Fakeperson",
    "https://laftly.com/p/sentinel-photo",
];

/// `text` with the brand file's names in place of its `{brand...}` and `{domain}` tokens, so an
/// expected line follows a brand switch (WORD-001, D-1932, D-3347).
fn branded(text: &str, spanish: bool) -> String {
    brand().fill(text, spanish).expect("known brand tokens")
}

fn at(s: &str) -> Timestamp {
    s.parse().expect("time")
}

fn links() -> IdSecret {
    IdSecret::new(
        1,
        SecretString::from("test-only-link-secret-not-a-real-key".to_owned()),
    )
    .expect("secret")
}

fn sender() -> NoticeSender {
    let secret = SecretString::from("test-only-email-secret-not-real".to_owned());
    NoticeSender::new((secret, links()), POSTAL, MailboxKind::PoBox).expect("sender")
}

fn lines(business_texting_on: bool) -> Lines {
    let line = |on| Line {
        texting_on: on,
        number: Some(SendingNumber::parse("+15555550100").expect("fake number")),
        state: NumberState::Working,
    };
    Lines {
        homeowner: line(true),
        business: line(business_texting_on),
    }
}

/// Runs the business-notice handler for task `id` with the business line open or closed.
async fn send(
    db: &mut PgConnection,
    (payload, id): (&Value, i64),
    texting: bool,
    now: Timestamp,
) -> Result<NoticeOutcome, laftly_messaging::api::EmailError> {
    business_notice(db, (&sender(), &Gate, &lines(texting)), (id, payload), now).await
}

/// The pick whose notice still waits (its "Accept by" is [`ACCEPT_BY`]); any other moved on.
const WAITING_PICK: u128 = 0x501;
/// 4 p.m. Arizona time on the test day.
const ACCEPT_BY: &str = "2026-11-10T23:00:00Z";

/// The composition's checks: `businesses::api::may_text`, read when the notice is sent (D-1760),
/// and a stand-in for `picks::api::notice_sent` (D-1503).
struct Gate;

impl SendChecks for Gate {
    async fn may_text(
        &self,
        conn: &mut PgConnection,
        business: Uuid,
        phone: Uuid,
    ) -> Result<bool, laftly_messaging::api::EmailError> {
        may_text(conn, business, phone)
            .await
            .map_err(|_| laftly_messaging::api::EmailError::Database)
    }

    async fn accept_by(
        &self,
        _: &mut PgConnection,
        pick: Uuid,
        _: Timestamp,
    ) -> Result<Option<Timestamp>, EmailError> {
        Ok((pick == Uuid::from_u128(WAITING_PICK)).then(|| at(ACCEPT_BY)))
    }

    /// A stand-in for the composition's pick-email hook (D-6517): a fake link and fake facts.
    async fn pick_email(
        &self,
        _: &mut PgConnection,
        ask: PickEmailAsk,
    ) -> Result<Option<PickEmail>, laftly_messaging::api::EmailError> {
        Ok(Some(fake_pick_email(&ask, 7500)))
    }
}

/// The fixture's fake pick email: a fake Confirm link for the mailbox and fake card facts.
fn fake_pick_email(ask: &PickEmailAsk, fee_cents: u64) -> PickEmail {
    let link = format!(
        "https://example.test/b/a/confirm/{}/fake-{}",
        ask.pick, ask.mailbox
    );
    PickEmail {
        link: SecretString::from(link),
        job_type: "Plumbing".to_owned(),
        town: "Lake Havasu City".to_owned(),
        fee_cents,
    }
}

/// An active business with the welcome sent: owner (mailbox 0xa0), a "Cards and quotes" member
/// (0xa1) and a "Confirm and billing" member (0xa2). Returns the business and the member IDs.
async fn business(db: &mut PgConnection, seed: u128) -> (Uuid, [Uuid; 3]) {
    let t = at(NOON);
    let b = create(db, false, t).await.expect("business");
    let owner = add_owner(db, b, Uuid::from_u128(seed), t)
        .await
        .expect("owner");
    let by = Acting {
        business: b,
        member: owner,
    };
    let cards = Roles::new(true, false).expect("roles");
    let bill = Roles::new(false, true).expect("roles");
    let m1 = add_member(db, by, Uuid::from_u128(seed + 1), cards, t)
        .await
        .expect("m1");
    let m2 = add_member(db, by, Uuid::from_u128(seed + 2), bill, t)
        .await
        .expect("m2");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    apply(db, b, Event::Checked(ok), Actor::System, t)
        .await
        .expect("active");
    request_welcome(db, b, t).await.expect("welcome");
    welcome_sent(db, b, t).await.expect("sent");
    (b, [owner, m1, m2])
}

async fn phone(db: &mut PgConnection, b: Uuid, by: Uuid) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO businesses.staff_phone (business_id, linked_by, linked_at) \
         VALUES ($1, $2, now()) RETURNING id",
    )
    .bind(b)
    .bind(by)
    .fetch_one(db)
    .await
    .expect("phone")
}

fn card<'a>() -> CardNotice<'a> {
    CardNotice {
        number: 1042,
        category: "plumbing",
        town: "Lake Havasu City",
        card: "Kitchen sink drips under the cabinet. How soon: this week. Sent to 3 businesses.",
    }
}

/// Queues `b`'s card for `job` and returns the queued payload.
async fn queued_card(db: &mut PgConnection, job: Uuid, b: Uuid, texting: bool) -> Value {
    let queued = queue_card_notice(db, (job, b), &card(), (texting, at(NOON))).await;
    assert!(queued.expect("card"));
    sqlx::query_scalar(
        "SELECT payload FROM core.task WHERE kind = 'messaging.business_notice' \
         AND payload->>'business' = $1::text",
    )
    .bind(b)
    .fetch_one(db)
    .await
    .expect("task")
}

async fn emailed(db: &mut PgConnection, b: Uuid) -> Vec<(Uuid, String, String, String)> {
    sqlx::query_as(
        "SELECT recipient_id, subject, html, plain FROM messaging.email_outbox \
         WHERE $1 = ANY(subject_ids) ORDER BY recipient_id",
    )
    .bind(b)
    .fetch_all(db)
    .await
    .expect("emails")
}

async fn texted(db: &mut PgConnection, phone: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM messaging.outbox WHERE recipient_id = $1")
        .bind(phone)
        .fetch_one(db)
        .await
        .expect("texts")
}

/// TD-BIZ-14, TD-TXT-17 (BIZ-019, BIZ-037, CARD-020, TXT-035): by default a card goes by email to
/// the owner and the "Cards and quotes" member, never the "Confirm and billing" one, and no text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_14_card_email_to_owner_and_cards_members_only(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, [owner, _, _]) = business(&mut db, 0xa0).await;
    let p = phone(&mut db, b, owner).await;
    let payload = queued_card(&mut db, Uuid::from_u128(0x10b), b, false).await;
    assert_eq!(payload["texts"], json!([]));
    let run = send(&mut db, (&payload, 1), false, at(NOON));
    assert_eq!(
        run.await.expect("sent"),
        NoticeOutcome::Sent {
            emails: 2,
            texts: 0
        }
    );
    let to: Vec<Uuid> = emailed(&mut db, b).await.into_iter().map(|e| e.0).collect();
    assert_eq!(to, vec![Uuid::from_u128(0xa0), Uuid::from_u128(0xa1)]);
    assert_eq!(texted(&mut db, p).await, 0);
    let picks = notice_recipients(&mut db, b, NoticePurpose::PicksAndRelease, false).await;
    let picks: Vec<Uuid> = picks
        .expect("picks")
        .into_iter()
        .map(|r| r.mailbox)
        .collect();
    assert_eq!(picks, vec![Uuid::from_u128(0xa0), Uuid::from_u128(0xa2)]);
}

/// TD-TXT-17 (TXT-035, BIZ-036): text or both is refused while business texting is off, and a
/// stored choice gives no phone while it is off.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_17_text_refused_while_business_texting_is_off(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, [owner, _, _]) = business(&mut db, 0xb0).await;
    phone(&mut db, b, owner).await;
    for choice in [NoticeChannel::Text, NoticeChannel::Both] {
        let refused = set_notice_channel(&mut db, b, (choice, false), at(NOON)).await;
        assert_eq!(refused, Err(ChannelError::TextingOff));
    }
    set_notice_channel(&mut db, b, (NoticeChannel::Both, true), at(NOON))
        .await
        .expect("on");
    let off = notice_recipients(&mut db, b, NoticePurpose::Cards, false)
        .await
        .expect("off");
    assert!(off.iter().all(|r| r.phones.is_empty() && r.email));
}

/// TD-TXT-17, TD-BIZ-14 (TXT-035, CON-019, BIZ-019, D-1715, D-1760): with texting on and "both",
/// the consented phone gets the text; a phone with no ticked box, or any phone once the line is
/// closed, gets email instead.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_17_text_only_to_a_consented_phone_read_at_send(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, [owner, m1, _]) = business(&mut db, 0xc0).await;
    let (p0, p1) = (phone(&mut db, b, owner).await, phone(&mut db, b, m1).await);
    let text = [ConsentChannel::Text];
    record_consent(&mut db, (b, owner, Some(p0)), &text, true, at(NOON))
        .await
        .expect("box");
    set_notice_channel(&mut db, b, (NoticeChannel::Text, true), at(NOON))
        .await
        .expect("text");
    let payload = queued_card(&mut db, Uuid::from_u128(0x10c), b, true).await;
    assert_eq!(payload["to"], json!([]));
    let run = send(&mut db, (&payload, 2), true, at(NOON));
    assert_eq!(
        run.await.expect("sent"),
        NoticeOutcome::Sent {
            emails: 1,
            texts: 1
        }
    );
    assert_eq!(
        (texted(&mut db, p0).await, texted(&mut db, p1).await),
        (1, 0)
    );
    let to: Vec<Uuid> = emailed(&mut db, b).await.into_iter().map(|e| e.0).collect();
    assert_eq!(to, vec![Uuid::from_u128(0xc1)]);
    let replay = send(&mut db, (&payload, 2), true, at(NOON)).await;
    assert_eq!(
        replay.expect("replay"),
        NoticeOutcome::Sent {
            emails: 0,
            texts: 0
        }
    );
    let closed = send(&mut db, (&payload, 3), false, at(NOON));
    assert_eq!(
        closed.await.expect("sent"),
        NoticeOutcome::Sent {
            emails: 1,
            texts: 0
        }
    );
    let to: Vec<_> = emailed(&mut db, b).await.into_iter().map(|e| e.0).collect();
    assert_eq!(to, [0xc0, 0xc1].map(Uuid::from_u128));
}

/// TD-BIZ-14 (QH-005, CARD-020): a card notice due at 21:30 is held as a whole (no email, no text)
/// and queued again for 08:00 Arizona time, and its 24-hour window counts from 08:00 (D-1828).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_14_notice_at_2130_held_whole_to_0800(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, _) = business(&mut db, 0xd0).await;
    let payload = queued_card(&mut db, Uuid::from_u128(0x10d), b, false).await;
    let night = at("2026-11-11T04:30:00Z");
    let run = send(&mut db, (&payload, 4), false, night);
    let eight = at("2026-11-11T15:00:00Z");
    assert_eq!(
        run.await.expect("held"),
        NoticeOutcome::Held { until: eight }
    );
    assert!(emailed(&mut db, b).await.is_empty());
    let due: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.task WHERE dedupe_key = 'messaging.business_notice.held.4' \
         AND extract(epoch FROM run_at)::bigint = $1",
    )
    .bind(eight.as_second())
    .fetch_one(&mut *db)
    .await
    .expect("held task");
    assert_eq!(due, 1);
    let morning = send(&mut db, (&payload, 9), false, eight).await;
    assert!(matches!(morning, Ok(NoticeOutcome::Sent { emails: 2, .. })));
    let subject = emailed(&mut db, b).await.remove(0).1;
    assert!(
        subject.ends_with("Quote by 8 a.m. Arizona time."),
        "{subject}"
    );
    assert_eq!(held_until(at("2026-11-10T15:00:00Z")), None);
    assert_eq!(held_until(at("2026-11-11T02:59:59Z")), None);
    assert_eq!(held_until(at("2026-11-11T03:00:00Z")), Some(eight));
}

/// TD-TXT-18 (PICK-024, TXT-036, D-1761): the release email holds only its sentence and each
/// person's own signed sign-in link, never a sentinel; a card-fix email is signed the same way.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_18_release_email_has_a_signed_link_per_person(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, _) = business(&mut db, 0xe0).await;
    let to = [Uuid::from_u128(0xe0), Uuid::from_u128(0xe2)];
    for (template, id) in [("release_notice", 5_i64), ("card_fix_notice", 6)] {
        let payload = json!({"template": template, "text_template": "release_text", "business": b,
            "pick": Uuid::from_u128(0x300 + u128::from(id.unsigned_abs())), "to": to,
            "values": {"job": 1042, "time": 1_794_340_800}});
        let run = send(&mut db, (&payload, id), false, at(NOON));
        run.await.expect("sent");
    }
    let expires = at(NOON) + LINK_LIFE;
    let rows = emailed(&mut db, b).await;
    assert_eq!(rows.len(), 4);
    for (person, subject, html, plain) in &rows {
        let link = sign_in_link(&links(), *person, 1042, expires).expect("link");
        assert!(plain.contains(&link), "{plain}");
        assert!(html.contains(&link.replace('&', "&#38;")), "{html}");
        for other in to.iter().filter(|p| *p != person) {
            assert!(!plain.contains(&other.to_string()));
        }
        for s in SENTINELS {
            assert!(!subject.contains(s) && !html.contains(s) && !plain.contains(s));
        }
    }
    let release = rows
        .iter()
        .find(|r| r.1.contains("confirmed"))
        .expect("release");
    let line = branded(
        "{brand_short}: Job 1042 is confirmed. Sign in to see the homeowner's details.",
        false,
    );
    assert!(release.3.starts_with(&line));
}

/// TD-TXT-18 (TXT-036, D-306): every business text template, rendered with sentinel homeowner
/// values in any homeowner-shaped placeholder, holds none of them, and none asks for one.
#[test]
fn td_txt_18_no_business_text_template_carries_a_homeowner_detail() {
    let homeowner = [
        "name",
        "first_name",
        "address",
        "street",
        "email",
        "contact",
        "photo",
    ];
    for raw in [
        include_str!("../../../app/messaging/templates/en.json"),
        include_str!("../../../app/messaging/templates/es.json"),
    ] {
        let all: serde_json::Map<String, Value> = serde_json::from_str(raw).expect("json");
        for (id, t) in all.iter().filter(|(_, t)| t["audience"] == "business") {
            let text = t["text"].as_str().expect("text");
            for key in homeowner {
                assert!(!text.contains(&format!("{{{key}}}")), "{id} asks for {key}");
            }
            let filled = SENTINELS.iter().fold(text.to_owned(), |acc, s| {
                homeowner
                    .iter()
                    .fold(acc, |a, k| a.replace(&format!("{{{k}}}"), s))
            });
            assert!(SENTINELS.iter().all(|s| !filled.contains(s)), "{id}");
        }
    }
}

/// TD-PRIV-12, TD-BIZ-14 (PRIV-027, CARD-020): a card email has the CARD-020 subject, the card, the
/// WORD-002 statement and exactly one link to the signed-in job page; no image bytes or tags.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_priv_12_card_email_has_no_image_and_one_job_page_link(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, _) = business(&mut db, 0xf0).await;
    let payload = queued_card(&mut db, Uuid::from_u128(0x10f), b, false).await;
    let run = send(&mut db, (&payload, 7), false, at(NOON));
    run.await.expect("sent");
    let (_, subject, html, plain) = emailed(&mut db, b).await.remove(0);
    assert_eq!(
        subject,
        branded(
            "{brand_short}: New plumbing job in Lake Havasu City. Quote by 12 p.m. Arizona time.",
            false
        )
    );
    assert!(plain.contains("Kitchen sink drips") && plain.contains("not a contractor"));
    for bytes in [&html, &plain] {
        assert!(
            !bytes.contains("<img") && !bytes.contains("data:image") && !bytes.contains("base64")
        );
    }
    assert_eq!(
        html.matches(&branded("href=\"https://{domain}/b/jobs/1042\"", false))
            .count(),
        1
    );
    assert_eq!(
        html.matches("href=").count(),
        2,
        "the job page and the footer's manage link"
    );
}

/// TD-TXT-22 (CARD-019, D-491): N counts card holders whose card notice the provider accepted;
/// one whose every card email hard-bounced drops out.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_txt_22_sent_count_leaves_out_a_hard_bounced_business(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let job = Uuid::from_u128(0x110);
    let mut ids = Vec::new();
    for seed in [0x200_u128, 0x210, 0x220] {
        let (b, _) = business(&mut db, seed).await;
        let payload = queued_card(&mut db, job, b, false).await;
        let run = send(&mut db, (&payload, 8), false, at(NOON));
        run.await.expect("sent");
        sqlx::query("INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at) VALUES ($1, $2, false, now())")
            .bind(job).bind(b).execute(&mut *db).await.expect("card");
        ids.push(b);
    }
    assert_eq!(
        sent_count(&mut db, job).await.expect("count"),
        0,
        "nothing accepted yet"
    );
    sqlx::query(
        "UPDATE messaging.email_outbox SET status = 'sent', sent_at = now(), \
         provider_id = 'fake-' || id, subject = NULL, html = NULL, plain = NULL",
    )
    .execute(&mut *db)
    .await
    .expect("accepted");
    assert_eq!(sent_count(&mut db, job).await.expect("count"), 3);
    sqlx::query(
        "INSERT INTO messaging.email_event (provider_id, kind, event_at, received_at) \
         SELECT provider_id, 'email.bounced', now(), now() FROM messaging.email_outbox \
         WHERE $1 = ANY(subject_ids)",
    )
    .bind(ids[0])
    .execute(&mut *db)
    .await
    .expect("bounce");
    assert_eq!(sent_count(&mut db, job).await.expect("count"), 2);
}

/// TD-BIZ-14 (BIZ-019, CON-019, D-1760): "both" sends the consented phone a text and its person
/// the email too; a text box no longer ticked when the notice runs (its row gone, as no revoke
/// path exists yet) sends the email instead.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_14_both_sends_email_and_text_and_an_unticked_box_gets_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, [owner, _, _]) = business(&mut db, 0x230).await;
    let p0 = phone(&mut db, b, owner).await;
    let text = [ConsentChannel::Text];
    record_consent(&mut db, (b, owner, Some(p0)), &text, true, at(NOON))
        .await
        .expect("box");
    set_notice_channel(&mut db, b, (NoticeChannel::Both, true), at(NOON))
        .await
        .expect("both");
    let payload = queued_card(&mut db, Uuid::from_u128(0x111), b, true).await;
    let run = send(&mut db, (&payload, 10), true, at(NOON)).await;
    assert_eq!(
        run.expect("sent"),
        NoticeOutcome::Sent {
            emails: 2,
            texts: 1
        }
    );
    assert_eq!(texted(&mut db, p0).await, 1);
    let to: Vec<Uuid> = emailed(&mut db, b).await.into_iter().map(|e| e.0).collect();
    assert_eq!(to, vec![Uuid::from_u128(0x230), Uuid::from_u128(0x231)]);
    set_notice_channel(&mut db, b, (NoticeChannel::Text, true), at(NOON))
        .await
        .expect("text");
    let job = Uuid::from_u128(0x112);
    let queue = queue_card_notice(&mut db, (job, b), &card(), (true, at(NOON))).await;
    assert!(queue.expect("queued"));
    let payload: Value = sqlx::query_scalar(
        "SELECT payload FROM core.task WHERE kind = 'messaging.business_notice' \
         AND payload->>'job' = $1::text",
    )
    .bind(job)
    .fetch_one(&mut *db)
    .await
    .expect("task");
    assert_eq!(payload["to"], json!([Uuid::from_u128(0x231)]));
    sqlx::query("DELETE FROM businesses.esign_consent WHERE line_id = $1")
        .bind(p0)
        .execute(&mut *db)
        .await
        .expect("unticked");
    let run = send(&mut db, (&payload, 11), true, at(NOON)).await;
    assert_eq!(
        run.expect("sent"),
        NoticeOutcome::Sent {
            emails: 2,
            texts: 0
        }
    );
    assert_eq!(texted(&mut db, p0).await, 1, "no second text");
}

/// TD-BIZ-14, TD-TXT-18 (PICK-019, FEE-020, FEE-038, D-1503, D-1761, D-1828): a pick notice's
/// "Accept by" is set at the send, and a pick that moved on gets nothing; a card-fix notice whose
/// window is stopped sends its untimed words; a `{link}` notice with no job number fails rather
/// than send the shared portal address.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_14_times_are_set_at_send_and_a_link_is_never_unsigned(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, _) = business(&mut db, 0x240).await;
    let to = [Uuid::from_u128(0x240)];
    let notice = |template: &str, pick: u128, values: Value| {
        json!({"template": template, "business": b, "pick": Uuid::from_u128(pick), "to": to,
               "values": values})
    };
    let moved = notice(
        "pick_notice",
        0x502,
        json!({"job": 1042, "window": 240, "cant_take": "example.com/b/picks/x/cant-take"}),
    );
    let run = send(&mut db, (&moved, 12), false, at(NOON)).await;
    assert_eq!(run.expect("dropped"), NoticeOutcome::Dropped);
    assert!(emailed(&mut db, b).await.is_empty());
    let pick = notice(
        "pick_notice",
        WAITING_PICK,
        json!({"job": 1042, "window": 240, "cant_take": "example.com/b/picks/x/cant-take"}),
    );
    send(&mut db, (&pick, 13), false, at(NOON))
        .await
        .expect("pick");
    let fix = notice("card_fix_notice", 0x503, json!({"job": 1042, "time": null}));
    send(&mut db, (&fix, 14), false, at(NOON))
        .await
        .expect("fix");
    let mails = emailed(&mut db, b).await;
    let plains: Vec<String> = mails.iter().map(|e| e.3.clone()).collect();
    let line = branded(
        "{brand_short}: A homeowner picked your quote for job 1042. Accept by 4 p.m. Arizona time.",
        false,
    );
    let opening = branded(
        "{brand_short}: A homeowner picked your quote for job 1042 (Plumbing, Lake Havasu City). \
         To accept the introduction, tap Confirm and pay $75 by 4 p.m. Arizona time.",
        false,
    );
    let pick_mail = mails
        .iter()
        .find(|m| m.1 == line)
        .expect("PICK-037 subject");
    assert!(pick_mail.3.starts_with(&opening), "{}", pick_mail.3);
    let untimed = plains
        .iter()
        .find(|p| p.contains("didn't go through"))
        .expect("fix");
    assert!(
        untimed.contains("Try again") && !untimed.contains("After"),
        "{untimed}"
    );
    let no_job = notice("card_fix_notice", 0x504, json!({"time": 1_794_340_800}));
    let run = send(&mut db, (&no_job, 15), false, at(NOON)).await;
    assert!(matches!(
        run,
        Err(laftly_messaging::api::EmailError::Template)
    ));
}

/// TD-PICK-43 (PICK-050, PICK-037, TXT-001, D-3024): the pick notice and the emergency pick notice
/// each carry the "Can't take it" line with the pick's own page address, in the stored plain body
/// and inside the HTML body's line as text, never as a link (only `{link}` is made one).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_pick_43_pick_notices_carry_the_cant_take_line(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, _) = business(&mut db, 0x260).await;
    let address = "example.com/b/picks/x/cant-take";
    for (template, id) in [("pick_notice", 16_i64), ("pick_notice_emergency", 17)] {
        let payload = json!({"template": template, "business": b,
            "pick": Uuid::from_u128(WAITING_PICK), "to": [Uuid::from_u128(0x260)],
            "values": {"job": 1042, "window": 240, "cant_take": address}});
        send(&mut db, (&payload, id), false, at(NOON))
            .await
            .expect("sent");
    }
    let rows = emailed(&mut db, b).await;
    assert_eq!(rows.len(), 2, "one email per notice");
    let line = format!("Can't take it: {address}");
    for (_, subject, html, plain) in rows {
        assert!(!subject.contains(address), "{subject}");
        assert!(plain.contains(&line), "{plain}");
        let held = html
            .split("<p")
            .find(|p| p.contains("take it:"))
            .expect("the line's paragraph");
        assert!(held.contains(address) && !held.contains("<a"), "{held}");
    }
}

/// The backup mailbox of the "Confirm and billing" member in the T994 cases.
const BACKUP: u128 = 0x3f0;

/// The pick emails' checks for T994, as the server composition's hook does them: the mailbox
/// bound to its member only through `notice_mailboxes`, the Confirm link minted by `portals` for
/// that pick, business and member to the "Accept by" end, fake card facts and `fee_cents`; every
/// pick waits until [`ACCEPT_BY`]; `texting` stands in for `may_text`.
struct Minting {
    fee_cents: u64,
    texting: bool,
}

impl SendChecks for Minting {
    async fn may_text(
        &self,
        _: &mut PgConnection,
        _: Uuid,
        _: Uuid,
    ) -> Result<bool, laftly_messaging::api::EmailError> {
        Ok(self.texting)
    }

    async fn accept_by(
        &self,
        _: &mut PgConnection,
        _: Uuid,
        _: Timestamp,
    ) -> Result<Option<Timestamp>, EmailError> {
        Ok(Some(at(ACCEPT_BY)))
    }

    async fn pick_email(
        &self,
        db: &mut PgConnection,
        ask: PickEmailAsk,
    ) -> Result<Option<PickEmail>, laftly_messaging::api::EmailError> {
        Ok(minted(db, ask, self.fee_cents).await)
    }
}

/// The fixture's pick email with a real Confirm link minted for the mailbox's member; none for a
/// mailbox that is no member's or a refused mint.
async fn minted(db: &mut PgConnection, ask: PickEmailAsk, fee_cents: u64) -> Option<PickEmail> {
    use laftly_portals::api::{ActionKind, ActionTarget, mint_action_link};
    let people = notice_mailboxes(db, ask.business, NoticePurpose::PicksAndRelease).await;
    let member = people
        .ok()?
        .into_iter()
        .find(|p| p.mailbox == ask.mailbox)?
        .member;
    let target = ActionTarget {
        kind: ActionKind::Confirm,
        object: ask.pick,
        member,
        business: ask.business,
    };
    let link = mint_action_link(db, target, None, (ask.now, ask.ends)).await;
    let fake = fake_pick_email(&ask, fee_cents);
    Some(PickEmail {
        link: link.ok()?,
        ..fake
    })
}

/// Gives member `member` of `b` the verified backup mailbox `mailbox` (BIZ-043).
async fn backup(db: &mut PgConnection, (b, member): (Uuid, Uuid), mailbox: u128) {
    sqlx::query(
        "INSERT INTO businesses.backup_address (business_id, member_id, mailbox_id, \
         requested_by, sent_at, verified_at) VALUES ($1, $2, $3, $2, now(), now())",
    )
    .bind(b)
    .bind(member)
    .bind(Uuid::from_u128(mailbox))
    .execute(db)
    .await
    .expect("backup");
}

/// Runs the notice `template` for `pick` to `to` through [`Minting`] at noon.
async fn send_pick(
    db: &mut PgConnection,
    (checks, b, pick): (&Minting, Uuid, u128),
    (template, to): (&str, &[Uuid]),
    texts: Value,
) -> NoticeOutcome {
    let payload = json!({"template": template, "business": b, "pick": Uuid::from_u128(pick),
        "to": to, "texts": texts,
        "values": {"job": 1042, "window": 240, "cant_take": "example.com/b/picks/x/cant-take"}});
    let parts = (&sender(), checks, &lines(checks.texting));
    let id = i64::try_from(pick).expect("id");
    business_notice(db, parts, (id, &payload), at(NOON))
        .await
        .expect("sent")
}

/// The token of the one Confirm link for `pick` in `plain`.
fn token(plain: &str, pick: u128) -> String {
    let path = format!("/b/a/confirm/{}/", Uuid::from_u128(pick));
    let mut found = plain
        .lines()
        .filter_map(|l| l.split_once(&path).map(|x| x.1));
    let one = found.next().expect("a Confirm link").to_owned();
    assert!(found.next().is_none(), "one Confirm link: {plain}");
    one
}

/// The events and span fields every log line holds, as text.
struct Capture(std::sync::Arc<std::sync::Mutex<Vec<String>>>);
struct Fields(String);

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, f: &tracing::field::Field, v: &dyn std::fmt::Debug) {
        self.0.push_str(&format!("{}={v:?} ", f.name()));
    }
}

impl Capture {
    fn keep(&self, line: Fields) {
        self.0.lock().expect("lock").push(line.0);
    }
}

impl tracing::Subscriber for Capture {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, s: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        let mut line = Fields(s.metadata().name().to_owned());
        s.record(&mut line);
        self.keep(line);
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, r: &tracing::span::Record<'_>) {
        let mut line = Fields(String::new());
        r.record(&mut line);
        self.keep(line);
    }
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, e: &tracing::Event<'_>) {
        let mut line = Fields(String::new());
        e.record(&mut line);
        self.keep(line);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// T994 (PICK-037, PICK-021, BIZ-043, SEC-025, D-6494): the owner and the "Confirm and billing"
/// member each get their own Confirm link, one per email; the member's backup gets the member's;
/// a link works only for its own person and pick and only before the "Accept by" end; the
/// "Can't take it" line stays; no log line holds a link or its token.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn t994_each_person_gets_their_own_confirm_link_and_a_backup_its_members(pool: PgPool) {
    use laftly_portals::api::{ActionKind, open_action_link, use_action_link};
    let mut db = pool.acquire().await.expect("connection");
    let (b, [owner, _, bill]) = business(&mut db, 0x300).await;
    backup(&mut db, (b, bill), BACKUP).await;
    let to = notice_addresses(&mut db, b, NoticePurpose::PicksAndRelease)
        .await
        .expect("to");
    assert_eq!(to, [0x300, 0x302, BACKUP].map(Uuid::from_u128));
    let checks = Minting {
        fee_cents: 7500,
        texting: false,
    };
    let logs = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let guard = tracing::subscriber::set_default(Capture(std::sync::Arc::clone(&logs)));
    let sent = send_pick(
        &mut db,
        (&checks, b, 0x601),
        ("pick_notice", &to),
        json!([]),
    )
    .await;
    drop(guard);
    assert_eq!(
        sent,
        NoticeOutcome::Sent {
            emails: 3,
            texts: 0
        }
    );
    let rows = emailed(&mut db, b).await;
    let tokens: Vec<String> = rows.iter().map(|r| token(&r.3, 0x601)).collect();
    assert_ne!(tokens[0], tokens[1], "owner and member get different links");
    let logged = logs.lock().expect("lock").join("\n");
    for ((mailbox, _, html, plain), token) in rows.iter().zip(&tokens) {
        assert!(!logged.contains(token.as_str()), "a token in the logs");
        let confirm = branded("href=\"https://{domain}/b/a/confirm/", false);
        assert_eq!(html.matches(&confirm).count(), 1, "{html}");
        assert!(plain.contains("Can't take it: example.com/b/picks/x/cant-take"));
        let pick = Uuid::from_u128(0x601);
        let other = open_action_link(
            &mut db,
            (ActionKind::Confirm, Uuid::from_u128(0x602)),
            token,
            at(NOON),
        );
        assert!(other.await.is_err(), "another pick");
        let late = open_action_link(&mut db, (ActionKind::Confirm, pick), token, at(ACCEPT_BY));
        assert!(late.await.is_err(), "after the Accept by end");
        let grant = use_action_link(&mut db, (ActionKind::Confirm, pick), token, None, at(NOON));
        let grant = grant.await.expect("works for its own person");
        let (mine, theirs) = if *mailbox == Uuid::from_u128(0x300) {
            (owner, bill)
        } else {
            (bill, owner)
        };
        assert_eq!((grant.member(), grant.business()), (mine, b));
        assert_ne!(grant.member(), theirs, "never the other person's");
    }
    assert!(!logged.contains("/b/a/confirm/"), "a link in the logs");
}

/// T994 (PICK-037, PICK-044): the emergency pick email carries the recipient's own link the same
/// way, under PICK-037's EMERGENCY subject; a cards-only member's mailbox and a mailbox bound to
/// no member get no email, since no link is minted for them.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn t994_emergency_carries_the_link_and_no_link_sends_no_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, _) = business(&mut db, 0x310).await;
    let checks = Minting {
        fee_cents: 2500,
        texting: false,
    };
    let to = [0x310, 0x312].map(Uuid::from_u128);
    let sent = send_pick(
        &mut db,
        (&checks, b, 0x611),
        ("pick_notice_emergency", &to),
        json!([]),
    );
    assert_eq!(
        sent.await,
        NoticeOutcome::Sent {
            emails: 2,
            texts: 0
        }
    );
    let subject = branded(
        "{brand_short}: EMERGENCY: a homeowner picked your quote for job 1042. Accept by 4 p.m. Arizona time.",
        false,
    );
    let rows = emailed(&mut db, b).await;
    assert_eq!(rows.len(), 2);
    assert_ne!(token(&rows[0].3, 0x611), token(&rows[1].3, 0x611));
    assert!(rows.iter().all(|r| r.1 == subject), "{rows:?}");
    let none = [0x311, 0x3ff].map(Uuid::from_u128);
    let sent = send_pick(
        &mut db,
        (&checks, b, 0x612),
        ("pick_notice", &none),
        json!([]),
    );
    assert_eq!(
        sent.await,
        NoticeOutcome::Sent {
            emails: 0,
            texts: 0
        }
    );
    assert_eq!(
        emailed(&mut db, b).await.len(),
        2,
        "no email without a link"
    );
}

/// T994 (PICK-037, FEE-045, D-478): the body opens with PICK-037's sentence and the introduction
/// fee by job size for each tier, and "tap Confirm" alone when no fee is due; English in
/// production, the Spanish templates render each tier and the no-fee one.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn t994_the_fee_sentence_shows_each_tier_and_none_when_no_fee_is_due(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, _) = business(&mut db, 0x320).await;
    let head = "{brand_short}: A homeowner picked your quote for job 1042 (Plumbing, Lake Havasu City). \
                To accept the introduction, tap Confirm";
    let tail =
        " by 4 p.m. Arizona time. Then we share their first name and job address, as they asked.";
    for (n, (cents, pay)) in [
        (2500, " and pay $25"),
        (7500, " and pay $75"),
        (19900, " and pay $199"),
        (0, ""),
    ]
    .into_iter()
    .enumerate()
    {
        let pick = 0x621 + u128::try_from(n).expect("n");
        let checks = Minting {
            fee_cents: cents,
            texting: false,
        };
        let to = [Uuid::from_u128(0x320)];
        send_pick(&mut db, (&checks, b, pick), ("pick_notice", &to), json!([])).await;
        let rows = emailed(&mut db, b).await;
        let path = format!("/b/a/confirm/{}/", Uuid::from_u128(pick));
        let plain = &rows.iter().find(|r| r.3.contains(&path)).expect("email").3;
        let opening = branded(&format!("{head}{pay}{tail}"), false);
        assert!(plain.starts_with(&opening), "{plain}");
        assert_eq!(plain.contains('$'), cents > 0, "{plain}");
        assert!(!plain.to_lowercase().contains("commission"));
    }
    let values = |fee: &'static str| {
        [
            ("job", "1042"),
            ("job_type", "Fontanería"),
            ("town", "Lake Havasu City"),
            ("fee", fee),
            ("time", "4 p.m."),
            ("cant_take", "example.com/x"),
        ]
    };
    for fee in ["25", "75", "199"] {
        let es = render("pick_notice_email", Language::Es, true, &values(fee)).expect("es");
        assert_eq!(es.language, Language::Es);
        let want =
            format!("Para aceptar la presentación, toque Confirmar y pague ${fee} antes de 4 p.m.");
        assert!(es.body.contains(&want), "{}", es.body);
    }
    let free = render("pick_notice_email_free", Language::Es, true, &values("0")).expect("es");
    assert!(free.body.contains("toque Confirmar antes de 4 p.m.") && !free.body.contains('$'));
    let en = render("pick_notice_email_free", Language::En, false, &values("0")).expect("en");
    assert!(en.body.contains("tap Confirm by 4 p.m.") && !en.body.contains('$'));
}

/// T994 (PICK-037, TXT-001): the text path is unchanged: the text keeps T714's words with no
/// Confirm link, while the other people's emails carry theirs.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn t994_the_text_keeps_its_words_and_gets_no_confirm_link(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, [owner, _, _]) = business(&mut db, 0x330).await;
    let p0 = phone(&mut db, b, owner).await;
    let checks = Minting {
        fee_cents: 7500,
        texting: true,
    };
    let to = [Uuid::from_u128(0x332)];
    let texts = json!([{"mailbox": Uuid::from_u128(0x330), "phone": p0}]);
    let sent = send_pick(&mut db, (&checks, b, 0x631), ("pick_notice", &to), texts).await;
    assert_eq!(
        sent,
        NoticeOutcome::Sent {
            emails: 1,
            texts: 1
        }
    );
    let body: String =
        sqlx::query_scalar("SELECT body FROM messaging.outbox WHERE recipient_id = $1")
            .bind(p0)
            .fetch_one(&mut *db)
            .await
            .expect("text");
    let want = branded(
        "{brand_short}: A homeowner picked your quote for job 1042. Accept by 4 p.m. Arizona time. \
         Can't take it: example.com/b/picks/x/cant-take",
        false,
    );
    assert_eq!(body, want);
    let rows = emailed(&mut db, b).await;
    assert_eq!(rows.len(), 1);
    token(&rows[0].3, 0x631);
}

/// T994 (BIZ-043, D-3176): `notice_mailboxes` pairs each mailbox with its member in
/// `notice_addresses`' order, a backup with its member, a mailbox where it first comes with that
/// place's member, and `notice_addresses` is its projection for every purpose.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn t994_notice_mailboxes_pairs_each_mailbox_with_its_member(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, [owner, cards, bill]) = business(&mut db, 0x340).await;
    backup(&mut db, (b, owner), 0x342).await;
    backup(&mut db, (b, bill), BACKUP).await;
    let pairs = notice_mailboxes(&mut db, b, NoticePurpose::PicksAndRelease)
        .await
        .expect("pairs");
    let got: Vec<(Uuid, Uuid)> = pairs.iter().map(|p| (p.mailbox, p.member)).collect();
    let boxes = |m: u128| Uuid::from_u128(m);
    assert_eq!(
        got,
        vec![
            (boxes(0x340), owner),
            (boxes(0x342), owner),
            (boxes(BACKUP), bill)
        ]
    );
    for purpose in [
        NoticePurpose::PicksAndRelease,
        NoticePurpose::Cards,
        NoticePurpose::Money,
        NoticePurpose::Account,
    ] {
        let pairs = notice_mailboxes(&mut db, b, purpose).await.expect("pairs");
        let flat = notice_addresses(&mut db, b, purpose).await.expect("flat");
        assert_eq!(pairs.iter().map(|p| p.mailbox).collect::<Vec<_>>(), flat);
    }
    let cards_pairs = notice_mailboxes(&mut db, b, NoticePurpose::Cards)
        .await
        .expect("cards");
    assert!(
        cards_pairs
            .iter()
            .any(|p| p.mailbox == boxes(0x341) && p.member == cards)
    );
}

/// The composition root, `app/server/src/lib.rs`, compiled into this test crate, so the real pick
/// email hook (`server::pick_email`) runs against stored fee rows (T994, D-6682).
#[path = r"../../../app/server/src/lib.rs"]
#[allow(dead_code, reason = "only the pick email hook is called here")]
mod server;
#[allow(
    unused_imports,
    reason = "the composition's modules name each other as `crate::<module>`"
)]
use server::*;

/// The real hook's settings: a fake ID secret and the launch at `launch`.
fn waiver(launch: Option<&str>) -> server::PickWaiver {
    server::PickWaiver {
        secret: SecretString::from("fake-id-secret-t994".to_owned()),
        launch: launch.map(at),
    }
}

/// The shipped catalog stored; its first category's code and name.
async fn a_category(db: &mut PgConnection) -> (String, String) {
    laftly_catalog::api::load_embedded(db)
        .await
        .expect("catalog");
    sqlx::query_as("SELECT code, name FROM catalog.category ORDER BY code LIMIT 1")
        .fetch_one(db)
        .await
        .expect("category")
}

/// A new fake job of trade `code` with its sent card in Lake Havasu City and the fee fixed at
/// `pick` for business `b` (`cents`: 0 is a fee-free job type); returns the job.
async fn fee_row(db: &mut PgConnection, (pick, b): (Uuid, Uuid), code: &str, cents: i64) -> Uuid {
    let job = Uuid::new_v4();
    let text = format!("Fake card for {job}");
    sqlx::query(
        "INSERT INTO quotes.shown_card (request_id, job_id, digest, card_text, town, place, \
         photo_ids, category, candidates, emergency, recorded_at, sent_at) VALUES ($1, $2, $3, \
         $4, 'Lake Havasu City', 'house', '{}', $5, '{}', false, now(), now())",
    )
    .bind(Uuid::new_v4())
    .bind(job)
    .bind(laftly_quotes::api::card_digest(&text))
    .bind(&text)
    .bind(code)
    .execute(&mut *db)
    .await
    .expect("card");
    let kind = if cents > 0 { "charged" } else { "fee_free" };
    sqlx::query(
        "INSERT INTO payments.pick_fee (pick_id, business_id, job_id, mode, kind, amount_cents, \
         terms_version, fixed_at) VALUES ($1, $2, $3, 'tiers', $4, $5, 1, now())",
    )
    .bind(pick)
    .bind(b)
    .bind(job)
    .bind(kind)
    .bind(cents)
    .execute(db)
    .await
    .expect("pick fee");
    job
}

/// The real hook's pick email for `pick` of `b` to mailbox `mailbox`, sent at noon.
async fn real_email(
    db: &mut PgConnection,
    (pick, b, mailbox): (Uuid, Uuid, u128),
    waiver: &server::PickWaiver,
) -> Option<PickEmail> {
    let ask = PickEmailAsk {
        pick,
        business: b,
        mailbox: Uuid::from_u128(mailbox),
        now: at(NOON),
        ends: at(ACCEPT_BY),
    };
    server::pick_email(db, ask, waiver)
        .await
        .expect("the pick email's reads work")
}

/// Rows in the waiver tables, which the hook's check must leave as they were.
async fn waiver_rows(db: &mut PgConnection) -> i64 {
    sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM payments.ledger_entry) \
              + (SELECT count(*) FROM payments.free_win) \
              + (SELECT count(*) FROM payments.free_win_claim)",
    )
    .fetch_one(db)
    .await
    .expect("count")
}

/// T994 (PICK-037, FEE-045, D-6682): the server's own hook reads the stored $25, $75 and $199
/// rows and a fee-free row of the notice's business, with the sent card's job type and town and
/// the recipient's Confirm link; a fee row of another business gives no email; nothing written.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn t994_the_real_hook_reads_each_stored_fee_and_its_card(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (code, name) = a_category(&mut db).await;
    let (b, _) = business(&mut db, 0x380).await;
    let (other, _) = business(&mut db, 0x390).await;
    let settings = waiver(Some(NOON));
    for cents in [2500, 7500, 19900, 0] {
        let pick = Uuid::new_v4();
        fee_row(&mut db, (pick, b), &code, cents).await;
        let email = real_email(&mut db, (pick, b, 0x380), &settings).await;
        let email = email.expect("an email");
        assert_eq!(i64::try_from(email.fee_cents).expect("cents"), cents);
        assert_eq!(
            (email.job_type.as_str(), email.town.as_str()),
            (name.as_str(), "Lake Havasu City")
        );
        let link = email.link.expose_secret().to_owned();
        assert!(link.contains(&format!("/b/a/confirm/{pick}/")), "{link}");
    }
    let theirs = Uuid::new_v4();
    fee_row(&mut db, (theirs, other), &code, 7500).await;
    assert!(
        real_email(&mut db, (theirs, b, 0x380), &settings)
            .await
            .is_none()
    );
    assert!(
        real_email(&mut db, (Uuid::new_v4(), b, 0x380), &settings)
            .await
            .is_none()
    );
    assert_eq!(waiver_rows(&mut db).await, 0);
}

/// PICK-037, FEE-005: a pick made before the fee table changed is still emailed, with the amount
/// stored at the pick. $49 stands for the old price, because no fee today is $49.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn a_pick_at_an_old_price_is_emailed_its_stored_fee(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (code, _) = a_category(&mut db).await;
    let (b, _) = business(&mut db, 0x3e0).await;
    let pick = Uuid::new_v4();
    fee_row(&mut db, (pick, b), &code, 4900).await;
    let email = real_email(&mut db, (pick, b, 0x3e0), &waiver(None)).await;
    assert_eq!(email.expect("an email").fee_cents, 4900);
    assert_eq!(waiver_rows(&mut db).await, 0);
}

/// The real hook as the worker's checks: every pick waits until [`ACCEPT_BY`], no texting.
struct Real(server::PickWaiver);

impl SendChecks for Real {
    async fn may_text(
        &self,
        _: &mut PgConnection,
        _: Uuid,
        _: Uuid,
    ) -> Result<bool, laftly_messaging::api::EmailError> {
        Ok(false)
    }

    async fn accept_by(
        &self,
        _: &mut PgConnection,
        _: Uuid,
        _: Timestamp,
    ) -> Result<Option<Timestamp>, EmailError> {
        Ok(Some(at(ACCEPT_BY)))
    }

    async fn pick_email(
        &self,
        db: &mut PgConnection,
        ask: PickEmailAsk,
    ) -> Result<Option<PickEmail>, laftly_messaging::api::EmailError> {
        server::pick_email(db, ask, &self.0).await
    }
}

/// T994 (PICK-037, BIZ-043, SEC-025, D-6494, D-6682): through `business_notice`, the real hook
/// gives the owner, the "Confirm and billing" member and that member's backup each a Confirm link
/// that acts only as their own member of the notice's business, only for its own pick and only
/// before the "Accept by" end.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn t994_the_real_hook_binds_each_mailbox_to_its_own_member(pool: PgPool) {
    use laftly_portals::api::{ActionKind, open_action_link, use_action_link};
    let mut db = pool.acquire().await.expect("connection");
    let (code, _) = a_category(&mut db).await;
    let (b, [owner, _, bill]) = business(&mut db, 0x3c0).await;
    backup(&mut db, (b, bill), BACKUP).await;
    let (pick, next) = (Uuid::from_u128(0x6c1), Uuid::from_u128(0x6c2));
    fee_row(&mut db, (pick, b), &code, 7500).await;
    fee_row(&mut db, (next, b), &code, 2500).await;
    let to = [0x3c0, 0x3c2, BACKUP].map(Uuid::from_u128);
    let payload = json!({"template": "pick_notice", "business": b, "pick": pick,
        "to": to, "texts": [],
        "values": {"job": 1042, "window": 240, "cant_take": "example.com/b/picks/x/cant-take"}});
    let checks = Real(waiver(None));
    let parts = (&sender(), &checks, &lines(false));
    business_notice(&mut db, parts, (0x3c1, &payload), at(NOON))
        .await
        .expect("sent");
    let rows = emailed(&mut db, b).await;
    let mailboxes: Vec<Uuid> = rows.iter().map(|r| r.0).collect();
    assert_eq!(mailboxes, to, "one email per mailbox");
    let tokens: Vec<String> = rows.iter().map(|r| token(&r.3, 0x6c1)).collect();
    assert_ne!(tokens[0], tokens[1], "owner and member get different links");
    for (token, mine) in tokens.iter().zip([owner, bill, bill]) {
        let other = open_action_link(&mut db, (ActionKind::Confirm, next), token, at(NOON));
        assert!(other.await.is_err(), "another pick");
        let late = open_action_link(&mut db, (ActionKind::Confirm, pick), token, at(ACCEPT_BY));
        assert!(late.await.is_err(), "at the Accept by end");
        let just = at("2026-11-10T22:59:59Z");
        let just = open_action_link(&mut db, (ActionKind::Confirm, pick), token, just);
        assert!(just.await.is_ok(), "a second before the Accept by end");
        let grant = use_action_link(&mut db, (ActionKind::Confirm, pick), token, None, at(NOON));
        let grant = grant.await.expect("works for its own person");
        assert_eq!((grant.member(), grant.business()), (mine, b));
    }
}

/// T994 (PICK-037, FEE-010 to FEE-012, D-478, D-6682): a $75 pick that is the business's free
/// first win is emailed "tap Confirm" with no fee, decided as Confirm would and rolled back, so the
/// win stays unused; with no launch setting there is no win and the email names $75.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn t994_a_free_first_win_is_told_no_fee_and_nothing_is_written(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (code, _) = a_category(&mut db).await;
    let (b, _) = business(&mut db, 0x3a0).await;
    sqlx::query(
        "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
         VALUES ($1, gen_random_uuid(), $2::timestamptz, '{}')",
    )
    .bind(b)
    .bind(NOON)
    .execute(&mut *db)
    .await
    .expect("sign-up row");
    let pick = Uuid::new_v4();
    fee_row(&mut db, (pick, b), &code, 7500).await;
    let none = real_email(&mut db, (pick, b, 0x3a0), &waiver(None)).await;
    assert_eq!(none.expect("email").fee_cents, 7500);
    let checks = Real(waiver(Some(NOON)));
    let payload = json!({"template": "pick_notice", "business": b, "pick": pick,
        "to": [Uuid::from_u128(0x3a0)], "texts": [],
        "values": {"job": 1042, "window": 240, "cant_take": "example.com/b/picks/x/cant-take"}});
    let parts = (&sender(), &checks, &lines(false));
    business_notice(&mut db, parts, (0x3a1, &payload), at(NOON))
        .await
        .expect("sent");
    let rows = emailed(&mut db, b).await;
    let plain = &rows
        .iter()
        .find(|r| r.3.contains(&pick.to_string()))
        .expect("email")
        .3;
    assert!(
        plain.contains("tap Confirm by") && !plain.contains('$'),
        "{plain}"
    );
    assert_eq!(waiver_rows(&mut db).await, 0);
    let again = real_email(&mut db, (pick, b, 0x3a0), &checks.0).await;
    assert_eq!(
        again.expect("email").fee_cents,
        0,
        "the win is still unused"
    );
}

/// T994 (PICK-037, FEE-013, D-478, D-6682): a $75 pick by a homeowner whose earlier job with the
/// business was a confirmed introduction is a repeat customer: the real hook names no fee.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn t994_a_repeat_customer_is_told_no_fee(pool: PgPool) {
    use laftly_payments::api::{
        BusinessId, FeeJob, FeeMode, FeeQuote, PeriodJob, RecurringCap, Service, VisitTier,
        fee_at_pick,
    };
    use laftly_portals::api::{ConfirmedPick, decide_at_confirm};
    use sqlx::Connection as _;
    let mut db = pool.acquire().await.expect("connection");
    let (code, _) = a_category(&mut db).await;
    let (b, _) = business(&mut db, 0x3b0).await;
    let (first_pick, pick) = (Uuid::new_v4(), Uuid::new_v4());
    let first = fee_row(&mut db, (first_pick, b), &code, 0).await;
    let job = fee_row(&mut db, (pick, b), &code, 7500).await;
    let period = PeriodJob {
        job: FeeJob {
            diagnostic_visit: false,
            visit_tier: VisitTier::DEFAULT,
            fee_free: true,
        },
        service: Service::NotRecurring,
        cap: RecurringCap::DEFAULT,
    };
    let free = fee_at_pick(FeeQuote::Fixed(100_000), None, period, FeeMode::Tiers, None);
    let free = free.expect("fee-free");
    let confirmed = ConfirmedPick {
        pick: first_pick,
        business: BusinessId(b),
        job: first,
        fee_cents: free.cents(),
        same_customer_jobs: &[],
    };
    let mut tx = db.begin().await.expect("begin");
    let secret = waiver(None).secret;
    decide_at_confirm(&mut tx, &secret, confirmed, None)
        .await
        .expect("first job confirmed");
    tx.commit().await.expect("commit");
    let before = waiver_rows(&mut db).await;
    let charged = real_email(&mut db, (pick, b, 0x3b0), &waiver(None)).await;
    assert_eq!(charged.expect("email").fee_cents, 7500, "not yet her job");
    her_requests(&mut db, (first, job)).await;
    let email = real_email(&mut db, (pick, b, 0x3b0), &waiver(None)).await;
    assert_eq!(email.expect("email").fee_cents, 0);
    assert_eq!(waiver_rows(&mut db).await, before);
}

/// One fake homeowner whose closed request opened job `first` and whose open request opened `job`.
async fn her_requests(db: &mut PgConnection, (first, job): (Uuid, Uuid)) {
    let home: Uuid = sqlx::query_scalar(
        "INSERT INTO intake.homeowner (contact_id, created_at) \
         VALUES (gen_random_uuid(), now()) RETURNING id",
    )
    .fetch_one(&mut *db)
    .await
    .expect("homeowner");
    for (j, closed) in [(first, true), (job, false)] {
        sqlx::query(
            "INSERT INTO intake.conversation (homeowner_id, language, first_inbox_id, \
             consent_template, consent_sent_at, opened_at, closed_at, job_id) VALUES ($1, 'en', \
             gen_random_uuid(), 'consent_first', now(), now(), CASE WHEN $2 THEN now() END, $3)",
        )
        .bind(home)
        .bind(closed)
        .bind(j)
        .execute(&mut *db)
        .await
        .expect("request");
    }
}

/// Moves the consent table away (`away`) or back, so `businesses::api::may_text` fails to read.
async fn consent_table(db: &mut PgConnection, away: bool) {
    let sql = if away {
        "ALTER TABLE businesses.esign_consent RENAME TO esign_consent_away_for_test"
    } else {
        "ALTER TABLE businesses.esign_consent_away_for_test RENAME TO esign_consent"
    };
    sqlx::query(sql).execute(db).await.expect("consent table");
}

/// L-1476, L-2088, D-7412 (CON-019, TXT-035): a consent that cannot be read at the send fails the
/// notice for the queue to retry; it is never read as an unticked box, so no text is stored and no
/// one gets the email instead. Once the read works the consented phone gets its text.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn an_unreadable_consent_fails_the_notice_and_swaps_nothing_to_email(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (b, [owner, _, _]) = business(&mut db, 0xd0).await;
    let p0 = phone(&mut db, b, owner).await;
    let text = [ConsentChannel::Text];
    record_consent(&mut db, (b, owner, Some(p0)), &text, true, at(NOON))
        .await
        .expect("box");
    set_notice_channel(&mut db, b, (NoticeChannel::Text, true), at(NOON))
        .await
        .expect("text");
    let payload = queued_card(&mut db, Uuid::from_u128(0x10d), b, true).await;
    consent_table(&mut db, true).await;
    let failed = send(&mut db, (&payload, 4), true, at(NOON)).await;
    consent_table(&mut db, false).await;
    assert_eq!(
        (texted(&mut db, p0).await, emailed(&mut db, b).await.len()),
        (0, 0)
    );
    assert!(failed.is_err(), "{failed:?}");
    let again = send(&mut db, (&payload, 4), true, at(NOON)).await;
    assert_eq!(texted(&mut db, p0).await, 1, "{again:?}");
}

/// L-2086, D-7412 (PICK-037, D-6494): the real hook answers an error, not "no email", when a read
/// it needs fails (here the stored fee's table is away), so the notice task fails and is retried;
/// a pick with no stored fee is still no email, and the same pick gets its email once the read
/// works.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn the_real_hook_fails_on_a_read_error_and_is_none_only_with_no_fee(pool: PgPool) {
    use laftly_messaging::api::EmailError;
    let mut db = pool.acquire().await.expect("connection");
    let (code, _) = a_category(&mut db).await;
    let (b, _) = business(&mut db, 0x3e0).await;
    let pick = Uuid::new_v4();
    fee_row(&mut db, (pick, b), &code, 7500).await;
    let ask = |pick| PickEmailAsk {
        pick,
        business: b,
        mailbox: Uuid::from_u128(0x3e0),
        now: at(NOON),
        ends: at(ACCEPT_BY),
    };
    let settings = waiver(None);
    let move_fees = |sql: &'static str| sqlx::query(sql);
    move_fees("ALTER TABLE payments.pick_fee RENAME TO pick_fee_away_for_test")
        .execute(&mut *db)
        .await
        .expect("away");
    let failed = server::pick_email(&mut db, ask(pick), &settings).await;
    move_fees("ALTER TABLE payments.pick_fee_away_for_test RENAME TO pick_fee")
        .execute(&mut *db)
        .await
        .expect("back");
    assert_eq!(failed.err(), Some(EmailError::Database));
    let none = server::pick_email(&mut db, ask(Uuid::new_v4()), &settings).await;
    assert!(matches!(none, Ok(None)));
    let found = server::pick_email(&mut db, ask(pick), &settings).await;
    assert!(matches!(found, Ok(Some(_))));
}

/// L-2089: both phones are refused, but they share one mailbox.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn refused_phones_count_one_new_fallback_per_mailbox(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let mailbox = Uuid::from_u128(0x610);
    let (business, [owner, _, _]) = business(&mut db, 0x610).await;
    let a = phone(&mut db, business, owner).await;
    let b = phone(&mut db, business, owner).await;
    let payload = json!({
        "template": "release_notice", "text_template": "release_text", "business": business,
        "pick": Uuid::from_u128(0x611), "to": [],
        "texts": [{"mailbox": mailbox, "phone": a}, {"mailbox": mailbox, "phone": b}],
        "values": {"job": 1042, "time": 1_794_340_800}
    });
    for emails in [1, 0] {
        let result = send(&mut db, (&payload, 7), true, at(NOON)).await;
        assert_eq!(
            result.expect("send"),
            NoticeOutcome::Sent { emails, texts: 0 }
        );
        let rows = emailed(&mut db, business).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, mailbox);
    }
    assert_eq!(texted(&mut db, a).await + texted(&mut db, b).await, 0);
}

/// L-3342, D-7412 (PICK-037, FEE-013): a ledger write that fails during the fee check's dry run is
/// a failed read of the fee, so the notice task fails for the queue to retry, never "no email".
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l3342_a_failed_ledger_write_in_the_fee_check_fails_the_pick_email(pool: PgPool) {
    use laftly_messaging::api::EmailError;
    let mut db = pool.acquire().await.expect("connection");
    let (code, _) = a_category(&mut db).await;
    let (b, _) = business(&mut db, 0x3f0).await;
    let (first, pick) = (Uuid::new_v4(), Uuid::new_v4());
    let earlier = fee_row(&mut db, (Uuid::new_v4(), b), &code, 7500).await;
    let job = fee_row(&mut db, (pick, b), &code, 7500).await;
    sqlx::query(
        "INSERT INTO payments.ledger_entry (kind, business_id, job_id, amount_cents, \
         idempotency_key) VALUES ('charge', $1, $2, 7500, $3)",
    )
    .bind(b)
    .bind(earlier)
    .bind(format!("fake-l3342-{first}"))
    .execute(&mut *db)
    .await
    .expect("earlier introduction");
    her_requests(&mut db, (earlier, job)).await;
    sqlx::raw_sql(
        "CREATE FUNCTION public.l3342_refuse() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'fake write failure'; END $$; \
         CREATE TRIGGER l3342 BEFORE INSERT ON payments.ledger_entry \
         FOR EACH ROW EXECUTE FUNCTION public.l3342_refuse()",
    )
    .execute(&mut *db)
    .await
    .expect("trigger");
    let ask = PickEmailAsk {
        pick,
        business: b,
        mailbox: Uuid::from_u128(0x3f0),
        now: at(NOON),
        ends: at(ACCEPT_BY),
    };
    let sent = server::pick_email(&mut db, ask, &waiver(None)).await;
    assert_eq!(sent.err(), Some(EmailError::Database));
}

/// CARD-019, TD-TXT-22, L-2925: the count over holders with every kind of notice: an email sent,
/// all emails bounced, one of two bounced, a text sent, an email still queued, none at all, and one
/// sent for another job.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l2925_sent_count_reads_every_kind_of_notice(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (job, other) = (Uuid::from_u128(0x2925), Uuid::from_u128(0x2926));
    assert_eq!(sent_count(&mut db, job).await, Ok(0), "no holder");
    for n in 1..=7 {
        for job in [job, other] {
            sqlx::query("INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at) VALUES ($1, $2, false, now())")
                .bind(job).bind(Uuid::from_u128(n)).execute(&mut *db).await.expect("card");
        }
    }
    for (n, job, status, provider) in [
        (1, job, "sent", Some("fake-1")),
        (2, job, "sent", Some("fake-2")),
        (3, job, "sent", Some("fake-3a")),
        (3, job, "sent", Some("fake-3b")),
        (5, job, "queued", None),
        (7, other, "sent", Some("fake-7")),
    ] {
        sqlx::query(
            "INSERT INTO messaging.email_outbox (idempotency_key, template_id, recipient_id, \
             recipient_kind, subject_ids, class, status, not_before, provider_id, queued_at, sent_at, \
             subject, html, plain) \
             VALUES (encode(sha256(gen_random_uuid()::text::bytea), 'hex'), 'job_card_notice', \
             gen_random_uuid(), 'business', ARRAY[$1, $2], 'notice', $3, now(), $4, now(), \
             CASE WHEN $3 = 'sent' THEN now() END, CASE WHEN $3 = 'queued' THEN 'Fake' END, \
             CASE WHEN $3 = 'queued' THEN 'Fake' END, CASE WHEN $3 = 'queued' THEN 'Fake' END)",
        )
        .bind(job)
        .bind(Uuid::from_u128(n))
        .bind(status)
        .bind(provider)
        .execute(&mut *db)
        .await
        .expect("email");
    }
    for bounced in ["fake-2", "fake-3a"] {
        sqlx::query(
            "INSERT INTO messaging.email_event (provider_id, kind, event_at, received_at) \
             VALUES ($1, 'email.bounced', now(), now())",
        )
        .bind(bounced)
        .execute(&mut *db)
        .await
        .expect("bounce");
    }
    sqlx::query(
        "INSERT INTO messaging.outbox (idempotency_key, template_id, recipient_id, recipient_kind, \
         subject_ids, body, status, provider_sid, sent_at) \
         VALUES (encode(sha256(gen_random_uuid()::text::bytea), 'hex'), 'job_card_notice', \
         gen_random_uuid(), 'business', ARRAY[$1, $2], NULL, 'sent', \
         'SM' || md5(gen_random_uuid()::text), now())",
    )
    .bind(job)
    .bind(Uuid::from_u128(4))
    .execute(&mut *db)
    .await
    .expect("text");
    assert_eq!(sent_count(&mut db, job).await, Ok(3), "1, 3 and 4");
    assert_eq!(sent_count(&mut db, other).await, Ok(1), "7");
}
