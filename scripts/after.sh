#!/usr/bin/env bash
# after.sh N -- cmd... : run cmd once pull request N has merged
n=$1; shift 2; for i in $(seq 1 700); do m=$(gh api repos/casey451/askhava/pulls/$n --jq '[.merged,.state]|@tsv' 2>/dev/null); case "$m" in true*) echo "#$n merged"; exec "$@";; *closed) echo "#$n closed unmerged"; exit 1;; esac; sleep 30; done; echo TIMEOUT
