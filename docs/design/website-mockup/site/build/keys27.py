from playwright.sync_api import sync_playwright
B='http://127.0.0.1:8771/'
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    pg=b.new_page(viewport={'width':1440,'height':900});pg.goto(B+'about.html');pg.wait_for_timeout(6500)
    pg.focus('#tale input');print('slider focus outline',pg.evaluate("getComputedStyle(document.activeElement).outlineStyle"),'value',pg.input_value('#tale input'))
    for k in ('ArrowLeft','ArrowLeft','ArrowLeft','ArrowRight','Home','End'):
        pg.keyboard.press(k);pg.wait_for_timeout(350);print(k,pg.input_value('#tale input'),pg.evaluate("[...document.querySelectorAll('.seq-w .fr')].filter(f=>f.style.visibility!='hidden').length"))
    pg.goto(B+'business.html');pg.wait_for_timeout(400);pg.focus('#calc-q');pg.keyboard.press('Control+a');pg.keyboard.type('900');print('calc ->',pg.inner_text('.calc-out'))
    pg.focus('#calc-m');pg.keyboard.press('Space');print('monthly ->',pg.inner_text('.calc-out'),'| hint shown',pg.is_visible('#calc-h'))
    n=pg.evaluate("document.querySelectorAll('details.fold').length")
    pg.focus('details.fold summary');pg.keyboard.press('Enter');print('fold opens by Enter',pg.evaluate("document.querySelector('details.fold').open"),'of',n)
    pg.goto(B+'how-it-works.html');pg.wait_for_timeout(300);pg.focus('#cmp-r');pg.keyboard.press('ArrowRight');print('compare slider',pg.evaluate("document.querySelector('#cmp').style.getPropertyValue('--p')"))
    b.close()
