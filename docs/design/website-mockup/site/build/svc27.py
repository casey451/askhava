from playwright.sync_api import sync_playwright
from PIL import Image
B='http://127.0.0.1:8771/';OUT='/tmp/claude-0/s/471770139541/scratchpad/shots27/'
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    pg=b.new_context(viewport={'width':1440,'height':900}).new_page();errs=[];pg.on('pageerror',lambda e:errs.append(str(e)))
    pg.goto(B+'index.html');pg.wait_for_timeout(500)
    btns=pg.evaluate("[...document.querySelectorAll('[data-view]')].map(b=>b.dataset.view)");print(btns)
    ims=[]
    for v in btns:
        pg.evaluate(f"document.querySelector('[data-view={v}]').scrollIntoView({{block:'center'}})");pg.click(f'[data-view={v}]');pg.wait_for_timeout(700)
        pg.screenshot(path=OUT+'svc.png');i=Image.open(OUT+'svc.png').convert('RGB');i.thumbnail((640,400));ims.append(i)
    o=Image.new('RGB',(4*646,2*406),'red')
    for k,i in enumerate(ims):o.paste(i,((k%4)*646,(k//4)*406))
    o.save(OUT+'_svc.png');print(errs)
    b.close()
