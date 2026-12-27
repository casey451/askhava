-- payments: record disputes without a usable evidence deadline (FEE-026, FEE-027).
-- The charge is still disputed and must block refunds. Only timed actions need this date.
SET LOCAL lock_timeout = '2s';
ALTER TABLE payments.dispute ALTER COLUMN due_at DROP NOT NULL;
-- A later event can supply the first usable deadline for the same dispute.
GRANT UPDATE (due_at) ON payments.dispute TO laftly_app;
