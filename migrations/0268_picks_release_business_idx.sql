-- picks (T1024): find a business's released picks (D-7670; L-3107, BIZ-051).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- `pick_numbers` (app/picks/src/business_numbers.rs) reads one business's releases in time order for
-- its home page. The only index was the pick's own ID, so it read every business's releases. An
-- index only: no row, column or grant changes.
SET LOCAL lock_timeout = '2s';
CREATE INDEX release_business_idx ON picks.release (business_id, released_at);
