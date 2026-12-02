#!/bin/bash
# regen.sh "T1 T2 ..." : regenerate prompts for touched tasks only, keep their context_pct, restore others
TOUCH="$1"
cp kit/tasks.json /tmp/claude-0/regen_applied.json
python3 scripts/gen_prompts.py >/dev/null
cp kit/tasks.json /tmp/claude-0/regen_gen.json
python3 - "$TOUCH" <<'EOF'
import json,sys,subprocess,os
touch=set(sys.argv[1].split())
a=json.load(open('/tmp/claude-0/regen_applied.json'));g={t['id']:t for t in json.load(open('/tmp/claude-0/regen_gen.json'))['tasks']}
for t in a['tasks']:
    if t['id'] in touch: t['budget']['context_pct']=g[t['id']]['budget']['context_pct']
open('kit/tasks.json','w').write(json.dumps(a,indent=1,ensure_ascii=True)+'\n')
ch=subprocess.run(['git','diff','--name-only','--','kit/prompts'],capture_output=True,text=True).stdout.split()
rest=[p for p in ch if os.path.basename(p)[:-3] not in touch]
if rest: subprocess.run(['git','checkout','--']+rest,check=True)
print('restored',len(rest))
EOF
python3 scripts/check_plan_lock.py --write >/dev/null
python3 scripts/validate_tasks.py | grep -E "ERROR|^Errors"
python3 scripts/trace_spec.py | tail -1
python3 scripts/gen_prompts.py --check 2>&1 | grep -E "ERROR|checked"
python3 scripts/check_code_docs.py | tail -3
python3 scripts/pii_scan.py --root . | tail -1
