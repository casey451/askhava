"""The owner's test: if the words were gibberish, would it still look set up properly? Every letter is swapped for
another of a like width (same lengths, same line breaks to within a word), then all four pages are shot at phone width."""
import random,re
from playwright.sync_api import sync_playwright
from PIL import Image
O='/tmp/claude-0/s/471770139541/scratchpad/shots29/gib-'
JS="""()=>{let s=7;const R=()=>(s=(s*16807)%2147483647)/2147483647,V='aeou',C='nrhvcxz',w=document.createTreeWalker(document.body,4);let n;while(n=w.nextNode()){if(/SCRIPT|STYLE/.test(n.parentNode.tagName))continue;n.data=n.data.replace(/[a-zA-Zà-ÿ]/g,c=>/[il1tfj]/.test(c)?'itl'[R()*3|0]:/[mw]/.test(c)?'m':/[A-Z]/.test(c)?'NRHVX'[R()*5|0]:(/[aeouáéóú]/.test(c)?V[R()*4|0]:C[R()*7|0]))}}"""
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome',args=['--no-sandbox']);cx=b.new_context(viewport={'width':384,'height':760},reduced_motion='reduce',device_scale_factor=1.25)
    for n in('index','how-it-works','business','about'):
        pg=cx.new_page();pg.goto(f'http://127.0.0.1:8772/{n}.html');pg.wait_for_timeout(400)
        for y in range(0,8000,500):pg.evaluate(f'scrollTo(0,{y})');pg.wait_for_timeout(40)
        pg.evaluate('scrollTo(0,0)');pg.evaluate(JS);pg.wait_for_timeout(200);f=O+n+'.png';pg.screenshot(path=f,full_page=True)
        im=Image.open(f).convert('RGB');w,h=im.size;s=1900;k=-(-h//s);m=Image.new('RGB',(k*(w+16),s),'#888')
        for i in range(k):m.paste(im.crop((0,i*s,w,min(h,(i+1)*s))),(i*(w+16),0))
        m.save(f.replace('.png','.jpg'))
