//! Stores the built-in trade catalog in the database when the web process starts.
//!
//! Every reader of a trade's on/off switch reads the database, so an empty table would turn every
//! trade off. Loading is safe to repeat, also when two processes start at once. It never switches a
//! trade on that the owner switched off. A failure stops the start, as a bad setting does.
//! Requirements: LIC-001, LIC-002, LIC-003, SEC-002.

use std::io;

use sqlx::PgPool;

/// LIC-001: stores the compiled-in catalog over one connection from the app pool. A new category
/// starts with the file's switch and an existing one keeps its own (LIC-002, LIC-003).
///
/// # Errors
///
/// An [`io::Error`] that names no value: the database is unreachable, or the load failed.
pub async fn store_catalog(pool: &PgPool) -> io::Result<()> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(|_| io::Error::other("the database is unreachable for the catalog load"))?;
    laftly_catalog::api::load_embedded(&mut conn)
        .await
        .map_err(|_| io::Error::other("the catalog file could not be stored"))
}
