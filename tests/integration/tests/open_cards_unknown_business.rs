//! CARD-022, D-6850: the hourly open-cards email run, `picks.open_cards_email`, skips a
//! `quotes.job_card` whose `business_id` has no business row (no foreign key across schemas)
//! instead of failing the whole run, so a real business sorted after it still gets its 5 p.m.
//! email (T851). Every business, job, town and address is fake.

use std::sync::Arc;

use askhava_businesses::api::{
    Acting, OpenCardsTime, OpenCardsTimes, Roles, add_member, add_owner, create,
    set_open_cards_times,
};
use askhava_core::api::{Claimed, HandlerError};
use askhava_messaging::api::{MailboxKind, PostalAddress};
use askhava_picks::api::{
    DigestLink, OPEN_CARDS_EMAIL_KIND, OPEN_CARDS_TEMPLATE, OpenCardsLinks, OpenCardsParts,
    run_open_cards_email,
};
use askhava_portals::api::{ActionKind, ActionTarget, mint_action_link};
use jiff::Timestamp;
use secrecy::SecretString;
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

/// 5:05 p.m. Arizona time (UTC-7) on November 10, 2026: the default open-cards slot.
const FIVE: &str = "2026-11-11T00:05:00Z";
/// A card sent then ends at 7 p.m. Arizona time that day: open at the 5 p.m. run.
const SENT: &str = "2026-11-10T02:00:00Z";
/// A business ID with no business row that sorts before every random v4 ID.
const UNKNOWN: Uuid = Uuid::from_u128(1);

fn at(text: &str) -> Timestamp {
    text.parse().expect("time")
}

/// The composition's link maker, as `app/server/src/lib.rs` implements it.
struct Links;

impl OpenCardsLinks for Links {
    async fn link(
        &self,
        db: &mut PgConnection,
        (business, member): (Uuid, Uuid),
        to: DigestLink,
        now_ends: (Timestamp, Timestamp),
    ) -> Result<SecretString, HandlerError> {
        let (kind, object) = match to {
            DigestLink::Quote(job) => (ActionKind::Quote, job),
            DigestLink::Confirm(pick) => (ActionKind::Confirm, pick),
        };
        let target = ActionTarget {
            kind,
            object,
            member,
            business,
        };
        mint_action_link(db, target, None, now_ends)
            .await
            .map_err(|_| HandlerError("no link"))
    }
}

/// Runs one seeding statement over `ids` (`$1`, a uuid array) and `text` (`$2`).
async fn seed(db: &mut PgConnection, sql: &'static str, ids: &[Uuid], text: &str) {
    let q = sqlx::query(sql).bind(ids).bind(text.to_owned());
    q.execute(db).await.expect("seed");
}

/// An open job whose plumbing card in Fake Town went to `business` at [`SENT`].
async fn card(db: &mut PgConnection, business: Uuid) {
    let ids = [Uuid::new_v4(), business];
    let job = "INSERT INTO jobs.job (id, status, created_at, status_at, timer_from) \
               VALUES (($1::uuid[])[1], $2, '2026-11-09T00:00Z', '2026-11-09T00:00Z', \
               '2026-11-09T00:00Z')";
    seed(db, job, &ids, "open").await;
    let shown = "INSERT INTO quotes.shown_card (request_id, job_id, digest, card_text, town, \
                 place, photo_ids, category, candidates, emergency, recorded_at, sent_at) \
                 VALUES (gen_random_uuid(), ($1::uuid[])[1], '0123456789abcdef0123456789abcdef', \
                 'Fake card', 'Fake Town', 'house', '{}', $2, '{}', false, '2026-11-09T00:00Z', \
                 '2026-11-09T00:00Z')";
    seed(db, shown, &ids, "plumbing_repair").await;
    let sent_card = "INSERT INTO quotes.job_card (job_id, business_id, handyman, sent_at) \
                     VALUES (($1::uuid[])[1], ($1::uuid[])[2], false, $2::timestamptz)";
    seed(db, sent_card, &ids, SENT).await;
}

/// An active business with its owner (the default 5 p.m.) and a "Cards and quotes" member who
/// chose 5 p.m.: the business and the two mailboxes.
async fn team(db: &mut PgConnection) -> (Uuid, [Uuid; 2]) {
    let start = at("2026-11-01T00:00:00Z");
    let catalog = askhava_catalog::api::load_embedded(db).await;
    catalog.expect("catalog");
    let business = create(db, false, start).await.expect("business");
    let active = "UPDATE businesses.business SET status = $2 WHERE id = ($1::uuid[])[1]";
    seed(db, active, &[business], "active").await;
    let boxes = [Uuid::new_v4(), Uuid::new_v4()];
    let owner = Acting {
        business,
        member: add_owner(db, business, boxes[0], start)
            .await
            .expect("owner"),
    };
    let roles = Roles::new(true, false).expect("roles");
    let member = add_member(db, owner, boxes[1], roles, start).await;
    let cards = Acting {
        business,
        member: member.expect("cards member"),
    };
    let times = OpenCardsTimes::new(&[OpenCardsTime::FivePm]).expect("one time");
    set_open_cards_times(db, cards, times, start)
        .await
        .expect("times");
    (business, boxes)
}

/// One run of the handler at `when`, with the footer postal line set.
async fn run(pool: &PgPool, when: &str) -> Result<(), HandlerError> {
    let postal = PostalAddress::new("PO Box 0000, Fake Town, AZ 86403", MailboxKind::PoBox);
    let parts = Arc::new(OpenCardsParts {
        secret: SecretString::from("fake-id-secret-for-tests-only-0001".to_owned()),
        postal: Some(postal.expect("postal")),
        links: Links,
    });
    let task = Claimed {
        id: 1,
        kind: OPEN_CARDS_EMAIL_KIND.to_owned(),
        payload: serde_json::json!({}),
        attempts: 1,
    };
    run_open_cards_email(pool.clone(), parts, task, at(when)).await
}

/// The mailboxes of the stored open-cards emails whose subjects name `business`.
async fn mailboxes(db: &mut PgConnection, business: Uuid) -> Vec<Uuid> {
    let sql = "SELECT recipient_id FROM messaging.email_outbox \
               WHERE template_id = $1 AND $2 = ANY(subject_ids) ORDER BY recipient_id";
    let q = sqlx::query_scalar(sql)
        .bind(OPEN_CARDS_TEMPLATE)
        .bind(business);
    q.fetch_all(db).await.expect("emails")
}

#[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
async fn card_022_an_unknown_business_is_skipped_and_the_real_one_emailed_once(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let (business, boxes) = team(&mut db).await;
    assert!(UNKNOWN < business, "the unknown ID is listed first");
    card(&mut db, UNKNOWN).await;
    card(&mut db, business).await;

    run(&pool, FIVE).await.expect("the run succeeds");
    run(&pool, FIVE)
        .await
        .expect("a second run in the hour succeeds");

    let mut expected = boxes.to_vec();
    expected.sort_unstable();
    assert_eq!(
        mailboxes(&mut db, business).await,
        expected,
        "the owner and the member, once each"
    );
    assert_eq!(mailboxes(&mut db, UNKNOWN).await, Vec::<Uuid>::new());
    let all: i64 = sqlx::query_scalar("SELECT count(*) FROM messaging.email_outbox")
        .fetch_one(&mut *db)
        .await
        .expect("count");
    assert_eq!(all, 2, "nothing else is queued");
}
