from playwright.sync_api import sync_playwright
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required'])
    pg=b.new_context(viewport={'width':390,'height':844},device_scale_factor=2).new_page()
    pg.add_init_script("window.__s=[];new PerformanceObserver(l=>{for(const e of l.getEntries())if(!e.hadRecentInput)__s.push([Math.round(e.startTime),e.value.toFixed(4),scrollY,(e.sources||[]).map(s=>s.node&&(s.node.nodeName+'.'+(s.node.className||'')+'#'+(s.node.id||''))+' '+JSON.stringify([s.previousRect.y,s.previousRect.height,s.currentRect.y,s.currentRect.height])).slice(0,3)])}).observe({type:'layout-shift',buffered:true})")
    pg.goto('http://127.0.0.1:8771/index.html',wait_until='load');pg.wait_for_timeout(1500);pg.mouse.move(195,400)
    H=pg.evaluate('document.documentElement.scrollHeight');y=0
    while y<H-844:pg.mouse.wheel(0,110);y+=110;pg.wait_for_timeout(32)
    pg.wait_for_timeout(600)
    for s in pg.evaluate('__s'):print(s)
    b.close()
