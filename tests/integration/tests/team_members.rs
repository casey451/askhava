//! Team members across `businesses`, `ops`' audit log, `core`'s task queue and `messaging`'s
//! sender directory (TD-BIZ-34: BIZ-023, CALL-012; D-191, D-491).
//!
//! Proves on a fresh database that each member change writes one audit row, that the owner keeps
//! both roles, and that removing a member who linked two staff phones takes both out of the
//! directory and queues exactly one end-sessions event (`portals` ends the sessions, TD-BIZ-06).
//! The directory link is the composition's: `messaging::api::sender_add` with the vault. All
//! numbers and IDs are fake.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use laftly_businesses::api::{
    Acting, MEMBER_REMOVED_KIND, Roles, SenderLink, TeamError, add_member, add_owner,
    approve_phone, create, current_member, link_phone, members, remove_member, set_roles,
};
use laftly_messaging::api::{OutboxError, sender_add, sender_business};
use laftly_privacy::api::Vault;
use secrecy::{ExposeSecret, SecretString};
use sqlx::types::Uuid;
use sqlx::{PgConnection, PgPool};

struct Directory(Vault);

impl SenderLink for Directory {
    async fn link(
        &self,
        db: &mut PgConnection,
        business_line: (Uuid, Uuid),
        number: &SecretString,
    ) -> Result<(), TeamError> {
        sender_add(db, &self.0, business_line, number.expose_secret())
            .await
            .map_err(|e| match e {
                OutboxError::BadPhone => TeamError::BadPhone,
                OutboxError::SenderTaken => TeamError::PhoneTaken,
                _ => TeamError::Database,
            })
    }
}

fn directory() -> Directory {
    let key = |b: u8| SecretString::from(format!("1:{}", STANDARD.encode([b; 32])));
    let url = SecretString::from("postgres://laftly_app@db.invalid/laftly".to_owned());
    Directory(Vault::new(&key(0x53), &key(0x63), &url).expect("vault"))
}

fn at(minute: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + minute * 60).expect("time")
}

async fn count(db: &mut PgConnection, sql: &'static str, id: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(db)
        .await
        .expect("count")
}

async fn found(db: &mut PgConnection, dir: &Directory, number: &str) -> Option<Uuid> {
    sender_business(db, &dir.0, number).await.expect("lookup")
}

const MEMBER_AUDIT: &str = "SELECT count(*) FROM ops.audit_log \
     WHERE subject_kind = 'businesses.team_member' AND subject_id::text = $1";
const REMOVED_EVENTS: &str = "SELECT count(*) FROM core.task \
     WHERE kind = 'businesses.member_removed' AND payload->>'member' = $1";

/// TD-BIZ-34 (BIZ-023, CALL-012, D-491): add, change and remove each write one audit row; the
/// removal unlinks both staff phones the member linked, takes both out of the sender directory
/// and queues one end-sessions event; the owner keeps both roles throughout. The member's phones
/// work only once the owner approves them (BIZ-033, D-3081).
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn td_biz_34_removing_a_member_unlinks_both_phones_once(pool: PgPool) {
    let dir = directory();
    let mut db = pool.acquire().await.expect("connection");
    let business = create(&mut db, false, at(0)).await.expect("business");
    let owner = add_owner(&mut db, business, Uuid::from_u128(0xd0), at(1))
        .await
        .expect("owner");
    let by = Acting {
        business,
        member: owner,
    };
    let cards = Roles::new(true, false).expect("roles");
    let member = add_member(&mut db, by, Uuid::from_u128(0xd1), cards, at(2))
        .await
        .expect("add");
    let id = member.to_string();
    set_roles(&mut db, by, member, Roles::BOTH)
        .await
        .expect("change");
    assert_eq!(count(&mut db, MEMBER_AUDIT, &id).await, 2);
    for (minute, number) in [(3, "928-555-0190"), (4, "928-555-0191")] {
        let number = SecretString::from(number.to_owned());
        let linker = Acting { business, member };
        let line = link_phone(&mut db, &dir, (linker, false), &number, at(minute))
            .await
            .expect("link");
        assert_eq!(found(&mut db, &dir, number.expose_secret()).await, None);
        approve_phone(&mut db, by, (line, at(minute)), at(minute))
            .await
            .expect("approve");
    }
    assert_eq!(found(&mut db, &dir, "928-555-0190").await, Some(business));
    assert_eq!(found(&mut db, &dir, "928-555-0191").await, Some(business));
    let cards_member = Acting { business, member };
    let refused = remove_member(&mut db, cards_member, member, at(5)).await;
    assert_eq!(refused, Err(TeamError::NotAllowed));
    assert_eq!(found(&mut db, &dir, "928-555-0190").await, Some(business));
    remove_member(&mut db, by, member, at(5))
        .await
        .expect("remove");
    let again = remove_member(&mut db, by, member, at(6)).await;
    assert_eq!(again, Err(TeamError::UnknownMember));
    assert_eq!(found(&mut db, &dir, "928-555-0190").await, None);
    assert_eq!(found(&mut db, &dir, "928-555-0191").await, None);
    assert_eq!(count(&mut db, MEMBER_AUDIT, &id).await, 3);
    assert_eq!(MEMBER_REMOVED_KIND, "businesses.member_removed");
    assert_eq!(count(&mut db, REMOVED_EVENTS, &id).await, 1);
    let left = members(&mut db, business).await.expect("members");
    assert_eq!(left.len(), 1);
    assert!(left[0].id == owner && left[0].roles == Roles::BOTH);
    assert_eq!(
        set_roles(&mut db, by, owner, cards).await,
        Err(TeamError::OwnerKeepsBoth)
    );
}

/// BIZ-023, SEC-025, L-0179 (D-7660): one member read by ID is the member the team list holds; a
/// removed member, another business's and an unknown ID are none.
#[sqlx::test(migrator = "laftly_core::api::MIGRATOR")]
async fn l0179_one_member_reads_as_the_team_list_has_them(pool: PgPool) {
    let mut db = pool.acquire().await.expect("connection");
    let mut teams = Vec::new();
    for n in [0, 10] {
        let business = create(&mut db, false, at(0)).await.expect("business");
        let boss = add_owner(&mut db, business, Uuid::from_u128(0xe0 + n), at(1)).await;
        let by = Acting {
            business,
            member: boss.expect("owner"),
        };
        for (k, roles) in [(1, (true, false)), (2, (false, true)), (3, (true, true))] {
            let roles = Roles::new(roles.0, roles.1).expect("roles");
            add_member(&mut db, by, Uuid::from_u128(0xe0 + n + k), roles, at(2))
                .await
                .expect("add");
        }
        teams.push((by, members(&mut db, business).await.expect("members")));
    }
    for (by, team) in &teams {
        assert_eq!(team.len(), 4);
        for member in team {
            let read = current_member(&mut db, by.business, member.id).await;
            assert_eq!(read, Ok(Some(*member)));
        }
    }
    let ((by, team), (other, _)) = (&teams[0], &teams[1]);
    let gone = team[1].id;
    remove_member(&mut db, *by, gone, at(5))
        .await
        .expect("remove");
    for (business, member) in [
        (by.business, gone),
        (other.business, by.member),
        (by.business, Uuid::from_u128(0xdead)),
    ] {
        assert_eq!(current_member(&mut db, business, member).await, Ok(None));
    }
}
