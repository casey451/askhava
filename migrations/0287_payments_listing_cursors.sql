-- payments: (FEE-029, FEE-030) resume an interrupted Stripe listing at the last
-- page and detect repeated cursors across tasks. Only Stripe charge IDs go here.
-- NULL preserves existing retry steps. Clear the IDs once the listing finishes.
ALTER TABLE payments.reconcile_progress ADD COLUMN listing_cursors text[];
GRANT UPDATE (listing_cursors) ON payments.reconcile_progress TO laftly_app;
