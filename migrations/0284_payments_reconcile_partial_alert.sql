-- payments: one alert per dashboard partial refund charge, even after resolution.
-- FEE-029, D-6404. New append-only table, no personal details.
CREATE TABLE payments.reconcile_partial_alert (
  stripe_charge_id text PRIMARY KEY,
  pick_id uuid NOT NULL,
  alerted_at timestamptz NOT NULL
);

GRANT SELECT, INSERT ON payments.reconcile_partial_alert TO laftly_app;
REVOKE UPDATE, DELETE, TRUNCATE ON payments.reconcile_partial_alert FROM laftly_app;
