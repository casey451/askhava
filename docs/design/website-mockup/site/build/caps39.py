"""Every line of the film in place: a phone with enlarged text (or .es), and a desktop."""
import sys
from playwright.sync_api import sync_playwright
from PIL import Image
O='/tmp/claude-0/s/471770139541/scratchpad/shots29/cap-'
Z="z=>{const a=[...document.querySelectorAll('body *')].map(e=>[e,parseFloat(getComputedStyle(e).fontSize)]);a.forEach(([e,f])=>e.style.fontSize=f*z+'px');dispatchEvent(new Event('resize'))}"
T=(2,6,10.2,13.5,17,20,23.7,25.2,28.5,32,35,41.5)
def shot(b,w,h,l,z,sel,n,cols):
    pg=b.new_context(viewport={'width':w,'height':h},device_scale_factor=1.5 if w<700 else 1).new_page();er=[];pg.on('pageerror',lambda e:er.append(str(e)))
    pg.goto(f'http://127.0.0.1:8772/index{l}.html');pg.wait_for_timeout(1200)
    if z!=1:pg.evaluate(Z,z)
    ims=[]
    for t in T:
        pg.evaluate("s=>new Promise(r=>{const v=document.querySelector('#fm-v');v.onseeked=r;v.currentTime=s})",t);pg.wait_for_timeout(420)
        f=O+'t.png';pg.locator(sel).screenshot(path=f);ims.append(Image.open(f).convert('RGB').copy())
    iw,ih=ims[0].size;m=Image.new('RGB',(cols*(iw+8),-(-len(ims)//cols)*(ih+8)),'#888')
    for i,im in enumerate(ims):m.paste(im,((i%cols)*(iw+8),(i//cols)*(ih+8)))
    m.thumbnail((2200,2200));m.save(O+n+'.jpg');print(n,er)
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required'])
    shot(b,360,638,'',1.15,'.fm','en',4);shot(b,360,638,'.es',1.15,'.fm','es',4);shot(b,1366,700,'',1,'.fm','desk',3)
