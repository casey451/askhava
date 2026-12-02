"""Generic plan-edit applier. Usage: applyjson.py EDITS.json NEWTASKS.json [extra_deps_json]
Edits keys: id, acceptance_append, goal_replace (obj or list of {old,new}), deps_add, deps_remove,
decisions_add, owns_add, owns_remove, budget {files,lines}. New tasks: stage-6 ones go before T237,
stage-5 ones after the last stage-5 task. Reads HEAD:kit/tasks.json, writes kit/tasks.json, prints touched ids."""
import json, subprocess, sys
e = json.load(open(sys.argv[1])); n = json.load(open(sys.argv[2])) if len(sys.argv) > 2 and sys.argv[2] != '-' else []
extra = json.loads(sys.argv[3]) if len(sys.argv) > 3 else {}
T = json.loads(subprocess.run(['git', 'show', 'HEAD:kit/tasks.json'], capture_output=True, text=True, check=True).stdout)
L = T['tasks']; by = {t['id']: t for t in L}
touched = []
def add(lst, items):
    for i in items:
        if i not in lst: lst.append(i)
for x in e:
    t = by[x['id']]; touched.append(t['id'])
    g = x.get('goal_replace')
    for r in (g if isinstance(g, list) else ([g] if g else [])):
        assert t['goal'].count(r['old']) == 1, (t['id'], r['old'][:80])
        t['goal'] = t['goal'].replace(r['old'], r['new'])
    if x.get('acceptance_append'): t['acceptance'] = t['acceptance'].rstrip() + ' ' + x['acceptance_append']
    add(t['deps'], x.get('deps_add', [])); t['deps'] = [d for d in t['deps'] if d not in x.get('deps_remove', [])]
    add(t['decisions'], x.get('decisions_add', []))
    add(t['owns'], x.get('owns_add', []))
    for o in x.get('owns_remove', []):
        assert o in t['owns'], (t['id'], o); t['owns'].remove(o)
    for k, v in (x.get('budget') or {}).items(): t['budget'][k] = v
for t in n: assert t['id'] not in by, t['id']
s6 = [t for t in n if str(t['stage']) != '5']; s5 = [t for t in n if str(t['stage']) == '5']
if s6:
    k = [t['id'] for t in L].index('T237'); L[k:k] = s6
last5 = max(i for i, t in enumerate(L) if str(t.get('stage')) == '5'); L[last5 + 1:last5 + 1] = s5
by = {t['id']: t for t in L}
for i, ds in extra.items(): add(by[i]['deps'], ds)
touched += [t['id'] for t in n]
open('kit/tasks.json', 'w').write(json.dumps(T, indent=1, ensure_ascii=True) + '\n')
print(' '.join(dict.fromkeys(touched)))
