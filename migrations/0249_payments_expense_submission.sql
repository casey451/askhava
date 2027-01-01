-- payments (T988): durable owner expense submissions (FEE-046, SEC-006, A11Y-031,
-- D-6390, D-6404, L-0674). Existing entries have no known submission ID.
-- No backfill or new grants. The app still has only SELECT and INSERT.
ALTER TABLE payments.expense
  ADD COLUMN owner_id uuid,
  ADD COLUMN submission_id uuid,
  ADD CONSTRAINT expense_submission_pair CHECK ((owner_id IS NULL) = (submission_id IS NULL)),
  ADD CONSTRAINT expense_submission_once UNIQUE (owner_id, submission_id);
