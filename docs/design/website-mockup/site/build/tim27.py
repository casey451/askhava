from playwright.sync_api import sync_playwright
from PIL import Image
B='http://127.0.0.1:8771/';OUT='/tmp/claude-0/s/471770139541/scratchpad/shots27/'
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    for w,h,dpr in ((1440,900,1),(390,844,2)):
        pg=b.new_context(viewport={'width':w,'height':h},device_scale_factor=dpr).new_page();errs=[];pg.on('pageerror',lambda e:errs.append(str(e)))
        pg.goto(B+'about.html');pg.wait_for_timeout(6500)
        print(w,'after play: value',pg.evaluate("document.querySelector('#tale input').value"),'frames',pg.evaluate("document.querySelectorAll('.seq-w .fr').length"),'src',pg.evaluate("document.querySelector('.fr0 img').currentSrc.split('/').pop()"),errs)
        ims=[]
        for v in (0,300,560,850,925,1000):
            pg.evaluate(f"r=document.querySelector('#tale input');r.value={v};r.dispatchEvent(new Event('input'))");pg.wait_for_timeout(250)
            pg.screenshot(path=f'{OUT}tim-{w}-{v}.png');i=Image.open(f'{OUT}tim-{w}-{v}.png').convert('RGB')
            if w>500:i=i.crop((560,60,1440,800))
            else:i=i.crop((0,300,780,1100))
            i.thumbnail((440,440));ims.append(i)
        o=Image.new('RGB',(6*448,ims[0].height),'red')
        for k,i in enumerate(ims):o.paste(i,(k*448,0))
        o.save(f'{OUT}_tim{w}.png');pg.close()
    b.close()
