"""Prices against captions with every word enlarged as a phone's text-size setting does; focus with the keyboard; desktop."""
from playwright.sync_api import sync_playwright
from PIL import Image
O='/tmp/claude-0/s/471770139541/scratchpad/shots29/y'
Z="z=>{const a=[...document.querySelectorAll('body *')].map(e=>[e,parseFloat(getComputedStyle(e).fontSize)]);a.forEach(([e,f])=>e.style.fontSize=f*z+'px');dispatchEvent(new Event('resize'))}"
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required']);sh=[]
    for w,h,z,l in((360,638,1.15,''),(360,638,1.3,''),(360,638,1.3,'.es'),(375,553,1,''),(390,700,1,'')):
        cx=b.new_context(viewport={'width':w,'height':h},has_touch=True,is_mobile=True,device_scale_factor=1.5);pg=cx.new_page();pg.goto(f'http://127.0.0.1:8772/index{l}.html');pg.wait_for_timeout(1200)
        if z!=1:pg.evaluate(Z,z)
        pg.evaluate("s=>new Promise(r=>{const v=document.querySelector('#fm-v');v.pause();v.onseeked=r;v.currentTime=s})",22.0);pg.evaluate("document.querySelector('#fm-v').play()");pg.wait_for_timeout(1500)
        g=pg.evaluate("[Math.max(...[...document.querySelectorAll('.fq')].map(e=>e.getBoundingClientRect().bottom)),(()=>{const r=document.createRange();r.selectNodeContents(document.querySelector('[data-c=\"4\"]'));return r.getBoundingClientRect().top})(),document.querySelector('#ask .btn').getBoundingClientRect().bottom]")
        print(w,h,z,l,'gap',round(g[1]-g[0],1),'button bottom',round(g[2]),'of',h,'snap',pg.evaluate("document.documentElement.classList.contains('snap')"))
        f=O+f'{len(sh)}.png';pg.screenshot(path=f);sh.append(f)
        if len(sh)==1:
            pg.tap('#job');pg.wait_for_timeout(900);print('focus: heading',pg.evaluate("document.querySelector('.ask-h').getBoundingClientRect().top"))
            pg.fill('#job','My AC is broken');pg.evaluate("document.querySelector('.tile[data-svc=garage]').click()");pg.wait_for_timeout(900);print('tile:',pg.evaluate("[document.querySelector('#job').value,document.querySelector('.ask-h').getBoundingClientRect().top]"))
        cx.close()
    ims=[Image.open(f).convert('RGB') for f in sh];ims=[i.resize((i.width*800//i.height,800)) for i in ims];m=Image.new('RGB',(sum(i.width+10 for i in ims),800),'#888');x=0
    for i in ims:m.paste(i,(x,0));x+=i.width+10
    m.save(O+'.jpg')
    pg=b.new_context(viewport={'width':1440,'height':860}).new_page();pg.goto('http://127.0.0.1:8772/index.html');pg.wait_for_timeout(900);pg.evaluate("document.querySelector('#fm-skip').click()");pg.wait_for_timeout(1500)
    for y in range(0,4000,400):pg.evaluate(f'scrollTo(0,{y})');pg.wait_for_timeout(60)
    pg.evaluate('scrollTo(0,0)');pg.wait_for_timeout(300);pg.screenshot(path=O+'d.png',full_page=True)
