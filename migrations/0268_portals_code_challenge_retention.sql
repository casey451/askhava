-- portals (T1024): an old code challenge can be deleted (PRIV-010, SEC-055; D-7658; Hermes L-1241).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- A challenge is live for 10 minutes; 0176 revoked DELETE, so each row, with the record ID and times
-- it holds, stayed for good, even after "Delete my data". The daily purge
-- (portals::purge_challenges) deletes a challenge 30 days after it was made (`sent_at`), whoever it
-- was for. TRUNCATE and table-wide UPDATE stay revoked.
SET LOCAL lock_timeout = '2s';
GRANT DELETE ON portals.code_challenge TO laftly_app;
