-- ai (T1024): the `no_trade` outcome of an AI call (D-7611; AI-005, AI-024, OPS-008).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- The reading instruction lets the model answer `none` when no category fits. That is an answer, not
-- a fault, so it gets its own outcome instead of `catalog` (a category that is closed, or a job type
-- under the wrong one), and the health page and weekly summary stop counting it as an error. Existing
-- rows keep their outcome and stay valid; grants are unchanged.
SET LOCAL lock_timeout = '2s';
ALTER TABLE ai.call_stat DROP CONSTRAINT call_stat_outcome_check;
ALTER TABLE ai.call_stat ADD CONSTRAINT call_stat_outcome_check CHECK (outcome IN ('ok',
  'daily_cap', 'budget', 'timed_out', 'connection', 'http_error', 'malformed', 'refusal',
  'max_tokens', 'other_stop', 'schema', 'catalog', 'no_trade'));
