import sys
from playwright.sync_api import sync_playwright
B='http://127.0.0.1:8771/';OUT='/tmp/claude-0/s/471770139541/scratchpad/shots27/'
import os;os.makedirs(OUT,exist_ok=True)
from PIL import Image
def row(ns,out,h):
    ims=[Image.open(OUT+n+'.png').convert('RGB') for n in ns]
    for i in ims: i.thumbnail((2400,h))
    o=Image.new('RGB',(sum(i.width for i in ims)+8*len(ims),h),'red');x=0
    for i in ims:o.paste(i,(x,0));x+=i.width+8
    o.save(OUT+out)
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    for w,h in ((1440,900),(390,844)):
        pg=b.new_context(viewport={'width':w,'height':h}).new_page()
        pg.goto(B+'index.html');pg.wait_for_timeout(500)
        for sel,n in (('.pwrap','priv'),('.close-pic','dusk')):
            pg.evaluate(f"document.querySelector('{sel}').scrollIntoView({{block:'center'}})");pg.wait_for_timeout(900);pg.screenshot(path=f'{OUT}{n}-{w}.png')
        pg.goto(B+'business.html');pg.wait_for_timeout(600);pg.screenshot(path=f'{OUT}biz-{w}.png')
        if w<500: pg.evaluate("scrollBy(0,620)");pg.wait_for_timeout(300);pg.screenshot(path=f'{OUT}biz2-{w}.png')
        pg.goto(B+'how-it-works.html');pg.wait_for_timeout(400)
        for i in (1,2,3):
            pg.evaluate(f"document.querySelectorAll('.rw-t')[{i-1}].scrollIntoView({{block:'center'}})");pg.wait_for_timeout(800);pg.screenshot(path=f'{OUT}how{i}-{w}.png')
        pg.close()
    b.close()
row(['priv-1440','dusk-1440','biz-1440'],'_a.png',420)
row(['how1-1440','how2-1440','how3-1440'],'_b.png',420)
row(['priv-390','dusk-390','biz-390','biz2-390','how3-390'],'_c.png',760)
