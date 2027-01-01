#[path = "source/crates/audit/src/lib.rs"]
mod audit;
#[path = "source/crates/quotes/src/lib.rs"]
mod quotes;

use std::cell::Cell;

struct MockStore(Cell<usize>);

impl audit::StatusStore for MockStore {
    fn lookup(&self, id: u32) -> Option<u32> {
        self.0.set(self.0.get() + 1);
        Some(id)
    }
}

fn main() {
    assert_eq!(quotes::subtotal(7, 3), Some(10));
    assert_ne!(quotes::subtotal(7, 3), Some(21));
    let store = MockStore(Cell::new(0));
    assert_eq!(audit::statuses(&store, &[1, 2]), vec![Some(1), Some(2)]);
    assert_eq!(store.0.get(), 4);
    assert!(audit::completion_allowed(true, false));
    assert!(audit::completion_allowed(false, true));

    assert!(quotes::retry_allowed(2, 3));
    assert!(!quotes::retry_allowed(3, 3));

    assert_eq!(u32::MAX.saturating_mul(2), u32::MAX);
    assert_eq!(u32::MAX.checked_mul(2), None);
    let repeated = MockStore(Cell::new(0));
    let proposed: Vec<_> = [4, 4]
        .iter()
        .map(|&id| audit::StatusStore::lookup(&repeated, id))
        .collect();
    assert_eq!(proposed, vec![Some(4), Some(4)]);
    assert_eq!(repeated.0.get(), 2);
    println!("Verified all three planted findings, the clean control, and two proposed-fix gaps.");
}
