-- calls (T1024): old PIN and LINK counts can be deleted (PRIV-010, CALL-025; D-7658; Hermes L-1177, L-1259).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- calls.pin_try and calls.link_reply_refusal are read for the current Arizona day only, and
-- calls.pin_call only while its call is on. 0151 and 0185 granted no DELETE, so callers' keyed
-- digests stayed for good. The daily purge (calls::purge_counts) keeps each row 7 days.
-- calls.pin_call had no time: `recorded_at` is the database's own, and a row from before this
-- migration ages from the day it runs (one stored default, so the table is not rewritten).
SET LOCAL lock_timeout = '2s';
ALTER TABLE calls.pin_call ADD COLUMN recorded_at timestamptz NOT NULL DEFAULT now();
GRANT DELETE ON calls.pin_try, calls.pin_call, calls.link_reply_refusal TO laftly_app;
