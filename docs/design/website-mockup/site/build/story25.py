from playwright.sync_api import sync_playwright
import time
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required'])
    pg=b.new_context(viewport={'width':1440,'height':900}).new_page()
    pg.goto('http://127.0.0.1:8771/index.html');t0=time.time();last=None;seen=0
    while time.time()-t0<75:
        s=pg.evaluate("""(()=>{const x=document.querySelector('.stage')||document.body,bx=document.querySelector('[data-beat]'),v=document.querySelector('.stage-pic video');
          return [bx?bx.dataset.beat:'',document.querySelector('#st-cap').textContent,v&&!v.hidden?(v.currentSrc||'').split('/').pop():'',v?+v.currentTime.toFixed(1):0,[...document.querySelectorAll('#st-chips .chip.ok')].length,bx&&bx.classList.contains('hold')]})()""")
        k=(s[0],s[1],s[2],s[4])
        if k!=last:
            print(f'{time.time()-t0:5.1f}s',s,flush=True);last=k
            if s[0]=='home':seen+=1
            if seen>1:break
        time.sleep(.1)
    b.close()
