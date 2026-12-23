import subprocess,os,sys
from PIL import Image,ImageDraw,ImageFont,ImageFilter
os.chdir('/tmp/claude-0/s/471770139541/scratchpad/runway')
F='../ending/wip/newsreader.ttf'; W,H=1280,720
S=[('n01','First, it was the garage door.',2.8),('n02','Then the water heater.',2.6),('n03','Then the AC. And, of course, the lights.',3.2),('n05','So you say what’s wrong. Just once.',3.2),('n06','Local businesses that want the job send you a quote.',3.4),
('n07','You pick the one that fits. Or none.',3.6),('n08','The business you pick gets to work.',3),('n09','One thing gets fixed.',2.4),('n10a','Then another.',1.9),('n10b','And another.',1.9),('n10c','And another.',1.9),('n11','And you can breathe again.',3.4),('n12','',4.5)]
def cards(im):
    d=ImageDraw.Draw(im); f=ImageFont.truetype(F,32); g=ImageFont.truetype(F,20)
    for i,(c,p) in enumerate([('#D9A441','$265'),('#5B7C99','$310'),('#A5533F','$295')]):
        x,y=850,140+i*94; d.rounded_rectangle((x,y,x+310,y+80),14,fill='#FBF8F1'); d.rounded_rectangle((x+14,y+16,x+20,y+64),3,fill=c)
        d.text((x+36,y+20),p,font=f,fill='#1E2926'); d.text((x+124,y+29),'Garage door repair',font=g,fill='#55605B')
    d.rounded_rectangle((846,136,1164,224),17,outline='#D9A441',width=4); d.text((852,426),'Made-up example',font=g,fill='#FBF8F1')
os.makedirs('film/an',exist_ok=True); L=[]
for n,c,t in S:
    im=Image.open(f'film/stills/{n}.png').convert('RGB').resize((W,H),Image.LANCZOS)
    if n=='n07': cards(im)
    if c:
        f=ImageFont.truetype(F,50); o=Image.new('L',(W,H),0); d=ImageDraw.Draw(o); w=d.textlength(c,font=f); d.text(((W-w)/2,H-104),c,font=f,fill=255)
        g=Image.new('L',(W,H),0); ImageDraw.Draw(g).rectangle((0,H-170,W,H),fill=150); g=g.filter(ImageFilter.GaussianBlur(45))
        im.paste((10,18,15),mask=g); im.paste((250,245,234),mask=o)
    p=f'film/an/{n}.png'; im.save(p); L.append((p,t))
a=[];fl='';
for i,(p,t) in enumerate(L):
    a+=['-loop','1','-t',str(t),'-i',p]; fl+=f'[{i}]fps=24,format=yuv420p,setsar=1[v{i}];'
fl+=''.join(f'[v{i}]' for i in range(len(L)))+f'concat=n={len(L)}[o]'
subprocess.run(['ffmpeg','-v','error','-y',*a,'-filter_complex',fl,'-map','[o]','-c:v','libx264','-crf','20','-movflags','+faststart','film/Laftly story preview.mp4'],check=True)
