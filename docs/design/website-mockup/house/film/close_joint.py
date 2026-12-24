"""The last move of the About picture: the right log slides in and up while its tongue swells to the shape of the notch,
until the joint is seated (frames 20 to 24). Made from frame 19; the left log and its shadow stay."""
from PIL import Image,ImageDraw
import numpy as np
from scipy import ndimage as nd
A='/tmp/claude-0/s/471770139541/scratchpad/site3/assets/tim/'
x=np.asarray(Image.open(A+'19.webp').convert('RGB')).astype(np.float32); H,W=x.shape[:2]
wood=(x[...,0]-x[...,2]>34); l,n=nd.label(nd.binary_opening(wood,iterations=2)); s=nd.sum(wood,l,range(1,n+1)); a,b=[i+1 for i in np.argsort(s)[::-1][:2]]
if nd.center_of_mass(l==a)[1]>nd.center_of_mass(l==b)[1]: a,b=b,a
dark=(x.mean(2)<75); xs=np.arange(W); ys=np.arange(H)[:,None]
left=nd.binary_dilation(l==a,iterations=3)&(wood|dark); left=nd.binary_fill_holes(left|(nd.binary_dilation(l==a,iterations=14)&dark&(xs[None]<470)))
right=nd.binary_fill_holes(nd.binary_dilation(l==b,iterations=2)&wood)
soft=lambda m,r=.9:np.clip(nd.gaussian_filter(m.astype(np.float32),r),0,1)[...,None]
# the scene without the left log, so nothing of it shows when the rest is moved
hole=nd.binary_dilation(left,iterations=4); src=~(hole|nd.binary_dilation(right,iterations=4)); ix=nd.distance_transform_edt(~src,return_distances=False,return_indices=True)
fill=x[ix[0],ix[1]]; fill=np.stack([nd.gaussian_filter(fill[...,c],7) for c in range(3)],-1); clean=np.where(hole[...,None],fill,x)
def move(a,dx,dy):
    o=np.roll(np.roll(a,dy,0),dx,1)
    if a.ndim==3:
        if dx<0: o[:,dx:]=a[:,-1:]
        if dy<0: o[dy:]=a[-1:]
    return o
for k,(dx,dy,g) in enumerate(((-13,-8,.12),(-27,-22,.4),(-39,-36,.72),(-46,-46,.93),(-48,-50,1))):
    sh=move(clean,dx,dy); rs=move(right,dx,dy)
    # the tongue: from its own pointed shape to the notch's
    own=[(353+dx,484+dy),(353+dx,510+dy),(444+dx,550+dy)]; full=[(309,436),(309,556),(398,588)]
    p=[tuple(np.array(o)*(1-g)+np.array(f)*g) for o,f in zip(own,full)]
    im=Image.new('L',(W,H)); ImageDraw.Draw(im).polygon([p[0],p[1],p[2],(446+dx+4,560+dy+(38*g)),(470+dx,470+dy),(470+dx,438+dy)],fill=255)
    ton=(np.asarray(im)>127)&~nd.binary_erosion(rs,iterations=9); tex=move(sh,-120,51); rs2=rs|ton
    w=soft(ton,2.2)*(ton|rs)[...,None]; w=np.where((ton&~nd.binary_erosion(rs,iterations=4))[...,None],1,w); lay=tex*w+sh*(1-w)
    up=np.zeros((H,W),np.float32)
    for c in range(W):
        if rs2[:,c].any(): up[:np.argmax(rs2[:,c])+5,c]=1
    up*=np.clip((690-xs)/90,0,1)[None]; up=np.maximum(up,np.clip((330-xs)/20,0,1)[None]); up[:300,:440]=1
    lo=np.clip((ys-672)/14,0,1)*np.clip((470-xs)/70,0,1)[None]; up=np.maximum(up,lo); up=nd.gaussian_filter(up,1.2)[...,None]
    o=sh*(1-up)+x*up
    # the log's own soft shadow, just below it
    e=np.clip(nd.gaussian_filter(move(rs2,6,9).astype(np.float32),6),0,1)[...,None]; o*=1-.16*e
    o=o*(1-soft(rs2))+lay*soft(rs2); o=o*(1-soft(left))+x*soft(left)
    im=Image.fromarray(np.clip(o,0,255).astype(np.uint8))
    for suf,size in (('',(960,864)),('.m',(600,540))):
        j=im if size==(960,864) else im.resize(size,Image.LANCZOS); j.save(A+f'{20+k}{suf}.webp',quality=82); j.save(A+f'{20+k}{suf}.avif',quality=62)
    im.save(f'/tmp/claude-0/s/471770139541/scratchpad/jury/fm/j{k}.png')
