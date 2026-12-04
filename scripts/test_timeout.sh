#!/usr/bin/env bash
# Cargo's target runner for the smoke's `cargo test --workspace --locked` (D-6129): runs one test binary under
# `timeout --foreground --kill-after=10 <limit>` with its arguments unchanged; --foreground keeps the binary in
# the smoke's process group, so the runner's process-group kill of a stopped smoke also ends it (D-6130).
# A timeout (124, or 137 when --kill-after fired) prints the binary's name and the limit and runs it once more;
# any other status, libtest's 101 included, is returned at once and never retried.
# A second timeout returns that status with a line saying so.
#
# TEST_TIMEOUT_SECS may only shorten the limit (for tests): a whole number from 1 to 299; anything else,
# larger, zero or non-numeric, leaves the default of 300 s.
#
# Usage: scripts/test_timeout.sh <binary> [args...]
set -uo pipefail

limit=300
wanted="${TEST_TIMEOUT_SECS:-}"
if [[ "${wanted}" =~ ^[0-9]{1,3}$ ]] && ((10#${wanted} >= 1 && 10#${wanted} < limit)); then
  limit=$((10#${wanted}))
fi

name="$(basename -- "$1")"
rc=0
for attempt in 1 2; do
  rc=0
  timeout --foreground --kill-after=10 "${limit}" "$@" || rc=$?
  case "${rc}" in
    124 | 137) ;;
    *) exit "${rc}" ;;
  esac
  if [ "${attempt}" = "1" ]; then
    echo "test_timeout.sh: ${name} timed out after ${limit} s (exit ${rc}); running it once more" >&2
  else
    echo "test_timeout.sh: ${name} timed out twice (${limit} s each, exit ${rc})" >&2
  fi
done
exit "${rc}"
