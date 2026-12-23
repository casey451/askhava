"""Counts the words a reader can see on each page (default state, script on), by section."""
from playwright.sync_api import sync_playwright
JS='''()=>{function txt(e){if(e.nodeType===3)return e.nodeValue;if(e.nodeType!==1)return'';const c=getComputedStyle(e);if(c.display==='none'||e.hidden||e.classList.contains('vh')||c.clipPath!=='none'||/^(SCRIPT|STYLE|svg|TEXTAREA|LINK)$/.test(e.tagName))return' ';let t=' ';for(const k of e.childNodes)t+=txt(k);return t+' '}
const secs=[['header',document.querySelector('header')],...[...document.querySelectorAll('main > section, main > div')].map(s=>[s.id||s.className.split(' ')[0],s]),['footer',document.querySelector('footer')]];
return secs.map(([n,e])=>{const t=txt(e).replace(/\\s+/g,' ').trim();return [n,t?t.split(' ').length:0]})}'''
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    for page in ('index.html','index.es.html','about.html','about.es.html','how-it-works.html','how-it-works.es.html','business.html','business.es.html'):
        for w,h in ((1440,900),(390,844)):
            pg=b.new_page(viewport={'width':w,'height':h}); pg.goto(f'http://127.0.0.1:8771/{page}'); pg.wait_for_timeout(600)
            r=pg.evaluate(JS); print(page,w,'total',sum(x[1] for x in r),'|',', '.join(f'{n} {c}' for n,c in r)); pg.close()
    b.close()
