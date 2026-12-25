//! Filing a number's opt-out and START events under the active `VAULT_INDEX_KEY` version (CON-022,
//! CON-036, PRIV-024; D-7672).
//!
//! `messaging.optout_event` keeps the digest an event was logged under, and nothing changes that
//! row. Once that key version is dropped the number's own digest under it goes too
//! (`privacy::api::settle_index_versions`), so an opt-out a START has lifted since could no longer
//! be told apart from a stranger's, and CON-022's 5 years would miss it. While both versions are
//! configured, `server rotate-keys` runs [`link_optout_events_batch`] until it returns 0: each event
//! with no digest under the active version, whose number a contact holds, gets one row in
//! `messaging.optout_event_digest` (migration 0269), which `messaging.optout_events_of` reads. An
//! event filed in an earlier rotation is found by the digest filed then. It must run before
//! `privacy::api::rotate_batch` removes the digests of a dropped version.
//!
//! An event whose phone no contact holds concerns no record we keep: it is not filed, not counted
//! by [`optout_event_backlog`] and holds nothing back. No phone or digest is logged or put in an
//! error.

use laftly_privacy::api::{IndexPurpose, Vault, held_phone_digests, phone_for_index};
use secrecy::ExposeSecret;
use sqlx::{Connection, PgConnection};

use crate::optout::lock_number;
use crate::suppression_rekey::RekeyError;

/// How many digests [`optout_event_backlog`] reads at once.
const PAGE: i64 = 1000;

/// An index key version and a homeowner-phone digest under it.
type Digest = (u16, [u8; 32]);

fn database<E>(_: E) -> RekeyError {
    RekeyError::Database
}

/// Files the opt-out and START events of numbers a contact holds, found only under an older index
/// key version, under `vault`'s active one, until at least `limit` are filed or none is left, and
/// returns how many it filed; run it until it returns 0 (CON-022, PRIV-024, D-7672). Each number is
/// its own transaction under its opt-out lock, so the consent sweep and an opt-out wait for it. `db`
/// must be outside any transaction (the vault read audits and commits first, PRIV-003). Safe to run
/// twice: an event is filed once per version.
///
/// # Errors
///
/// [`RekeyError::Vault`] or [`RekeyError::Database`].
pub async fn link_optout_events_batch(
    db: &mut PgConnection,
    vault: &Vault,
    limit: usize,
) -> Result<usize, RekeyError> {
    let active = i16::try_from(vault.index_version()).map_err(database)?;
    let page = i64::try_from(limit).map_err(database)?;
    let (mut linked, mut after) = (0, (0_i16, Vec::new()));
    while linked < limit {
        let Some(held) = next_held(db, active, &mut after, page).await? else {
            break;
        };
        for digest in held {
            if linked >= limit {
                break;
            }
            linked += link_number(db, vault, digest).await?;
        }
    }
    Ok(linked)
}

/// Counts the events [`link_optout_events_batch`] still has to file under `vault`'s active index
/// version (CON-022, PRIV-024, D-7672): `server rotate-keys` caps its loop by it, and
/// `server retire-index-version` refuses while it is above 0.
///
/// # Errors
///
/// [`RekeyError::Database`].
pub async fn optout_event_backlog(db: &mut PgConnection, vault: &Vault) -> Result<u64, RekeyError> {
    let active = i16::try_from(vault.index_version()).map_err(database)?;
    let (mut versions, mut hashes) = (Vec::new(), Vec::new());
    let mut after = (0_i16, Vec::new());
    while let Some(held) = next_held(db, active, &mut after, PAGE).await? {
        versions.extend(held.iter().map(|(v, _)| v.cast_signed()));
        hashes.extend(held.iter().map(|(_, d)| d.to_vec()));
    }
    let count = sqlx::query_scalar!(
        "WITH k AS (SELECT e.id, e.index_version AS v, e.digest AS d FROM messaging.optout_event e \
           UNION ALL SELECT l.event_id, l.index_version, l.digest \
           FROM messaging.optout_event_digest l) \
         SELECT count(DISTINCT k.id) AS \"count!\" FROM k \
         JOIN UNNEST($2::smallint[], $3::bytea[]) AS h (v, d) ON h.v = k.v AND h.d = k.d \
         WHERE NOT EXISTS (SELECT 1 FROM k a WHERE a.id = k.id AND a.v = $1)",
        active,
        &versions,
        &hashes
    )
    .fetch_one(db)
    .await
    .map_err(database)?;
    Ok(count.cast_unsigned())
}

/// The next `page` digests after `after`, under a version other than `active`, of events with none
/// under `active`, kept only when a contact holds the phone; `None` at the end. Moves `after` on.
async fn next_held(
    db: &mut PgConnection,
    active: i16,
    after: &mut (i16, Vec<u8>),
    page: i64,
) -> Result<Option<Vec<Digest>>, RekeyError> {
    let rows = sqlx::query!(
        "WITH k AS (SELECT e.id, e.index_version AS v, e.digest AS d FROM messaging.optout_event e \
           UNION ALL SELECT l.event_id, l.index_version, l.digest \
           FROM messaging.optout_event_digest l) \
         SELECT DISTINCT k.v AS \"v!\", k.d AS \"d!\" FROM k \
         WHERE k.v <> $1 AND (k.v, k.d) > ($2, $3) \
         AND NOT EXISTS (SELECT 1 FROM k a WHERE a.id = k.id AND a.v = $1) \
         ORDER BY 1, 2 LIMIT $4",
        active,
        after.0,
        &after.1,
        page
    )
    .fetch_all(&mut *db)
    .await
    .map_err(database)?;
    let Some(last) = rows.last() else {
        return Ok(None);
    };
    *after = (last.v, last.d.clone());
    let digests = rows
        .into_iter()
        .map(|r| {
            let version = u16::try_from(r.v).map_err(database)?;
            Ok((version, <[u8; 32]>::try_from(r.d).map_err(database)?))
        })
        .collect::<Result<Vec<Digest>, RekeyError>>()?;
    held_phone_digests(db, &digests)
        .await
        .map(Some)
        .map_err(database)
}

/// Files every event found by `held`, under an older version, with the same phone's digest under the
/// active one, inside the number's opt-out lock; returns how many (D-7672). 0 when the contact lost
/// that phone meanwhile.
async fn link_number(
    db: &mut PgConnection,
    vault: &Vault,
    held: Digest,
) -> Result<usize, RekeyError> {
    let phone = phone_for_index(db, vault, held)
        .await
        .map_err(|_| RekeyError::Vault)?;
    let Some(phone) = phone else { return Ok(0) };
    let digests = vault.blind_index(IndexPurpose::HomeownerPhone, phone.expose_secret());
    let active = digests.iter().find(|(v, _)| *v == vault.index_version());
    let (version, digest) = active.ok_or(RekeyError::Database)?;
    let mut tx = db.begin().await.map_err(database)?;
    lock_number(&mut tx, &digests).await.map_err(database)?;
    let linked = sqlx::query!(
        "WITH k AS (SELECT e.id, e.index_version AS v, e.digest AS d FROM messaging.optout_event e \
           UNION ALL SELECT l.event_id, l.index_version, l.digest \
           FROM messaging.optout_event_digest l) \
         INSERT INTO messaging.optout_event_digest (event_id, index_version, digest) \
         SELECT DISTINCT k.id, $1::smallint, $2::bytea FROM k WHERE k.v = $3 AND k.d = $4 \
         AND NOT EXISTS (SELECT 1 FROM k a WHERE a.id = k.id AND a.v = $1) \
         ON CONFLICT (event_id, index_version) DO NOTHING",
        version.cast_signed(),
        &digest[..],
        held.0.cast_signed(),
        &held.1[..]
    )
    .execute(&mut *tx)
    .await
    .map_err(database)?
    .rows_affected();
    tx.commit().await.map_err(database)?;
    usize::try_from(linked).map_err(database)
}
