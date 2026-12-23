"""Plays the home story at full speed and logs each change of beat, caption, clip, frame and tick count. With a step,
saves a picture every STEP seconds into OUT. Usage: story28.py <width> <height> <page> [step] [seconds]"""
import sys,time,os
from playwright.sync_api import sync_playwright
w,h,page=int(sys.argv[1]),int(sys.argv[2]),sys.argv[3];step=float(sys.argv[4]) if len(sys.argv)>4 else 0;lim=float(sys.argv[5]) if len(sys.argv)>5 else 80
OUT='/tmp/claude-0/s/471770139541/scratchpad/shots28/';os.makedirs(OUT,exist_ok=True)
JS="""(()=>{const bx=document.querySelector('.stage'),v=document.querySelector('.stage-pic video');
 return [bx.dataset.beat||'',document.querySelector('#st-cap').textContent,v&&!v.hidden?(v.currentSrc||'').split('/').pop():'',bx.classList.contains('framed')?'framed':'cut-out',[...document.querySelectorAll('#st-chips .chip.ok')].length]})()"""
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required'])
    pg=b.new_context(viewport={'width':w,'height':h},device_scale_factor=1).new_page()
    errs=[];pg.on('pageerror',lambda e:errs.append(str(e)));pg.on('console',lambda m:errs.append(m.text) if m.type=='error' else None)
    pg.goto('http://127.0.0.1:8771/'+page);t0=time.time();last=None;n=0;end=0;nx=0
    while time.time()-t0<lim:
        s=pg.evaluate(JS);now=time.time()-t0
        if s!=last:
            print(f'{now:5.1f}s',s,flush=True);last=s
            if s[0]=='home' and not end:end=now
        if step and now>=nx:pg.screenshot(path=f'{OUT}f{w}-{n:03d}.jpg',type='jpeg',quality=80);n+=1;nx+=step
        if end and now>end+4:break
        time.sleep(.03)
    print('errors',errs,'shots',n);b.close()
