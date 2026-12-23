import sys
from playwright.sync_api import sync_playwright
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    for page,w,h,cpu in (('index.html',390,844,4),('index.es.html',390,844,4),('index.html',1440,900,1),('business.html',390,844,4)):
        ctx=b.new_context(viewport={'width':w,'height':h}); pg=ctx.new_page(); cdp=ctx.new_cdp_session(pg); cdp.send('Network.enable'); cdp.send('Network.setCacheDisabled',{'cacheDisabled':True})
        cdp.send('Network.emulateNetworkConditions',{'offline':False,'downloadThroughput':1600*1024/8,'uploadThroughput':750*1024/8,'latency':150})
        if cpu>1: cdp.send('Emulation.setCPUThrottlingRate',{'rate':cpu})
        pg.add_init_script("window.__s=[];new PerformanceObserver(l=>{for(const e of l.getEntries())__s.push([Math.round(e.startTime),+e.value.toFixed(4),e.sources.map(s=>(s.node&&(s.node.nodeName+'.'+(s.node.className||'')+'#'+(s.node.id||'')))+' '+JSON.stringify([s.previousRect.y,s.currentRect.y,s.previousRect.height,s.currentRect.height].map(Math.round))).slice(0,4)])}).observe({type:'layout-shift',buffered:true})")
        pg.goto(f'http://127.0.0.1:8771/{page}',wait_until='load'); pg.wait_for_timeout(3000)
        print(page,w); [print('  ',x) for x in pg.evaluate('__s')]
        ctx.close()
    b.close()
