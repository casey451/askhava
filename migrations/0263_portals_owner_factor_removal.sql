-- portals (T1024): let the app role remove one of the owner's sign-in methods (SEC-007, SEC-043; Hermes L-0437).
-- A fix outside any task: the header rule wants a task, so it names the newest one with a migration.
-- The owner's "Sign-in methods" page removes a passkey or an authenticator app, never below two
-- (portals::remove_owner_factor locks the owner's row and counts first). The app role still cannot
-- change a stored authenticator secret, insert a recovery code or insert or delete an owner.
SET LOCAL lock_timeout = '2s';
GRANT DELETE ON portals.owner_factor TO laftly_app;
