from playwright.sync_api import sync_playwright
O='/tmp/claude-0/s/471770139541/scratchpad/shots29/k'
Z="z=>{const a=[...document.querySelectorAll('body *')].map(e=>[e,parseFloat(getComputedStyle(e).fontSize)]);a.forEach(([e,f])=>e.style.fontSize=f*z+'px')}"
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required']);i=0
    for w,l,z in((390,'',1),(360,'',1.2),(360,'.es',1),(360,'.es',1.2),(430,'',1.3)):
        pg=b.new_page(viewport={'width':w,'height':700});pg.goto(f'http://127.0.0.1:8772/index{l}.html');pg.wait_for_timeout(1200)
        if z!=1:pg.evaluate(Z,z)
        for t in (22.9,46.5):
            pg.evaluate("s=>new Promise(r=>{const v=document.querySelector('#fm-v');v.pause();v.onseeked=r;v.currentTime=s})",t);pg.evaluate("document.querySelector('#fm-v').play()");pg.wait_for_timeout(700 if t<30 else 1900);pg.screenshot(path=f'{O}{i}.png');i+=1
        pg.close()
    b.close()
