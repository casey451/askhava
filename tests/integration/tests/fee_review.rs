//! FEE-033: the owner sees only known prices among the ten most recent confirmed quotes.
use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use laftly_core::api::OwnerFlagLimits;
use laftly_portals::api::owner_flags;
use sqlx::{PgPool, types::Uuid};

/// FEE-033: the latest ten confirmed quotes are selected before excluding unknown bases.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn fee_review_counts_each_quote_once(pool: PgPool) {
    let mut db = pool.acquire().await.unwrap();
    let now = Timestamp::now();
    let b = Uuid::new_v4();
    firm_quotes(&mut db, b, now).await;
    let limits = OwnerFlagLimits::default();
    let flags = owner_flags(&mut db, now, &limits).await.unwrap();
    assert_eq!(
        flags.edges,
        vec![laftly_picks::api::EdgeReview {
            business: b,
            near: 3,
            known: 10,
            total: 10
        }]
    );
    let tier_job = Uuid::new_v4();
    sqlx::query("INSERT INTO quotes.quote (job_id, business_id, format, tier_names, tier_cents, confirm_on_site,
        notes, original, ai_read, confirmed, received_at) VALUES ($1,$2,'tiers',ARRAY['A','B'],ARRAY[1,49999],
        false,'','Fake',false,true,$3)")
        .bind(tier_job).bind(b).bind(now.to_sqlx()).execute(&mut *db).await.unwrap();
    sqlx::query(
        "UPDATE quotes.quote SET amount_cents=49999 WHERE amount_cents=3 AND business_id=$1",
    )
    .bind(b)
    .execute(&mut *db)
    .await
    .unwrap();
    let flags = owner_flags(&mut db, now, &limits).await.unwrap();
    assert_eq!((flags.edges[0].near, flags.edges[0].known), (3, 9));
    let strict = OwnerFlagLimits {
        edge_count: 4,
        ..limits
    };
    assert!(
        owner_flags(&mut db, now, &strict)
            .await
            .unwrap()
            .edges
            .is_empty()
    );
    sqlx::query("INSERT INTO picks.pick (job_id,business_id,quote_number,channel,status,picked_at,tier_index,tier_name,tier_cents)
        VALUES ($1,$2,1,'page','paid',$3,1,'B',49999)")
        .bind(tier_job).bind(b).bind(now.to_sqlx()).execute(&mut *db).await.unwrap();
    let flags = owner_flags(&mut db, now, &strict).await.unwrap();
    assert_eq!((flags.edges[0].near, flags.edges[0].known), (4, 10));
}

async fn firm_quotes(db: &mut sqlx::PgConnection, b: Uuid, now: Timestamp) {
    for (i, cents) in [
        47500_i64, 49999, 142500, 50000, 150000, 47499, 142499, 1, 2, 3, 4,
    ]
    .into_iter()
    .enumerate()
    {
        let when = now - SignedDuration::from_hours(i64::try_from(i).unwrap() + 1);
        sqlx::query("INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, confirm_on_site,
            notes, original, ai_read, confirmed, received_at) VALUES (gen_random_uuid(), $1, 'firm', $2,
            false, '', 'Fake', false, true, $3)")
            .bind(b).bind(cents).bind(when.to_sqlx()).execute(&mut *db).await.unwrap();
    }
}
