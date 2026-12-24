#!/usr/bin/env bash
# advance.sh PR BRANCH TIP DECISION: when TIP is green and main's tree is the tree TIP was stacked on, merge main -s ours, push, auto-merge on.
set -uo pipefail; R=repos/casey451/askhava; n=$1; b=$2; t=$3; d=$4; under=$5
for i in $(seq 1 200); do
 j=$(gh api "$R/commits/$t/check-runs?filter=latest&per_page=60" --jq '([.check_runs[]]|group_by(.name)|map(max_by(.id))) as $c|[([$c[]|select(.conclusion=="failure" and .name!="Governance")|.name]|join(",")),([$c[]|select(.name=="Ci" or .name=="Twin" or .name=="Ally")|select(.conclusion=="success")]|length)]|@tsv') || { sleep 30; continue; }
 f=${j%%$'\t'*}; k=${j##*$'\t'}; [ -n "$f" ] && { echo "FAILED #$n $f"; exit 1; }; [ "$k" = 3 ] && break; sleep 40; done
[ "$k" = 3 ] || { echo TIMEOUT; exit 1; }
cd /home/claude/askhava-next; exec 7>/tmp/claude-0/s/255725667517/scratchpad/adv.lock; flock 7; git fetch -q origin main
[ "$(git rev-parse origin/main^{tree})" = "$(git rev-parse $under^{tree})" ] || { echo "#$n green, but main moved to another tree: merge by hand"; exit 1; }
git checkout -q --detach $t && git merge -q -s ours origin/main -m "Merge main

Plan-Change: $d" && [ "$(git rev-parse HEAD^{tree})" = "$(git rev-parse $t^{tree})" ] && git push -q origin HEAD:refs/heads/$b 2>&1 | grep -iE 'error|reject'
gh api -X PUT $R/pulls/$n/ccr/auto_merge -f merge_method=squash >/dev/null && echo "ADVANCED #$n $(git rev-parse HEAD)"
exec 7>&-; exec /tmp/claude-0/s/255725667517/scratchpad/watch.sh $n
