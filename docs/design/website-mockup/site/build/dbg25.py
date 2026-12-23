from playwright.sync_api import sync_playwright
import time,sys
port=sys.argv[1]
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox','--autoplay-policy=no-user-gesture-required'])
    pg=b.new_context(viewport={'width':1440,'height':900}).new_page()
    pg.goto(f'http://127.0.0.1:{port}/index.html')
    pg.evaluate("""()=>{window.LOG=[];const t0=performance.now();const bx=document.querySelector('[data-beat]')||document.querySelector('.stage');
      new MutationObserver(()=>{const b=document.querySelector('[data-beat]');LOG.push([Math.round(performance.now()-t0),b&&b.dataset.beat,b&&b.className,[...document.querySelectorAll('#st-prog i')].findIndex(i=>i.className=='now')])}).observe(document.querySelector('.hero'),{attributes:true,subtree:true,attributeFilter:['data-beat','class']});
      document.querySelector('#st-prog').addEventListener('animationend',e=>LOG.push([Math.round(performance.now()-t0),'END',[...e.target.parentNode.parentNode.children].indexOf(e.target.parentNode),e.elapsedTime]),true)}""")
    time.sleep(50)
    for l in pg.evaluate("LOG.filter(x=>x[0]>36000&&(x[1]=='END'||x[1]=='yard'||x[1]=='home'))")[:40]:print(l)
    print(pg.evaluate("[...document.querySelectorAll('#st-prog b')].map(b=>b.style.animationDuration)"))
    b.close()
