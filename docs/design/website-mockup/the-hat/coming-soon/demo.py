"""Private preview: the coming soon screen in front of the real preview site. The practice password is not the real one."""
import shutil,os
P='/home/claude/proto/';D=P+'soon_demo/';shutil.rmtree(D,ignore_errors=True);shutil.copytree(P+'site',D);shutil.copytree(P+'soon/o',D+'o')
f=open(P+'soon/soon.html').read().replace('@O','o');h=open(D+'index.html').read()
assert h.count('<header>')==1
h=h.replace('<header>',f+'<script>document.documentElement.style.overflow="hidden"</script><header>').replace('Laftly tap-through','Laftly coming soon')
h=h.replace('</body>','''<script>window.SOON={art:'o/',check:function(v){return new Promise(function(ok){setTimeout(function(){ok(v.trim().toLowerCase()==='goodfit')},500)})},open:function(){document.documentElement.style.overflow='';scrollTo(0,0);R.forEach(function(e){e.inert=false})}};var R=[].slice.call(document.querySelectorAll('header,main,footer'));R.forEach(function(e){e.inert=true})</script><script src="soon.js"></script><script>SOON.start()</script></body>''')
open(D+'index.html','w').write(h);shutil.copy(P+'soon/soon.js',D+'soon.js')
