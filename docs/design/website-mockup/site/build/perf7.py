"""First-view weight, FCP, LCP, CLS, long tasks during load; then long frames and long tasks while scrolling,
with the CPU slowed 4 and 6 times (taps and keys: inp7.py). Local server, no compression, cache off."""
import sys,json
from playwright.sync_api import sync_playwright
OBS="""()=>{window.__m={lcp:0,el:'',cls:0,long:[],inp:[]};
new PerformanceObserver(l=>{for(const e of l.getEntries()){__m.lcp=e.startTime;__m.el=(e.element&&(e.element.tagName+'.'+e.element.className))||''}}).observe({type:'largest-contentful-paint',buffered:true});
new PerformanceObserver(l=>{for(const e of l.getEntries())if(!e.hadRecentInput)__m.cls+=e.value}).observe({type:'layout-shift',buffered:true});
new PerformanceObserver(l=>{for(const e of l.getEntries())__m.long.push(Math.round(e.duration))}).observe({type:'longtask',buffered:true});
new PerformanceObserver(l=>{for(const e of l.getEntries())__m.inp.push([e.name,Math.round(e.duration)])}).observe({type:'event',durationThreshold:16,buffered:true});}"""
FR="""()=>{window.__f=[];let last=performance.now();(function t(n){__f.push(n-last);last=n;window.__raf=requestAnimationFrame(t)})(last)}"""
NETS={'broadband':None,'slow 4G':(1600*1024/8,750*1024/8,150)}
def run(b,page,name,w,h,net,cpu):
    ctx=b.new_context(viewport={'width':w,'height':h},device_scale_factor=2 if w<500 else 1,has_touch=w<500)
    pg=ctx.new_page(); cdp=ctx.new_cdp_session(pg); cdp.send('Network.enable'); cdp.send('Network.setCacheDisabled',{'cacheDisabled':True})
    if NETS[net]: t=NETS[net]; cdp.send('Network.emulateNetworkConditions',{'offline':False,'downloadThroughput':t[0],'uploadThroughput':t[1],'latency':t[2]})
    if cpu>1: cdp.send('Emulation.setCPUThrottlingRate',{'rate':cpu})
    sizes={}; urls={}
    cdp.on('Network.loadingFinished',lambda e: sizes.__setitem__(e['requestId'],e.get('encodedDataLength',0)))
    cdp.on('Network.requestWillBeSent',lambda e: urls.__setitem__(e['requestId'],e['request']['url']))
    pg.add_init_script('('+OBS+')()')
    pg.goto(f'http://127.0.0.1:8771/{page}',wait_until='load'); first=sum(sizes.values()); nreq=len(sizes)
    pg.wait_for_timeout(5000 if NETS[net] else 2500)
    m=pg.evaluate('__m'); fcp=pg.evaluate("(performance.getEntriesByName('first-contentful-paint')[0]||{}).startTime||0")
    ext=[u for u in urls.values() if '127.0.0.1' not in u and not u.startswith('data:')]
    print(f"{page:14} {name:8} {net:9} cpu x{cpu} | first view {first/1024:6.1f} KB in {nreq} req, after idle {sum(sizes.values())/1024:6.1f} KB | FCP {fcp:5.0f} LCP {m['lcp']:5.0f} ({m['el'][:22]}) CLS {m['cls']:.4f} | long tasks in load {m['long']} | third-party {len(ext)}")
    ctx.close()
def scroll(b,page,name,w,h,cpu):
    ctx=b.new_context(viewport={'width':w,'height':h},device_scale_factor=2 if w<500 else 1)
    pg=ctx.new_page(); cdp=ctx.new_cdp_session(pg); pg.add_init_script('('+OBS+')()')
    pg.goto(f'http://127.0.0.1:8771/{page}',wait_until='load'); pg.wait_for_timeout(1500)
    cdp.send('Emulation.setCPUThrottlingRate',{'rate':cpu}); pg.evaluate('__m.long=[];__m.cls=0;__m.inp=[]'); pg.evaluate('('+FR+')()')
    H=pg.evaluate('document.documentElement.scrollHeight'); pg.mouse.move(w/2,h/2); y=0
    while y<H-h:
        pg.mouse.wheel(0,110); y+=110; pg.wait_for_timeout(32)
    pg.wait_for_timeout(600)
    f=pg.evaluate('__f'); m=pg.evaluate('__m'); f=f[2:]
    over=lambda t: sum(1 for x in f if x>t)
    print(f"scroll {page:12} {name:8} cpu x{cpu} | frames {len(f)} | worst frame {max(f):.0f} ms | over 34 ms: {over(34)} | over 50 ms: {over(50)} | long tasks {m['long']} | CLS in scroll {m['cls']:.4f}")
    ctx.close()
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    which=sys.argv[1] if len(sys.argv)>1 else 'all'
    if which in('all','load'):
        for page in ('index.html','about.html','index.es.html','how-it-works.html','business.html'):
            for name,w,h in (('desktop',1440,900),('phone',390,844)):
                run(b,page,name,w,h,'broadband',1); run(b,page,name,w,h,'slow 4G',4 if w<500 else 1)
    if which in('all','scroll'):
        for page in ('index.html','about.html','business.html'):
            for name,w,h in (('desktop',1440,900),('phone',390,844)):
                for cpu in (4,6): scroll(b,page,name,w,h,cpu)
    b.close()
