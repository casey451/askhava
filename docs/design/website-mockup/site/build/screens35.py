"""Phones of many sizes: does each part of the home page fill exactly one screen, and does scrolling settle on a whole one?"""
import sys
from playwright.sync_api import sync_playwright
from PIL import Image
O='/tmp/claude-0/s/471770139541/scratchpad/shots29/z'
P=[(360,638,1.17,''),(360,640,1.17,'.es'),(375,553,1,''),(360,560,1,''),(390,664,1,''),(393,740,1,''),(412,785,1.1,''),(430,800,1,'.es'),(320,520,1,'')]
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required'])
    for n,(w,h,z,l) in enumerate(P):
        cx=b.new_context(viewport={'width':w,'height':h},device_scale_factor=2,has_touch=True,is_mobile=True);pg=cx.new_page();er=[];pg.on('pageerror',lambda e:er.append(str(e)))
        pg.goto(f'http://127.0.0.1:8772/index{l}.html');pg.add_style_tag(content='html{font-size:%d%%}'%(z*100));pg.wait_for_timeout(500)
        pg.evaluate("document.querySelector('#fm-skip').click()");pg.evaluate("document.activeElement.blur()");pg.evaluate("dispatchEvent(new Event('resize'))");pg.wait_for_timeout(1300)
        H=pg.evaluate("[...document.querySelectorAll('main>section')].map(e=>Math.round(e.offsetHeight)).concat(Math.round(document.querySelector('.ftr').offsetHeight))")
        sn=pg.evaluate("document.documentElement.classList.contains('snap')");sw=pg.evaluate('document.documentElement.scrollWidth')
        ims=[];ys=[]
        for i in range(5):
            if i:pg.evaluate('y=>scrollTo(0,y)',sum(H[:i])+ (37 if i<4 else 0));pg.wait_for_timeout(500)
            ys.append(round(pg.evaluate('scrollY')));f=O+'t.png';pg.screenshot(path=f);ims.append(Image.open(f).convert('RGB').copy())
        print((w,h,z,l),'room',h-61,'parts',H,'snap',sn,'stops',ys,'wide',sw,er)
        m=Image.new('RGB',(5*(w*2+16),h*2),'#888')
        for i,im in enumerate(ims):m.paste(im,(i*(w*2+16),0))
        m.save(O+f'{n}.jpg');cx.close()
