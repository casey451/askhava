"""New phone shot: the phone's camera light came on for ten frames (50-59). Put the dark phone back; water keeps moving."""
import subprocess,shutil,os
from PIL import Image,ImageDraw,ImageFilter
os.makedirs('new/g',exist_ok=True)
m=Image.new('L',(1920,1080),0);ImageDraw.Draw(m).rectangle((640,165,1085,620),fill=255);m=m.filter(ImageFilter.GaussianBlur(12))
P=lambda i:Image.open(f'new/f/{i:03d}.png').convert('RGB')
n=len(os.listdir('new/f'))
for i in range(1,n+1):
    s=49 if 50<=i<=57 else 44 if i in(58,59) else None
    (P(i) if s is None else Image.composite(P(s),P(i),m)).save(f'new/g/{i:03d}.png')
subprocess.run(['ffmpeg','-v','error','-y','-framerate','24','-i','new/g/%03d.png','-i','film/clips/n1.mp4','-map','0:v','-map','1:a','-shortest','-c:v','libx264','-crf','10','-pix_fmt','yuv420p','-c:a','aac','-b:a','192k','film/clips/n1k.mp4'],check=True)
