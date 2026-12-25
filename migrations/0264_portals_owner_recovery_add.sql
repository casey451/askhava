-- portals (T1024): a sign-in method added after a recovery-code sign-in waits a day (SEC-007, SEC-043, D-7680).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- portals.owner_factor.usable_from is when such a method starts to work; null means at once. The app
-- role may set it only on insert, so no route can shorten a wait. portals.owner_session.recovery
-- marks a session a recovery code started, set only on insert too. Both tables are empty before
-- Gate C, and the added columns rewrite no row.
SET LOCAL lock_timeout = '2s';
ALTER TABLE portals.owner_factor ADD COLUMN usable_from timestamptz;
ALTER TABLE portals.owner_session ADD COLUMN recovery boolean NOT NULL DEFAULT false;
