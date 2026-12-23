from playwright.sync_api import sync_playwright
B='http://127.0.0.1:8771/';OUT='/tmp/claude-0/s/471770139541/scratchpad/shots24/'
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    pg=b.new_context(viewport={'width':1440,'height':900}).new_page()
    pg.goto(B+'how-it-works.html');pg.wait_for_timeout(400)
    for i in (1,2,3):
        pg.evaluate(f"document.querySelectorAll('.rw-t')[{i-1}].scrollIntoView({{block:'center'}})");pg.wait_for_timeout(800)
        print('step',pg.evaluate("document.querySelector('.rows').dataset.step"))
        pg.screenshot(path=f'{OUT}how-s{i}.png')
    pg.goto(B+'about.html');pg.wait_for_timeout(300)
    pg.evaluate("document.querySelector('#tale').scrollIntoView({block:'center'})")
    for k,ms in (('a',200),('b',1900),('c',2500)):
        pg.wait_for_timeout(ms);pg.screenshot(path=f'{OUT}tale-{k}.png')
    pg.goto(B+'business.html');pg.wait_for_timeout(400);pg.screenshot(path=f'{OUT}biz-top.png')
    print('biz words',pg.evaluate("document.querySelector('main').innerText.split(/\\s+/).length"))
    for l in ('','.es'):
        pg.goto(B+'index'+l+'.html');pg.wait_for_timeout(500)
        print(l,pg.evaluate("""(()=>{const c=document.querySelector('#st-cap'),L=LAFTLY,out=[];const keys=Object.keys(L.copy?L.copy[L.now]||{}:{});
          const s=getComputedStyle(c);const m=document.createElement('span');m.style.cssText='position:absolute;visibility:hidden;white-space:nowrap;font:'+s.font+';letter-spacing:'+s.letterSpacing;document.body.append(m);
          const ks=['st.open','st.say','st.quotes','st.pick','st.work','st.done','st.more','st.yard','st.home','st.home0','st.home1','fx.heater','fx.fan','fx.lamps','fx.ac','fx.gate','fx.garage','fx.lawn'];
          return [c.clientWidth,ks.map(k=>{m.textContent=L.t(k);return k+':'+m.offsetWidth}).filter(x=>+x.split(':')[1]>c.clientWidth)]})()"""))
    pg.close()
    for w in (390,):
        pg=b.new_context(viewport={'width':w,'height':844}).new_page()
        for l in ('','.es'):
            pg.goto(B+'index'+l+'.html');pg.wait_for_timeout(700);pg.screenshot(path=f'{OUT}home{l}-{w}.png')
            print(pg.evaluate("[...document.querySelectorAll('#st-chips .chip')].map(c=>{const r=c.getBoundingClientRect();return Math.round(r.left)+','+Math.round(r.top)+','+Math.round(r.width)})"))
        pg.goto(B+'about.html');pg.wait_for_timeout(300);pg.evaluate("document.querySelector('#tale').scrollIntoView({block:'center'})");pg.wait_for_timeout(300);pg.screenshot(path=f'{OUT}tale-390a.png');pg.wait_for_timeout(4000);pg.screenshot(path=f'{OUT}tale-390c.png')
        pg.goto(B+'index.html');pg.click('.menu summary');pg.wait_for_timeout(300);pg.screenshot(path=f'{OUT}menu-390.png')
    b.close()
