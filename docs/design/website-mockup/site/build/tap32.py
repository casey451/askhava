"""The film's buttons: hidden while it plays, up on a tap, gone after three seconds, kept while paused."""
from playwright.sync_api import sync_playwright
O='/tmp/claude-0/s/471770139541/scratchpad/shots29/t'
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    cx=b.new_context(viewport={'width':384,'height':740},is_mobile=True,has_touch=True,device_scale_factor=2);pg=cx.new_page();er=[];pg.on('pageerror',lambda e:er.append(str(e)))
    pg.goto('http://127.0.0.1:8772/index.html');pg.wait_for_timeout(1500)
    op=lambda:pg.evaluate("[getComputedStyle(document.querySelector('.fm-ctl')).opacity,document.querySelector('#fm-v').paused,document.querySelector('#film').dataset.f]")
    seek=lambda t:pg.evaluate("s=>new Promise(r=>{const v=document.querySelector('#fm-v');v.onseeked=r;v.currentTime=s})",t)
    print('playing',op());pg.touchscreen.tap(150,250);pg.wait_for_timeout(500);print('tap',op())
    pg.wait_for_timeout(3200);print('3 s later',op());pg.touchscreen.tap(150,250);pg.wait_for_timeout(400);pg.touchscreen.tap(150,250);pg.wait_for_timeout(400);print('tap twice',op())
    pg.touchscreen.tap(150,250);pg.wait_for_timeout(300);pg.tap('#fm-play');pg.wait_for_timeout(3600);print('paused stays',op());pg.tap('#fm-play');pg.wait_for_timeout(3700);print('resumed, gone',op())
    seek(21.9);pg.wait_for_timeout(900);pg.screenshot(path=O+'0.png');pg.touchscreen.tap(150,200);pg.wait_for_timeout(350);pg.screenshot(path=O+'1.png')
    seek(13);pg.wait_for_timeout(3600);pg.screenshot(path=O+'2.png');seek(46.3);pg.wait_for_timeout(1900);pg.screenshot(path=O+'3.png');pg.wait_for_timeout(1500);print('end',op(),er);pg.screenshot(path=O+'4.png')
    pg=b.new_page(viewport={'width':1440,'height':800});pg.goto('http://127.0.0.1:8772/index.html');pg.wait_for_timeout(1500);print('desktop',op());pg.mouse.move(400,300);pg.mouse.move(420,320);pg.wait_for_timeout(400);print('mouse',op());pg.wait_for_timeout(3300);print('still',op())
    for _ in range(30):
        pg.keyboard.press('Tab')
        if pg.evaluate("document.activeElement.id")=='fm-play':break
    pg.wait_for_timeout(3500);print('keyboard',op())
