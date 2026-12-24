"""recite.py BASE: take kit/ from BASE, then move every "path.rs:N" cite in kit/tasks.json whose file changed since BASE to the line with the same text."""
import re,subprocess,difflib,sys
base=sys.argv[1]; run=lambda *a: subprocess.run(a,capture_output=True,text=True,check=True).stdout
run('git','checkout','-q',base,'--','kit')
changed=set(run('git','diff','--name-only','--diff-filter=MR',base,'--','app','tests','scripts','runner').split())
maps={}
def mp(f):
    if f not in maps:
        old=run('git','show',f'{base}:{f}').split('\n'); new=open(f,encoding='utf-8').read().split('\n'); m={}
        for tag,i1,i2,j1,j2 in difflib.SequenceMatcher(None,old,new,autojunk=False).get_opcodes():
            for k in range(i1,i2): m[k+1]=(j1+k-i1+1,True,old[k]) if tag=='equal' else (min(j1+k-i1,max(j2-1,j1))+1,False,old[k])
        maps[f]=m
    return maps[f]
t=open('kit/tasks.json',encoding='utf-8').read(); moved=[];unsure=[]
def fix(x):
    f,n,tail=x.group(1),int(x.group(2)),x.group(3) or ''
    if f not in changed or n not in mp(f): return x.group(0)
    k,same,text=mp(f)[n]
    if not same: unsure.append((x.group(0),k,text.strip()[:80]))
    if tail:
        e=int(tail[1:]); tail=tail[0]+str(mp(f).get(e,(e,))[0])
    if k!=n: moved.append((x.group(0),k))
    return f'{f}:{k}{tail}'
t=re.sub(r'(?m)(?<=^    ")((?:app|tests|scripts|runner)/[\w./-]+?\.(?:rs|py|ts|html|sql|json)):(\d+)([-–]\d+)?(?=",?$)',fix,t)
open('kit/tasks.json','w',encoding='utf-8').write(t)
print('moved',len(moved)); [print('  unsure',u) for u in unsure]
