"""Cut the Laftly film. python3 edit.py  -> film/Laftly film.mp4 (with sound)"""
import subprocess,os,json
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
    im=Image.new('RGBA',(W,H),(0,0,0,0)); x,y,w,h=1262,196+i*146,500,122
    s=Image.new('RGBA',(W,H),(0,0,0,0)); ImageDraw.Draw(s).rounded_rectangle((x,y+10,x+w,y+h+10),24,fill=(10,20,15,110)); im.alpha_composite(s.filter(ImageFilter.GaussianBlur(16)))
    d=ImageDraw.Draw(im); c=['#D9A441','#5B7C99','#A5533F'][i]; d.rounded_rectangle((x,y,x+w,y+h),24,fill='#FBF8F1')
    if sel: d.rounded_rectangle((x-5,y-5,x+w+5,y+h+5),28,outline=c,width=7)
    d.ellipse((x+28,y+34,x+82,y+88),fill=c); d.text((x+108,y+20),['$265','$310','$295'][i],font=F(46),fill='#1E2926'); d.text((x+108,y+74),'Garage door repair',font=F(25),fill='#5B665F')
    if sel: d.line([(x+42,y+62),(x+52,y+72),(x+69,y+50)],fill='#FBF8F1',width=7)
    im.save(p)
def run(a): subprocess.run(['ffmpeg','-v','error','-y',*a],check=True)
for i in range(3): card(i,f'film/cut/c{i}.png',False)
card(0,'film/cut/sel.png',True)
t=Image.new('RGBA',(W,H),(0,0,0,0)); ImageDraw.Draw(t).rounded_rectangle((1262,628,1530,680),26,fill=(24,34,29,215)); ImageDraw.Draw(t).text((1279,635),'Made-up example',font=F(28),fill=CREAM+(235,)); t.save('film/cut/tag.png')
parts=[]
for k,s in enumerate(SHOTS):
    out=f'film/cut/{k:02d}.mp4'; L=s['len']; inp=['-ss',str(s['in']),'-t',str(L-s.get('hold',0)),'-i',f"film/clips/{s['clip']}.mp4"]
    vf='[0:v]'+(f"crop={s['crop']}," if s.get('crop') else '')+f'scale={W}:{H}:flags=lanczos,fps={FPS},setsar=1'+(f",tpad=stop_mode=clone:stop_duration={s['hold']}" if s.get('hold') else '')+'[v0]'; n=1; cur='v0'
    def add(png,st,en=None,rise=0):
        global n,cur,vf,inp
        inp+=['-loop','1','-t',str(L),'-i',png]; vf+=f";[{n}:v]format=rgba,fade=in:st={st}:d=0.35:alpha=1"+(f",fade=out:st={en}:d=0.3:alpha=1" if en else '')+f"[p{n}];[{cur}][p{n}]overlay=0:'{rise}*pow(max(0,1-(t-{st})/0.4),3)':eof_action=pass[v{n}]"; cur=f'v{n}'; n+=1
    if s.get('cards'):
        for i,st in enumerate(s['cards']): add(f'film/cut/c{i}.png',st,None,40)
        add('film/cut/tag.png',s['cards'][0]); add('film/cut/sel.png',s['pick'])
    if s.get('cap'): caption(s['cap'],f'film/cut/cap{k}.png'); add(f'film/cut/cap{k}.png',s.get('capin',.25),None if s.get('capkeep') else L-.35)
    if s.get('logo'): add('film/cut/logo.png',s['logo'],None,16); add('film/cut/slogan.png',s['logo']+.7,None,10)
    vol=s.get('vol',.8); af=f"[0:a]aresample=48000,volume={vol},afade=in:d=0.04,apad,atrim=0:{L},afade=out:st={L-.12}:d=0.12[a]"
    fx=''.join([f",fade=in:d={s['fi']}" if s.get('fi') else '',f",fade=out:st={L-s['fo']}:d={s['fo']}" if s.get('fo') else ''])
    run([*inp,'-filter_complex',vf+f';[{cur}]format=yuv420p{fx}[v];'+af,'-map','[v]','-map','[a]','-t',str(L),'-c:v','libx264','-crf','14','-preset','fast','-c:a','pcm_s16le',out.replace('.mp4','.mov')]); parts.append(out.replace('.mp4','.mov'))
open('film/cut/list.txt','w').write(''.join(f"file '{os.path.basename(p)}'\n" for p in parts))
run(['-f','concat','-safe','0','-i','film/cut/list.txt','-c','copy','film/cut/all.mov'])
T=sum(s['len'] for s in SHOTS); print('length',T)
run(['-i','film/cut/all.mov','-i','film/score.mp3','-filter_complex',f"[1:a]aresample=48000,volume=0.55,apad,atrim=0:{T},afade=out:st={T-2}:d=2[m];[0:a][m]amix=inputs=2:normalize=0,alimiter=limit=0.89,loudnorm=I=-16:TP=-1.5:LRA=11[a]",'-map','0:v','-map','[a]','-c:v','libx264','-crf','17','-preset','slow','-pix_fmt','yuv420p','-c:a','aac','-b:a','192k','-ar','48000','-movflags','+faststart','film/Laftly film.mp4'])
