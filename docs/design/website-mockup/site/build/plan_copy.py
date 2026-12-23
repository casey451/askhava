"""Prints the final copy by section, both languages, as Markdown tables for PLAN.md (taken from build/src/copy.py)."""
import re,importlib.util,os
H=os.path.dirname(os.path.abspath(__file__))
spec=importlib.util.spec_from_file_location('c',H+'/src/copy.py'); C=importlib.util.module_from_spec(spec); spec.loader.exec_module(C)
src=open(H+'/src/copy.py').read().split('ES={')[0]
fixed={k:re.sub(r'.*FIXED,?\s*','',c).strip() for k,c in re.findall(r"^'([\w.]+)':.*# (.*FIXED.*)$",src,re.M)}
strip=lambda s:re.sub(r'<[^>]+>','',s).replace('|','/')
SEC=[('Page titles and descriptions',('meta.','about.title','about.desc','hw.title','hw.desc','bz.title','bz.desc')),('Header, menu, footer',('skip','nav.','menu','lang.','hdr.','ftr.','soon')),
('Home 1. First screen',('hero.',)),('Home 1. ZIP check and its three states',('zip.','open.','job.','wait.','mock')),('Home 1. The story on the home',('stage.','st.','sc.','chip.','eg.','fx.','see.','qn.','q.')),
('Home 2. How it works, three lines',('how.','more')),('Home 3. Services',('svc.',)),('Home 4. What stays private',('priv.',)),
('Home 5. The name',('name.',)),('Home 6. For businesses',('biz.','fee.')),('Home 7. Close, 911 line',('close.','who.')),('How it works page',('hw.','jc.')),('For businesses page',('bz.',)),
('About 1. Who we are',('ab.k','ab.h1','ab.lede','ab.why','ab.f')),('About 2. Mission',('ab.mk','ab.m')),('About 3. What it means for each side',('ab.sides','ab.hk','ab.hh','ab.hp','ab.bk','ab.bh','ab.bp')),
('About 4. The name',('ab.nk','ab.nh','ab.e','ab.np','ab.alt','ab.src')),('About 5. Rules that do not bend',('ab.r',)),('About 6. Where it is open, who runs it',('ab.w',)),('About 7. Two doors',('ab.d',))]
done=set()
for title,pre in SEC:
    keys=[k for k in C.EN if k not in done and (k in pre or any(k.startswith(p) and p.endswith(('.','e','r','w','d','f','k')) for p in pre) or k in pre)]
    keys=[k for k in C.EN if k not in done and any(k==p or k.startswith(p) for p in pre)]
    if not keys: continue
    print(f'\n**{title}**\n\n| English | Spanish (draft, needs native review) | Fixed by |\n|---|---|---|')
    for k in keys: done.add(k); print(f'| {strip(C.EN[k])} | {strip(C.ES[k])} | {fixed.get(k,"")} |')
left=[k for k in C.EN if k not in done]
assert not left,left
