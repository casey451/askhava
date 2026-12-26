import sys; sys.path.insert(0,'/tmp/claude-0/s/471770139541/scratchpad/ending')
import looks_type as t
from PIL import Image,ImageDraw,ImageFont,ImageFilter
W,H=1920,1080; x0,x1=int(.66*W),int(.955*W); u=(x1-x0)/(262.4-6.9); C=(246,239,225)
def save(lay,p):
    o=Image.new('RGBA',(W,H),(0,0,0,0)); s=Image.new('RGBA',(W,H),(12,18,15,0)); s.putalpha(lay.getchannel('A').point(lambda a:int(a*.5)))
    o.alpha_composite(s.filter(ImageFilter.GaussianBlur(8)),(4,6)); o.alpha_composite(lay); o.save(p)
save(t.word_layer(W,H,x0-6.9*u,.40*H,u,C),'film/cut/logo.png')
l=Image.new('RGBA',(W,H),(0,0,0,0)); d=ImageDraw.Draw(l); a,b='Good work starts','with a good fit.'
f=ImageFont.truetype('../fonts/dm.ttf',100); f=ImageFont.truetype('../fonts/dm.ttf',int(100*(x1-x0)*.9/max(d.textlength(a,font=f),d.textlength(b,font=f))))
for i,q in enumerate((a,b)): d.text((x0,.455*H+i*f.size*1.2),q,font=f,fill=C+(255,))
save(l,'film/cut/slogan.png'); print(f.size)
