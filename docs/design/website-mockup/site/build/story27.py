"""Plays the home story at full speed and logs each change of beat, caption, clip and tick count; saves a frame
0.9 s after each change. Usage: story27.py <width> <height> <page> [shots]"""
import sys,time
from playwright.sync_api import sync_playwright
w,h,page=int(sys.argv[1]),int(sys.argv[2]),sys.argv[3];shots=len(sys.argv)>4
OUT='/tmp/claude-0/s/471770139541/scratchpad/shots27/'
JS="""(()=>{const bx=document.querySelector('.stage'),v=document.querySelector('.stage-pic video');
 return [bx.dataset.beat||'',document.querySelector('#st-cap').textContent,v&&!v.hidden?(v.currentSrc||'').split('/').pop():'',[...document.querySelectorAll('#st-chips .chip.ok')].length,v?v.videoWidth:0]})()"""
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required'])
    pg=b.new_context(viewport={'width':w,'height':h},device_scale_factor=2 if w<500 else 1).new_page()
    errs=[];pg.on('pageerror',lambda e:errs.append(str(e)))
    pg.goto('http://127.0.0.1:8771/'+page);t0=time.time();last=None;due=[];n=0;end=0
    while time.time()-t0<80:
        s=pg.evaluate(JS);k=tuple(s[:4]);now=time.time()-t0
        if k!=last:
            print(f'{now:5.1f}s',s,flush=True);last=k
            if shots and s[2]:due.append((now+.9,f'{n:02d}-{s[0]}'));n+=1
            if s[0]=='home' and not end:end=now
        if due and now>=due[0][0]:pg.screenshot(path=f'{OUT}st{w}-{due[0][1]}.png',clip={'x':0,'y':0,'width':w,'height':h});due.pop(0)
        if end and now>end+6:break
        time.sleep(.08)
    pg.screenshot(path=f'{OUT}st{w}-end-{page}.png');print('errors',errs)
    b.close()
