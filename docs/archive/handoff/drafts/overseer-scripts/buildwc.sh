#!/bin/bash
# run in a plan worktree whose HEAD has D-6334; applies PLAN-WEBCHAT-FINAL as D-6342
set -e
S=docs/handoff/drafts/overseer-scripts; I=docs/handoff/drafts/PLAN-WEBCHAT-FINAL
python3 - <<'PY'
import json
I='docs/handoff/drafts/PLAN-WEBCHAT-FINAL/'
n=json.load(open(I+'PLAN-WEBCHAT-final-new-tasks.json'))
order=['T975','T976','T980','T977','T978','T981']
by={t['id']:t for t in n}
json.dump([by[i] for i in order]+[by['T979']],open('/tmp/claude-0/wc_new.json','w'))
PY
TOUCH=$(python3 $S/applyjson.py $I/PLAN-WEBCHAT-final-edits.json /tmp/claude-0/wc_new.json)
python3 - <<'PY'
import json
I='docs/handoff/drafts/PLAN-WEBCHAT-FINAL/'
r=json.load(open(I+'PLAN-WEBCHAT-final-renumber.json'))
T=json.load(open('kit/tasks.json'));by={t['id']:t for t in T['tasks']}
for x in r:
    t=by[x['id']]
    if x['old']!=x['new']:
        i=t['owns'].index(x['old']); t['owns'][i]=x['new']
    a=x.get('acceptance_append')
    if a and a not in t['acceptance']: t['acceptance']=t['acceptance'].rstrip()+' '+a
    for d in x.get('decisions_add',[]):
        if d not in t['decisions']: t['decisions'].append(d)
ra=by['T981']['review_areas']
if 'money' not in ra: ra.append('money')
open('kit/tasks.json','w').write(json.dumps(T,indent=1,ensure_ascii=True)+'\n')
PY
R=$(python3 -c "import json;print(' '.join(x['id'] for x in json.load(open('$I/PLAN-WEBCHAT-final-renumber.json'))))")
python3 -c "
p='docs/decisions.md';s=open(p).read().rstrip('\n')+'\n'+open('$I/D-6342.md').read().strip()+'\n';open(p,'w').write(s)"
mkdir -p docs/handoff/drafts/PLAN-WEBCHAT docs/handoff/drafts/PLAN-WEBCHAT-FINAL docs/handoff/drafts/TESTS-OWNER
true # PLAN-WEBCHAT inputs already filed
true
true # TESTS-OWNER already filed by the 2026-12-02-0120 hand-off
true
echo "$TOUCH $R" > /tmp/claude-0/wc_touch.txt
bash $S/regen.sh "$TOUCH $R"
