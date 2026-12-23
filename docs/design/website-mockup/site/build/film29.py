from playwright.sync_api import sync_playwright
def show(pg):
    pg.mouse.move(150,200);pg.mouse.move(160,210);pg.wait_for_timeout(450)
Q="document.querySelector('%s')"
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    for w,h in((1440,800),(390,844)):
        cx=b.new_context(viewport={'width':w,'height':h});pg=cx.new_page();errs=[];pg.on('pageerror',lambda e:errs.append(str(e)))
        pg.add_init_script("window.cls=0;new PerformanceObserver(l=>l.getEntries().forEach(e=>{if(!e.hadRecentInput)cls+=e.value})).observe({type:'layout-shift',buffered:true});new PerformanceObserver(l=>l.getEntries().forEach(e=>window.lcp=e.startTime)).observe({type:'largest-contentful-paint',buffered:true})")
        reqs=[];pg.on('response',lambda r:reqs.append((r.url.split('/')[-1],r.headers.get('content-length'))))
        pg.goto('http://127.0.0.1:8772/index.html');pg.wait_for_timeout(2500)
        st=lambda:pg.evaluate("(()=>{const v=document.querySelector('#fm-v'),f=document.querySelector('#film');return [f.dataset.f,f.className,v.paused,v.muted,+v.currentTime.toFixed(1),document.activeElement.id]})()")
        print(w,'auto',st()); show(pg);pg.click('#fm-play');print('pause',st(),pg.get_attribute('#fm-play','aria-label'))
        show(pg);pg.click('#fm-play');pg.wait_for_timeout(300);show(pg);pg.click('#fm-snd');print('sound',st(),pg.get_attribute('#fm-snd','aria-label'))
        pg.evaluate('scrollTo(0,2500)');pg.wait_for_timeout(500);print('away',st());pg.evaluate('scrollTo(0,0)');pg.wait_for_timeout(500);print('back',st())
        pg.click('.lang a[hreflang=es]');pg.wait_for_timeout(300);print(pg.inner_text('#fm-skip'),pg.get_attribute('#fm-snd','aria-label'));pg.click('.lang a[hreflang=en]')
        pg.wait_for_timeout(200);show(pg);pg.click('#fm-skip');pg.wait_for_timeout(500);print('skip',st());pg.click('#fm-again');pg.wait_for_timeout(900);print('again',st())
        pg.fill('#zip','12');pg.click('#zip-form button');print('bad zip',pg.inner_text('#zip-err'));pg.fill('#zip','86403');pg.press('#zip','Enter');pg.wait_for_timeout(200);print('zip',st());pg.click('#svc-chips [data-svc=garage]');print(pg.get_attribute('#job','placeholder'))
        print('errors',errs,'cls',pg.evaluate('cls'),'lcp',pg.evaluate('lcp'));print([r for r in reqs if 'film' in r[0] or 'first' in r[0] or 'last' in r[0]])
        cx.close()
