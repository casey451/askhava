import sys
from playwright.sync_api import sync_playwright
cpu=int(sys.argv[1]) if len(sys.argv)>1 else 4
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    for w,h in ((1440,900),(390,844)):
        ctx=b.new_context(viewport={'width':w,'height':h},device_scale_factor=2 if w<500 else 1); pg=ctx.new_page(); cdp=ctx.new_cdp_session(pg)
        pg.add_init_script("window.__e=[];new PerformanceObserver(l=>{for(const e of l.getEntries())__e.push([e.name,Math.round(e.duration),Math.round(e.processingStart-e.startTime),Math.round(e.processingEnd-e.processingStart),(e.target&&(e.target.id||e.target.className||e.target.nodeName))||''])}).observe({type:'event',durationThreshold:16})")
        pg.goto('http://127.0.0.1:8771/index.html',wait_until='load'); pg.wait_for_timeout(1200)
        cdp.send('Emulation.setCPUThrottlingRate',{'rate':cpu})
        acts=[('scene heater',lambda:pg.click('#st-chips [data-scene=heater]')),('scene garage',lambda:pg.click('#st-chips [data-scene=garage]')),('next beat',lambda:pg.click('#st-next')),('pause',lambda:pg.click('#st-pause')),
              ('to ES',lambda:pg.click('.lang a[hreflang=es]')),('to EN',lambda:pg.click('.lang a[hreflang=en]')),
              ('type zip',lambda:pg.type('#zip','86403',delay=70)),('enter zip',lambda:pg.keyboard.press('Enter')),('chip plumbing',lambda:pg.click('[data-svc=plumbing]')),('type job',lambda:pg.type('#job',' and the garage',delay=70)),
              ('service view',lambda:(pg.evaluate("document.querySelector('#svc-list').scrollIntoView({block:'center'})"),pg.wait_for_timeout(1500),pg.evaluate('__e=[]'),pg.click('.svc-b[data-view=ac]'))),('service view 2',lambda:pg.click('.svc-b[data-view=home]'))]
        worst=0
        for name,f in acts:
            pg.evaluate('__e=[]'); f(); pg.wait_for_timeout(700)
            ev=[e for e in pg.evaluate('__e') if e[0] in('pointerdown','pointerup','click','keydown','keyup','input','keypress')]
            m=max(ev,key=lambda e:e[1]) if ev else None; worst=max(worst,m[1] if m else 0)
            print(f'  {w} x{cpu} {name:14} slowest {m}')
        print(w,'cpu x',cpu,'WORST',worst); ctx.close()
    b.close()
