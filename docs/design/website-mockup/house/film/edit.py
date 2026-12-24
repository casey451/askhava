"""Cut the Laftly film. python3 edit.py  -> film/Laftly film.mp4 (with sound)"""
import subprocess,os,json,re
from PIL import Image,ImageDraw,ImageFont,ImageFilter
os.chdir('/tmp/claude-0/s/471770139541/scratchpad/runway'); os.makedirs('film/cut',exist_ok=True)
W,H=1920,1080; FT='../fonts/dm.ttf'; FPS=24
CREAM=(250,245,234)
# clip, in, length, caption, sound level, optional zoom crop
SHOTS=json.load(open('film/shots.json'))
def F(s): return ImageFont.truetype(FT,s)
def caption(t,p):
    im=Image.new('RGBA',(W,H),(0,0,0,0)); g=Image.new('L',(W,H),0); ImageDraw.Draw(g).rectangle((0,H-200,W,H+200),fill=165); g=g.filter(ImageFilter.GaussianBlur(75))
    im.paste((8,16,13,255),mask=None) if 0 else None
    sh=Image.new('RGBA',(W,H),(8,16,13,255)); sh.putalpha(g); im.alpha_composite(sh)
    d=ImageDraw.Draw(im); f=F(70); w=d.textlength(t,font=f); d.text(((W-w)/2,H-158),t,font=f,fill=CREAM+(255,)); im.save(p)
def card(i,p,sel):
    im=Image.new('RGBA',(W,H),(0,0,0,0)); x,y,w,h=1340,232+i*150,330,124
    s=Image.new('RGBA',(W,H),(0,0,0,0)); ImageDraw.Draw(s).rounded_rectangle((x,y+10,x+w,y+h+10),24,fill=(10,20,15,110)); im.alpha_composite(s.filter(ImageFilter.GaussianBlur(16)))
    d=ImageDraw.Draw(im); c=['#D9A441','#5B7C99','#A5533F'][i]; d.rounded_rectangle((x,y,x+w,y+h),24,fill='#FBF8F1')
    if sel: d.rounded_rectangle((x-5,y-5,x+w+5,y+h+5),28,outline=c,width=7)
    d.ellipse((x+34,y+35,x+88,y+89),fill=c); d.text((x+120,y+62),['$265','$310','$295'][i],font=F(66),fill='#1E2926',anchor='lm')
    if sel: d.line([(x+48,y+63),(x+58,y+73),(x+75,y+51)],fill='#FBF8F1',width=7)
    im.save(p)
def run(a): subprocess.run(['ffmpeg','-v','error','-y',*a],check=True)
for i in range(3): card(i,f'film/cut/c{i}.png',False)
card(2,'film/cut/sel.png',True)
for i in (0,1):  # once one is picked, the other two step back
    q=Image.open(f'film/cut/c{i}.png'); q.putalpha(q.getchannel('A').point(lambda a:int(a*.5))); q.save(f'film/cut/d{i}.png')
def say(t,p,x=790,y=520,h=108,fs=52,c='#235A47'):
    im=Image.new('RGBA',(W,H),(0,0,0,0)); f=F(fs); w=int(ImageDraw.Draw(im).textlength(t,font=f))+76
    s=Image.new('RGBA',(W,H),(0,0,0,0)); ImageDraw.Draw(s).rounded_rectangle((x,y+10,x+w,y+h+10),34,fill=(5,12,9,130)); im.alpha_composite(s.filter(ImageFilter.GaussianBlur(16)))
    d=ImageDraw.Draw(im); d.rounded_rectangle((x,y,x+w,y+h),34,fill=c); d.polygon([(x+30,y+h-6),(x+84,y+h-6),(x+14,y+h+34)],fill=c); d.text((x+38,y+h/2),t,font=f,fill='#FBF8F1',anchor='lm'); im.save(p)
say('The garage door won’t go up.','film/cut/say.png')
for i in range(3): say('The garage door won’t go up.',f'film/cut/nag{i}.png',1226,70+i*134,92,42,'#59615D')
def chip(t,p,x,y):   # what the phone says back
    im=Image.new('RGBA',(W,H),(0,0,0,0)); f=F(44); w=int(ImageDraw.Draw(im).textlength(t,font=f))+132; h=92
    s=Image.new('RGBA',(W,H),(0,0,0,0)); ImageDraw.Draw(s).rounded_rectangle((x,y+10,x+w,y+h+10),46,fill=(5,12,9,130)); im.alpha_composite(s.filter(ImageFilter.GaussianBlur(16)))
    d=ImageDraw.Draw(im); d.rounded_rectangle((x,y,x+w,y+h),46,fill='#59615D')
    im.alpha_composite(Image.open('film/cut/phone.png').convert('RGBA').resize((54,54),Image.LANCZOS),(x+30,y+19)); d.text((x+96,y+h/2),t,font=f,fill='#FBF8F1',anchor='lm'); im.save(p)
for i,t in enumerate(['No answer.','Voicemail.','Maybe next week.']): chip(t,f'film/cut/chip{i}.png',960,130+i*126)
parts=[]
for k,s in enumerate(SHOTS):
    out=f'film/cut/{k:02d}.mp4'; L=s['len']; inp=['-ss',str(s['in']),'-t',str(L-s.get('hold',0)),'-i',f"film/clips/{s['clip']}.mp4"]
    vf='[0:v]'+(f"crop={s['crop']}," if s.get('crop') else '')+f'scale={W}:{H}:flags=lanczos,fps={FPS},setsar=1'+(f",tpad=stop_mode=clone:stop_duration={s['hold']}" if s.get('hold') else '')+'[v0]'; n=1; cur='v0'
    def add(png,st,en=None,rise=0):
        global n,cur,vf,inp
        inp+=['-loop','1','-t',str(L),'-i',png]; vf+=f";[{n}:v]format=rgba,fade=in:st={st}:d=0.35:alpha=1"+(f",fade=out:st={en}:d=0.3:alpha=1" if en else '')+f"[p{n}];[{cur}][p{n}]overlay=0:'{rise}*pow(max(0,1-(t-{st})/0.4),3)':eof_action=pass[v{n}]"; cur=f'v{n}'; n+=1
    if s.get('cards'):
        for i,st in enumerate(s['cards']): add(f'film/cut/c{i}.png',st,s['pick'] if i<2 else None,40)
        for i in (0,1): add(f'film/cut/d{i}.png',s['pick'])
        add('film/cut/sel.png',s['pick'])
    for i,st in enumerate(s.get('chip',[])): add(f'film/cut/chip{i}.png',st,3.65,24)
    for i,st in enumerate(s.get('nag',[])): add(f'film/cut/nag{i}.png',st,3.6,24)
    if s.get('say'): add('film/cut/say.png',s['say'][0],s['say'][1],30)
    if s.get('cap'): caption(s['cap'],f'film/cut/cap{k}.png'); add(f'film/cut/cap{k}.png',s.get('capin',.25),None if s.get('capkeep') else L-.35)
    for m,(t_,a_,b_) in enumerate(s.get('caps',[])): caption(t_,f'film/cut/cap{k}_{m}.png'); add(f'film/cut/cap{k}_{m}.png',a_,b_-.3)
    if s.get('logo'): add('film/cut/logo.png',s['logo'],None,16); add('film/cut/slogan.png',s['logo']+.7,None,10)
    vol=s.get('vol',.8); af=f"[0:a]aresample=48000,volume={vol},afade=in:d=0.04,apad,atrim=0:{L},afade=out:st={L-.12}:d=0.12[a]"
    fx=''.join([f",fade=in:d={s['fi']}" if s.get('fi') else '',f",fade=out:st={L-s['fo']}:d={s['fo']}" if s.get('fo') else ''])
    run([*inp,'-filter_complex',vf+f';[{cur}]format=yuv420p{fx}[v];'+af,'-map','[v]','-map','[a]','-t',str(L),'-c:v','libx264','-crf','14','-preset','fast','-c:a','pcm_s16le',out.replace('.mp4','.mov')]); parts.append(out.replace('.mp4','.mov'))
open('film/cut/list.txt','w').write(''.join(f"file '{os.path.basename(p)}'\n" for p in parts))
run(['-f','concat','-safe','0','-i','film/cut/list.txt','-c','copy','film/cut/all.mov'])
T=sum(s['len'] for s in SHOTS); print('length',T)
# Music: the first score (C minor) carries the trouble; from "Tell Laftly once" a second one (C major) carries the help.
# Second score, 109 BPM, bars of 2.2018 s on 2.191+k*bar: drums at 8.80, melody at 17.60, last chord at 35.21. It starts on
# the bar at 6.59 so the drums meet the shop lights and the melody meets the arrival; bar F is played twice so the
# last chord meets the name.
TURN=15.66; b=lambda k:2.191+k*240/109-.012
af=(f"[1:a]atempo=0.925,aresample=48000,volume=0.55,atrim=0:{TURN+.5},afade=out:st={TURN-1.3}:d=1.6[m1];"
 f"[2:a]aresample=48000,asplit[a][b];[a]atrim={b(2)}:{b(11)+.03},asetpts=PTS-STARTPTS,afade=in:d=0.05[a1];[b]atrim={b(10)-.03}:43,asetpts=PTS-STARTPTS[b1];"
 f"[a1][b1]acrossfade=d=0.06:c1=qsin:c2=qsin,volume='0.575*if(gt(t,{b(15)-b(2)+240/109-.02}),1.7,1)':eval=frame,adelay={int(TURN*1000)}:all=1[m2];"
 f"[0:a][m1][m2]amix=inputs=3:normalize=0:duration=first,afade=out:st={T-1.2}:d=1.2")
MUS=['-i','film/cut/all.mov','-i','film/score.mp3','-i','film/score2t.wav']
r=subprocess.run(['ffmpeg','-hide_banner','-nostats',*MUS,'-filter_complex',af+',ebur128[a]','-map','[a]','-f','null','-'],capture_output=True,text=True).stderr
I=float(re.findall(r'I:\s+(-?[\d.]+) LUFS',r)[-1]); print('loudness before',I)
# one fixed gain, so the quiet start stays quieter than the happy half
run([*MUS,'-filter_complex',af+f',volume={-16-I}dB,alimiter=limit=0.76:level=false[a]','-map','0:v','-map','[a]','-c:v','libx264','-crf','17','-preset','slow','-pix_fmt','yuv420p','-c:a','aac','-b:a','192k','-ar','48000','-movflags','+faststart','film/Laftly film.mp4'])
