-- intake (T1004): INT-032, CARD-023, PRIV-011, L-1338. T1004 owns
-- order_dispatch.rs::open_job, which writes the dated link immediately
-- before models::set_first_job. T745 owns 0213 and precedes T988 and T297.
-- 0213 could keep the conversation start instead of the first job's time.
-- Match the latest exact job answer, but only replace that fallback if
-- every matching answer is later and within the request. Leave missing,
-- conflicting and already distinct times alone. Never remap a job.
WITH dated AS (
    SELECT c.id, c.job_id, c.opened_at, max(a.answered_at) AS job_time
    FROM intake.conversation c
    JOIN intake.intake_answer a ON a.conversation_id = c.id
        AND a.question_id LIKE 'job.%'
        AND a.choice = replace(c.job_id::text, '-', '')
    GROUP BY c.id
    HAVING min(a.answered_at) > c.opened_at
       AND (c.closed_at IS NULL OR max(a.answered_at) <= c.closed_at)
)
UPDATE intake.request_job r
SET opened_at = d.job_time
FROM dated d
WHERE r.conversation_id = d.id AND r.job_id = d.job_id
  AND r.opened_at = d.opened_at;
