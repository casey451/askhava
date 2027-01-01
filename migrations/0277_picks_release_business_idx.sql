-- picks (T1024): find a business's releases of some jobs (D-7670; L-3107, BIZ-025).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- `connections` (app/picks/src/business_numbers.rs) reads one business's releases among the jobs
-- that left Connected in a month, for its home page. The only index was the pick's own ID, so it
-- read every business's releases. released_at is the one other column it reads, so the table itself
-- is not read. An index only: no row, column or grant changes.
-- Built without CONCURRENTLY, as in 0275: the table is small before launch.
SET LOCAL lock_timeout = '2s';
CREATE INDEX release_business_idx ON picks.release (business_id, job_id) INCLUDE (released_at);
