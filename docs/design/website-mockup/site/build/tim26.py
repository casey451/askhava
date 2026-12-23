from playwright.sync_api import sync_playwright
B='http://127.0.0.1:8771/';OUT='/tmp/claude-0/s/471770139541/scratchpad/shots24/'
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    for w,h in ((1440,900),(390,844)):
        pg=b.new_context(viewport={'width':w,'height':h}).new_page();errs=[];pg.on('pageerror',lambda e:errs.append(str(e)))
        reqs=[];pg.on('request',lambda r:'/tim/' in r.url and reqs.append(r.url.split('/')[-1]))
        pg.goto(B+'about.html');pg.wait_for_timeout(250);pg.screenshot(path=f'{OUT}t26-{w}-a.png')
        print(w,'at load',reqs[:4],len(reqs))
        for k,ms in (('b',1900),('c',1500),('d',2200)):
            pg.wait_for_timeout(ms);print(k,pg.evaluate("[document.querySelector('#tale input').value,[...document.querySelectorAll('.fr')].map(f=>f.style.opacity).join(' ')]"));pg.screenshot(path=f'{OUT}t26-{w}-{k}.png')
        print('reqs',len(reqs),sorted(set(reqs))[:3])
        # reader drags: every position, check exactly one partial frame and no gaps
        bad=pg.evaluate("""(()=>{const r=document.querySelector('#tale input'),out=[];for(let v=0;v<=1000;v+=7){r.value=v;r.dispatchEvent(new Event('input'));
          const fr=[...document.querySelectorAll('.seq-w .fr')].sort((a,b)=>a.style.zIndex-b.style.zIndex).map(f=>+f.style.opacity);
          const part=fr.filter(o=>o>0&&o<1).length,firstZero=fr.findIndex(o=>o===0),after=firstZero<0?[]:fr.slice(firstZero).filter(o=>o>0);
          if(part>1||after.length||fr[0]!==1)out.push(v)}return out})()""")
        print('scrub faults',bad,'errors',errs)
        pg.evaluate("r=document.querySelector('#tale input');r.value=400;r.dispatchEvent(new Event('input'))");pg.screenshot(path=f'{OUT}t26-{w}-e.png')
        print('overflow',pg.evaluate("[document.documentElement.scrollWidth,innerWidth]"))
        pg.close()
    # reduced motion
    pg=b.new_context(viewport={'width':1440,'height':900},reduced_motion='reduce').new_page();reqs=[];pg.on('request',lambda r:'/tim/' in r.url and reqs.append(r.url.split('/')[-1]))
    pg.goto(B+'about.html');pg.wait_for_timeout(1500);print('reduced',reqs,pg.evaluate("getComputedStyle(document.querySelector('.mk2')).opacity"))
    pg.goto(B+'business.html');pg.wait_for_timeout(500);pg.screenshot(path=f'{OUT}t26-biz.png')
    b.close()
