import numpy as np,subprocess,glob,json
import tl4 as tl
from tl4 import CT, new,ev,ST,LN
SR=48000;T=tl.TN;N=int(SR*T);rng=np.random.default_rng(4)
def rd(f):return np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i',f,'-ac','2','-ar',str(SR),'-f','f32le','-'],capture_output=True).stdout,np.float32).reshape(-1,2).copy()
A={f.split('/')[-1].rsplit('_',1)[0]:rd(f) for f in glob.glob('../aud/*')}
M=[v for k,v in A.items() if 'Hat' in k][0];fx={k:v for k,v in A.items() if k[:2]=='fx'}
S=np.zeros((N+SR*3,2))
def add(t,x,g=1,pan=0,a=None,b=None,fo=.05):
    x=np.array(x,dtype=float)
    if x.ndim==1:x=np.stack([x*(1-max(0,pan)),x*(1+min(0,pan))],1)
    if a is not None:x=x[int(a*SR):]
    if b is not None:x=x[:int(b*SR)]
    n=min(len(x),int(fo*SR));x[-n:]*=np.linspace(1,0,n)[:,None];m=min(len(x),int(.004*SR));x[:m]*=np.linspace(0,1,m)[:,None]
    i=int(t*SR);S[i:i+len(x)]+=x*10**(g/20)
def env(n,d):return np.exp(-np.arange(n)/SR/d)
def wood(f,d=.05,p=.0):
    n=int(SR*.4);x=np.arange(n)/SR;k=rng.normal(0,1,n)*env(n,.0025)*.5
    y=np.sin(2*np.pi*f*x)*env(n,d*.6)+.45*np.sin(2*np.pi*f*2.76*x)*env(n,d*.25)+.2*np.sin(2*np.pi*f*5.4*x)*env(n,d*.12)+k
    return y*.5
def deep(f=70):return wood(f*2,.12)+1.2*wood(f,.2)
add(0,fx['fx_waves'],-9,b=ST['s02']+.02,fo=.03)
add(ST['s02']+.12,wood(520,.04),-16);add(ST['s02']+.28,wood(430,.05),-14)
add(new(2.97),wood(330,.06),-14)
for i in range(0,25,2):add(new(3.2+i/25),wood(1500+260*(i%3),.012),-23,pan=.2)
add(new(4.65),wood(300,.06),-9);add(new(4.66),wood(900,.03),-18)
for i,t in enumerate((5.6,6.0,6.4)):add(new(t+.08),wood((560,660,780)[i],.06),-8,pan=.25)
add(new(8.9),wood(260,.08),-7);add(new(8.92),wood(780,.05),-14)
add(new(9.15),wood(200,.05),-15);add(new(9.3),wood(170,.05),-15)
add(new(10.45),wood(784,.12),-12);add(new(10.45)+.12,wood(1046,.14),-12)
for d in (.05,.4,1.35,1.7):add(ST['s06b']+d,fx['fx_buzz'],-9,b=.28)
add(new(12.4),wood(420,.04),-18)
add(ST['s07'],wood(700,.04),-18);add(ST['s07']+.25,wood(620,.04),-18)
add(ev('s07',.95),fx['fx_ac_on'],16)
add(ev('s08',.5)-.75,fx['fx_gust'],-5)
add(ST['s10']+.02,fx['fx_leak'],-16,fo=.1)
for d in (.5,1.0,1.5,1.95):add(ST['s10']+d,wood(1900,.05),-24)
add(ST['s11']+.45,wood(1500,.05),-17);add(ST['s11']+.75,wood(1650,.05),-17)
for n in ('s10','s12','s14','s16'):add(ST[n]+.13,wood(880,.05),-15)
add(ev('s13b',1.6),fx['fx_snips'],8,b=.5)
add(ST['s14']+.9,fx['fx_plates'],-6,a=.95,b=.6,fo=.3)
add(ev('s15',.25)-.1,fx['fx_door'],7,b=1.6)
for i in range(5):add(ST['s15b']+i*.085,wood(230-18*i,.08),-9,pan=.2)
for d in (.2,.7,1.15,1.6,2.0):add(ST['s16']+d,fx['fx_snips'],5,a=.85,b=.45,fo=.2)
add(ev('s18',2.28),wood(620,.05),-10);add(ev('s18',2.28)+.02,deep(60),-13)
for f in (2,12,23):add(LN+f/24,wood(150,.05),-21,pan=.3)
add(LN+CT,deep(72),-6);add(LN+CT,wood(480,.06),-10);add(LN+CT+.35,wood(392,.12),-20)
MB=[v for k,v in A.items() if 'film_music_B' in k][0].astype(float);MC=[v for k,v in A.items() if 'ad_music_C' in k][0].astype(float)
HB,HC=53.79,27.40
db=lambda v:10**(v/20)
def out(m,s,name,L):
    x=m+s;n=int(.4*SR);x[-n:]*=np.linspace(1,0,n)[:,None]
    x.astype(np.float32).tofile('t.raw')
    subprocess.run(['ffmpeg','-y','-v','error','-f','f32le','-ar',str(SR),'-ac','2','-i','t.raw','-af','loudnorm=I=-15:TP=-1.5:LRA=14:linear=true,aresample=48000',name],check=True)
def lay(M,hit,at,L,duck):
    o=np.zeros((int(L*SR),2));d=at-hit
    if d>=0:x=M.copy();i=int(d*SR)
    else:x=M[int(-d*SR):].copy();i=0;f=int(.02*SR);x[:f]*=np.linspace(0,1,f)[:,None]
    n=min(len(x),len(o)-i);o[i:i+n]=x[:n];t=np.arange(len(o))/SR;print('music offset',round(d,2));return o*np.interp(t,*zip(*duck))[:,None]
g=db(-8);s6=ST['s06b'];lo=g*.88
m=lay(MB,HB,LN+CT,T,[(0,g),(new(8.3),g),(s6-.3,g),(s6+.25,lo),(ST['s07']-.6,lo),(ST['s07']+.2,g),(T,g)])
out(m,S[:len(m)],'full.wav',T)
seg=tl.segs('ad');LA=sum(b-a for a,b in seg);o=[];e=int(.012*SR);off=0;s6a=0
for a,b in seg:
    if a<=s6<b or abs(a-s6)<.1:s6a=off
    off+=b-a
    z=S[int(a*SR):int(a*SR)+int(round((b-a)*SR))].copy();z[:e]*=np.linspace(0,1,e)[:,None];z[-e:]*=np.linspace(1,0,e)[:,None];o.append(z)
s=np.vstack(o);con=LA-(seg[-1][1]-seg[-1][0])+LN+CT-seg[-1][0]
m=lay(MC,HC,con,LA,[(0,g),(s6a-.2,g),(s6a+.25,lo),(s6a+4.4,lo),(s6a+5,g),(LA,g)])
i0=int((con-.05)*SR);i1=int((con+1.1)*SR);R=np.random.default_rng(3);k=np.arange(int(3.2*SR))/SR;tail=np.zeros_like(m)
from scipy.signal import fftconvolve
for c in(0,1):
    ir=R.standard_normal(len(k))*np.exp(-k*1.9)*np.minimum(1,k/.08);ir/=np.sqrt((ir**2).sum());y=fftconvolve(m[i0:i1,c],ir)[:len(m)-i0];tail[i0:i0+len(y),c]=y
m=m+tail*db(-9)
n=min(len(s),len(m));out(m[:n],s[:n],'ad.wav',LA);print('ad',LA,'contact',con,'call',s6a)
