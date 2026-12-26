import subprocess,numpy as np,sys
f=sys.argv[1];sr=22050
x=np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i',f,'-ac','1','-ar',str(sr),'-f','f32le','-'],capture_output=True).stdout,np.float32)
N='C C# D D# E F F# G G# A A# B'.split()
maj=np.array([6.35,2.23,3.48,2.33,4.38,4.09,2.52,5.19,2.39,3.66,2.29,2.88]);mi=np.array([6.33,2.68,3.52,5.38,2.6,3.53,2.54,4.75,3.98,2.69,3.34,3.17])
def ch(s):
    n=8192;c=np.zeros(12);fr=np.fft.rfftfreq(n,1/sr);m=(fr>80)&(fr<2000);p=(np.round(12*np.log2(fr[m]/440)).astype(int)+9)%12
    for i in range(0,len(s)-n,4096):
        S=abs(np.fft.rfft(s[i:i+n]*np.hanning(n)));np.add.at(c,p,S[m])
    return c
c=ch(x);r=sorted([(np.corrcoef(np.roll(p,k),c)[0,1],N[k]+n) for k in range(12) for p,n in((maj,' major'),(mi,' minor'))],reverse=True)[:4];print('key',r)
for t in range(0,int(len(x)/sr)-1,2):
    s=x[t*sr:(t+2)*sr];print(t,round(20*np.log10(np.sqrt((s**2).mean())+1e-9),1),[N[i] for i in np.argsort(-ch(s))[:4]])
h=256;n=1024;w=np.hanning(n);M=np.array([abs(np.fft.rfft(x[i:i+n]*w)) for i in range(0,len(x)-n,h)]);o=np.maximum(0,np.diff(np.log1p(50*M),axis=0)).sum(1);o-=o.mean();fps=sr/h
best=max(((sum(o[np.clip((np.arange(ph,len(x)/sr-.2,60/b)*fps).astype(int),0,len(o)-1)])/len(np.arange(ph,len(x)/sr-.2,60/b)),b,ph) for b in np.arange(95,130,.25) for ph in np.arange(0,.6,.02)))
print('beat',best)
pk=[i for i in range(3,len(o)-3) if o[i]==max(o[i-3:i+4]) and o[i]>o.std()*2.2];print('onsets',[round((i+2)/fps,2) for i in pk])
