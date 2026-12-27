WITH candidates AS (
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
             FROM n