//! The stored trade and job type pairs of a request: written, read back and rebuilt.
//!
//! Codes only, never her words (D-4602).
//! Requirements: CARD-001, INT-007, INT-014, INT-049.

use std::collections::BTreeMap;

use jiff::Timestamp;
use laftly_catalog::api::category;
use sqlx::PgConnection;
use sqlx::types::Uuid;

use crate::matching::{
    Candidates, KeywordReading, PairKind, Reading, candidates, job_types_of, pair_kind,
    stored_job_types_of,
};
use crate::models::{self, IntakeError};

#[cfg(test)]
use super::tests;
use super::{CHOSEN, JOB_TYPE, Pair, TRADE_READING, WHICH_FITS};

/// D-4602: a job type label folded for the `intake_answer.choice` check: lower case, every run
/// of other characters one `_` ("AC not cooling" is `ac_not_cooling`).
pub(crate) fn label_code(label: &str) -> String {
    let mut code = String::new();
    for c in label.chars() {
        if c.is_ascii_alphanumeric() {
            code.push(c.to_ascii_lowercase());
        } else if !code.ends_with('_') {
            code.push('_');
        }
    }
    code.trim_end_matches('_').to_owned()
}

/// D-4602, D-4618, INT-007, INT-049: stores the keyword pairs of `reading` (its `job_types`,
/// `boundary` and `licensed_only`) as one set at `at`, codes only, never her words.
pub(super) async fn store_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    reading: &KeywordReading,
    at: Timestamp,
) -> Result<(), IntakeError> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    let all = reading.job_types.iter().chain(&reading.boundary);
    for (t, j) in all.chain(&reading.licensed_only) {
        let pair = ((*t).to_owned(), (*j).to_owned());
        if !pairs.contains(&pair) {
            pairs.push(pair);
        }
    }
    write_pairs(tx, conversation, &pairs, at).await
}

/// D-4602: writes `pairs` as `job_type.<trade>` rows, every one at `at` (one set).
pub(crate) async fn write_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    pairs: &[(String, String)],
    at: Timestamp,
) -> Result<(), IntakeError> {
    for (trade, label) in pairs {
        let question = format!("{JOB_TYPE}{trade}");
        models::insert_plain(tx, conversation, (&question, &label_code(label)), at).await?;
    }
    Ok(())
}

/// D-4602: a replacement owns a complete snapshot, including cross-trade boundary pairs.
/// Before any replacement the original T716 partition is the source of the initial candidates.
pub(crate) async fn stored_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
) -> Result<Vec<(String, String)>, IntakeError> {
    let rows = match scope_generation(tx, conversation, trade).await? {
        Some(generation) => scoped_rows(tx, conversation, generation).await?,
        None => legacy_rows(tx, conversation, trade).await?,
    };
    decode_pairs(tx, rows).await
}

/// Legacy initial reading: never resurrect an older per-trade row.
async fn legacy_rows(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
) -> Result<Vec<Pair>, IntakeError> {
    let rows = sqlx::query!(
        r#"SELECT substr(a.question_id, 10) AS "trade!", a.choice AS "choice!"
           FROM intake.intake_answer a WHERE a.conversation_id = $1 AND a.choice IS NOT NULL
             AND starts_with(a.question_id, $2)
             AND a.answered_at = (SELECT max(b.answered_at) FROM intake.intake_answer b
               WHERE b.conversation_id = $1 AND starts_with(b.question_id, $2))
             AND NOT EXISTS (SELECT 1 FROM intake.intake_answer r WHERE r.conversation_id = $1
               AND r.question_id = $3 AND r.choice = substr(a.question_id, 10) AND r.choice <> $4)
           ORDER BY a.question_id, a.choice"#,
        conversation,
        JOB_TYPE,
        TRADE_READING,
        trade
    )
    .fetch_all(tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    Ok(rows.into_iter().map(|r| (r.trade, r.choice)).collect())
}

/// Numeric generations distinguish replacements even when two turns share a timestamp.
async fn scope_generation(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
) -> Result<Option<i64>, IntakeError> {
    let question = format!("job_set.{trade}");
    sqlx::query_scalar!(
        "SELECT max(choice::bigint) FROM intake.intake_answer \
         WHERE conversation_id=$1 AND question_id=$2",
        id,
        question
    )
    .fetch_one(tx)
    .await
    .map_err(|_| IntakeError::Database)
}

async fn scoped_rows(
    tx: &mut PgConnection,
    id: Uuid,
    generation: i64,
) -> Result<Vec<Pair>, IntakeError> {
    let prefix = format!("job_set_pair.{generation}.");
    let rows = sqlx::query!(
        r#"SELECT substr(question_id, length($2)+1) AS "trade!", choice AS "choice!"
           FROM intake.intake_answer
           WHERE conversation_id=$1 AND starts_with(question_id,$2) AND choice IS NOT NULL
           ORDER BY question_id, choice"#,
        id,
        prefix
    )
    .fetch_all(tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    Ok(rows.into_iter().map(|r| (r.trade, r.choice)).collect())
}

/// Only known keyword, licensed-only or catalog labels can enter the matching set.
/// Catalog fallback labels are read once per trade in this decode (L-1786, D-4618).
pub(super) async fn decode_pairs(
    tx: &mut PgConnection,
    rows: Vec<Pair>,
) -> Result<Vec<Pair>, IntakeError> {
    let mut pairs = Vec::new();
    let mut catalog_by_trade = BTreeMap::new();
    for (trade, choice) in rows {
        let Some(label) = decoded_label(tx, &mut catalog_by_trade, &trade, &choice).await? else {
            continue;
        };
        let pair = (trade, label);
        if !pairs.contains(&pair) {
            pairs.push(pair);
        }
    }
    Ok(pairs)
}

/// Compiled-in labels first, then this decode's cached catalog labels for `trade`.
async fn decoded_label(
    tx: &mut PgConnection,
    catalog_by_trade: &mut BTreeMap<String, Vec<String>>,
    trade: &str,
    choice: &str,
) -> Result<Option<String>, IntakeError> {
    let known = stored_job_types_of(trade);
    if let Some(label) = known.into_iter().find(|l| label_code(l) == choice) {
        return Ok(Some(label.to_owned()));
    }
    if !catalog_by_trade.contains_key(trade) {
        catalog_by_trade.insert(trade.to_owned(), catalog_labels(tx, trade).await?);
    }
    Ok(catalog_by_trade
        .get(trade)
        .into_iter()
        .flatten()
        .find(|label| label_code(label) == choice)
        .cloned())
}

/// A scope's generation is allocated under the existing request turn lock. Pair rows and its
/// marker commit together. Question/choice values contain only catalog codes and a counter.
async fn save_scope(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
    pairs: &[Pair],
    at: Timestamp,
) -> Result<(), IntakeError> {
    let generation = sqlx::query_scalar!(
        r#"SELECT coalesce(max(choice::bigint),0)+1 AS "generation!" FROM intake.intake_answer
           WHERE conversation_id=$1 AND starts_with(question_id,'job_set.')"#,
        id
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    for (candidate, label) in pairs {
        let question = format!("job_set_pair.{generation}.{candidate}");
        models::insert_plain(tx, id, (&question, &label_code(label)), at).await?;
    }
    models::insert_plain(
        tx,
        id,
        (&format!("job_set.{trade}"), &generation.to_string()),
        at,
    )
    .await
}

/// D-4602, D-105, D-102: `trade`'s candidates rebuilt from stored `pairs` by
/// `matching::candidates`, each pair put back where `matching::pair_kind` says the rules put it
/// (licensed-only, license-boundary or plain); a label of `trade` no rule names stands as a
/// reading of it.
pub(super) fn rebuilt(trade: &str, pairs: &[(String, String)]) -> Candidates {
    let mut kw = KeywordReading::default();
    let mut plain = Vec::new();
    for (t, j) in pairs {
        match pair_kind(t, j) {
            PairKind::LicensedOnly(p) => kw.licensed_only.push(p),
            PairKind::Boundary(p) => {
                kw.job_types.push(p);
                kw.boundary.push(p);
            }
            PairKind::Plain(p) => kw.job_types.push(p),
            PairKind::Unknown if t == trade => plain.push(j.as_str()),
            PairKind::Unknown => {}
        }
    }
    let read = Reading {
        trade,
        job_type: plain.first().copied(),
    };
    let mut found = candidates(trade, [read, read], &kw);
    for label in plain {
        let pair = (trade.to_owned(), label.to_owned());
        if !found.job_types.contains(&pair) {
            found.job_types.push(pair);
        }
    }
    found
}

/// D-5606, CARD-001: the pairs a card send uses for `trade`'s job, read by [`final_of`] as
/// the coverage count reads them; `None` when the request stored no (trade, job type) pair, so
/// the send keeps the stored card's facts.
pub(crate) async fn send_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
) -> Result<Option<Vec<(String, String)>>, IntakeError> {
    let pairs = stored_pairs(tx, conversation, trade).await?;
    if pairs.is_empty() {
        return Ok(None);
    }
    Ok(Some(final_of(tx, conversation, trade, pairs).await?))
}

/// D-4602, INT-014: `trade`'s candidate pairs: the chosen set once "Which fits best?" chose one
/// (`<trade>_other` when the choice was that), else [`rebuilt`]'s.
pub(super) async fn final_pairs(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
) -> Result<Vec<(String, String)>, IntakeError> {
    let pairs = stored_pairs(tx, conversation, trade).await?;
    final_of(tx, conversation, trade, pairs).await
}

/// [`final_pairs`] of the [`stored_pairs`] already read.
async fn final_of(
    tx: &mut PgConnection,
    conversation: Uuid,
    trade: &str,
    pairs: Vec<Pair>,
) -> Result<Vec<Pair>, IntakeError> {
    let chosen = models::latest_answer(tx, conversation, WHICH_FITS).await?;
    let unsure = models::latest_answer(tx, conversation, &format!("fit_unsure.{trade}")).await?;
    let scoped = scope_generation(tx, conversation, trade).await?.is_some();
    let final_set = models::latest_answer(tx, conversation, &format!("job_set_final.{trade}"))
        .await?
        .is_some();
    if !pairs.is_empty()
        && (final_set || (!scoped && chosen.as_deref() == Some(CHOSEN)) || unsure.is_some())
    {
        return Ok(pairs);
    }
    Ok(rebuilt(trade, &pairs).job_types)
}

/// D-4618: only actual catalog job types, never refused labels.
async fn catalog_labels(tx: &mut PgConnection, trade: &str) -> Result<Vec<String>, IntakeError> {
    #[cfg(test)]
    tests::CATALOG_LABEL_READS.with(|n| n.set(n.get() + 1));
    let stored = category(tx, trade)
        .await
        .map_err(|_| IntakeError::Database)?
        .ok_or(IntakeError::Database)?;
    Ok(stored.job_types.into_iter().map(|j| j.name).collect())
}

/// D-4602: expand the synthetic own-trade candidate; explicitly named pairs remain.
pub(super) async fn expanded_pairs(
    tx: &mut PgConnection,
    trade: &str,
    pairs: &[Pair],
) -> Result<Vec<Pair>, IntakeError> {
    let placeholder = format!("{trade}_other");
    if !pairs.iter().any(|(t, j)| t == trade && j == &placeholder) {
        return Ok(pairs.to_vec());
    }
    let mut expanded: Vec<Pair> = pairs
        .iter()
        .filter(|(t, j)| t != trade || j != &placeholder)
        .cloned()
        .collect();
    if !expanded.iter().any(|(t, _)| t == trade) {
        let mut labels: Vec<String> = job_types_of(trade).into_iter().map(str::to_owned).collect();
        if labels.is_empty() {
            labels = catalog_labels(tx, trade).await?;
        }
        for label in labels {
            let pair = (trade.to_owned(), label);
            if !expanded.contains(&pair) {
                expanded.push(pair);
            }
        }
    }
    Ok(expanded)
}

/// Keep independent snapshots; also maintain T716's turn-time `job_type.*` projection.
pub(super) async fn replace_pairs(
    tx: &mut PgConnection,
    id: Uuid,
    trade: &str,
    pairs: &[Pair],
    at: Timestamp,
) -> Result<(), IntakeError> {
    let others = sqlx::query_scalar!(
        r#"SELECT DISTINCT choice AS "choice!" FROM intake.intake_answer WHERE conversation_id=$1
           AND question_id=$2 AND choice IS NOT NULL AND choice<>$3"#,
        id,
        TRADE_READING,
        trade
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| IntakeError::Database)?;
    let mut set = pairs.to_vec();
    for other in others {
        let other_pairs = stored_pairs(tx, id, &other).await?;
        if scope_generation(tx, id, &other).await?.is_none() {
            save_scope(tx, id, &other, &other_pairs, at).await?;
        }
        for pair in other_pairs {
            if !set.contains(&pair) {
                set.push(pair);
            }
        }
    }
    save_scope(tx, id, trade, pairs, at).await?;
    models::insert_plain(tx, id, (&format!("job_set_final.{trade}"), "yes"), at).await?;
    write_pairs(tx, id, &set, at).await
}
