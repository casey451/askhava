import sys
from PIL import Image
# sheet.py out cols scale files...
out,cols,sc=sys.argv[1],int(sys.argv[2]),float(sys.argv[3]); ims=[Image.open(f).convert('RGB') for f in sys.argv[4:]]
ims=[i.resize((round(i.width*sc),round(i.height*sc))) for i in ims]; w=max(i.width for i in ims); h=max(i.height for i in ims)
rows=(len(ims)+cols-1)//cols; o=Image.new('RGB',(cols*(w+4),rows*(h+4)),(255,0,255))
for n,i in enumerate(ims): o.paste(i,((n%cols)*(w+4),(n//cols)*(h+4)))
o.save(out)
