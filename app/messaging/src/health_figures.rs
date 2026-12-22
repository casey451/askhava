//! The messaging figures of the owner health page (OPS-008, OPS-004, OPS-037; T475, D-3753).
//!
//! Each reader takes a window `[from, to)` and runs one query; shares are per thousand, rounded
//! down, and medians are whole seconds, all computed in SQL; an empty window gives `None`, never a
//! division by zero. Counts and durations only, never a phone, an address, a name or a body
//! (PRIV-005).
//!
//! - [`text_figures`]: per audience, texts sent in the window (`messaging.outbox` `sent`, by
//!   `sent_at`), those Twilio reported `delivered` (`messaging.delivery_event`) and its rate, and
//!   failed texts: a sent text reported `undelivered` or `failed`, or a row whose retries ran out
//!   (`failed`, by `created_at`).
//! - [`email_figures`]: per audience, emails sent in the window (`messaging.email_outbox` `sent`)
//!   and how many drew an `email.delivered`, `email.bounced` or `email.complained` event
//!   (`messaging.email_event`), each with its rate.
//! - [`emails_sent`]: emails sent in the window, for the OPS-004 sending-limit use; the page calls
//!   it with today's and this month's windows and takes the limits from settings. Only `sent`
//!   counts; any other status, a later one too, counts as not sent.
//! - [`notice_timing`]: OPS-037's medians from `messaging.notice_log` (`email_timing`, T198): from
//!   send to first opening (card and pick notices), to quote (cards) and to Confirm (picks), and
//!   the share of cards quoted within a limit (a setting, 6 hours). One business's notices about
//!   one job of one kind are one card or pick: its first send, first opening and first act.

use jiff::{SignedDuration, Timestamp};
use jiff_sqlx::ToSqlx;
use sqlx::PgConnection;

use crate::models::EmailError;

/// The two audiences a figure is split by (OPS-008).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PerAudience<T> {
    /// Homeowners.
    pub homeowner: T,
    /// Businesses.
    pub business: T,
}

impl<T> PerAudience<T> {
    /// The slot of `kind` (`homeowner` or `business`, the tables' `recipient_kind` codes).
    fn slot(&mut self, kind: &str) -> Option<&mut T> {
        match kind {
            "homeowner" => Some(&mut self.homeowner),
            "business" => Some(&mut self.business),
            _ => None,
        }
    }
}

/// One audience's texts in a window (OPS-008).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextFigures {
    /// Texts sent.
    pub sent: i64,
    /// Of those, the texts reported delivered.
    pub delivered: i64,
    /// `delivered` per thousand `sent`; `None` with none sent.
    pub delivered_per_mille: Option<i64>,
    /// Sent texts reported undelivered or failed, and rows whose retries ran out.
    pub failed: i64,
}

/// One audience's emails in a window (OPS-008).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EmailFigures {
    /// Emails sent.
    pub sent: i64,
    /// Of those, the emails with a delivered, a bounced and a complained event.
    pub delivered: i64,
    /// See `delivered`.
    pub bounced: i64,
    /// See `delivered`.
    pub complained: i64,
    /// `delivered`, `bounced` and `complained` per thousand `sent`; `None` with none sent.
    pub per_mille: Option<(i64, i64, i64)>,
}

/// OPS-037's weekly timing figures (OPS-008).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoticeTiming {
    /// Median from send to the first opening of a card's Quote page or a pick's Confirm page.
    pub to_first_open: Option<SignedDuration>,
    /// Median from a card's send to its quote.
    pub to_quote: Option<SignedDuration>,
    /// Median from a pick's send to its Confirm.
    pub to_confirm: Option<SignedDuration>,
    /// Cards quoted within the limit, per thousand cards sent; `None` with no card.
    pub quoted_within_per_mille: Option<i64>,
}

/// OPS-008: [`TextFigures`] per audience for texts of `[from, to)`.
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn text_figures(
    db: &mut PgConnection,
    from: Timestamp,
    to: Timestamp,
) -> Result<PerAudience<TextFigures>, EmailError> {
    let rows = sqlx::query!(
        r#"WITH t AS (
             SELECT o.recipient_kind AS kind, o.status = 'sent' AS sent,
                    EXISTS (SELECT 1 FROM messaging.delivery_event e
                             WHERE e.provider_sid = o.provider_sid AND e.status = 'delivered') AS ok,
                    o.status = 'failed' OR EXISTS (SELECT 1 FROM messaging.delivery_event e
                             WHERE e.provider_sid = o.provider_sid
                               AND e.status IN ('undelivered', 'failed')) AS bad
               FROM messaging.outbox o
              WHERE (o.status = 'sent' AND o.sent_at >= $1 AND o.sent_at < $2)
                 OR (o.status = 'failed' AND o.created_at >= $1 AND o.created_at < $2))
           SELECT kind AS "kind!", count(*) FILTER (WHERE sent) AS "sent!",
                  count(*) FILTER (WHERE sent AND ok) AS "delivered!",
                  1000 * count(*) FILTER (WHERE sent AND ok)
                    / NULLIF(count(*) FILTER (WHERE sent), 0) AS "rate?",
                  count(*) FILTER (WHERE bad) AS "failed!"
             FROM t GROUP BY kind"#,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_all(db)
    .await
    .map_err(|_| EmailError::Database)?;
    let mut out = PerAudience::<TextFigures>::default();
    for r in rows {
        if let Some(slot) = out.slot(&r.kind) {
            *slot = TextFigures {
                sent: r.sent,
                delivered: r.delivered,
                delivered_per_mille: r.rate,
                failed: r.failed,
            };
        }
    }
    Ok(out)
}

/// OPS-008: [`EmailFigures`] per audience for emails sent in `[from, to)`.
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn email_figures(
    db: &mut PgConnection,
    from: Timestamp,
    to: Timestamp,
) -> Result<PerAudience<EmailFigures>, EmailError> {
    let rows = sqlx::query!(
        r#"WITH m AS (
             SELECT o.recipient_kind AS kind,
                    count(*) FILTER (WHERE e.kind = 'email.delivered') > 0 AS ok,
                    count(*) FILTER (WHERE e.kind = 'email.bounced') > 0 AS bounced,
                    count(*) FILTER (WHERE e.kind = 'email.complained') > 0 AS complained
               FROM messaging.email_outbox o
               LEFT JOIN messaging.email_event e ON e.provider_id = o.provider_id
              WHERE o.status = 'sent' AND o.sent_at >= $1 AND o.sent_at < $2
              GROUP BY o.id, o.recipient_kind)
           SELECT kind AS "kind!", count(*) AS "sent!", count(*) FILTER (WHERE ok) AS "ok!",
                  count(*) FILTER (WHERE bounced) AS "bounced!",
                  count(*) FILTER (WHERE complained) AS "complained!",
                  1000 * count(*) FILTER (WHERE ok) / NULLIF(count(*), 0) AS "ok_rate?",
                  1000 * count(*) FILTER (WHERE bounced) / NULLIF(count(*), 0) AS "bounced_rate?",
                  1000 * count(*) FILTER (WHERE complained) / NULLIF(count(*), 0)
                    AS "complained_rate?"
             FROM m GROUP BY kind"#,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_all(db)
    .await
    .map_err(|_| EmailError::Database)?;
    let mut out = PerAudience::<EmailFigures>::default();
    for r in rows {
        if let Some(slot) = out.slot(&r.kind) {
            *slot = EmailFigures {
                sent: r.sent,
                delivered: r.ok,
                bounced: r.bounced,
                complained: r.complained,
                per_mille: r
                    .ok_rate
                    .zip(r.bounced_rate)
                    .zip(r.complained_rate)
                    .map(|((ok, bounced), complained)| (ok, bounced, complained)),
            };
        }
    }
    Ok(out)
}

/// OPS-004, OPS-008: emails sent in `[from, to)`; only a `sent` row counts.
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn emails_sent(
    db: &mut PgConnection,
    from: Timestamp,
    to: Timestamp,
) -> Result<i64, EmailError> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "sent!" FROM messaging.email_outbox
            WHERE status = 'sent' AND sent_at >= $1 AND sent_at < $2"#,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
    )
    .fetch_one(db)
    .await
    .map_err(|_| EmailError::Database)
}

/// OPS-037, OPS-008: the [`NoticeTiming`] of cards and picks first sent in `[from, to)`, with
/// `quoted_within` as the quote limit (6 hours by default, a setting the caller passes).
/// Candidate keys are those with a send in the window; every sent row of those keys is then
/// grouped, and `HAVING min(sent_at)` keeps the first-send check (L-2143).
///
/// # Errors
///
/// [`EmailError::Database`].
pub async fn notice_timing(
    db: &mut PgConnection,
    from: Timestamp,
    to: Timestamp,
    quoted_within: SignedDuration,
) -> Result<NoticeTiming, EmailError> {
    let r = sqlx::query!(
        r#"WITH candidates AS (
             SELECT DISTINCT business_id, job_id, kind
               FROM messaging.notice_log
              WHERE kind IN ('card', 'pick') AND sent_at IS NOT NULL
                AND sent_at >= $1 AND sent_at < $2),
           n AS (
             SELECT l.kind,
                    extract(epoch FROM min(l.first_opened_at) - min(l.sent_at))::float8 AS open,
                    extract(epoch FROM min(l.acted_at) - min(l.sent_at))::float8 AS acted
               FROM messaging.notice_log l
               JOIN candidates c
                 ON c.business_id = l.business_id AND c.job_id = l.job_id AND c.kind = l.kind
              WHERE l.kind IN ('card', 'pick') AND l.sent_at IS NOT NULL
              GROUP BY l.business_id, l.job_id, l.kind
             HAVING min(l.sent_at) >= $1 AND min(l.sent_at) < $2)
           SELECT round(percentile_cont(0.5) WITHIN GROUP (ORDER BY open))::int8 AS "open?",
                  round(percentile_cont(0.5) WITHIN GROUP (ORDER BY acted)
                    FILTER (WHERE kind = 'card'))::int8 AS "quote?",
                  round(percentile_cont(0.5) WITHIN GROUP (ORDER BY acted)
                    FILTER (WHERE kind = 'pick'))::int8 AS "confirm?",
                  1000 * count(*) FILTER (WHERE kind = 'card' AND acted <= $3)
                    / NULLIF(count(*) FILTER (WHERE kind = 'card'), 0) AS "within?"
             FROM n"#,
        from.to_sqlx() as _,
        to.to_sqlx() as _,
        quoted_within.as_secs_f64(),
    )
    .fetch_one(db)
    .await
    .map_err(|_| EmailError::Database)?;
    Ok(NoticeTiming {
        to_first_open: r.open.map(SignedDuration::from_secs),
        to_quote: r.quote.map(SignedDuration::from_secs),
        to_confirm: r.confirm.map(SignedDuration::from_secs),
        quoted_within_per_mille: r.within,
    })
}

#[cfg(test)]
mod tests {
    //! L-2143, OPS-037: first-send window and later-recipient minima.

    use jiff::SignedDuration;
    use sqlx::PgPool;

    use super::*;

    /// The `notice_timing` query text, taken from this file so a later edit cannot drift.
    fn notice_timing_sql() -> &'static str {
        let src = include_str!("health_figures.rs");
        let fn_at = src
            .find("pub async fn notice_timing")
            .expect("notice_timing");
        let start = src[fn_at..].find("r#\"").expect("sql") + fn_at + 3;
        let end = src[start..].find("\"#").expect("sql end") + start;
        &src[start..end]
    }

    /// A week: Monday Nov 9, 2026 to Monday Nov 16, Arizona midnight.
    fn week() -> (Timestamp, Timestamp) {
        (
            "2026-11-09T07:00:00Z".parse().expect("from"),
            "2026-11-16T07:00:00Z".parse().expect("to"),
        )
    }

    /// Inserts one sent card or pick notice for the fake business.
    async fn notice(
        db: &mut PgConnection,
        job: &str,
        kind: &str,
        sent: &str,
        opened: &str,
        acted: &str,
    ) {
        sqlx::query!(
            "INSERT INTO messaging.notice_log (business_id, job_id, kind, mailbox_id, sent_at,
               first_opened_at, acted_at)
             VALUES ('00000000-0000-4000-8000-000000000001', md5($1)::uuid, $2, gen_random_uuid(),
               $3::text::timestamptz, NULLIF($4, '')::timestamptz, NULLIF($5, '')::timestamptz)",
            job,
            kind,
            sent,
            opened,
            acted,
        )
        .execute(db)
        .await
        .expect("notice");
    }

    /// L-2143: `notice_timing` selects in-window candidate keys before grouping.
    #[test]
    fn l_2143_notice_timing_sql_selects_candidates_first() {
        let sql = notice_timing_sql();
        assert!(sql.contains("WITH candidates AS"), "{sql}");
        assert!(sql.contains("JOIN candidates"), "{sql}");
        assert!(sql.contains("HAVING min("), "{sql}");
    }

    /// L-2143, OPS-037: a send before the window keeps a later in-window resend out of the medians.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn l_2143_pre_window_send_excludes_in_window_resend(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        notice(
            &mut db,
            "kept",
            "card",
            "2026-11-10T17:00:00Z",
            "2026-11-10T17:20:00Z",
            "2026-11-10T18:00:00Z",
        )
        .await;
        notice(
            &mut db,
            "resent",
            "card",
            "2026-11-02T17:00:00Z",
            "2026-11-02T17:05:00Z",
            "2026-11-02T17:10:00Z",
        )
        .await;
        notice(
            &mut db,
            "resent",
            "card",
            "2026-11-12T17:00:00Z",
            "2026-11-12T17:01:00Z",
            "2026-11-12T17:02:00Z",
        )
        .await;
        let (from, to) = week();
        let got = notice_timing(&mut db, from, to, SignedDuration::from_hours(6))
            .await
            .expect("timing");
        assert_eq!(got.to_first_open, Some(SignedDuration::from_mins(20)));
        assert_eq!(got.to_quote, Some(SignedDuration::from_mins(60)));
        assert_eq!(got.quoted_within_per_mille, Some(1000));
    }

    /// L-2143, OPS-037: later recipients of one card keep the earliest opening and act.
    #[sqlx::test(migrator = "askhava_core::api::MIGRATOR")]
    async fn l_2143_later_recipients_keep_first_open_and_act_minima(pool: PgPool) {
        let mut db = pool.acquire().await.expect("db");
        notice(
            &mut db,
            "multi",
            "card",
            "2026-11-10T17:00:00Z",
            "2026-11-10T17:50:00Z",
            "2026-11-10T18:30:00Z",
        )
        .await;
        notice(
            &mut db,
            "multi",
            "card",
            "2026-11-10T17:00:00Z",
            "2026-11-10T17:20:00Z",
            "2026-11-10T18:00:00Z",
        )
        .await;
        notice(
            &mut db,
            "other",
            "pick",
            "2026-11-11T17:00:00Z",
            "2026-11-11T17:40:00Z",
            "2026-11-11T17:45:00Z",
        )
        .await;
        notice(
            &mut db,
            "other",
            "pick",
            "2026-11-11T17:00:00Z",
            "2026-11-11T17:10:00Z",
            "2026-11-11T17:30:00Z",
        )
        .await;
        let (from, to) = week();
        let got = notice_timing(&mut db, from, to, SignedDuration::from_hours(6))
            .await
            .expect("timing");
        assert_eq!(got.to_first_open, Some(SignedDuration::from_mins(15)));
        assert_eq!(got.to_quote, Some(SignedDuration::from_mins(60)));
        assert_eq!(got.to_confirm, Some(SignedDuration::from_mins(30)));
    }
}
