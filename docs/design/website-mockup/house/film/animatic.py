import subprocess,os,sys
from PIL import Image,ImageDraw,ImageFont,ImageFilter
os.chdir('/tmp/claude-0/s/471770139541/scratchpad/runway')
F='../ending/wip/newsreader.ttf'; W,H=1280,720
S=[('n01','The garage door.',3),('n02','The water heater.',2.6),('n03','The AC. Then the lights.',2.8),('n05','Say what’s wrong. Once.',3),('n06','Businesses that want the job send a quote.',3),
('n07','Pick one, or none.',3.4),('n08','The business you pick does the work.',3),('n09','',2.6),('n10a','A leak.',1.9),('n10b','The lights.',1.9),('n10c','The AC.',1.9),('n11','A weight off your shoulders.',3.2),('n12','',4)]
def cards(im):
    d=ImageDraw.Draw(im); f=ImageFont.truetype(F,24)
    for i,c in enumerate(['#D9A441','#5B7C99','#A5533F']):
        x,y=850,150+i*92; d.rounded_rectangle((x,y,x+300,y+76),12,fill='#FBF8F1'); d.rounded_rectangle((x,y,x+10,y+76),4,fill=c)
        d.text((x+30,y+22),['A quote','Another quote','A third quote'][i],font=f,fill='#1E2926')
    if True: d.rounded_rectangle((846,146,1154,230),14,outline='#D9A441',width=4)
os.makedirs('film/an',exist_ok=True); L=[]
for n,c,t in S:
    im=Image.open(f'film/stills/{n}.png').convert('RGB').resize((W,H),Image.LANCZOS)
    if n=='n07': cards(im)
    if c:
        f=ImageFont.truetype(F,46); o=Image.new('L',(W,H),0); d=ImageDraw.Draw(o); w=d.textlength(c,font=f); d.text(((W-w)/2,H-104),c,font=f,fill=255)
        g=Image.new('L',(W,H),0); ImageDraw.Draw(g).rectangle((0,H-170,W,H),fill=150); g=g.filter(ImageFilter.GaussianBlur(45))
        im.paste((10,18,15),mask=g); im.paste((250,245,234),mask=o)
    p=f'film/an/{n}.png'; im.save(p); L.append((p,t))
a=[];fl='';
for i,(p,t) in enumerate(L):
    a+=['-loop','1','-t',str(t),'-i',p]; fl+=f'[{i}]fps=24,format=yuv420p,setsar=1[v{i}];'
fl+=''.join(f'[v{i}]' for i in range(len(L)))+f'concat=n={len(L)}[o]'
subprocess.run(['ffmpeg','-v','error','-y',*a,'-filter_complex',fl,'-map','[o]','-c:v','libx264','-crf','20','-movflags','+faststart','film/Laftly story preview.mp4'],check=True)
