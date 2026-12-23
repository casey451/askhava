from playwright.sync_api import sync_playwright
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    bad=0
    for page in ('index.html','index.es.html','about.html','about.es.html','how-it-works.html','how-it-works.es.html','business.html','business.es.html'):
        for zp in ('','86403','10001'):
            if zp and 'about' in page and zp=='10001': continue
            for w,h in ((320,640),(360,740),(390,844),(520,900),(768,1024),(900,700),(960,700),(1000,700),(1100,700),(1180,800),(1024,768),(1366,700),(1440,900),(1920,1080),(2560,1440)):
                ctx=b.new_context(viewport={'width':w,'height':h}); pg=ctx.new_page()
                pg.goto(f'http://127.0.0.1:8771/{page}')
                if zp: pg.evaluate(f"localStorage.setItem('laftly-zip','{zp}')"); pg.reload()
                pg.wait_for_timeout(250)
                r=pg.evaluate("""()=>{const W=innerWidth,o=[];document.querySelectorAll('h1,h2,h3,h4,p,a,button,li,dd,dt,label,td,th,input,textarea,span').forEach(e=>{const r=e.getBoundingClientRect();if(!r.width||e.closest('.vh,.menu-panel,.toast,.joinery,.slide,.cmp'))return;if(getComputedStyle(e).clipPath!=='none')return;if(r.right>W+1||r.left<-1)o.push(e.tagName+'.'+e.className+':'+e.textContent.trim().slice(0,22)+':'+Math.round(r.left)+'-'+Math.round(r.right))});
                  const hd=[...document.querySelectorAll('.hdr-row > *')].filter(e=>e.getClientRects().length).map(e=>e.getBoundingClientRect());let ov=0;for(let i=1;i<hd.length;i++)if(hd[i].left<hd[i-1].right-1)ov++;
                  return [document.documentElement.scrollWidth>W,o.slice(0,5),ov]}""")
                if r[0] or r[1] or r[2]: bad+=1; print(page,zp,w,r)
                ctx.close()
    print('pages with a problem:',bad); b.close()
