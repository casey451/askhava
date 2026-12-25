from playwright.sync_api import sync_playwright
pw=open('password').read().strip();U='http://localhost:8790/askhava/'
with sync_playwright() as p:
    b=p.chromium.launch(args=['--autoplay-policy=no-user-gesture-required'])
    c=b.new_context(viewport={'width':390,'height':844},device_scale_factor=2,is_mobile=True,has_touch=True);g=c.new_page();er=[];g.on('pageerror',lambda e:er.append(str(e)));bad=[];g.on('response',lambda r:bad.append((r.status,r.url)) if r.status>=400 else None)
    g.goto(U);g.wait_for_timeout(600);g.screenshot(path='g1.png')
    g.goto(U+'site/about.html');print('no key, inner page ->',g.locator('#h').inner_text(),g.url)
    g.fill('#p','wrong-guess-1234');g.click('#b');g.wait_for_selector('text=isn’t right');print('wrong: refused')
    g.fill('#p',' '+pw.replace('-',' ').title()+' ');g.click('#b');g.wait_for_url('**/site/index.html',timeout=20000);g.wait_for_timeout(6000)
    print('in:',g.title(),g.evaluate("(()=>{let v=document.querySelector('video');return [v.currentTime,v.readyState,v.videoWidth,v.error&&v.error.message]})()"))
    g.screenshot(path='g2.png');print(g.evaluate("(async()=>{let v=document.querySelector('video');v.currentTime=37;await new Promise(r=>setTimeout(r,1500));return [v.currentTime,v.readyState]})()"))
    g.goto(U+'site/business.es.html');print(g.title(), g.evaluate("[...document.images].filter(i=>i.complete&&!i.naturalWidth).length"))
    g.goto(U+'site/about.html');g.wait_for_timeout(1500);print(g.title())
    g.goto(U+'site/nothing.html');g.wait_for_timeout(800);print('unknown ->',g.url)
    g.close();g=c.new_page();g.goto(U);g.wait_for_url('**/site/index.html');print('returning visitor goes straight in')
    print('errors',er,[x for x in bad if 'about.html' not in x[1]][:5])
    d=b.new_context(viewport={'width':1366,'height':768},locale='es-MX').new_page();d.goto(U);d.wait_for_timeout(500);d.screenshot(path='g3.png')
    d.fill('#p',pw);d.keyboard.press('Enter');d.wait_for_url('**/site/index.es.html');d.wait_for_timeout(3000);d.screenshot(path='g4.png')
