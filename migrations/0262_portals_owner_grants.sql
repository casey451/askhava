-- portals (T1024): let the app role use the owner's session and passkey challenges (SEC-005, SEC-006, SEC-043).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- Migration 0110 narrowed the default privileges to SELECT and INSERT, and 0135, written for the
-- wider ones, made these two tables after it with no GRANT. So as laftly_app every owner page
-- failed when it noted the session's last use, a step-up could not store its time, and a passkey
-- challenge could be neither used up nor swept. Each grant is what the app's own statements need
-- and no more: a session's two times, and removing a challenge.
SET LOCAL lock_timeout = '2s';
GRANT UPDATE (last_seen_at, factor_at) ON portals.owner_session TO laftly_app;
GRANT DELETE ON portals.owner_challenge TO laftly_app;
