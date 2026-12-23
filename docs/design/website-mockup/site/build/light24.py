"""Light pass: 8 pages, four widths, folds open: sideways scroll, axe at 390 and 1440, a few screenshots."""
import sys,json
from playwright.sync_api import sync_playwright
B='http://127.0.0.1:8772/';OUT='/tmp/claude-0/s/471770139541/scratchpad/shots24/'
import os;os.makedirs(OUT,exist_ok=True)
axe=open('build/vendor/axe.min.js').read()
pages=['index','about','how-it-works','business']
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    for w,h in ((320,640),(390,844),(1024,768),(1440,900)):
        cx=b.new_context(viewport={'width':w,'height':h});pg=cx.new_page()
        errs=[];pg.on('pageerror',lambda e:errs.append(str(e)))
        for n in pages:
            for l in ('','.es'):
                pg.goto(B+n+l+'.html');pg.wait_for_timeout(500)
                pg.evaluate("document.querySelectorAll('details.fold').forEach(d=>d.open=true)")
                ov=pg.evaluate("[document.documentElement.scrollWidth,innerWidth]")
                bad=pg.evaluate("[...document.querySelectorAll('main *,footer *')].filter(e=>{const r=e.getBoundingClientRect();return r.width&&r.right>innerWidth+1&&getComputedStyle(e).position!=='fixed'&&!e.closest('.slide,.stage-pic,.pg-pic,.close-pic,.tale,.ptable,.view,.cmp,.rw-bg,.ab-pic')}).slice(0,4).map(e=>e.className||e.tagName)")
                msg=f'{n}{l} {w}: scroll {ov[0]}/{ov[1]}'+(' OVERFLOW' if ov[0]>ov[1] else '')+(' out:'+str(bad) if bad else '')
                if w in (390,1440):
                    pg.evaluate("window.scrollTo(0,document.body.scrollHeight)");pg.wait_for_timeout(300);pg.evaluate("window.scrollTo(0,0)")
                    pg.evaluate(axe);r=pg.evaluate("axe.run(document,{runOnly:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}).then(r=>r.violations.map(v=>v.id+':'+v.nodes.length+' '+v.nodes[0].target))")
                    msg+=' axe '+str(len(r))+(' '+json.dumps(r) if r else '')
                    if 0: pg.screenshot(path=f'{OUT}{n}{l}-{w}.png',full_page=(n!='index'))
                print(msg,flush=True)
        if errs:print('JS errors',errs[:3])
        cx.close()
    b.close()
