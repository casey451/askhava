-- core (T1024): find a kind's unfinished tasks by the start of their key (D-7670; L-2658, PRIV-007, JOB-006).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- `unfinished` (app/core/src/task_queries.rs) and `due_or_running` (app/core/src/api.rs) ask whether
-- a task of one kind whose dedupe key starts with a prefix is not done. Finished tasks are kept, and
-- the unique index on dedupe_key follows the database's own sort order, which cannot answer "starts
-- with", so the first read the whole table and the second every task still due. text_pattern_ops
-- compares plain bytes, so it can. Dead tasks stay in the index (done_at is unset): the retention
-- purge counts them. An index only: no row, column or grant changes.
-- Built without CONCURRENTLY, as every index here (0159, 0182): writes to core.task wait while it
-- builds, which is harmless while the table is small before launch.
SET LOCAL lock_timeout = '2s';
CREATE INDEX task_unfinished_idx ON core.task (kind, dedupe_key text_pattern_ops)
  WHERE done_at IS NULL;
