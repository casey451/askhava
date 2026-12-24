#!/usr/bin/env bash
# watch.sh PR: ends on merge, a failed check on the current head, or a conflict/behind state
R=repos/casey451/askhava; n=$1
for i in $(seq 1 240); do p=$(gh api $R/pulls/$n --jq '[.merged,.mergeable_state,.head.sha]|@tsv' 2>/dev/null) || { sleep 30; continue; }
read m s h <<<"$p"; [ "$m" = true ] && { echo "MERGED #$n"; exit; }; case $s in behind|dirty) b=$((${b:-0}+1)); [ $b -ge 6 ] && { echo "#$n is $s"; exit; };; *) b=0;; esac
f=$(gh api "$R/commits/$h/check-runs?filter=latest&per_page=60" --jq '[.check_runs[]|select(.conclusion=="failure")|.name]|join(",")' 2>/dev/null); [ -n "$f" ] && { echo "FAILED #$n $f"; exit; }; sleep 40; done; echo TIMEOUT
