"""First screen and whole page, as on his phone (360 wide, text 1.17x), film at given moments, plus flows and desktop."""
import sys
from playwright.sync_api import sync_playwright
from PIL import Image
O='shots29/h34-';ES='.es' if '.es' in sys.argv else ''
def big(pg): pg.add_style_tag(content='html{font-size:117%}')
SEEK="s=>new Promise(r=>{const v=document.querySelector('#fm-v');v.pause();v.onseeked=r;v.currentTime=s})"
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required']);errs=[]
    sh=[]
    cx=b.new_context(viewport={'width':360,'height':640},device_scale_factor=2,has_touch=True,is_mobile=True)
    pg=cx.new_page();pg.on('pageerror',lambda e:errs.append(str(e)));pg.goto(f'http://127.0.0.1:8772/index{ES}.html');big(pg);pg.wait_for_timeout(1500)
    def s(n): pg.wait_for_timeout(500);f=O+n+'.png';pg.screenshot(path=f);sh.append(f)
    for t in (13.2,19.8,24.8): pg.evaluate(SEEK,t);pg.evaluate("document.querySelector('#fm-v').play()");s('f%d'%t)
    pg.evaluate(SEEK,51);pg.evaluate("document.querySelector('#fm-v').play()");pg.wait_for_timeout(1800);s('end')
    pg.click('#ask .btn');s('err')
    pg.fill('#job','');pg.type('#job','La puerta del garaje no abre' if not ES else 'The garage door will not open and it is stuck');s('lang')
    pg.click('.tile[data-svc=yard]');pg.wait_for_timeout(600);s('tile')
    pg.fill('#zip','86403');pg.click('#ask .btn');s('open')
    pg.click('#ask-open [data-ask-change]');pg.fill('#zip','10001');pg.click('#ask .btn');s('wait')
    ims=[Image.open(f).convert('RGB').resize((540,960)) for f in sh];m=Image.new('RGB',(5*550,2*970),'#888')
    for i,im in enumerate(ims):m.paste(im,((i%5)*550,(i//5)*970))
    m.save(O+'flow.jpg')
    pg=cx.new_page();pg.goto(f'http://127.0.0.1:8772/index{ES}.html');big(pg);pg.wait_for_timeout(500);pg.click('#fm-skip',force=True) if 0 else pg.evaluate("document.querySelector('#fm-skip').click()");pg.wait_for_timeout(900)
    H=pg.evaluate('document.documentElement.scrollHeight');print('home height',H,'scrollw',pg.evaluate('document.documentElement.scrollWidth'))
    for y in range(0,H,400):pg.evaluate(f'scrollTo(0,{y})');pg.wait_for_timeout(60)
    pg.evaluate('scrollTo(0,0)');pg.wait_for_timeout(200);pg.screenshot(path=O+'full.png',full_page=True)
    im=Image.open(O+'full.png').convert('RGB');k=-(-im.height//1500);m=Image.new('RGB',(k*740,1500),'#888')
    for i in range(k):m.paste(im.crop((0,i*1500,720,min(im.height,(i+1)*1500))),(i*740,0))
    m.save(O+'full.jpg')
    c2=b.new_context(viewport={'width':1440,'height':860});pg=c2.new_page();pg.on('pageerror',lambda e:errs.append(str(e)));pg.goto(f'http://127.0.0.1:8772/index{ES}.html');pg.wait_for_timeout(1200)
    pg.evaluate("document.querySelector('#fm-skip').click()");pg.wait_for_timeout(1000);H=pg.evaluate('document.documentElement.scrollHeight')
    for y in range(0,H,400):pg.evaluate(f'scrollTo(0,{y})');pg.wait_for_timeout(60)
    pg.evaluate('scrollTo(0,0)');pg.wait_for_timeout(200);pg.screenshot(path=O+'desk.png',full_page=True);print('errors',errs)
