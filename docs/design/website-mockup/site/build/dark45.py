import sys
from playwright.sync_api import sync_playwright
from PIL import Image
urls=sys.argv[2:];ims=[]
with sync_playwright() as p:
    b=p.chromium.launch()
    for u in urls:
        c=b.new_context(viewport={'width':384,'height':780},is_mobile=True,has_touch=True,color_scheme='dark');pg=c.new_page()
        c.new_cdp_session(pg).send('Emulation.setAutoDarkModeOverride',{'enabled':True})
        pg.goto(u);pg.wait_for_timeout(2500);pg.screenshot(path='/tmp/claude-0/s/471770139541/scratchpad/x.png');ims.append(Image.open('/tmp/claude-0/s/471770139541/scratchpad/x.png').convert('RGB'))
o=Image.new('RGB',(394*len(ims),780));[o.paste(i,(394*k,0)) for k,i in enumerate(ims)];o.save(sys.argv[1])
