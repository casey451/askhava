#!/bin/bash
# usage: pgsetup.sh <repo dir>  -- recreate askhava_ci db and apply migrations
R=${1:-/home/claude/askhava}
pg_lsclusters | grep -q online || pg_ctlcluster 16 main start
su postgres -c "psql -q" <<SQL
DROP DATABASE IF EXISTS askhava_ci;
DO \$\$BEGIN IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname='askhava_ci') THEN CREATE ROLE askhava_ci LOGIN SUPERUSER; END IF;
IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname='askhava_app') THEN CREATE ROLE askhava_app; END IF;
IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname='askhava_migrator') THEN CREATE ROLE askhava_migrator; END IF; END\$\$;
GRANT askhava_app, askhava_migrator TO askhava_ci;
CREATE DATABASE askhava_ci OWNER askhava_ci;
SQL
for f in $(ls $R/migrations/*.sql | sort); do psql -q -v ON_ERROR_STOP=1 postgres://askhava_ci@127.0.0.1:5432/askhava_ci -f $f >/dev/null || { echo "FAIL $f"; exit 1; }; done; echo migrations ok
