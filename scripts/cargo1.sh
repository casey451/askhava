#!/usr/bin/env bash
# One build at a time in the shared target, and no crate reused from another worktree.
# Use from inside a worktree: cargo1.sh test -p laftly-picks ...
# Builds wait (they don't fail) while less than 3 GB is free; the main session frees space.
free_kb(){ df --output=avail / | tail -1; }
while [ "${1:-}" != fmt ] && [ "$(free_kb)" -lt 3000000 ]; do echo "waiting: disk under 3 GB" >&2; sleep 60; done
set -euo pipefail
S=/tmp/claude-0/s/255725667517/scratchpad
W=$(git rev-parse --show-toplevel)
if [ "${1:-}" = fmt ]; then cd "$W"; exec cargo "$@"; fi
# First come, first served: wait until no older ticket of a live process is left, then take the lock.
ticket="$S/tickets/$(date +%s%N).$$"; : > "$ticket"; trap 'rm -f "$ticket"' EXIT
older(){ local f p; for f in "$S"/tickets/*; do [ "$f" = "$ticket" ] && return 1; p=${f##*.}; kill -0 "$p" 2>/dev/null && return 0; rm -f "$f"; done; return 1; }
while older; do sleep 2; done
exec 8>"$S/build.lock"; flock 8; rm -f "$ticket"
last=$(cat "$S/build.last" 2>/dev/null || true)
if [ "$last" != "$W" ]; then
  # Every source that differs from main's base or is changed here, in either worktree.
  { for t in "$W" ${last:+"$last"}; do git -C "$t" diff --name-only 42e1420088 -- . 2>/dev/null || true; git -C "$t" ls-files -o --exclude-standard; done; } | sort -u |
    while read -r f; do [ -f "$W/$f" ] && touch "$W/$f"; d=${f%%/src/*}; [ -f "$W/$d/src/lib.rs" ] && touch "$W/$d/src/lib.rs"; true; done
  echo "$W" > "$S/build.last"
fi
export CARGO_INCREMENTAL=0 SQLX_OFFLINE=true CARGO_TARGET_DIR=/home/claude/askhava/target
cd "$W"
# No run may hold the queue for ever: 40 minutes, then it is stopped (a hung test, not a slow build).
timeout --signal=TERM 2400 cargo "$@" 8>&- &
run=$!; trap 'kill $run 2>/dev/null' TERM INT
# Beside it: a test program of this run that is over 6 minutes old and used no CPU for 3 minutes is ended.
( exec 8>&-; declare -A at; while sleep 30 && kill -0 $run 2>/dev/null; do
    c=$(pgrep -P $run | head -1); for p in $(pgrep -P "${c:-0}" -f '/target/debug/' || true); do
      n=$(awk '{print $14+$15}' /proc/$p/stat 2>/dev/null) || continue; [ -n "$n" ] || continue; o=${at[$p]:-}
      if [ -n "$o" ] && [ $((n-${o%%:*})) -lt 20 ]; then
        if [ $(($(date +%s)-${o##*:})) -ge 180 ] && [ "$(ps -o etimes= -p $p)" -gt 360 ]; then echo "$(date -u +%T) ended idle test program $(ps -o args= -p $p | cut -c1-140)" | tee -a "$S/unstick.log" >&2; kill $p; fi
      else at[$p]="$n:$(date +%s)"; fi; done; done ) & watch=$!
rc=0; wait $run || rc=$?; kill $watch 2>/dev/null || true; exit $rc
