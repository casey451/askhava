-- ai (T236): AI-028's per-step call budgets and AI-021's atomic daily admission (AI-021, AI-028,
-- AI-029, D-1154, D-1757, D-2038, D-7244).
-- ai.call_budget holds one counter row per budget key: a reading's message, a bank question's
-- rewords, the request's follow-up, a job's card and project file, concept prompts, a photo's
-- screening calls, a business's quote reads, the per-day ('day:<contact>:<Arizona date>') and
-- per-job backstops, the AI-021 slots of an Arizona day ('cap:<date>') and each alert kind's
-- once-a-day claim ('alert:<kind>:<date>'). A use is added by one statement only while the row
-- is below its limit, so concurrent calls never pass a budget together. Keys hold IDs, codes and
-- dates only, never text. ai.call_stat gains the `budget` outcome (a refused call, never counted
-- toward the daily cap) and the request, job, step and quoting business a call was for (null for
-- the held-connection test wrapper). The new columns are nullable, so existing rows stay valid.

CREATE TABLE ai.call_budget (
  key text PRIMARY KEY CHECK (key ~ '^[a-z_]{1,16}(:[A-Za-z0-9_.-]{1,64}){0,3}$'),
  used integer NOT NULL CHECK (used >= 1)
);
GRANT SELECT, INSERT, UPDATE ON ai.call_budget TO askhava_app;
REVOKE DELETE, TRUNCATE ON ai.call_budget FROM askhava_app;

ALTER TABLE ai.call_stat DROP CONSTRAINT call_stat_outcome_check;
ALTER TABLE ai.call_stat ADD CONSTRAINT call_stat_outcome_check CHECK (outcome IN ('ok',
  'daily_cap', 'budget', 'timed_out', 'connection', 'http_error', 'malformed', 'refusal',
  'max_tokens', 'other_stop', 'schema', 'catalog'));
ALTER TABLE ai.call_stat
  ADD COLUMN conversation_id uuid,
  ADD COLUMN job_id uuid,
  ADD COLUMN step text CHECK (step IN ('reading', 'reword', 'follow_up', 'card', 'project_file',
    'concept_prompt', 'photo_screen', 'quote_read')),
  ADD COLUMN business_id uuid;
CREATE INDEX call_stat_conversation_idx ON ai.call_stat (conversation_id)
  WHERE conversation_id IS NOT NULL;
