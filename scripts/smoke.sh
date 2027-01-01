#!/usr/bin/env bash
# Smoke test (D-476): what every build session runs on main before it starts a task, and on its
# branch before hand-in (kit/prompts/TEMPLATE.md, BUILD_BRIEF.md:240). It runs the same checks as
# the Ci job, minus the slow dependency audits (add --full for cargo-audit and cargo-deny), against
# a local PostgreSQL 16 it starts if needed. Exit status 0 means green; anything else means red,
# and if this is main, the only task is "fix main". --plan-half (D-5682) runs every check up to the Python tests
# as always, then only the two Rust tests that read kit/tasks.json at run time: the runner's pre-session and
# background smokes use it for a commit that changes only plan and docs paths since a full green.
#
# Usage: bash scripts/smoke.sh [--full | --plan-half]
set -euo pipefail
cd "$(dirname "$0")/.."

FULL="${1:-}"
step() { printf '\n== %s\n' "$1"; }

pg16_path() {
  # D-4708: initdb and pg_ctl live only in PostgreSQL 16's bin directory and /usr/bin/pg_dump is Debian's
  # pg_wrapper, so the tests that run them by name need it first on PATH (Ci's preflight step does the same).
  local pg16=/usr/lib/postgresql/16/bin
  if [ -d "${pg16}" ]; then
    export PATH="${pg16}:${PATH}"
  else
    echo "${pg16} is missing: PostgreSQL 16's initdb, pg_ctl and pg_dump are not on the path (D-4708)" >&2
  fi
}

local_database() {
  # Ci brings its own Postgres service and sets DATABASE_URL; a session starts its own.
  if [ -n "${CI:-}" ] && [ -n "${DATABASE_URL:-}" ]; then
    return
  fi
  if ! command -v pg_lsclusters >/dev/null 2>&1; then
    echo "PostgreSQL 16 is not installed in this session; integration tests run in Ci only." >&2
    return
  fi
  if ! pg_lsclusters | awk '$1 == "16" && $2 == "main" {print $4}' | grep -q online; then
    sudo -n pg_ctlcluster 16 main start
  fi
  # The role is a superuser because Ci's is, and some tests need one (they switch triggers off or run a full
  # restore). Its password is new each run and local only: never written to a file, printed or committed.
  local pass; pass="$(head -c 18 /dev/urandom | base64 | tr -dc 'A-Za-z0-9')"
  sudo -n -u postgres psql -qtc "SELECT 1 FROM pg_roles WHERE rolname = 'laftly_ci'" | grep -q 1 \
    || sudo -n -u postgres psql -qc "CREATE ROLE laftly_ci LOGIN"
  sudo -n -u postgres psql -qc "ALTER ROLE laftly_ci SUPERUSER PASSWORD '${pass}'" >/dev/null
  sudo -n -u postgres psql -qtc "SELECT 1 FROM pg_database WHERE datname = 'laftly_ci'" | grep -q 1 \
    || sudo -n -u postgres createdb -O laftly_ci laftly_ci
  export DATABASE_URL="postgres://laftly_ci:${pass}@localhost:5432/laftly_ci"
  # The two application roles the migrations grant to (D-092, D-491): created here and in Ci, never by a
  # migration. laftly_ci is a member of both so tests can SET ROLE to either.
  for role in laftly_app laftly_migrator; do
    sudo -n -u postgres psql -qtc "SELECT 1 FROM pg_roles WHERE rolname = '${role}'" | grep -q 1 \
      || sudo -n -u postgres psql -qc "CREATE ROLE ${role} NOLOGIN"
    sudo -n -u postgres psql -qc "GRANT ${role} TO laftly_ci" >/dev/null
  done
}

secret_scan() {
  # Ci's gitleaks step, run over the files Ci sees (tracked and new, never ignored ones such as
  # target/), copied to a scratch folder so a local build tree cannot cause a false hit (D-582).
  if ! command -v gitleaks >/dev/null 2>&1; then
    echo "skipped: no gitleaks on PATH (Ci runs it)"
    return
  fi
  local scan
  scan="$(mktemp -d)"
  git ls-files -z --cached --others --exclude-standard \
    | tar --null --files-from=- --ignore-failed-read -cf - 2>/dev/null | tar -xf - -C "${scan}"
  (cd "${scan}" && gitleaks dir . --no-banner --redact --verbose --exit-code 1) || { rm -rf "${scan}"; exit 1; }
  rm -rf "${scan}"
}

step "Sources unchanged"
sha256sum -c --quiet kit/sources.sha256

step "Secret scan (gitleaks)"
secret_scan

step "Plan and wording checks"
for check in trace_spec validate_tasks check_catalog check_legal_docs check_ai_smell check_copy check_code_docs pii_scan check_plan_lock check_rust_rules check_crates check_conflict_markers; do
  python3 "scripts/${check}.py" >/dev/null || { echo "FAILED: scripts/${check}.py"; python3 "scripts/${check}.py" | tail -20; exit 1; }
  echo "ok  ${check}"
done
python3 scripts/gen_prompts.py --check >/dev/null && echo "ok  gen_prompts --check"

step "Python tests"
python3 -m pytest tests -q -p no:cacheprovider

rust_env() {
  pg16_path
  local_database
  toolchain="$(sed -n 's/^channel *= *"\(.*\)"/\1/p' rust-toolchain.toml)"
  rustup toolchain install "${toolchain}" --profile minimal -c clippy -c rustfmt >/dev/null 2>&1
  export SQLX_OFFLINE=true  # compile against the committed .sqlx/ data, as Ci does (D-481)
}

# The plan half's two Rust test targets, with the warm-up's `cargo test --workspace --locked` feature set so no
# dependency rebuilds: route_wiring and architecture_migrations read kit/tasks.json at run time (D-5682).
plan_tests() { cargo test --workspace --locked --test route_wiring --test architecture_migrations; }

if [ "${FULL}" = "--plan-half" ]; then
  if [ -f Cargo.toml ]; then
    rust_env
    step "Rust tests that read the plan (plan half)"
    plan_tests
  fi
  printf '\nsmoke: green (plan half)\n'
  exit 0
fi

if [ -f Cargo.toml ]; then
  rust_env
  step "Rust format, lint and tests"
  cargo fmt --all --check
  cargo clippy --workspace --all-targets --locked -- -D warnings -F clippy::allow_attributes_without_reason
  # The binaries' own dependency graph builds with the lockfile (D-481, D-488).
  cargo build -p laftly-server --locked
  if command -v sqlx >/dev/null 2>&1 && [ -n "${DATABASE_URL:-}" ]; then
    sqlx migrate run
    cargo sqlx prepare --workspace --check -- --all-targets --all-features
  fi
  # Each test binary runs under a 300 s limit with one retry on a timeout only (D-6129); the runner variable
  # is read only when a test runs, so the warm-up's compiled targets stay valid.
  triple="$(rustc -vV | sed -n 's/^host: //p')"
  [ -n "${triple}" ] || { echo "rustc -vV printed no host triple" >&2; exit 1; }
  triple="${triple//-/_}"
  export "CARGO_TARGET_${triple^^}_RUNNER=${PWD}/scripts/test_timeout.sh"
  cargo test --workspace --locked
  if [ "${FULL}" = "--full" ]; then
    step "Rust dependency audit"
    cargo audit
    cargo deny check licenses bans sources advisories
  fi
fi

if [ -f package-lock.json ]; then
  step "TypeScript"
  npm ci --ignore-scripts >/dev/null
  npx tsc --noEmit
fi

printf '\nsmoke: green\n'
