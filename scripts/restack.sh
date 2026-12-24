#!/usr/bin/env bash
# restack.sh FROM TO BASE DECISION BRANCH [OLDTIP]: put exactly the change FROM..TO on BASE as one commit (never a merge that can drop it), D last, lock rewritten; then join OLDTIP with -s ours so the push is a fast-forward.
set -uo pipefail; S=/tmp/claude-0/s/255725667517/scratchpad; cd /home/claude/askhava-review
[ -z "$(git status --short)" ] || { echo "work folder not clean"; exit 1; }
git checkout -q --detach $3; X=':!kit/plan.lock'; [ -n "${RECITE:-}" ] && X=':!kit'  # RECITE=1: only moved line cites changed in kit/, so work them out again
git diff --binary $1 $2 -- . ':!docs/decisions.md' "$X" > $S/restack.patch
git apply --3way --index $S/restack.patch || { echo "PATCH CONFLICTS"; git status --short | grep -E '^(U|.U|AA)'; exit 1; }
python3 - "$2" "$3" "$4" <<'P'
import subprocess,sys
g=lambda x:subprocess.run(['git','show',x+':docs/decisions.md'],capture_output=True,text=True,check=True).stdout
t,b,d=sys.argv[1:4]; B=g(b); L=g(t).split('\n'); i=[n for n,x in enumerate(L) if x.startswith(f'- **{d}**')]; assert len(i)==1 and f'- **{d}**' not in B,(d,len(i))
e=i[0]+1
while e<len(L) and not L[e].startswith('- **D-') and not L[e].startswith('#'): e+=1
l=['\n'.join(L[i[0]:e]).rstrip('\n')]  # the entry with its indented lines
open('docs/decisions.md','w',encoding='utf-8').write(B.rstrip('\n')+'\n\n'+l[0]+'\n')
P
[ -n "${RECITE:-}" ] && python3 $S/recite.py "$3"; python3 $S/stale.py | tail -1; python3 scripts/check_plan_lock.py --write | tail -1; git add -A; git commit -q -m "Put the reviewed change of $5 on the line's tip

Reviewed as $1..$2.

Plan-Change: $4"
if [ -n "${6:-}" ]; then t=$(git rev-parse HEAD^{tree}); git merge -q -s ours $6 -m "Take the place of this branch's earlier tip

Plan-Change: $4"; [ "$(git rev-parse HEAD^{tree})" = "$t" ] || { echo TREE CHANGED; exit 1; }; fi
a=$(git diff $1 $2 --shortstat); b=$(git diff $3 HEAD --shortstat); echo "reviewed:$a"; echo "now:     $b"
git diff $1 $2 -- . ':!docs/decisions.md' ':!kit' | grep -E '^[+-]' | grep -vE '^(\+\+\+|---)' | sort | md5sum; git diff $3 HEAD -- . ':!docs/decisions.md' ':!kit' | grep -E '^[+-]' | grep -vE '^(\+\+\+|---)' | sort | md5sum
bash $S/prepush.sh 2>&1 | grep -E 'FAIL|ERROR|stale' | head; python3 scripts/check_pr_change.py --base $3 --branch $5 | tail -2; echo "TIP $(git rev-parse HEAD)"
