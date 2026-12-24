"""The power is out: turn off this house's lamp, doorway and window in the porch shot (f05i -> f05k).
python3 dark.py. The regions are drawn on the first picture and follow the slow push-in; the figure is cut out
picture by picture so the cardigan, face and phone glow keep their own light. The neighbours stay lit."""
import cv2,numpy as np,subprocess
C='film/clips/'; W,H=1920,1080
r=subprocess.run(['ffmpeg','-v','error','-i',C+'f05i.mp4','-vf','fps=24','-pix_fmt','bgr24','-f','rawvideo','-'],capture_output=True).stdout
F=np.frombuffer(r,np.uint8).reshape(-1,H,W,3); n=len(F); print(n)
def poly(*p):
    m=np.zeros((H,W),np.uint8)
    for q in p: cv2.fillPoly(m,[np.array(q,np.int32)],255)
    return m
glow=poly([(238,195),(452,240),(452,372),(238,372)],[(238,195),(280,215),(280,800),(238,845)],[(732,300),(822,316),(812,572),(732,572)],[(526,256),(594,256),(594,346),(526,346)])
door=poly([(254,205),(452,242),(452,812),(254,838)])
floor=poly([(150,800),(470,800),(520,900),(150,900)])
house=poly([(0,0),(790,0),(1030,225),(925,250),(925,700),(760,800),(855,822),(860,905),(620,960),(140,985),(0,900)])
sift=cv2.ORB_create(6000); g0=cv2.cvtColor(F[0],cv2.COLOR_BGR2GRAY)
still=np.full((H,W),255,np.uint8); still[440:1010,430:830]=0
k0,d0=sift.detectAndCompute(g0,still); bf=cv2.BFMatcher(cv2.NORM_HAMMING,True)
def track(f):
    k,d=sift.detectAndCompute(cv2.cvtColor(f,cv2.COLOR_BGR2GRAY),None); m=sorted(bf.match(d0,d),key=lambda x:x.distance)[:1500]
    A,_=cv2.estimateAffinePartial2D(np.float32([k0[x.queryIdx].pt for x in m]),np.float32([k[x.trainIdx].pt for x in m]),ransacReprojThreshold=2); return A
A=np.array([track(f) for f in F]); t=np.arange(n)
for i in range(2):
    for j in range(3): A[:,i,j]=np.polyval(np.polyfit(t,A[:,i,j],5),t)   # a camera move is smooth
prev=None; bgd=np.zeros((1,65)); fgd=np.zeros((1,65)); fig0=poly([(592,592),(535,622),(505,670),(490,740),(465,780),(462,850),(490,870),(525,868),(610,930),(616,975),(705,985),(705,958),(790,962),(795,940),(752,905),(738,770),(745,745),(740,700),(748,684),(715,684),(690,710),(688,680),(665,632),(692,612),(701,560),(690,522),(650,504),(612,520),(598,565)]); M0=None
def warp(m,a,b=0):
    m=cv2.warpAffine(m,a,(W,H),borderMode=cv2.BORDER_REPLICATE)
    return (cv2.GaussianBlur(m,(0,0),b) if b else m).astype(np.float32)/255
RAW=[]
for i,f in enumerate(F):
    # the figure
    s=cv2.resize(f,(W//2,H//2),interpolation=cv2.INTER_AREA)
    # certain background: what has not changed since the first picture (once the camera move is taken out) and was not the figure then
    K=np.ones((3,3),np.uint8); half=lambda a:cv2.resize(a,(W//2,H//2),interpolation=cv2.INTER_AREA)
    base=half(cv2.warpAffine(fig0 if M0 is None else M0,A[i],(W,H)))
    df=cv2.GaussianBlur(np.abs(s.astype(np.float32)-half(cv2.warpAffine(F[0],A[i],(W,H))).astype(np.float32)).max(2),(0,0),2.5)
    near=cv2.dilate(base,K,iterations=3 if M0 is None else 34)>0
    moved=(df>15)&near
    m=np.full(base.shape,cv2.GC_BGD,np.uint8); m[moved]=cv2.GC_PR_FGD; m[cv2.dilate(base,K,iterations=2)>0]=cv2.GC_PR_FGD
    if M0 is None: m[cv2.erode(base,K,iterations=5)>127]=cv2.GC_FGD
    bgd=np.zeros((1,65)); fgd=np.zeros((1,65))
    cv2.grabCut(s,m,None,bgd,fgd,4,cv2.GC_INIT_WITH_MASK)
    q=np.where((m==1)|(m==3),255,0).astype(np.uint8); q=cv2.morphologyEx(cv2.morphologyEx(q,cv2.MORPH_OPEN,K),cv2.MORPH_CLOSE,np.ones((7,7),np.uint8))
    c,l,st,_=cv2.connectedComponentsWithStats(q); q=np.where(l==1+np.argmax(st[1:,4]),255,0).astype(np.uint8) if c>1 else q
    q=cv2.morphologyEx(q,cv2.MORPH_OPEN,np.ones((9,9),np.uint8)); fig=cv2.resize(q,(W,H),interpolation=cv2.INTER_LINEAR); prev=1; M0=np.where(fig>127,255,0).astype(np.uint8) if M0 is None else M0
    RAW.append(fig)
# The head is the part a cutout loses (pale phone light on it, a pale post behind it), so it is drawn: its path is keyed by
# eye on seven pictures, sharpened on the frames where the cutout did find it, and smoothed over time.
keys=np.array([(0,651,571),(24,645,571),(48,630,577),(60,621,577),(72,605,571),(84,590,568),(95,556,556),(125,556,556)],float)
zoom=np.hypot(A[:,0,0],A[:,1,0]); hx=np.interp(t,keys[:,0],keys[:,1]); hy=np.interp(t,keys[:,0],keys[:,2]); fit=[]
for i in range(n):
    r=np.zeros((H,W),np.uint8); cv2.ellipse(r,((hx[i],hy[i]),(150,170),0),255,-1); m=cv2.bitwise_and(RAW[i],r); m[int(hy[i]+48):]=0
    area=(m>127).sum(); want=np.pi*52*64*zoom[i]**2
    if area>.72*want:
        c=max(cv2.findContours((m>127).astype(np.uint8),cv2.RETR_EXTERNAL,cv2.CHAIN_APPROX_NONE)[0],key=cv2.contourArea)[:,0]; c=c[c[:,1]<hy[i]+34]
        e=cv2.fitEllipse(c.astype(np.float32)); a,b=sorted(e[1])
        if abs(e[0][0]-hx[i])<26 and abs(e[0][1]-hy[i])<26 and 88<a<150 and 110<b<175: fit.append((i,e[0][0],e[0][1],a,b,(e[2]+90)%180-90))
fit=np.array(fit); print('head found on',len(fit),'of',n)
def smooth(k):
    v=np.interp(t,fit[:,0],fit[:,k]); v=np.array([np.median(v[max(0,i-4):i+5]) for i in range(n)]); return np.array([v[max(0,i-2):i+3].mean() for i in range(n)])
HX,HY,HA,HB,HT=[smooth(k) for k in range(1,6)]
print([(int(HX[i]),int(HY[i]),int(HA[i]),int(HB[i]),int(HT[i])) for i in (0,12,24,36,48,60,72,84,95)])
inv=[cv2.invertAffineTransform(a) for a in A]; ST=[cv2.warpAffine(RAW[i],inv[i],(W,H)) for i in range(n)]
POST=poly([(676,140),(746,140),(746,672),(676,672)]); TRIM=poly([(380,180),(506,180),(506,900),(380,900)]); LOW=poly([(676,672),(746,672),(746,800),(676,800)]); MAT=poly([(240,792),(500,792),(500,900),(240,900)])
def figure(i):
    m=np.median(np.stack(ST[max(0,i-3):i+4]),0).astype(np.uint8); m=cv2.warpAffine(m,A[i],(W,H))
    m=np.where(m>127,255,0).astype(np.uint8)
    cv2.ellipse(m,((HX[i],HY[i]),(HA[i]+1,HB[i]+1),HT[i]),255,-1)
    z=zoom[i]; cv2.line(m,(int(HX[i]-6*z),int(HY[i]+30*z)),(int(HX[i]-14*z),int(HY[i]+84*z)),255,int(34*z)); cv2.line(m,(int(HX[i]-14*z),int(HY[i]+84*z)),(int(HX[i]-4*z),int(HY[i]+128*z)),255,int(30*z))
    # the lamp-lit edges of the cardigan, and the far hand, are often missed: near the cutout, anything as strongly
    # coloured as wool or wood belongs to the figure (siding, door trim and post are far paler)
    x=cv2.GaussianBlur(F[i],(0,0),1.2).astype(np.float32); B,G,R=x[...,0],x[...,1],x[...,2]; X=np.arange(W)[None]; yy=np.arange(H)[:,None]
    sat=(R-B)/np.maximum(R,1); near=cv2.dilate(m,np.ones((3,3),np.uint8),iterations=26)>0
    up=yy<HY[i]+262*z
    add=near&up&(R>62)&(R>G+12)&(sat>np.where(X>HX[i]+20*z,.27 if 24<=i<=48 else .37,.45))
    add&=~(cv2.warpAffine(POST,A[i],(W,H))>127); add&=~((cv2.warpAffine(TRIM,A[i],(W,H))>127)&(sat<.62)); add&=~((cv2.warpAffine(LOW,A[i],(W,H))>127)&(sat<.46)); add&=~(cv2.warpAffine(MAT,A[i],(W,H))>127)
    add=cv2.morphologyEx(add.astype(np.uint8)*255,cv2.MORPH_OPEN,np.ones((3,3),np.uint8))
    m=cv2.morphologyEx(cv2.bitwise_or(m,add),cv2.MORPH_CLOSE,np.ones((9,9),np.uint8))
    thin=(m>0)&(cv2.erode(m,np.ones((3,3),np.uint8),iterations=13)==0)
    head=np.zeros((H,W),np.uint8); cv2.ellipse(head,((HX[i],HY[i]),(HA[i],HB[i]),HT[i]),255,-1)
    pale=thin&up&(head==0)&(X<HX[i]-30*z)&(sat<.36)
    wide=(m>0)&(cv2.erode(m,np.ones((3,3),np.uint8),iterations=32)==0); pale|=wide&(head==0)&(cv2.warpAffine(TRIM,A[i],(W,H))>127)&(cv2.GaussianBlur(sat.astype(np.float32),(0,0),2)<.62)
    k=np.where(pale,0,m).astype(np.uint8); k=cv2.morphologyEx(k,cv2.MORPH_OPEN,np.ones((5,5),np.uint8))
    c,l,st_,_=cv2.connectedComponentsWithStats(k); k=np.where(l==1+np.argmax(st_[1:,4]),255,0).astype(np.uint8)
    return k
out=subprocess.Popen(['ffmpeg','-v','error','-y','-f','rawvideo','-pix_fmt','bgr24','-s','1920x1080','-r','24','-i','-','-i',C+'f05i.mp4','-map','0:v','-map','1:a?','-c:v','libx264','-crf','12','-preset','slow','-pix_fmt','yuv420p','-c:a','copy',C+'f05k.mp4'],stdin=subprocess.PIPE)
FIG=[cv2.warpAffine(figure(i),inv[i],(W,H)) for i in range(n)]
for i,f in enumerate(F):
    fig=cv2.warpAffine(np.median(np.stack(FIG[max(0,i-2):i+3]),0).astype(np.uint8),A[i],(W,H))
    F1=(cv2.GaussianBlur(fig,(0,0),1.6).astype(np.float32)/255)[...,None]
    if i in (0,30,60,94): cv2.imwrite(f'../jury/fm/m{i}.png',fig)
    x=f.astype(np.float32); B,G,R=x[...,0],x[...,1],x[...,2]; Y=(.11*B+.59*G+.3*R)[...,None]
    warm=np.clip((R-B-28)/45,0,1)*np.clip((R-70)/50,0,1)
    y=x.copy()
    hs=warp(house,A[i],10)[...,None]
    cool=.45*x+.55*Y; cool=cool*np.array([.74,.60,.47],np.float32); y=y*(1-hs)+cool*hs
    dr=warp(door,A[i],1.2)[...,None]; y=y*(1-dr)+(.5*x+.5*Y)*np.array([.46,.38,.27],np.float32)*dr
    lit=(np.maximum(warp(glow,A[i],1.2)*np.maximum(warm,np.clip((Y[...,0]-105)/60,0,1)),warp(door,A[i],1.2)*warm))[...,None]
    dark=np.array([44,31,21],np.float32)+np.clip(Y-60,0,190)*np.array([.10,.075,.055],np.float32); y=y*(1-lit)+dark*lit
    y=y*(1-F1)+x*np.array([1.0,.93,.88],np.float32)*F1
    o=np.clip(y,0,255).astype(np.uint8); out.stdin.write(o.tobytes())
    if i in (0,30,60,94): cv2.imwrite(f'../jury/fm/k{i}.png',o)
out.stdin.close(); out.wait()
