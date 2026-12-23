"""Page pictures from the film's stills and clips. x is where the 3:2 window starts, as a share of the spare width."""
from PIL import Image,ImageEnhance
import os,glob
os.chdir('/tmp/claude-0/s/471770139541/scratchpad/runway/film'); O='../../site3/assets/hero/'
P={'heater-a':('stills/n02.png',.5),'ac-a':('stills/n03.png',.45),'lamps-a':('web/dark.png',.2),'garage-a':('stills/n01.png',.35),'gate-a':('stills/gate.png',0),'clean-a':('stills/clean.png',0),'yard-a':('stills/yard.png',0),
 'cmp-a':('web/cmpa.png',.75),'cmp-b':('web/cmpb.png',.75),'how-a':('stills/n01.png',.35),'how-w':('stills/n09.png',.6),'biz':('web/biz.png',.75),'card':('web/town.png',0),'close':('stills/n05.png',None)}
for f in glob.glob(O+'*'): os.remove(f)
for n,(s,x) in P.items():
    im=Image.open(s).convert('RGB'); w,h=im.size
    if x is not None and w/h>1.51: c=int(h*1.5); o=int((w-c)*x); im=im.crop((o,0,o+c,h))
    if n=='lamps-a': im=ImageEnhance.Brightness(im).enhance(1.3)
    im=im.resize((1200,800) if x is not None else (1400,788),Image.LANCZOS)
    im.save(O+n+'.avif',quality=55,speed=3); im.save(O+n+'.webp',quality=74,method=6)
