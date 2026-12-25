-- quotes (T1024): find the cards sent in a window (D-7670; L-3040, D-331, OPS-039).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- `typical_quotes` (app/quotes/src/business_numbers.rs) reads one month's sent cards for each
-- business home page, and `jobs_carded_in` (app/quotes/src/scorecard_inputs.rs) one window's for the
-- owner's scorecard. No index held sent_at, so both read every card ever recorded. Cards never sent
-- are left out: a window on sent_at implies one. An index only: no row, column or grant changes.
-- Built without CONCURRENTLY, as in 0275: the table is small before launch.
SET LOCAL lock_timeout = '2s';
CREATE INDEX shown_card_sent_idx ON quotes.shown_card (sent_at) WHERE sent_at IS NOT NULL;
