#!/usr/bin/env bash
# pushafter.sh LOCALREF REMOTEBRANCH DECISION UNDER : take main in with -s ours when its tree is UNDER's, then push
cd /home/claude/askhava-next; exec 7>/tmp/claude-0/s/255725667517/scratchpad/adv.lock; flock 7; git fetch -q origin main
[ "$(git rev-parse origin/main^{tree})" = "$(git rev-parse $4^{tree})" ] && git merge-base --is-ancestor $4 $1 || { echo "main is not the expected tree: by hand"; exit 1; }
git checkout -q --detach $1 && git merge -q -s ours origin/main -m "Merge main

Plan-Change: $3"; [ "$(git rev-parse HEAD^{tree})" = "$(git rev-parse $1^{tree})" ] || { echo tree changed; exit 1; }
if git fetch -q origin $2 2>/dev/null && ! git merge-base --is-ancestor FETCH_HEAD HEAD; then t=$(git rev-parse HEAD^{tree}); git merge -q -s ours FETCH_HEAD -m "Take the place of this branch's earlier tip

Plan-Change: $3"; [ "$(git rev-parse HEAD^{tree})" = "$t" ] || { echo tree changed; exit 1; }; fi
git push -q origin HEAD:refs/heads/$2 || { echo "PUSH FAILED $2"; exit 1; }; echo "PUSHED $2 $(git rev-parse HEAD)"
