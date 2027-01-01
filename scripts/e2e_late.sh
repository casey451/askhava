#!/usr/bin/env bash
# The late journeys, each alone (D-6860, T973): every spec file of Playwright's `late` project runs in
# its own `npx playwright test --project late --no-deps <file>` invocation against its own new, empty
# database `<DATABASE_URL's name>_late_<run>_<n>`, which tests/e2e/webserver.ts migrates; each invocation
# also gets its own scratch directory and so a fresh, forward-only test clock and new per-run secrets.
# No journey sees another spec's rows, rate-limit counts (counted on the real hour, D-5998), queued
# mail or moved clock. Ci's E2e job runs `--project main` once and then this script, so a worker
# reproduces Ci with `scripts/e2e_late.sh [spec ...]` (spec: a file name under tests/e2e, e.g.
# j3_operator.spec.ts). Needs DATABASE_URL (a role that may CREATE DATABASE; the laftly_app and
# laftly_migrator roles already made, as Ci's roles step does), the browser scripts built
# (`npm run build`) and stripe-mock on 127.0.0.1:12111, as in Ci's E2e job. E2E_CONFIG overrides the config.
# A spec passes only when Playwright exits 0 and its JSON report shows at least one test, all passed
# first time: none failed, skipped, flaky or interrupted, and no top-level error. Fake data only.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
: "${DATABASE_URL:?DATABASE_URL must be set to the Postgres URL Ci uses}"
config="${E2E_CONFIG:-tests/e2e/playwright.config.ts}"
base="${DATABASE_URL%/*}"
name="${DATABASE_URL##*/}"
name="${name%%\?*}"
[[ "$name" =~ ^[a-z_][a-z0-9_]{0,40}$ ]] || { echo "unsafe database name in DATABASE_URL" >&2; exit 1; }
work="$(mktemp -d)" || exit 1
trap 'rm -rf "$work"' EXIT
# Local runs can share a cluster. CREATE must succeed before we own a database.
run_id="$(python3 -I -c 'import secrets; print(secrets.token_hex(5))')" || exit 1
reporters="list,json"
[ -z "${CI:-}" ] || reporters="list,github,json"

# Prints the late project's spec file names, one per line, from Playwright's own list.
list_late() {
  local rc=0
  npx playwright test --config "$config" --project late --no-deps --list --reporter=json \
    >"$work/list.json" 2>"$work/list.err" || rc=$?
  if [ "$rc" -ne 0 ]; then
    cat "$work/list.err" >&2
    echo "listing the late project failed (exit $rc)" >&2
    return 1
  fi
  python3 -I -c '
import json, sys
report = json.load(open(sys.argv[1]))
if report.get("errors"):
    sys.exit("playwright reported errors while listing: %s" % report["errors"])
print("\n".join(sorted({s["file"] for s in report["suites"]})))
' "$work/list.json"
}

# Exits non-zero unless the JSON report at $1 shows only first-time passes and at least one test.
check_report() {
  python3 -I -c '
import json, sys
report = json.load(open(sys.argv[1]))
stats = report["stats"]
bad = {k: stats.get(k, 0) for k in ("unexpected", "flaky", "skipped", "interrupted")}
if report.get("errors") or any(bad.values()) or stats.get("expected", 0) < 1:
    sys.exit("report not clean: passed %s, %s, errors %d" % (stats.get("expected", 0), bad, len(report.get("errors", []))))
print("passed %d" % stats["expected"])
' "$1"
}

# Runs one late spec ($2) on new database number $1; returns non-zero on any failure.
run_one() {
  local n="$1" spec="$2" db="${name}_late_${run_id}_$1" rc=0 start
  # PostgreSQL truncates identifiers longer than 63 bytes.
  [ "${#db}" -le 63 ] || return 1
  psql "$DATABASE_URL" -q -v ON_ERROR_STOP=1 \
    -c "CREATE DATABASE ${db}" || return 1
  start=$(date +%s)
  echo "::group::late ${n}: ${spec} (database ${db})"
  DATABASE_URL="${base}/${db}" PLAYWRIGHT_JSON_OUTPUT_FILE="$work/late-${n}.json" \
    npx playwright test --config "$config" --project late --no-deps \
    --reporter "$reporters" --output "test-results/late-${n}" "tests/e2e/${spec##*/}" || rc=$?
  echo "::endgroup::"
  echo "late ${n}: ${spec} exit ${rc} in $(($(date +%s) - start))s"
  if [ "$rc" -eq 0 ]; then check_report "$work/late-${n}.json" || rc=1; fi
  psql "$DATABASE_URL" -q -v ON_ERROR_STOP=1 -c "DROP DATABASE IF EXISTS ${db} WITH (FORCE)" || rc=1
  return "$rc"
}

if [ "$#" -gt 0 ]; then
  specs=("$@")
else
  listing="$(list_late)" || exit 1
  mapfile -t specs <<<"$listing"
fi
if [ "${#specs[@]}" -eq 0 ] || [ -z "${specs[0]}" ]; then
  echo "no late spec found" >&2
  exit 1
fi

failed=()
n=0
for spec in "${specs[@]}"; do
  n=$((n + 1))
  run_one "$n" "$spec" || failed+=("$spec")
done

if [ "${#failed[@]}" -gt 0 ]; then
  echo "late journeys failed: ${failed[*]}" >&2
  exit 1
fi
echo "all ${#specs[@]} late journeys passed"
