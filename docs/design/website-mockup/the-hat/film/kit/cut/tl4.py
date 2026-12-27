import json,re
# name, old start, old end, base length, [(hold from, hold to, extra s)...], clip path [(share of shot 0..1, clip seconds)...] or None for a still
S=[['s01',0,1.15,1.7,[],.75],
['s02',1.15,2.85,2.0,[],.3],
['s35',2.85,11.65,8.8,[(4.2,4.25,.6),(7.0,8.1,.95),(8.42,8.48,.4),(9.95,10.4,1.25),(10.9,11.5,.7)],0],
['s06b',11.65,15.0,3.35,[(12.0,12.2,1.05),(13.4,14.6,.75)],0],
['s07',15.0,16.45,2.4,[],.5],
['s08',16.45,17.6,1.6,[],.05],
['s09',17.6,18.6,1.2,[],.4],
['s10',18.6,20.4,2.3,[],.2],
['s11',20.4,21.8,1.7,[],.2],
['s12',21.8,23.4,2.0,[(22.5,22.9,.4)],.3],
['s13b',23.4,25.3,2.4,[],.4],
['s14',25.3,27.0,2.2,[],.2],
['s15',27.0,27.95,1.4,[],.1],
['s15b',27.95,29.0,1.55,[],.1],
['s16',29.0,31.0,2.4,[],0],
['s17',31.0,32.6,1.7,[],1.33],
['s18',32.6,34.85,2.7,[],.33],
['s20',34.85,37.1,4.4,[],.1]]
ZOOM=dict(s08=(1.14,0,.2,.5),s09=(1.42,0,.1,1),s15b=(1.22,.8,.95,.35))
BT=.51724
t=0;ST={};LEN={};K=[]
# every cut lands on a beat: first beat at .33 s
for n,a,b,L,H,c in S:
    ho=sum(h[2] for h in H);k=(L+ho-(.33 if n=='s01' else 0))/BT;L=round(k)*BT+(.33 if n=='s01' else 0)-ho
    ST[n]=t;K.append((a,t));r=L/(b-a);x=0
    for p,q,e in H:
        K.append((p,t+(p-a)*r+x));x+=e;K.append((q,t+(q-a)*r+x))
    LEN[n]=L+x;t+=L+x
K=[k for i,k in enumerate(K) if i==0 or k[0]>K[i-1][0]+1e-9 or k[1]>K[i-1][1]+1e-9]
LN=t;CT=round(1.7/BT)*BT;F0=1084-round(CT*24);END=5.1
K+=[(37.1,LN),(37.3,LN+.45),(37.85,LN+CT+.1),(38.15,LN+CT+.45),(40.3,LN+END)]
TN=LN+END
def new(o):
    for (a,x),(b,y) in zip(K,K[1:]):
        if o<=b and b>a:return x+(o-a)*(y-x)/(b-a)
    return TN
def old(n):
    for (a,x),(b,y) in zip(K,K[1:]):
        if n<y and y>x:return a+(n-x)*(b-a)/(y-x)
    return 40.29
C={s[0]:s[5] for s in S}
def shot(n):return [s for s in S if ST[s[0]]<=n+1e-6][-1][0]
def clip(n):q=shot(n);return q,C[q]+n-ST[q]
def ev(n,c):return ST[n]+c-C[n]
AD=[[2.85,9.55],[11.65,14.95],[15.5,16.4],[18.75,19.95],[20.5,21.5],[23.7,25.0],[33.45,34.65],[34.9,37.1]]
def segs(cut):
    if cut=='full':return [[0,TN]]
    o=[]
    for a,b in AD:
        p,q=new(a),new(b);d=max(1,round((q-p)/BT))*BT;e=ST[shot(p)]+LEN[shot(p)];last=[x for x in S if ST[x[0]]<=q-1e-6][-1][0];E=ST[last]+LEN[last]
        q=p+d
        if q>E+1e-6:q=E;p=q-d
        o.append([p,q])
    u=sum(b-a for a,b in o);return o+[[LN+CT-BT*2,LN+CT-BT*2+min(4.6,29.95-u)]]
def at(cut,x):
    for a,b in segs(cut):
        if x<b-a:return a+x
        x-=b-a
    return segs(cut)[-1][1]-.01
if __name__=='__main__':
    import mk
    print('film',round(TN,2),'logo',round(LN,2),'ad',round(sum(b-a for a,b in segs('ad')),2),'groove',round(LN-ST['s07'],2))
    items=[(a,b,x[2]) for x in mk.C for a,b in [x[:2]]]+[(p['big'],p['down'],p['en']) for p in mk.P[1:]]+[(11.7,12.35,'Paper Kite Air calling'),(9.75,10.45,'You picked Paper Kite Air'),(10.45,11.55,'Paper Kite Air said yes'),(3.3,5.4,'My AC died. I need a new one.'),(37.9,40.3,'Laftly. Good work starts with a good fit.')]
    for cut in('full','ad'):
        for a,b,x in sorted(items):
            if cut=='full':d=new(b)-new(a)
            else:d=sum(max(0,min(new(b),q)-max(new(a),p)) for p,q in segs('ad'))
            if cut=='ad' and d<.05:continue
            need=0 if 0 else .4+len(x)/17;print(cut,f'{d:4.1f}s on screen, needs {need:4.1f}','ok ' if d>=need-.05 else 'LOW',x)
