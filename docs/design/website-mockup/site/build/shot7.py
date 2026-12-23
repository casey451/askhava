import sys,json
from playwright.sync_api import sync_playwright
# usage: shot7.py page w h out 'js-steps-json'   steps: [["wait",ms],["eval","js"],["shot","name"],["scroll","selector"],["type","sel","text"],["click","sel"],["key","Tab"]]
page,w,h,out=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),sys.argv[4]; steps=json.loads(sys.argv[5])
opts=json.loads(sys.argv[6]) if len(sys.argv)>6 else {}
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox'])
    ctx=b.new_context(viewport={'width':w,'height':h},device_scale_factor=1,reduced_motion=opts.get('rm','no-preference'),java_script_enabled=opts.get('js',True))
    pg=ctx.new_page(); pg.on('pageerror',lambda e: print('ERR',e)); pg.on('console',lambda m: print('CONSOLE',m.text) if m.type=='error' else None)
    pg.goto(f'http://127.0.0.1:8771/{page}')
    for s in steps:
        if s[0]=='wait': pg.wait_for_timeout(s[1])
        elif s[0]=='eval': print(pg.evaluate(s[1]))
        elif s[0]=='shot': pg.screenshot(path=f'{out}{s[1]}.png')
        elif s[0]=='scroll': pg.evaluate("s=>{const e=document.querySelector(s);scrollTo(0,e.getBoundingClientRect().top+scrollY-(innerHeight-e.offsetHeight)/2)}",s[1])
        elif s[0]=='type': pg.fill(s[1],''); pg.type(s[1],s[2],delay=20)
        elif s[0]=='click': pg.click(s[1])
        elif s[0]=='key': pg.keyboard.press(s[1])
        elif s[0]=='reload': pg.reload()
    b.close()
