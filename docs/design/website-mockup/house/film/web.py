"""Web cuts of the film, no words burned in (the page adds them, in both languages).
python3 web.py -> film/web/film.mp4 (16:9), film.m.mp4 (4:5, follows the action), first/last frames."""
import json,subprocess,os
os.chdir('/tmp/claude-0/s/471770139541/scratchpad/runway')
S=json.load(open('film/shots.json')); W='film/web/'
def run(*a): subprocess.run(['ffmpeg','-v','error','-y',*map(str,a)],check=True)
# centre of the 4:5 window (share of the width); a move is (from,to,start,end) in seconds
PAN={'f01':.45,'f02':.555,'f03':(.50,.43,3.4,4.2),'f05':.35,'f06':.33,'f07':.40,'f08':(.53,.42,3.0,3.9),'f09c':(.30,.66,1.25,2.0),'f10a':(.33,.655,2.0,2.6),'f10b':(.30,.74,.55,1.3),'f10c':(.34,.70,1.3,2.1)}
def x(p):
    if not isinstance(p,tuple): return f'{p*1920-432:.0f}'
    a,b,s,e=p; u=f'clip((t-{s})/{e-s},0,1)'; return f"'{a*1920-432:.0f}+{(b-a)*1920:.0f}*({u}*{u}*(3-2*{u}))'"
wide=[];tall=[]
for k,s in enumerate(S):
    L=s['len'] if not s.get('hold') else 8.4; h=max(0,L-7.0) if s.get('hold') else 0; src=f"film/clips/{s['clip']}.mp4"
    fx=(f",fade=in:d={s['fi']}" if s.get('fi') else '')+(f",fade=out:st={L-s['fo']}:d={s['fo']}" if s.get('fo') else '')
    hold=f",tpad=stop_mode=clone:stop_duration={h}" if h else ''
    base=['-ss',s['in'],'-t',L-h,'-i',src]
    enc=['-an','-t',L,'-c:v','libx264','-crf','12','-pix_fmt','yuv420p']
    run(*base,'-vf','scale=1920:1080,fps=24,setsar=1'+hold+fx,*enc,W+f'w{k:02d}.mp4')
    if s['clip']=='s12_a':
        v=f"[0:v]scale=1920:1080,fps=24,setsar=1,crop=1172:1080:76:0,split[a][b];[a]crop=1172:180:0:0,scale=1172:565[t];[b]crop=1172:900:0:180[u];[t][u]vstack,scale=864:1080{hold}{fx}[v]"
    else: v=f"[0:v]scale=1920:1080,fps=24,setsar=1,crop=864:1080:x={x(PAN[s['clip']])}:y=0{hold}{fx}[v]"
    run(*base,'-filter_complex',v,'-map','[v]',*enc,W+f't{k:02d}.mp4'); wide.append(f'w{k:02d}.mp4'); tall.append(f't{k:02d}.mp4')
T=sum(s['len'] for s in S)-1.6
for n,l,sz,crf in (('film',wide,'1600:900',26),('film.m',tall,'800:1000',27)):
    open(W+'l.txt','w').write(''.join(f"file '{p}'\n" for p in l))
    run('-f','concat','-safe','0','-i',W+'l.txt','-i','film/Laftly film.mp4','-map','0:v','-map','1:a','-t',T,'-vf',f'scale={sz}:flags=lanczos','-af',f'afade=out:st={T-1.2}:d=1.2','-c:v','libx264','-preset','slow','-crf',crf,'-g','96','-pix_fmt','yuv420p','-c:a','aac','-b:a','96k','-movflags','+faststart',W+n+'.mp4')
    run('-f','concat','-safe','0','-i',W+'l.txt','-frames:v','1',W+n+'-first.png')
    run('-sseof','-0.1','-i',W+l[-1],'-frames:v','1','-update','1',W+n+'-last.png')
print(T,[round(sum(s['len'] for s in S[:i]),2) for i in range(len(S))])
