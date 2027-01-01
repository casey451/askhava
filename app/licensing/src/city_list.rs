//! Finds a few businesses' own names in the city's long license list.
//!
//! [`candidates`] has PostgreSQL pick the rows worth comparing, by the letters and digits of the
//! names. It may give too many rows but never leaves out a real match, and the caller still
//! compares each one with `rules::compared`. One gap is known and accepted: an accent mark newer
//! than PostgreSQL 16's Unicode tables can hide a row.
//! Requirements: LIC-010, LIC-011.

use laftly_core::api::database_failure;
use sqlx::PgConnection;

use crate::imports::ImportError;
use crate::models::CityRecord;
use crate::rules::compared;

/// One row of the latest city list: its names and number, and its issue year if dated (LIC-038).
pub(crate) struct CityEntry {
    pub(crate) record: CityRecord,
    pub(crate) year: Option<i16>,
}

/// The three names a record can match on (LIC-011).
pub(crate) fn names_of(record: &CityRecord) -> impl Iterator<Item = &str> {
    [
        Some(&record.business_name),
        record.trade_name.as_ref(),
        record.owner_name.as_ref(),
    ]
    .into_iter()
    .flatten()
    .map(String::as_str)
}

/// The form the list is searched by: the ASCII letters and digits of [`compared`], so names that
/// compare equal have one form. `None` for a name that compares as empty and so matches nothing.
fn search_key(name: &str) -> Option<String> {
    let key = compared(name);
    (!key.is_empty()).then(|| key.chars().filter(char::is_ascii_alphanumeric).collect())
}

/// LIC-010, LIC-011: the rows of the latest city list that may match one of `names`: every row that
/// does by LIC-011's comparison (but for the module header's one gap), and a few that do not, which
/// the caller drops. None before any list, and none, without a read, when no name can match.
///
/// The SQL cuts a stored name down as [`search_key`] does: NFC, then U+0130 as `i` (after NFC the
/// only other character whose lower case holds an ASCII letter), ASCII lower case, ASCII letters
/// and digits only. It must stay word for word migration 0273's, whose indexes serve it.
///
/// # Errors
///
/// [`ImportError::Database`].
pub(crate) async fn candidates<'a>(
    conn: &mut PgConnection,
    names: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<CityEntry>, ImportError> {
    let keys: Vec<String> = names.into_iter().filter_map(search_key).collect();
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query!(
        r#"SELECT business_name, trade_name, owner_name, license_number,
                  EXTRACT(YEAR FROM issued_on)::int2 AS "year"
           FROM licensing.city_license_entry
           WHERE import_id = (SELECT id FROM licensing.list_import WHERE source = 'city'
                              ORDER BY list_date DESC LIMIT 1)
             AND (regexp_replace(lower(replace(normalize(business_name, NFC), U&'\0130', 'i') COLLATE "C"), '[^a-z0-9]', '', 'g') = ANY($1)
               OR regexp_replace(lower(replace(normalize(trade_name, NFC), U&'\0130', 'i') COLLATE "C"), '[^a-z0-9]', '', 'g') = ANY($1)
               OR regexp_replace(lower(replace(normalize(owner_name, NFC), U&'\0130', 'i') COLLATE "C"), '[^a-z0-9]', '', 'g') = ANY($1))"#,
        &keys[..],
    )
    .fetch_all(conn)
    .await
    .map_err(database_failure(ImportError::Database))?;
    let entries = rows.into_iter().map(|r| CityEntry {
        record: CityRecord {
            business_name: r.business_name,
            trade_name: r.trade_name,
            owner_name: r.owner_name,
            license_number: r.license_number,
        },
        year: r.year,
    });
    Ok(entries.collect())
}
