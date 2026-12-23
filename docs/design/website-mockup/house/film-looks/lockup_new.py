import io,sys,cairosvg
from PIL import Image,ImageDraw,ImageFont,ImageFilter
sys.path.insert(0,'ending'); import looks_type as t
im=Image.open('runway/out/ending_plate.png').convert('RGBA'); W,H=im.size
x0,x1=int(.63*W),int(.94*W); u=(x1-x0)/(262.4-6.9)
C=(246,239,225); lay=t.word_layer(W,H,x0-6.9*u,.47*H,u,C)
f=ImageFont.truetype('ending/wip/newsreader.ttf',10); s=t.SLOGAN['en']; d=ImageDraw.Draw(lay)
px=10*(x1-x0)/d.textlength(s,font=f); f=ImageFont.truetype('ending/wip/newsreader.ttf',int(px))
d.text((x0,.535*H),s,font=f,fill=C+(240,))
sh=Image.new('RGBA',im.size,(0,0,0,0)); sh.putalpha(lay.getchannel('A').point(lambda a:int(a*.45)))
sh=sh.filter(ImageFilter.GaussianBlur(9)); im.alpha_composite(sh,(6,8)); im.alpha_composite(lay)
im.convert('RGB').save('runway/out/Ending logo and slogan.png')
