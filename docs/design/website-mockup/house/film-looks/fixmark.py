import numpy as np
from PIL import Image,ImageFilter
from scipy.ndimage import map_coordinates
a=np.asarray(Image.open('runway/out/end2.png').convert('RGB')).astype(float); src=a.copy()
O=lambda x,y:(x+300,y+200)
# block: squash top down 36px, fill reveal from the right
X0,X1=300+613,300+769; T0,T1,B=200+1014,200+1050,200+1160
yy,xx=np.mgrid[T1:B,X0:X1].astype(float); sy=T0+(yy-T1)*(B-T0)/(B-T1)
blk=np.stack([map_coordinates(src[...,c],[sy,xx],order=1) for c in range(3)],-1)
w=np.linspace(0,1,X1-X0)[None,:,None]; tex=src[T0:T1,X1+5:X1+5+(X1-X0)]; a[T0:T1,X0:X1]=src[T0:T1,X0-6:X0-3].mean(1,keepdims=True)*(1-w)+src[T0:T1,X1+3:X1+6].mean(1,keepdims=True)*w+(tex-tex.mean(1,keepdims=True))*.6; a[T1:B,X0:X1]=blk
# timber: stretch down to the official lower edge
def lin(p,q): 
    m=(q[1]-p[1])/(q[0]-p[0]); return lambda x:p[1]+m*(x-p[0])
sb=lin(O(640,1044),O(1190,806)); tb=lin(O(632,1080),O(1190,806))
top=lin(O(470,735),O(1110,455))
out=a.copy()
for x in range(300+626,300+1192):
    r=np.clip((x-938)/140,0,1); r=r*r*(3-2*r); t,b,n=1095*(1-r)+(top(x)+30)*r,sb(x),tb(x)
    if n<=b: continue
    ys=np.arange(int(t),int(n)+1); s=t+(ys-t)*(b-t)/(n-t); xs=np.full_like(s,x) 
    col=np.stack([map_coordinates(src[...,c],[s,xs],order=1) for c in range(3)],-1)
    w=np.clip(n-ys,0,1)[:,None]; out[ys,x]=col*w+out[ys,x]*(1-w)
Image.fromarray(out.clip(0,255).astype('uint8')).save('runway/out/end_exact.png')
