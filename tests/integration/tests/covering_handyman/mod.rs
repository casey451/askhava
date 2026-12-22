//! One fake active handyman who covers what the stand-in AI reads from "paint".
//! Requirements: AI-005, INT-016, LIC-031. Decisions: D-7596.
//!
//! The stand-in reads it as `handyman`, `drywall patch`, one certain job type, so the coverage is
//! told at once and a request nobody covers closes. With this business in place the request stays
//! open and its job can be counted. Fake data only.

use std::collections::BTreeSet;

use askhava_businesses::api::{
    Checks, Event, JobTypeChoice, add_owner, apply, create, request_welcome, save_business_name,
    set_job_types, set_towns, welcome_sent,
};
use askhava_licensing::api::import_city_list;
use askhava_ops::api::Actor;
use sqlx::PgConnection;
use sqlx::types::Uuid;

/// The city list with the business on it, which is how a handyman is matched (LIC-031).
const CITY: &str = "license_number,business_name,trade_name,owner_name,issued_on\n\
CL-7301,Sample Patch LLC,,,2019-03-04\n";

/// Stores the business, active and welcomed, serving Lake Havasu City and ticking the one job
/// type. The catalog is loaded first.
pub async fn covering_handyman(db: &mut PgConnection) {
    let listed = "2026-11-01".parse().expect("date");
    import_city_list(db, listed, CITY).await.expect("city list");
    let at = "2026-11-01T18:00:00Z".parse().expect("instant");
    let b = create(db, false, at).await.expect("business");
    sqlx::query(
        "INSERT INTO businesses.signup (business_id, mailbox_id, submitted_at, trades) \
         VALUES ($1, $2, now(), ARRAY['handyman'])",
    )
    .bind(b)
    .bind(Uuid::new_v4())
    .execute(&mut *db)
    .await
    .expect("signup");
    add_owner(db, b, Uuid::new_v4(), at).await.expect("owner");
    let ok = Checks {
        code_done: true,
        match_passed: true,
        flagged: false,
    };
    apply(db, b, Event::Checked(ok), Actor::System, at)
        .await
        .expect("active");
    request_welcome(db, b, at).await.expect("welcome");
    welcome_sent(db, b, at).await.expect("sent");
    save_business_name(db, b, ("Sample Patch LLC", None), None)
        .await
        .expect("name");
    let actor = Actor::Business(b);
    set_towns(db, b, &["lake_havasu_city"], actor)
        .await
        .expect("towns");
    let choice = JobTypeChoice::new("handyman", "drywall patch");
    let allowed: BTreeSet<_> = [choice.clone()].into();
    set_job_types(db, b, &[choice], &allowed, actor)
        .await
        .expect("job types");
}
