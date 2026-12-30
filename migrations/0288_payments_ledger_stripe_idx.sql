-- payments: find ledger entries by Stripe ID during reconciliation (FEE-028, FEE-029, FEE-030).
-- ledger_facts looks up each charge and its intent. ledger_totals also reads dispute IDs.
-- Refunds and reversals can share an ID, so this index must allow multiple matches.
-- As in 0277, building it briefly blocks writes. Reassess the lock window on a large ledger.
SET LOCAL lock_timeout = '2s';
CREATE INDEX ledger_entry_stripe_idx ON payments.ledger_entry (stripe_id);
