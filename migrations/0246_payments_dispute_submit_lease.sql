-- payments (T785): dispute schema, L-0644 (T314, T722, FEE-027, FEE-050).
-- A short reservation after checking Stripe lets the owner and automatic sender arbitrate
-- on the same row without holding a transaction over HTTP. Existing rows are idle.
-- "verified" means Stripe already has a submission, with no known local sender.
ALTER TABLE payments.dispute
  ADD COLUMN submit_until timestamptz,
  DROP CONSTRAINT dispute_submitted_by_check,
  ADD CONSTRAINT dispute_submitted_by_check CHECK (submitted_by IN ('auto', 'owner', 'verified')),
  ADD CONSTRAINT dispute_submit_lease_check CHECK
    (submit_until IS NULL OR (auto_submit AND submitted_at IS NULL));

GRANT UPDATE (submit_until) ON payments.dispute TO askhava_app;
