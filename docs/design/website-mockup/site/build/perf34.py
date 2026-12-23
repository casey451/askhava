from playwright.sync_api import sync_playwright
from PIL import Image
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required']);sh=[]
    for w,h in((360,640),(390,700),(430,780),(768,1000),(1024,700),(1366,650),(1920,1000)):
        cx=b.new_context(viewport={'width':w,'height':h});pg=cx.new_page();er=[];pg.on('pageerror',lambda e:er.append(str(e)))
        pg.add_init_script("window.C=0;new PerformanceObserver(l=>l.getEntries().forEach(e=>{if(!e.hadRecentInput)C+=e.value})).observe({type:'layout-shift',buffered:true});window.LC=0;new PerformanceObserver(l=>l.getEntries().forEach(e=>LC=e.startTime)).observe({type:'largest-contentful-paint',buffered:true})")
        pg.goto('http://127.0.0.1:8772/index.html');pg.wait_for_timeout(2500)
        bt=pg.evaluate("Math.round(document.querySelector('#ask .btn').getBoundingClientRect().bottom)")
        pg.evaluate("document.querySelector('#fm-skip').click()");pg.wait_for_timeout(900)
        print(w,h,'button bottom',bt,'cls',round(pg.evaluate('C'),4),'lcp',round(pg.evaluate('LC')),'scrollw',pg.evaluate('document.documentElement.scrollWidth'),er)
        f=f'shots29/w{w}.png';pg.screenshot(path=f);sh.append(f)
    pg=b.new_context(viewport={'width':360,'height':640}).new_page();pg.goto('http://127.0.0.1:8772/index.html');pg.click('.menu summary');pg.wait_for_timeout(300);pg.screenshot(path='shots29/wmenu.png');sh.append('shots29/wmenu.png')
    ims=[Image.open(f).convert('RGB') for f in sh];ims=[i.resize((i.width*600//i.height,600)) for i in ims]
    m=Image.new('RGB',(2450,1210),'#888');x=y=0
    for i in ims:
        if x+i.width>2450:x=0;y=610
        m.paste(i,(x,y));x+=i.width+10
    m.save('shots29/widths.jpg')
