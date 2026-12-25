-- payments (T1024): the mark that a pick's PaymentIntent create was started (FEE-047, SEC-018;
-- L-0620, D-7671). A fix outside any task: the header names the newest task with a migration.
-- open_intent writes one row before it first calls Stripe for the pick, and never changes it.
-- Stripe forgets an idempotency key after about 24 hours, so a pick with an earlier mark and no
-- payments.pick_intent row (a lost answer or a failed insert) looks for its intent at Stripe before
-- it makes one. IDs and a time only, append-only for the app role, kept as pick_intent is. picks is
-- another schema, so no foreign key there (architecture section 4 rule 3). The table is new and
-- empty: a pick with an intent never needs a mark.
CREATE TABLE payments.intent_start (
  pick_id uuid PRIMARY KEY,
  started_at timestamptz NOT NULL
);

GRANT SELECT, INSERT ON payments.intent_start TO laftly_app;
REVOKE UPDATE, DELETE, TRUNCATE ON payments.intent_start FROM laftly_app;
