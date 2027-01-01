//! Finds homeowners who ask for quotes again and again and never pick.
//!
//! The owner's digest flags them. Read-only, and it returns vault IDs and counts only. Whether a
//! job was picked is asked through `picks`, never read from its tables.
//! Requirements: OPS-034, PRIV-028.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use laftly_core::api::database_failure;
use laftly_picks::api::picked_jobs;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::models::IntakeError;

/// OPS-034: each homeowner (vault contact ID) with `min` or more requests opened
/// in `[from, to)` and no pick on any of them, with her request count, by vault ID.
///
/// # Errors
///
/// [`IntakeError::Database`].
pub async fn repeat_requesters(
    db: &mut PgConnection,
    (from, to): (Timestamp, Timestamp),
    min: i64,
) -> Result<Vec<(Uuid, i64)>, IntakeError> {
    let rows = sqlx::query!(
        "SELECT h.contact_id, c.job_id FROM intake.conversation c \
         JOIN intake.homeowner h ON h.id = c.homeowner_id \
         WHERE c.opened_at >= $1 AND c.opened_at < $2",
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_all(&mut *db)
    .await
    .map_err(database_failure(IntakeError::Database))?;
    let jobs: Vec<Uuid> = rows.iter().filter_map(|r| r.job_id).collect();
    let picked = picked_jobs(db, &jobs)
        .await
        .map_err(|_| IntakeError::Database)?;
    let mut per_home: BTreeMap<Uuid, Option<i64>> = BTreeMap::new();
    for r in rows {
        let seen = per_home.entry(r.contact_id).or_insert(Some(0));
        let was_picked = r.job_id.is_some_and(|j| job_is_picked(&picked, &j));
        *seen = seen.filter(|_| !was_picked).map(|n| n + 1);
    }
    Ok(per_home
        .into_iter()
        .filter_map(|(home, n)| n.filter(|n| *n >= min).map(|n| (home, n)))
        .collect())
}

/// Whether `job` is in `picked`. `picked_jobs` returns distinct IDs in order (OPS-034).
fn job_is_picked<T: Ord>(picked: &[T], job: &T) -> bool {
    picked.binary_search(job).is_ok()
}

#[cfg(test)]
mod tests {
    use super::job_is_picked;
    use sqlx::types::Uuid;
    use std::cell::Cell;
    use std::cmp::Ordering;
    use std::rc::Rc;

    /// ID whose equality and order checks increment a shared comparison counter.
    #[derive(Clone)]
    struct Counted {
        id: u32,
        cmps: Rc<Cell<u32>>,
    }

    impl PartialEq for Counted {
        fn eq(&self, other: &Self) -> bool {
            self.cmps.set(self.cmps.get().saturating_add(1));
            self.id == other.id
        }
    }

    impl Eq for Counted {}

    impl PartialOrd for Counted {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    impl Ord for Counted {
        fn cmp(&self, other: &Self) -> Ordering {
            self.cmps.set(self.cmps.get().saturating_add(1));
            self.id.cmp(&other.id)
        }
    }

    fn counted_ids(n: u32) -> (Vec<Counted>, Rc<Cell<u32>>) {
        let cmps = Rc::new(Cell::new(0));
        let ids = (0..n)
            .map(|id| Counted {
                id,
                cmps: Rc::clone(&cmps),
            })
            .collect();
        (ids, cmps)
    }

    fn uuid(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn l_1680_picked_lookup_finds_ordered_ids() {
        let picked = [uuid(1), uuid(3), uuid(8)];
        assert!(!job_is_picked(&picked, &uuid(0)));
        assert!(job_is_picked(&picked, &uuid(1)));
        assert!(!job_is_picked(&picked, &uuid(2)));
        assert!(job_is_picked(&picked, &uuid(3)));
        assert!(job_is_picked(&picked, &uuid(8)));
        assert!(!job_is_picked(&picked, &uuid(9)));
        assert!(!job_is_picked::<Uuid>(&[], &uuid(1)));
    }

    /// Membership in the ordered picked-job list must stay logarithmic.
    #[test]
    fn l_1680_picked_lookup_comparisons_stay_logarithmic() {
        let (ids, cmps) = counted_ids(256);
        let hit = Counted {
            id: 255,
            cmps: Rc::clone(&cmps),
        };
        cmps.set(0);
        assert!(job_is_picked(&ids, &hit));
        let hit_cmps = cmps.get();
        assert!(
            hit_cmps <= 12,
            "hit used {hit_cmps} comparisons on 256 ordered IDs"
        );

        let miss = Counted {
            id: 256,
            cmps: Rc::clone(&cmps),
        };
        cmps.set(0);
        assert!(!job_is_picked(&ids, &miss));
        let miss_cmps = cmps.get();
        assert!(
            miss_cmps <= 12,
            "miss used {miss_cmps} comparisons on 256 ordered IDs"
        );
    }
}
