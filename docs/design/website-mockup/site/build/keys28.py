"""Keyboard and states: Tab order on Home with a problem open, focus always visible, Enter works; axe with the menu open, a
problem open, the story on its quotes and the privacy card opened; reduced motion; the privacy card starts covered."""
import json
from playwright.sync_api import sync_playwright
B='http://127.0.0.1:8771/';axe=open('build/vendor/axe.min.js').read()
AX="axe.run(document,{runOnly:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}).then(r=>r.violations.map(v=>v.id+':'+v.nodes.length+' '+v.nodes[0].target))"
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required'])
    for w,h in ((1440,900),(390,844)):
        pg=b.new_page(viewport={'width':w,'height':h});pg.goto(B+'index.html');pg.wait_for_timeout(1500)
        pg.focus('#st-chips [data-scene=gate]');pg.keyboard.press('Enter');pg.wait_for_timeout(2900)
        print(w,'gate by Enter ->',pg.inner_text('#st-cap'),'| said:',pg.inner_text('#st-say'))
        pg.focus('#zip');out=[]
        for i in range(12):
            pg.keyboard.press('Tab')
            out.append(pg.evaluate("(()=>{const e=document.activeElement,r=e.getBoundingClientRect();return (e.innerText||e.getAttribute('aria-label')||e.id).trim()+(getComputedStyle(e).outlineStyle==='none'?' NO OUTLINE':'')+(r.right<0||r.left>innerWidth?' OFF SCREEN':'')})()"))
        print('  tab:',' > '.join(out))
        pg.evaluate(axe);print('  axe, problem open',pg.evaluate(AX))
        pg.focus('#see-a');pg.keyboard.press('Enter');pg.wait_for_timeout(500);print('  Before by Enter ->',pg.inner_text('#st-cap'))
        pg.focus('#see-x');pg.keyboard.press('Enter');pg.wait_for_timeout(900);print('  whole home ->',pg.evaluate("document.querySelector('#stage').className"),'| focus on',pg.evaluate("document.activeElement.id||document.activeElement.tagName"))
        pg.click('#st-replay');pg.click('#st-next');pg.click('#st-next');pg.wait_for_timeout(3200);print('  axe, quotes',pg.evaluate(AX))
        pg.click('#st-pause');pg.wait_for_timeout(300);a=pg.evaluate("[document.querySelector('#st-v').currentTime,document.querySelector('#st-prog .now b').getAnimations()[0].currentTime]");pg.wait_for_timeout(1500);print('  paused, clock and clip still:',a==pg.evaluate("[document.querySelector('#st-v').currentTime,document.querySelector('#st-prog .now b').getAnimations()[0].currentTime]"))
        print('  privacy covered at start:',pg.evaluate("[...document.querySelectorAll('.cover')].every(c=>getComputedStyle(c,'::after').transform==='none'&&getComputedStyle(c.lastElementChild).opacity==='0')"))
        pg.focus('#p-1');pg.keyboard.press('Enter');pg.wait_for_timeout(900);print('  axe, card opened',pg.evaluate(AX))
        if w<500:
            pg.focus('.menu summary');pg.keyboard.press('Enter');pg.wait_for_timeout(300);print('  axe, menu',pg.evaluate(AX));pg.keyboard.press('Escape');print('  menu closed by Escape',not pg.evaluate("document.querySelector('.menu').open"))
        pg.close()
    for page in ('how-it-works.html','about.html','index.html'):
        pg=b.new_context(viewport={'width':1440,'height':900},reduced_motion='reduce').new_page();pg.goto(B+page);pg.wait_for_timeout(1500);pg.evaluate(axe);print('reduced',page,pg.evaluate(AX),pg.evaluate("document.getAnimations().filter(a=>a.playState==='running').length"),'running')
        if page=='index.html':
            for i in range(5):pg.click('#st-next');pg.wait_for_timeout(700)
            print(pg.inner_text('#st-cap'),pg.evaluate("getComputedStyle(document.querySelector('.ov-ptag')).opacity"));pg.screenshot(path='/tmp/claude-0/s/471770139541/scratchpad/look/rm.png')
        else:
            pg.evaluate("window.scrollTo(0,700)");pg.wait_for_timeout(300);pg.screenshot(path='/tmp/claude-0/s/471770139541/scratchpad/look/rm-'+page[:3]+'.png')
    b.close()
