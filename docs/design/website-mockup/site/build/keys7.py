"""Keyboard walk: Tab through the home page and act with keys only. Prints what took focus and what happened."""
from playwright.sync_api import sync_playwright
F="(()=>{const e=document.activeElement;const s=getComputedStyle(e);return (e.tagName+'#'+(e.id||'')+' '+(e.getAttribute('aria-label')||e.textContent||'').trim().slice(0,26)+' | outline '+s.outlineStyle+' '+s.outlineWidth)})()"
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    pg=b.new_page(viewport={'width':1440,'height':900}); pg.goto('http://127.0.0.1:8771/index.html'); pg.wait_for_timeout(500)
    for i in range(9): pg.keyboard.press('Tab'); print(i+1,pg.evaluate(F))
    pg.focus('#zip'); pg.keyboard.type('123'); pg.keyboard.press('Enter'); print('bad zip ->',pg.inner_text('#zip-err'),'| focus',pg.evaluate('document.activeElement.id'),'| aria-invalid',pg.get_attribute('#zip','aria-invalid'))
    pg.keyboard.type('ab45'); print('letters refused ->',pg.input_value('#zip'))
    pg.fill('#zip','86403'); pg.keyboard.press('Enter'); pg.wait_for_timeout(200); print('open ->',pg.evaluate('document.activeElement.id'),'|',pg.inner_text('#open-h'),'| chip',pg.inner_text('#area'))
    pg.keyboard.press('Tab'); pg.keyboard.press('Space'); pg.wait_for_timeout(300); print('first service by Space -> pressed',pg.evaluate("document.activeElement.getAttribute('aria-pressed')"),'| box:',pg.input_value('#job'),'| scene',pg.evaluate("document.querySelector('#st-chips [aria-pressed=true]').dataset.scene"),'| said:',pg.inner_text('#st-say'))
    pg.reload(); pg.wait_for_timeout(400); print('after reload chip ->',pg.inner_text('#area'),'| open panel shown',pg.is_visible('#zip-open'))
    pg.focus('#area'); pg.keyboard.press('Enter'); pg.wait_for_timeout(500); print('change ->',pg.evaluate('document.activeElement.id'),'| chip hidden',not pg.is_visible('#area'))
    pg.fill('#zip','60614'); pg.keyboard.press('Enter'); pg.wait_for_timeout(200); print('not yet ->',pg.evaluate('document.activeElement.id'),'|',pg.inner_text('#wait-h'))
    pg.focus('#email'); pg.keyboard.press('Enter'); print('empty email ->',pg.inner_text('#tell-note')); pg.keyboard.type('a@example.com'); pg.keyboard.press('Enter'); print('email ->',pg.inner_text('#tell-note'))
    pg.focus('.lang a[hreflang=es]'); pg.keyboard.press('Enter'); pg.wait_for_timeout(300); print('ES ->',pg.evaluate('document.documentElement.lang'),'|',pg.inner_text('h1').replace('\n',' '),'|',pg.inner_text('#wait-h'),'| title',pg.title())
    pg.goto('http://127.0.0.1:8771/about.html'); pg.wait_for_timeout(300); print('about remembers ->',pg.evaluate('document.documentElement.lang'),'|',pg.inner_text('h1').replace('\n',' '),'| chip',pg.inner_text('#area'))
    b.close()
