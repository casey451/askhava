"""axe, sideways scroll, small text and small targets on every page, language, ZIP state and mode."""
import sys
from playwright.sync_api import sync_playwright
import os
axe=open(os.path.dirname(os.path.abspath(__file__))+'/vendor/axe.min.js').read()
SMALL="""()=>{let ex=[];document.querySelectorAll('body *').forEach(e=>{for(const c of e.childNodes){if(c.nodeType===3&&c.textContent.trim()){const s=getComputedStyle(e);if(parseFloat(s.fontSize)<15.99&&s.visibility!=='hidden'&&e.getClientRects().length&&!e.closest('svg,.vh'))ex.push(e.className+':'+c.textContent.trim().slice(0,20)+':'+s.fontSize);break}}});return ex.slice(0,4)}"""
TG="""()=>{let ex=[];document.querySelectorAll('a,button,input,summary,textarea').forEach(e=>{const r=e.getBoundingClientRect();if(r.width&&r.height&&(r.height<43.5||r.width<43.5)&&getComputedStyle(e).display!=='inline'&&!e.closest('.vh'))ex.push(e.tagName+'.'+e.className+':'+Math.round(r.width)+'x'+Math.round(r.height)+':'+e.textContent.trim().slice(0,16))});return ex.slice(0,6)}"""
tot=0
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    for page in ('index.html','index.es.html','about.html','about.es.html','how-it-works.html','how-it-works.es.html','business.html','business.es.html'):
        for (w,h,rm,js,lang,zp) in ((1440,900,0,1,'','' ),(390,844,0,1,'','86403'),(390,844,1,1,'es','10001'),(1440,900,0,0,'',''),(768,1024,0,1,'es','86403'),(320,640,0,1,'','10001'),(1024,768,1,1,'','')):
            ctx=b.new_context(viewport={'width':w,'height':h},reduced_motion='reduce' if rm else 'no-preference',java_script_enabled=bool(js))
            pg=ctx.new_page(); errs=[]; pg.on('pageerror',lambda e: errs.append(str(e)))
            pg.goto(f'http://127.0.0.1:8771/{page}')
            if js and (lang or zp):
                pg.evaluate("([l,z])=>{if(l)localStorage.setItem('laftly-lang',l);if(z)localStorage.setItem('laftly-zip',z)}",[lang,zp]); pg.reload()
            pg.wait_for_timeout(500)
            H=pg.evaluate('document.documentElement.scrollHeight') if js else 9000
            if js:
                for y in range(0,H,500): pg.evaluate(f'scrollTo(0,{y})'); pg.wait_for_timeout(60)
                pg.wait_for_timeout(6500)
                pg.evaluate(axe); r=pg.evaluate("axe.run(document,{runOnly:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa','best-practice']})")
                v=[(x['id'],len(x['nodes']),x['nodes'][0]['html'][:120]) for x in r['violations']]; tot+=len(v)
                print(page,w,'rm' if rm else '',lang,zp,'axe',v,'ovf',pg.evaluate('document.documentElement.scrollWidth>innerWidth'),'small',pg.evaluate(SMALL),'targets',pg.evaluate(TG),errs)
            else:
                # no script: axe cannot be injected; check the page is whole instead
                print(page,w,'nojs words',len(pg.inner_text('body').split()),'hidden-by-opacity',pg.locator('[data-r]').first.evaluate("e=>getComputedStyle(e).opacity") if pg.locator('[data-r]').count() else '-')
            ctx.close()
    b.close()
print('AXE VIOLATIONS TOTAL',tot)
