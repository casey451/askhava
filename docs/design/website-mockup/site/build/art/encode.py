"""Web encodes of the hero4 renders. Reads ../hero4/stills (never writes there), writes assets/hero/.
Run again whenever a render lands, then run build/build.py: the build only uses pictures that exist, and a
picture already encoded is kept when its source is away (hero4 clears its folder while it renders).
   python3 build/art/encode.py [--all]

  hero4 name                 becomes                 what it is
  home_wrong                 home-800, home-1200     the whole home as the story opens (first picture on the page)
  dusk (transparent)         dusk-cut                the home at dusk, for the dark closing band (else home-cut)
  page_business              biz                     top of For businesses (else the water-heater close-up)
  page_privacy               card                    kitchen table with a blank card, behind the privacy card
  yard_, clean_ broken/fixed yard-a/-b, clean-a/-b   Yard care and House cleaning in the services list; the Yard button's before and after
  hero                       done-800, done-1200     the whole home with nothing wrong (finale, About, services)
  hero (transparent master)  home-cut                the same with no background, for the dark closing section
  <scene>_broken / _fixed    <scene>-a / <scene>-b   close-up as found / after the work
  story_repair               <lead>-w                the business at work
  story_<lead>_fixed         <lead>-d                the lead job done, story camera
Of a finished still in hero4/stills/ and the raw one in hero4/stills/raw/, the newest is used.
  NN_name.mp4 (+ .webp)      NN_name.mp4, NN_name    a story clip and its first frame"""
import os,sys,re
from PIL import Image
H=os.path.dirname(os.path.abspath(__file__)); S=H+'/../../../hero4/stills/'; OUT=H+'/../../assets/hero/'
LEAD='garage'
os.makedirs(OUT,exist_ok=True)
def find(name,alpha=False):
    c=[S+'raw/'+name+'.png'] if alpha else [S+name+'.png',S+'raw/'+name+'_page.png']
    c=[p for p in c if os.path.exists(p)]
    return max(c,key=os.path.getmtime) if c else None   # hero4 re-renders into raw/: the newest wins
def open_rgb(p):
    im=Image.open(p)
    if im.mode=='RGBA': bg=Image.new('RGBA',im.size,(247,245,240,255)); bg.alpha_composite(im); im=bg
    return im.convert('RGB')
def soft_edge(im):
    """Fades the alpha to nothing over the outer 7% of each side, so a shadow that runs off the render has no hard edge."""
    from PIL import ImageChops
    w,h=im.size; m=Image.new('L',(256,256),0); px=m.load(); e=18
    for y in range(256):
        for x in range(256): px[x,y]=int(255*min(1,min(x,y,255-x,255-y)/e))
    im.putalpha(ImageChops.multiply(im.getchannel('A'),m.resize((w,h),Image.BILINEAR))); return im
def bloom(im,amount=0.22,thresh=0.80):
    """hero4's lamp glow (src/post.py), so a picture made here from the clear master looks like hero4's own."""
    import numpy as np
    from PIL import ImageFilter
    a=np.asarray(im.convert('RGB')).astype(np.float32)/255; lum=a.max(axis=2); m=np.clip((lum-thresh)/(1-thresh),0,1)**2
    m*=np.clip((lum-a.min(axis=2)-.10)/.25,0,1); src=Image.fromarray((a*m[...,None]*255).astype('uint8')); W=im.size[0]
    b,b2=(np.asarray(src.filter(ImageFilter.GaussianBlur(W*k))).astype(np.float32)/255 for k in (.012,.04))
    return Image.fromarray(np.clip((1-(1-a)*(1-amount*1.6*b)*(1-amount*1.2*b2))*255+.5,0,255).astype('uint8'))
def clean(name):
    """Round 28: a close-up is shown in a clean rounded frame, so it is made from the clear master in raw/, which has
    no soft edge baked in. Returns (source path, True), or the finished picture when there is no clear master."""
    c=S+'raw/'+name+'.png'
    return (c,True) if os.path.exists(c) else (find(name),False)
def put(src,name,w,qa,qw,alpha=False):
    edge=True
    if isinstance(src,tuple): src,edge=src[0],not src[1]
    out=OUT+name+'.avif'
    if not src or (os.path.exists(out) and os.path.getmtime(out)>os.path.getmtime(src) and '--all' not in sys.argv): return
    im=soft_edge(Image.open(src).convert('RGBA')) if alpha else open_rgb(src)
    if not edge: im=bloom(im)
    if im.width!=w: im=im.resize((w,round(w*im.height/im.width)),Image.LANCZOS)
    im.save(out,quality=qa,speed=3); im.save(OUT+name+'.webp',quality=qw,method=6)
    print(name,im.size,os.path.getsize(out),os.path.getsize(OUT+name+'.webp'))
for src,base in ((find('home_wrong'),'home'),(find('hero'),'done')):
    put(src,base+'-1200',1200,58,80); put(src,base+'-800',800,58,80)
put(find('hero',alpha=True),'home-cut',1200,58,80,alpha=True)
# round 20 slots: each is used by the page as soon as it exists (build.py picks the first picture of a slot)
put(find('dusk',alpha=True),'dusk-cut',1200,58,80,alpha=True)   # evening home, no ground: the dark closing band
put(clean('page_business'),'biz',800,58,80)                      # top of For businesses
put(find('timbers_apart'),'timbers-a',960,58,80); put(find('timbers_joined'),'timbers-b',960,58,80)   # About: the name story
# About's showpiece: twenty positions of the two timbers coming together, 960 wide and a 600 phone set.
# All twenty or none (a part set would stutter). TIM_SRC names another folder for trying stand-ins.
TS=os.environ.get('TIM_SRC'); tim=[(TS+'/timbers_%02d_page.png'%i if TS else find('timbers_%02d'%i)) for i in range(20)]
if all(p and os.path.exists(p) for p in tim):
    TO=OUT+'../tim/'; os.makedirs(TO,exist_ok=True)
    for i,p in enumerate(tim):
        for suf,w,qa,qw in (('',960,60,78),('.m',600,56,76)):
            o=TO+'%02d%s.avif'%(i,suf)
            if os.path.exists(o) and os.path.getmtime(o)>os.path.getmtime(p) and '--all' not in sys.argv: continue
            im=open_rgb(p); im=im.resize((w,round(w*im.height/im.width)),Image.LANCZOS)
            im.save(o,quality=qa,speed=3); im.save(o[:-5]+'.webp',quality=qw,method=6)
    print('timbers',sum(os.path.getsize(TO+f) for f in os.listdir(TO) if f.endswith('.avif') and '.m.' not in f)//1024,'KB avif 960;',sum(os.path.getsize(TO+f) for f in os.listdir(TO) if f.endswith('.m.avif'))//1024,'KB avif 600')
put(clean('how_wide'),'how-a',1200,58,80); put(clean('how_wide_work'),'how-w',1200,58,80)            # How it works: the steps' picture
put(clean('page_privacy'),'card',800,58,80)                      # the kitchen table with a blank card: the privacy card's place
names=set(re.sub(r'(_page)?\.png$','',f) for d in (S,S+'raw/') if os.path.isdir(d) for f in os.listdir(d) if f.endswith('.png'))
for n in sorted(names):
    m=re.match(r'([a-z]+)_(broken|fixed)$',n)
    if m and m.group(1)!='story': put(clean(n),m.group(1)+('-a' if m.group(2)=='broken' else '-b'),960,58,80)
    # <scene>_green: the same "after" picture with a green lawn, used by the page once the lawn has been put right
    m=re.match(r'([a-z]+)_green$',n)
    if m: put(clean(n),m.group(1)+'-g',960,58,80)
put(clean('story_repair'),LEAD+'-w',960,58,80); put(clean('story_'+LEAD+'_fixed'),LEAD+'-d',960,58,80)

# Patches for the layered whole-home picture: the part of the pristine plate that covers one problem, with a
# soft edge, to lay over the opening plate. Any mix of fixed and unfixed problems can then be shown from two
# renders. Boxes are x, y, width, height in a 1200 x 800 plate and MUST be re-measured when hero4 changes
# the framing (better: hero4 ships them, see hero4/REQUESTS.md). build.py passes spots.json to the page.
PW,PH=1200,800
SPOTS={'garage':(300,360,190,150),'heater':(548,372,80,125),'fan':(715,195,100,60),'lamps':(758,378,175,150),'ac':(930,465,85,80),'gate':(628,526,84,42)}
# hero4 now ships the rectangles itself (fractions of the frame); they replace the hand-measured ones above.
import json
_sp=next((p for p in (S+'spots.json',S+'raw/spots.json',S+'../spots.json') if os.path.exists(p)),None)
if _sp: SPOTS={n:(round(v['left']*PW),round(v['top']*PH),round(v['width']*PW),round(v['height']*PH)) for n,v in json.load(open(_sp))['spots'].items()}
wrong,prist=find('home_wrong'),find('hero')
if wrong and prist:
    import json
    from PIL import ImageDraw,ImageFilter
    P=open_rgb(prist).resize((PW,PH),Image.LANCZOS)
    for n,(x,y,w,h) in SPOTS.items():
        out=OUT+'fix-'+n+'.avif'
        if os.path.exists(out) and os.path.getmtime(out)>max(os.path.getmtime(prist),os.path.getmtime(_sp) if _sp else 0) and Image.open(out).size==(w,h) and '--all' not in sys.argv: continue
        f=12; m=Image.new('L',(w,h),0); ImageDraw.Draw(m).rounded_rectangle((f,f,w-f,h-f),radius=f,fill=255); m=m.filter(ImageFilter.GaussianBlur(f/2))
        im=P.crop((x,y,x+w,y+h)).convert('RGBA'); im.putalpha(m)
        im.save(out,quality=60,speed=3); im.save(out[:-5]+'.webp',quality=82,method=6); print('fix-'+n,im.size,os.path.getsize(out))
    json.dump({n:[round(x/PW,4),round(y/PH,4),round(w/PW,4),round(h/PH,4)] for n,(x,y,w,h) in SPOTS.items()},open(H+'/spots.json','w'))
# Story clips. hero4 makes them; this brings them in, and with them each clip's first frame and its length.
#   rough cut   hero4/web/animatic/NN_name.mp4            480 x 320, copied as it is
#   finals      hero4/web/story/NN_name.mp4               1200 x 800, for screens 700 px and wider
#               hero4/web/story/NN_name.m.mp4             800 x 534, for phones
# A final beats a rough clip of the same name (any folder not called "animatic" wins), so the swap is this
# script again:  python3 build/build.py --art
# Byte cap: a clip may weigh CAP KB for each second it runs, never under FLOOR and never over TOP (wide: 200 KB
# a second, 150 to 400 KB; phone: 110, 90 to 240). A clip over its cap is encoded again here at the lowest crf
# (best picture) that fits; one under it is copied untouched. Round 14: the first caps (90 and 55 KB a second)
# forced hero4's own trial encode of 01_pushin (452 KB) down to crf 36, which is too rough for a 1200 px
# picture. With these caps the whole story is at most about 4 MB wide and 2.3 MB on a phone, fetched one beat
# ahead and never in the first view.
import glob,shutil,subprocess
CAP={'':200,'.m':110}; FLOOR={'':150,'.m':90}; TOP={'':700,'.m':380}; CRF=range(22,39,2)
# TRIM: the old lights clip opens on the bedroom fan (it glided on from the fan clip). The fan has left the story, so
# that opening is cut off here. Only for a clip of exactly this length: a redrawn clip is never trimmed.
TRIM={'10_fix_lamps':(1.83,.53)}
def fit(src,dst,cap,start=0):
    """Copies src to dst if it is within cap bytes, else re-encodes it (H.264, no sound, same size and rate)."""
    if not start and os.path.getsize(src)<=cap: shutil.copy2(src,dst); return 'as is'
    for crf in CRF:
        subprocess.run(['nice','-n','10','ffmpeg','-v','error','-y','-ss',str(start),'-i',src,'-an','-c:v','libx264','-profile:v','high','-pix_fmt','yuv420p','-crf',str(crf),
                        '-preset','slow','-g','15','-movflags','+faststart','-threads','2',dst+'.tmp.mp4'],check=True)
        if os.path.getsize(dst+'.tmp.mp4')<=cap or crf==CRF[-1]: break
    os.replace(dst+'.tmp.mp4',dst); os.utime(dst,(os.path.getmtime(src),)*2)
    return 'crf %d%s'%(crf,'' if os.path.getsize(dst)<=cap else ' STILL OVER THE CAP')
def length(path,name,man):
    m=json.load(open(man)).get(name,{}) if os.path.exists(man) else {}
    return m.get('seconds') or round(float(subprocess.run(['ffprobe','-v','error','-show_entries','format=duration','-of','csv=p=0',path],capture_output=True,text=True).stdout),2)
if os.environ.get('NO_CLIPS'): sys.exit()   # stills only, while hero4 is still writing clips
# The film's closing piece is made elsewhere (ending/final). END_SRC names another file, for trying a stand-in.
END=[f for f in (os.environ.get('END_SRC') or S+'../../ending/final/15_ending_site.mp4',) if os.path.exists(f)]
best={}
for src in [f for k in ('story','animatic') for f in glob.glob(S+'../web/'+k+'/*.mp4') if re.match(r'\d\d[a-z]?_',os.path.basename(f))]+END:   # these two folders only: hero4 keeps trial encodes elsewhere
    n='15_ending_site' if src in END else os.path.basename(src)[:-4]; rank=('animatic' not in src,os.path.getmtime(src))
    if '.tmp' not in n and (n not in best or rank>best[n][0]): best[n]=(rank,src)
# a phone cut is only used beside a wide cut from the same folder (never a final phone clip over a rough wide one)
best={n:v for n,v in best.items() if not n.endswith('.m') or (n[:-2] in best and os.path.dirname(best[n[:-2]][1])==os.path.dirname(v[1]))}
secs={}; stamp=H+'/clips.src.json'; seen=json.load(open(stamp)) if os.path.exists(stamp) else {}
for f in os.listdir(OUT):          # a clip that hero4 no longer makes, or whose phone cut is gone, leaves the page too
    if re.match(r'\d\d[a-z]?_.*\.mp4$',f) and f[:-4] not in best and not (f.endswith('.m.mp4') and f[:-6] in best and f[:-6]+'.m' not in best): os.remove(OUT+f); print('removed',f)
for n,(_,src) in sorted(best.items()):
    base=n[:-2] if n.endswith('.m') else n; kind='.m' if n.endswith('.m') else ''
    dst=OUT+n+'.mp4'; d=os.path.dirname(src); poster=d+'/'+base+'.webp'
    sig=[src.split('hero4/')[-1],os.path.getmtime(src),os.path.getsize(src)]
    secs[base]=length(src,base,d+'/manifest.json'); cutoff=TRIM[base][1] if TRIM.get(base,(0,))[0]==secs[base] else 0; secs[base]=round(secs[base]-cutoff,2); sig.append(cutoff)
    if seen.get(n)!=sig or not os.path.exists(dst):
        how=fit(src,dst,int(min(TOP[kind],max(FLOOR[kind],CAP[kind]*secs[base]))*1024),cutoff); seen[n]=sig
        print('clip',n,os.path.getsize(src),'->',os.path.getsize(dst),how,secs[base],'s')
        if not kind:
            if os.path.exists(poster) and not cutoff: shutil.copy2(poster,OUT+base+'.webp')
            else:
                subprocess.run(['ffmpeg','-v','error','-y','-i',dst,'-frames:v','1',OUT+base+'.png'],check=True)
                im=Image.open(OUT+base+'.png').convert('RGB'); im.thumbnail((1200,800)); im.save(OUT+base+'.webp',quality=80,method=6); os.remove(OUT+base+'.png')
            im=Image.open(OUT+base+'.webp').convert('RGB'); im.thumbnail((800,534),Image.LANCZOS); im.save(OUT+base+'.m.webp',quality=80,method=6)   # phones
    # a clip delivered in one size only (the closing piece): its phone cut is made here
    if not kind and base+'.m' not in best and (seen.get(n+'#m')!=sig or not os.path.exists(OUT+n+'.m.mp4')):
        subprocess.run(['nice','-n','10','ffmpeg','-v','error','-y','-i',src,'-an','-vf','scale=800:534:flags=lanczos','-c:v','libx264','-profile:v','high','-pix_fmt','yuv420p','-crf','27','-preset','slow','-g','15','-movflags','+faststart','-threads','2',OUT+n+'.m.mp4'],check=True)
        seen[n+'#m']=sig; json.dump(seen,open(stamp,'w'))
if secs: json.dump(secs,open(H+'/clips.json','w')); json.dump(seen,open(stamp,'w'))
# A clip's manifest entry may say when its cure begins ("cue", seconds from its start): the tick lands then.
_m=S+'../web/story/manifest.json'; _man=json.load(open(_m)) if os.path.exists(_m) else {}
json.dump({k:v['cue'] for k,v in _man.items() if isinstance(v,dict) and 'cue' in v and not k.endswith('.m')},open(H+'/clips.cue.json','w'))
# Where each clip is a cut-out (the whole home on the page) and where it is a picture in the rounded frame, read from
# the clip itself: the share of the frame's edge line (5.2% in from the sides, 7.75% from top and bottom) that is not
# page colour. clips.cam.json: name -> [framed at its start, framed at its end, seconds in when that changes].
# A manifest entry may say it instead: "cam": [1, 1, 0].
import numpy as np
def framed(path,sec):
    raw=subprocess.run(['ffmpeg','-v','error','-i',path,'-vf','fps=20,scale=120:80','-f','rawvideo','-pix_fmt','rgb24','-'],capture_output=True).stdout
    f=np.frombuffer(raw,np.uint8).reshape(-1,80,120,3).astype(int); x,y=6,6
    line=np.concatenate([f[:,y,x:-x],f[:,-y-1,x:-x],f[:,y:-y,x],f[:,y:-y,-x-1]],axis=1); on=(np.abs(line-(246,244,240)).max(axis=2)>22).mean(axis=1)>.34
    a,b=int(on[0]),int(on[-1]); k=next((i for i,v in enumerate(on) if v==on[-1]),0) if a!=b else 0
    return [a,b,round(k/20,2)]
cams={}
for n in secs: cams[n]=_man.get(n,{}).get('cam') or framed(OUT+n+'.mp4',secs[n])
json.dump(cams,open(H+'/clips.cam.json','w')); print(cams)
# The manifest may also set the story itself, under "_story": {"beats": {"say": ["01_pushin","02_say"], ...}, "also":
# ["heater","lamps","ac","gate"], "cards": [0.2,1.1,2.3]}; what it does not name stays as in src/boot.js.
json.dump(_man.get('_story',{}),open(H+'/clips.story.json','w'))
print(' '.join(sorted(f[:-5] for f in os.listdir(OUT) if f.endswith('.avif'))))
