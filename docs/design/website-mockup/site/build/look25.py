from playwright.sync_api import sync_playwright
B='http://127.0.0.1:8771/';OUT='/tmp/claude-0/s/471770139541/scratchpad/shots24/'
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    pg=b.new_context(viewport={'width':1440,'height':900}).new_page()
    for n in ('about','about.es','business.es'):
        pg.goto(B+n+'.html');pg.wait_for_timeout(4200);pg.screenshot(path=f'{OUT}r25-{n}.png')
    pg.close()
    pg=b.new_context(viewport={'width':390,'height':844}).new_page()
    for n in ('business','business.es','about'):
        pg.goto(B+n+'.html');pg.wait_for_timeout(4200);pg.screenshot(path=f'{OUT}r25m-{n}.png')
    pg.evaluate("document.querySelector('#mission').scrollIntoView()");pg.wait_for_timeout(300);pg.screenshot(path=f'{OUT}r25m-x.png')
    b.close()
