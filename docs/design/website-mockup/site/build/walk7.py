import sys
from playwright.sync_api import sync_playwright
from PIL import Image
# usage: walk7.py page w h prefix frac [lang] [zip] [settle ms] [cols]
page,w,h,pre,frac=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),sys.argv[4],float(sys.argv[5])
lang=sys.argv[6] if len(sys.argv)>6 else 'en'; zp=sys.argv[7] if len(sys.argv)>7 else '-'
settle=int(sys.argv[8]) if len(sys.argv)>8 else 900
tw=480 if w>500 else 234; th=round(tw*h/w); cols=int(sys.argv[9]) if len(sys.argv)>9 else (4 if w>500 else 8)
T='/tmp/claude-0/s/471770139541/scratchpad/_w.png'
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    ctx=b.new_context(viewport={'width':w,'height':h},device_scale_factor=1)
    pg=ctx.new_page(); errs=[]; pg.on('pageerror',lambda e: errs.append(str(e))); pg.on('console',lambda m: errs.append(m.text) if m.type=='error' else None)
    pg.goto(f'http://127.0.0.1:8771/{page}.html')
    pg.evaluate("([l,z])=>{try{if(l!=='en')localStorage.setItem('laftly-lang',l);if(z!=='-')localStorage.setItem('laftly-zip',z)}catch(e){}}",[lang,zp])
    if lang!='en' or zp!='-': pg.reload()
    pg.wait_for_timeout(1500)
    H=pg.evaluate('document.documentElement.scrollHeight'); ims=[]; y=0
    while y<H-h+h*frac:
        y2=min(y,H-h); cur=pg.evaluate('scrollY')
        for s in range(1,5): pg.evaluate(f'window.scrollTo(0,{cur+(y2-cur)*s/4})'); pg.wait_for_timeout(40)
        pg.wait_for_timeout(settle); pg.screenshot(path=T); ims.append(Image.open(T).convert('RGB').resize((tw,th))); y+=h*frac
    n=0
    for i in range(0,len(ims),cols*2):
        chunk=ims[i:i+cols*2]; o=Image.new('RGB',(tw*cols+(cols-1)*4,th*2+4),(255,0,255))
        for j,im in enumerate(chunk): o.paste(im,((j%cols)*(tw+4),(j//cols)*(th+4)))
        o.save(f'{pre}{n}.png'); n+=1
    print('H',H,'frames',len(ims),'sheets',n,errs[:5]); b.close()
