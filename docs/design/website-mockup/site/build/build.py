"""Builds the four pages (two pages, two languages) and the three asset files from build/src.
   python3 build/build.py     (run from the site folder)"""
import re,json,os,sys
HERE=os.path.dirname(os.path.abspath(__file__)); SRC=HERE+'/src/'; OUT=HERE+'/../'
sys.path.insert(0,SRC)
import importlib.util
if '--art' in sys.argv:   # bring in whatever hero4 has made since (stills, clips, posters, lengths), then build
    import subprocess; subprocess.run([sys.executable,os.path.dirname(os.path.abspath(__file__))+'/art/encode.py'],check=True)
spec=importlib.util.spec_from_file_location('sitecopy',SRC+'copy.py'); C=importlib.util.module_from_spec(spec); spec.loader.exec_module(C)
COPY={'en':C.EN,'es':C.ES}
rd=lambda f:open(SRC+f,encoding='utf-8').read()
ARR='<svg class="arr" viewBox="0 0 18 12" aria-hidden="true" focusable="false"><path d="M0 6h16M11 1l5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.5"/></svg>'

def css_parts():
    parts={}; name=None
    for line in rd('site.css').split('\n'):
        m=re.match(r'/\*@([\w-]+)\*/',line)
        if m: name=m.group(1); parts[name]=[]; continue
        parts[name].append(line)
    return {k:minify('\n'.join(v)) for k,v in parts.items()}
def minify(s):
    s=re.sub(r'/\*.*?\*/','',s,flags=re.S); s=re.sub(r'\s*\n\s*','',s); s=re.sub(r'\s*([{};,>])\s*',r'\1',s); s=re.sub(r':\s+',':',s); return s.replace(';}','}')
def minjs(s):
    s=re.sub(r'/\*.*?\*/','',s,flags=re.S); s=re.sub(r'(?m)^\s*//.*$','',s); return re.sub(r'\n\s*','\n',s).strip()

def joinery(first=False):
    """The name moment: the timber render, the mark and the word, stacked in one box the shape of the logo.
    About's top (first=True) loads it at once and, once they exist, uses the two new renders: timbers apart over
    timbers joined."""
    logo=open(OUT+'assets/img/laftly-logo-color.svg').read()
    mark,word=re.findall(r'<path fill="#[0-9A-F]+" transform="([^"]+)" d="([^"]+)"',logo)
    vb='viewBox="0 0 382.1 102" aria-hidden="true" focusable="false"'
    load='fetchpriority="high" decoding="async"' if first else 'loading="lazy" decoding="async"'
    def wood(src,cls,w,h): return f'<picture class="{cls}"><source type="image/avif" srcset="{src}.avif"><img src="{src}.webp" width="{w}" height="{h}" alt="" {load}></picture>'
    new=first and os.path.exists(OUT+'assets/hero/timbers-b.avif')
    pics=wood('assets/hero/timbers-b','wood',*_size('timbers-b')) if new else wood('assets/img/joint','wood',960,864)
    if new and os.path.exists(OUT+'assets/hero/timbers-a.avif'): pics+=wood('assets/hero/timbers-a','wood wood0',*_size('timbers-a'))
    return (pics+f'<svg class="mk" {vb}><path fill="#245849" transform="{mark[0]}" d="{mark[1]}"/></svg>'
        +f'<svg class="wm" {vb}><path fill="#1E2926" transform="{word[0]}" d="{word[1]}"/></svg>')

TALE='    <div class="tale" id="tale">\n      <div class="joinery" role="img" aria-label="" data-ta="aria-label=ab.alt"><div class="jn">@joinery!</div></div>\n      <p class="tale-ctl"><span aria-hidden="true" data-t="ab.s0"></span><input type="range" min="0" max="1000" value="1000" data-ta="aria-label=ab.sl"><span aria-hidden="true" data-t="ab.s1"></span></p>\n    </div>\n'
def tale():
    """About's top picture. With the twenty timber pictures in assets/tim it is that sequence (last and first in
    the page, the rest fetched by the script); without them, the single joint render as before."""
    if not os.path.exists(OUT+'assets/tim/24.avif'): return TALE
    def fr(n,cls,load): return (f'<picture class="fr{cls}"><source media="(max-width:699px)" type="image/avif" srcset="assets/tim/{n}.m.avif"><source type="image/avif" srcset="assets/tim/{n}.avif">'
        f'<source media="(max-width:699px)" type="image/webp" srcset="assets/tim/{n}.m.webp"><img src="assets/tim/{n}.webp" width="960" height="864" alt="" {load} decoding="async"></picture>')
    ctl=re.search(r'<p class="tale-ctl">.*?</p>',TALE,re.S).group(0)
    return ('    <div class="tale seqt" id="tale">\n      <div class="seq" role="img" aria-label="" data-ta="aria-label=ab.alt"><div class="seq-w" data-n="25">'
        +fr('24','','fetchpriority="high"')+fr('00',' fr0','')+'</div><img class="mk2" src="assets/img/laftly-mark-evergreen.svg" width="446" height="399" alt=""></div>\n      '+ctl+'\n    </div>\n')

def have():
    return sorted(f[:-5] for f in os.listdir(OUT+'assets/hero') if f.endswith('.avif') or re.match(r'\d\d[a-z]?_.*\.webp$',f))+sorted(f for f in os.listdir(OUT+'assets/hero') if f.endswith('.mp4'))
def scene_ids():
    ids=re.search(r"scenes:\[([^\]]*)\]",rd('boot.js')).group(1).replace("'",'').split(',')
    return [i for i in ids if i+'-a' in have() and i+'-b' in have()]
def scenes():
    return '\n          '.join(f'<button type="button" class="chip" data-scene="{i}" aria-pressed="false" data-ta="aria-label=sc.{i}"><span data-t="chip.{i}"></span></button>' for i in scene_ids())+('\n          <button type="button" class="chip" data-scene="lawn" aria-pressed="false" data-ta="aria-label=sc.lawn"><span data-t="chip.lawn"></span></button>' if "yard:'lawn'" in rd('boot.js') else '')

def _size(n):
    from PIL import Image
    return Image.open(OUT+'assets/hero/'+n+'.avif').size
def _first(names):
    """The first picture of a slot that exists: a new render is listed before the picture it replaces."""
    return next(n for n in names.split('|') if os.path.exists(OUT+'assets/hero/'+n+'.avif'))
def pic(m):
    """@pic(new|old; img attributes; picture class): a <picture> for whichever exists, with its true size."""
    parts=[p.strip() for p in m.group(1).split(';')]+['','']
    n=_first(parts[0]); w,h=_size(n)
    return (f'<picture{" class=%s"%chr(34)+parts[2]+chr(34) if parts[2] else ""}><source type="image/avif" srcset="assets/hero/{n}.avif">'
            f'<img src="assets/hero/{n}.webp" width="{w}" height="{h}" alt="" {parts[1]}></picture>')
def ratio(m):
    w,h=_size(_first(m.group(1))); return '32' if abs(w/h-1.5)<.02 else '54'
def table(m):
    """The privacy card's place in the home: the kitchen-table picture, once it has been rendered."""
    return pic(re.match(r'(.*)',"card; loading=\"lazy\" decoding=\"async\"; ptable")) if os.path.exists(OUT+'assets/hero/card.avif') else ''

def art(f):
    p=HERE+'/art/'+f; return open(p).read().replace(' ','') if os.path.exists(p) else '{}'
def page(name,lang,css):
    s=rd(name+'.html'); c=COPY[lang]
    title=re.search(r'<title>@t\(([\w.]+)\)',s).group(1)
    s=s.replace('@header',rd('header.html').strip().replace('<a class="btn btn-sm hdr-cta" href="index.html#start" data-t="hdr.cta"></a>','<a class="btn btn-sm hdr-cta hdr-biz" href="business-signup.html" data-soon="soon.biz" data-t="biz.go"></a>').replace('<a class="btn menu-cta" href="index.html#start" data-t="zip.go"></a>','<a class="btn menu-cta" href="business-signup.html" data-soon="soon.biz" data-t="biz.go"></a>') if name=='business' else rd('header.html').strip()).replace('@footer',rd('footer.html').strip().replace('data-t="ftr.state"','data-t="bz.ftr"') if name=='business' else rd('footer.html').strip())
    if name=='index': s=s.replace('<footer class="ftr">','<footer class="ftr">\n  <a class="forbiz" href="business.html">@pic(biz; loading="lazy" decoding="async")<span><b data-t="home.biz"></b><span class="fb-go"><span data-t="home.biz2"></span> @arr</span></span></a>')
    s=re.sub(r'@pic\(([^)]*)\)',pic,s); s=re.sub(r'@first\(([^)]*)\)',lambda m:_first(m.group(1)),s); s=re.sub(r'@r\(([^)]*)\)',ratio,s); s=re.sub(r'@table',table,s)
    s=s.replace('@tale',tale()).replace('@joinery!',joinery(True)).replace('@joinery',joinery()).replace('@scenes',scenes()).replace('@arr',ARR)
    s=s.replace('@lead',re.search(r"lead:'(\w+)'",rd('boot.js')).group(1))
    # one timber moment a page: once the film has its closing piece, the name section keeps its two timbers still
    if name=='index' and '15_ending_site.mp4' in have(): s=s.replace('id="name" data-go ','id="name" ')
    s=re.sub(r'@css\(([\w,-]+)\)',lambda m:''.join(css[k] for k in m.group(1).split(',')),s)
    s=s.replace(f'hreflang="{lang}" lang="{lang}"',f'hreflang="{lang}" lang="{lang}" aria-current="true"')
    s=s.replace('@lang',lang).replace('@en',name+'.html').replace('@es',name+'.es.html')
    s=re.sub(r'@t\(([\w.]+)\)',lambda m:re.sub(r'<[^>]+>','',c[m.group(1)]).replace('"','&quot;'),s)
    used=set(re.findall(r'data-t="([\w.]+)"',s))|{p.split('=')[1] for a in re.findall(r'data-ta="([^"]+)"',s) for p in a.split(' ')}
    # fill every element from the copy file
    s=re.sub(r'(<[a-z0-9]+\b[^>]*\bdata-t="([\w.]+)"[^>]*>)(</)',lambda m:m.group(1)+c[m.group(2)]+m.group(3),s)
    # the lead job's words are in the page before any script runs
    lead=re.search(r"lead:'(\w+)'",rd('boot.js')).group(1); names=c['qn.'+lead].split('|')
    for pat,val in ((r'( id="ov-msg">)(</)',c['eg.'+lead]),(r'( data-qn="0">)(</)',names[0]),(r'( data-qn="1">)(</)',names[1]),(r'( data-qn="2">)(</)',names[2])):
        s=re.sub(pat,lambda m:m.group(1)+val+m.group(2),s)
    def attrs(m):
        tag=m.group(0)
        for p in m.group(1).split(' '):
            a,k=p.split('='); v=c[k].replace('"','&quot;')
            tag=re.sub(r'\s%s="[^"]*"'%a,'',tag) if re.search(r'\s%s="'%a,tag) else tag
            tag=tag[:-1]+f' {a}="{v}">'
        return tag
    s=re.sub(r'<[a-z0-9]+\b[^>]*\bdata-ta="([^"]+)"[^>]*>',attrs,s)
    js_keys={k for k in c if re.match(r'(zip\.err|ask\.err|ask\.pick|ask\.hint|ask\.hcl|svc\.|wait\.err|mock|soon|st\.|sc\.|eg\.|fx\.|see\.|qn\.|film\.(?:pause|play|snd|mute)|calc\.say)',k)} if name=='index' else {'zip.err','wait.err','mock','soon','soon.biz','calc.say','calc.saym','qn.'+re.search(r"lead:'(\w+)'",rd('boot.js')).group(1)}
    keep=used|js_keys|{title}
    # every message a button can ask for must travel with the page (an empty one reached the preview once)
    need=set(re.findall(r'data-soon="([\w.]+)"',s))|(set(re.findall(r"\bt\((?:\w+\?)?'([\w.]+)'(?=[):])",rd('home.js'))) if name=='index' else set())
    assert need<=js_keys,(name,need-js_keys)
    # the page's own language is already in its HTML: only the words the scripts use travel twice (boot.js reads the rest back from the page)
    data={l:{k:v for k,v in COPY[l].items() if k in (js_keys|{title} if l==lang else keep)} for l in COPY}; data['_page']={'lang':lang,'title':title}
    blob=json.dumps(data,ensure_ascii=False,separators=(',',':')).replace('</','<\\/')
    s=s.replace('@copy',blob).replace('@boot',minjs(rd('boot.js')).replace('@have',json.dumps(have(),separators=(',',':'))).replace('@cues',(open(HERE+'/art/clips.cue.json').read().replace(' ','') if os.path.exists(HERE+'/art/clips.cue.json') else '{}')).replace('@secs',(open(HERE+'/art/clips.json').read().replace(' ','') if os.path.exists(HERE+'/art/clips.json') else '{}')).replace('@cams',art('clips.cam.json')).replace('@story',art('clips.story.json')).replace('@spots',open(HERE+'/art/spots.json').read().replace(' ','')))
    if lang=='es':   # Spanish pages link to Spanish pages; only the EN switch and the alternates point back
        s=re.sub(r'href="(%s)\.html'%'|'.join(PAGES),r'href="\1.es.html',s)
        s=re.sub(r'(hreflang="(?:en|x-default)" href=")([\w-]+)\.es\.html',r'\1\2.html',s)
        s=re.sub(r'(<a href=")([\w-]+)\.es\.html(" hreflang="en")',r'\1\2.html\3',s)
    missing=re.findall(r'@\w+',re.sub(r'@(media|font-face|keyframes|supports)','',s.split('<script type="application/json"')[0]))
    assert not missing,missing
    fn=name+('' if lang=='en' else '.es')+'.html'
    open(OUT+fn,'w',encoding='utf-8').write(s); return fn,len(s.encode())

# page: (styles inside the page, the stylesheet for the rest of it)
PAGES={'index':(('base','home-top'),'home'),'about':(('base','about-top'),'about'),'business':(('base','page-top'),'pages'),'how-it-works':(('base','page-top'),'pages')}
css=css_parts()
fix=lambda s:s.replace('url(assets/','url(')
for sheet in sorted({v[1] for v in PAGES.values()}): open(OUT+'assets/'+sheet+'.css','w').write(fix(css['below']+css[sheet]))
for f in ('site.js','home.js'): open(OUT+'assets/'+f,'w').write(minjs(rd(f)))
for n,(inline,sheet) in PAGES.items():
    if not os.path.exists(SRC+n+'.html'): continue
    for l in ('en','es'): print(*page(n,l,{k:css[k] for k in css}))
for f in sorted(os.listdir(OUT+'assets')):
    if f.endswith(('.css','.js')): print(f,os.path.getsize(OUT+'assets/'+f))
