//! Checks that each failed step of a lapse has its own fixed error text.
//!
//! Requirements: PRIV-016.

use std::collections::BTreeSet;

use crate::handlers::lapse_failed;
use crate::models::PicksError;

/// PICK-019, D-491, L-3152: a job that moved on, a text or an audit failure is never stored as a
/// database fault, and no two steps share a sentence.
#[test]
fn l3152_only_a_database_fault_is_called_one() {
    let errors = [
        PicksError::Database,
        PicksError::Job,
        PicksError::Quotes,
        PicksError::Template,
        PicksError::Outbox,
        PicksError::Audit,
        PicksError::Verify,
        PicksError::MovedOn,
    ];
    let said = |e: &PicksError| lapse_failed(e).0;
    for error in &errors {
        let database = said(error).contains("database statement failed");
        assert_eq!(database, *error == PicksError::Database, "{error:?}");
    }
    let different: BTreeSet<_> = errors.iter().map(said).collect();
    assert_eq!(different.len(), errors.len());
}
