-- payments (T797): L-0715, FEE-029, FEE-030. Keep one unfinished
-- retry pass across worker leases. Only the next step's UUID goes in core.task.
-- The report contains counts and aggregate cents only, never charge or contact
-- data. Start empty. A null step means the pass finished and its slot is reusable.
CREATE TABLE payments.reconcile_progress (
  id boolean PRIMARY KEY DEFAULT true CHECK (id),
  started_at timestamptz NOT NULL,
  step uuid,
  report jsonb CHECK (jsonb_typeof(report) = 'object')
);

GRANT SELECT, INSERT ON payments.reconcile_progress TO askhava_app;
GRANT UPDATE (started_at, step, report) ON payments.reconcile_progress TO askhava_app;
REVOKE DELETE, TRUNCATE ON payments.reconcile_progress FROM askhava_app;

-- Eligible rows precede this pass's start; each attempt moves past that bound.
CREATE INDEX reconcile_open_retry_idx ON payments.reconcile_open (last_tried, id)
  WHERE settled_at IS NULL;
