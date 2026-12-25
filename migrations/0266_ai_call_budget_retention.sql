-- ai (T1024): old AI call budgets can be deleted (PRIV-010, AI-028; D-7658; Hermes L-3301).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- 0229 gave ai.call_budget no time and the app role no DELETE, so every counter row stayed for good.
-- `last_used_at` is set by each use, and by a refused one at most once a day, so a counter still
-- asked for never ages out; a row from before this migration ages from the day it runs (one stored
-- default, so the table is not rewritten). The daily purge (ai::purge_budgets) deletes a row 7 days
-- after that time.
SET LOCAL lock_timeout = '2s';
ALTER TABLE ai.call_budget ADD COLUMN last_used_at timestamptz NOT NULL DEFAULT now();
GRANT DELETE ON ai.call_budget TO laftly_app;
