"""Ground truth for typing lag: records screencast frames while typing in the job box during a scene change,
and reports how long after each keystroke the box's pixels first changed."""
import sys,base64,io,time
from playwright.sync_api import sync_playwright
from PIL import Image,ImageChops
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    ctx=b.new_context(viewport={'width':1440,'height':900}); pg=ctx.new_page(); cdp=ctx.new_cdp_session(pg)
    pg.goto('http://127.0.0.1:8771/index.html',wait_until='load'); pg.wait_for_timeout(1200)
    cdp.send('Emulation.setCPUThrottlingRate',{'rate':4})
    pg.type('#zip','86403',delay=70); pg.keyboard.press('Enter'); pg.wait_for_timeout(600)
    box=pg.evaluate("(()=>{const r=document.querySelector('#job').getBoundingClientRect();return [r.left,r.top,r.right,r.bottom].map(Math.round)})()")
    frames=[]
    def on(e):
        frames.append((time.time(),e['data']))
        try: cdp.send('Page.screencastFrameAck',{'sessionId':e['sessionId']})
        except Exception: pass
    cdp.on('Page.screencastFrame',on)
    pg.click('[data-svc=plumbing]'); pg.wait_for_timeout(int(sys.argv[1]))
    cdp.send('Page.startScreencast',{'format':'png','everyNthFrame':1}); pg.wait_for_timeout(150)
    pg.focus('#job'); keys=[]
    for ch in ' and more':
        keys.append(time.time()); pg.keyboard.type(ch); pg.wait_for_timeout(70)
    pg.wait_for_timeout(1500); cdp.send('Page.stopScreencast')
    crops=[(t,Image.open(io.BytesIO(base64.b64decode(d))).convert('L').crop(box)) for t,d in frames]
    changes=[crops[i][0] for i in range(1,len(crops)) if ImageChops.difference(crops[i][1],crops[i-1][1]).getbbox()]
    lag=[]
    for k in keys:
        nxt=[c for c in changes if c>=k]; lag.append(round((nxt[0]-k)*1000) if nxt else None)
    print('frames',len(frames),'box changes',len(changes),'ms from key to changed pixels (includes test overhead):',lag)
    b.close()
