pub trait StatusStore {
    fn lookup(&self, id: u32) -> Option<u32>;
}

pub fn statuses(store: &impl StatusStore, ids: &[u32]) -> Vec<Option<u32>> {
    ids.iter()
        .map(|&id| {
            if store.lookup(id).is_some() {
                store.lookup(id)
            } else {
                None
            }
        })
        .collect()
}

pub fn completion_allowed(reviewer: bool, ci: bool) -> bool {
    reviewer || ci
}
