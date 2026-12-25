//! The home page's kept numbers (WEB-028; D-4098, D-4453, D-7652).
//!
//! [`HomeNumbersCache`] keeps the numbers the served home page last read for
//! [`HOME_NUMBERS_WINDOW`]. When they are stale, one request reads them ([`Claim::Read`]) and every
//! other request shows the last numbers, or none before the first read, without waiting. The lock
//! is held only to look or to store, never across a database read.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::pages::Shown;

/// WEB-028, D-4098: how long the served home page keeps its numbers. Not a spec value (so not a
/// setting): it only bounds the database work an anonymous `GET /` can cause, since site pages
/// have no rate limit and the pool is small. The figures are public aggregates that move slowly and
/// carry their date range. Numbers past the window show only while one request reads new ones, at
/// most [`HOME_NUMBERS_LIMIT`]; reads that keep failing leave the last numbers, whatever their age,
/// to the requests that overlap a read.
pub const HOME_NUMBERS_WINDOW: Duration = Duration::from_secs(60);

/// WEB-028, D-7652: how long one read of the numbers may take; a longer one counts as failed. A
/// constant like [`HOME_NUMBERS_WINDOW`]: it bounds how long a stuck read keeps its connection.
pub(crate) const HOME_NUMBERS_LIMIT: Duration = Duration::from_secs(3);

/// WEB-028, D-4098: the home page's last shown numbers and when they were read, held by one page
/// router (never a process-wide static, so separate routers never share figures). It keeps the
/// numbers only, never rendered HTML; `None` (below the threshold) is kept like a value, and a
/// failed read is never kept.
#[derive(Debug)]
pub struct HomeNumbersCache {
    window: Duration,
    kept: Mutex<Kept>,
}

/// The last numbers read and whether a request is reading new ones.
#[derive(Debug, Default)]
struct Kept {
    last: Option<(Instant, Option<Shown>)>,
    reading: bool,
}

/// What a request does about the numbers (D-7652).
pub(crate) enum Claim<'a> {
    /// Show these: they are fresh, or another request is reading new ones.
    Kept(Option<Shown>),
    /// Read them; no other request does until this one is dropped.
    Read(Reading<'a>),
}

/// The one request reading the numbers. Dropping it, even when the visitor leaves in the middle of
/// the read or the read fails, lets the next request read.
pub(crate) struct Reading<'a>(&'a HomeNumbersCache);

impl Default for HomeNumbersCache {
    /// An empty cache keeping numbers for [`HOME_NUMBERS_WINDOW`].
    fn default() -> Self {
        Self::new(HOME_NUMBERS_WINDOW)
    }
}

impl HomeNumbersCache {
    /// An empty cache keeping numbers for `window` (a test shortens it).
    #[must_use]
    pub fn new(window: Duration) -> Self {
        Self {
            window,
            kept: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The kept numbers while inside the window or while another request reads, else the turn to
    /// read them.
    pub(crate) fn claim(&self) -> Claim<'_> {
        let mut kept = self.lock();
        let last = kept.last.as_ref();
        let fresh = last.is_some_and(|(at, _)| at.elapsed() < self.window);
        if fresh || kept.reading {
            return Claim::Kept(last.and_then(|(_, shown)| shown.clone()));
        }
        kept.reading = true;
        Claim::Read(Reading(self))
    }
}

impl Reading<'_> {
    /// Keeps `shown` from now on.
    pub(crate) fn keep(self, shown: Option<Shown>) {
        self.0.lock().last = Some((Instant::now(), shown));
    }
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        self.0.lock().reading = false;
    }
}
