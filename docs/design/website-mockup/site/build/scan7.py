"""Runs the repo's three copy checks (check_copy.py, check_ai_smell.py, the wording scan) on every English line
in build/src/copy.py, plus a local scan for the words this round bans. Lines marked FIXED are checked for words only.
Needs a scratch copy of the repo's scripts in build/_scan (not shipped)."""
import re,subprocess,sys,os
from pathlib import Path
H=Path(__file__).parent; R=Path('/home/claude/askhava'); S=H/'_scan'
src=(H/'src/copy.py').read_text()
import importlib.util
spec=importlib.util.spec_from_file_location('c',H/'src/copy.py'); C=importlib.util.module_from_spec(spec); spec.loader.exec_module(C)
fixed=set(re.findall(r"^'([\w.]+)':.*# .*FIXED",src.split('ES={')[0],re.M))
strip=lambda s:re.sub(r'<[^>]+>','',s).replace('’',"'")
skip=lambda k:k.startswith(('meta.','about.title','about.desc','hw.title','hw.desc','bz.title','bz.desc','chip.','hw.row','hw.card','hw.alt','bz.c','bz.t','bz.fc','more','biz.more','qn.','st.also','see.','ab.e1','ab.src','ftr.base','sc.','svc.','priv.c','priv.name','priv.mobile','priv.addr','priv.job','nav.','ftr.h','ab.f','fee.','jc.','q.d','lang.','menu','skip','hdr.home'))
blocks=[]
for k,v in C.EN.items():
    if skip(k): continue
    aud='business' if k.startswith(('biz.','bz.','ab.b','ab.d2')) else 'homeowner'
    blocks.append((k,aud+(', fixed' if k in fixed else ''),strip(v).replace('{name}','Sample Co.')))
text="# Site copy\n\n"+"\n".join(f"## R7 · {k} ({a})\n> {t}\n" for k,a,t in blocks)
(S/'docs/copy/site-copy.md').write_text(text)
print(len(blocks),'blocks')
for cmd in (["python3","scripts/check_copy.py","--root","."],["python3","scripts/check_ai_smell.py","--root",".","docs/copy/site-copy.md"]):
    p=subprocess.run(cmd,cwd=S,capture_output=True,text=True); print("$"," ".join(cmd[1:]),"->",p.returncode); print((p.stdout+p.stderr).strip()[-2500:])
sys.path[:0]=[str(R/'scripts'),str(R/'tests/docs')]
import test_wording_scan as t
bad=0
for k,v in C.EN.items():
    f=t.scan(strip(v),'docs/copy/business-scratch.md' if k.startswith(('biz.','bz.','ab.b','ab.d2')) else 'docs/copy/scratch.md')
    if f: bad+=1; print('WORDING',k,'->',f)
print('wording scan hits:',bad,'of',len(C.EN))
BAN=r"\b(vetted|best|trusted|guarantee\w*|match\w*|connect\w*|leads?|partners?|our pros|book\w*|commission|rank(ed|ing)s?|havasu|desert|lake|palm|bridge)\b|—"
BAN_ES=r"\b(verificad\w+|mejor(es)?|confiable\w*|garant\w+|emparej\w+|conect\w+|prospectos?|clientes potenciales|socios?|comisi[oó]n|nuestros profesionales|nuestra red|reserv\w+|agend\w+)\b|—"
for name,d,rx in (('EN',C.EN,BAN),('ES',C.ES,BAN_ES+'|'+r"\b(havasu|desierto|lago|palma|puente)\b")):
    for k,v in d.items():
        m=re.search(rx,strip(v),re.I)
        if m: print('BANNED?',name,k,'->',m.group(0),'|',strip(v)[:90])
