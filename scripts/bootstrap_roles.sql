-- core (T012): create the database roles, once per cluster, before any migration (D-092, D-491).
-- recovery (T109) adds laftly_backup, the nightly export's read-only role (OPS-051, D-4293).
--
-- laftly_migrator owns every schema and runs `server migrate`; laftly_app is what web and worker
-- connect as, and it owns nothing (postgres brain P3). Migrations never create roles; they only grant
-- to laftly_app, so a missing role fails the first migration with its name.
--
-- Run as a superuser (or the host's admin role) against the app database; safe to run again:
--   LAFTLY_MIGRATOR_PASSWORD=... LAFTLY_APP_PASSWORD=... \
--     LAFTLY_BACKUP_PASSWORD=... psql "$ADMIN_URL" -q -v ON_ERROR_STOP=1 -f scripts/bootstrap_roles.sql
-- Passwords come only from the environment through \getenv, never from this file or a log line;
-- with none set a role keeps NOLOGIN. On a build or CI cluster add `-v test_cluster=1`, which lets the
-- migrator create sqlx test databases and SET ROLE laftly_app (D-491 deviation 3).
-- The passwords travel inside ALTER ROLE ... PASSWORD statements, so the server must not log them:
-- run this only where log_statement is 'none' (the PostgreSQL default; check with SHOW log_statement)
-- and log_min_duration_statement is -1, or the plain-text passwords land in the server log.
\set ON_ERROR_STOP on
\getenv migrator_password LAFTLY_MIGRATOR_PASSWORD
\getenv app_password LAFTLY_APP_PASSWORD
\getenv backup_password LAFTLY_BACKUP_PASSWORD

DO $roles$
BEGIN
  IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'laftly_migrator') THEN
    CREATE ROLE laftly_migrator NOLOGIN NOINHERIT;
  END IF;
  IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'laftly_app') THEN
    CREATE ROLE laftly_app NOLOGIN;
  END IF;
  IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'laftly_backup') THEN
    CREATE ROLE laftly_backup NOLOGIN NOINHERIT;
  END IF;
END
$roles$;
-- A role made earlier by hand keeps its other attributes; the migrator never inherits the app's rights.
ALTER ROLE laftly_migrator NOINHERIT;

\if :{?migrator_password}
ALTER ROLE laftly_migrator LOGIN PASSWORD :'migrator_password';
\endif
\if :{?app_password}
ALTER ROLE laftly_app LOGIN PASSWORD :'app_password';
\endif
\if :{?backup_password}
ALTER ROLE laftly_backup LOGIN PASSWORD :'backup_password';
\endif

-- laftly_backup (T109, OPS-051, D-4293): reads every table and sequence for `pg_dump` through
-- PostgreSQL's built-in pg_read_all_data (the app role holds no sequence rights, so a dump as the
-- app fails), owns nothing, is never granted to the app, and inherits only that one grant. Its
-- read-only default and timeouts bound anything else that logs in as it.
ALTER ROLE laftly_backup NOINHERIT CONNECTION LIMIT 2;
GRANT pg_read_all_data TO laftly_backup WITH INHERIT TRUE;
ALTER ROLE laftly_backup SET default_transaction_read_only = on;
ALTER ROLE laftly_backup SET statement_timeout = '4h';
ALTER ROLE laftly_backup SET idle_in_transaction_session_timeout = '60s';

-- Timeouts (postgres brain P10; values in docs/decisions.md D-699): the app never holds a lock or an
-- open transaction for long; a migration gives up on a busy table instead of queueing behind it.
ALTER ROLE laftly_app SET statement_timeout = '15s';
ALTER ROLE laftly_app SET lock_timeout = '10s';
ALTER ROLE laftly_app SET idle_in_transaction_session_timeout = '30s';
ALTER ROLE laftly_app SET timezone = 'UTC';
ALTER ROLE laftly_migrator SET lock_timeout = '10s';
ALTER ROLE laftly_migrator SET idle_in_transaction_session_timeout = '60s';

-- The migrator creates the module schemas; both may connect. sqlx keeps _sqlx_migrations in public,
-- so the migrator needs CREATE there (D-491 deviation 4); nobody else creates anything in public.
SELECT format('GRANT CONNECT, CREATE ON DATABASE %I TO laftly_migrator', current_database()) \gexec
SELECT format('GRANT CONNECT ON DATABASE %I TO laftly_app', current_database()) \gexec
SELECT format('GRANT CONNECT ON DATABASE %I TO laftly_backup', current_database()) \gexec
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT USAGE, CREATE ON SCHEMA public TO laftly_migrator;

\if :{?test_cluster}
ALTER ROLE laftly_migrator CREATEDB;
GRANT laftly_app TO laftly_migrator WITH INHERIT FALSE, SET TRUE;
\endif
