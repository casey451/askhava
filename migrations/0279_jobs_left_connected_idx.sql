-- jobs (T1024): find the jobs that left Connected in a window (D-7670; L-3107, BIZ-025, D-250).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- `left_connected` (app/jobs/src/business_numbers.rs) lists them for each business home page, so
-- that `picks` reads a business's releases of those jobs only, not all it ever had. No index held
-- `at`. Only moves out of Connected are in it, about one row in six of the history, and the job ID
-- rides along, so the table itself is not read. The query writes the status out as this index does:
-- a bound status could not use it. An index only: no row, column or grant changes.
-- Built without CONCURRENTLY, as in 0275: the table is small before launch.
SET LOCAL lock_timeout = '2s';
CREATE INDEX status_history_left_connected_idx ON jobs.status_history (at) INCLUDE (job_id)
  WHERE from_status = 'connected';
