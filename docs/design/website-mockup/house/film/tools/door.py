import subprocess,numpy as np
r=subprocess.run('ffmpeg -v error -i film/clips/f09.mp4 -vf fps=24,scale=320:180 -f rawvideo -pix_fmt gray -'.split(),capture_output=True).stdout
a=np.frombuffer(r,np.uint8).reshape(-1,180,320).astype(float); print(len(a))
b=sorted((np.abs(a[i]-a[j]).mean(),i,j) for i in range(22,42) for j in range(70,105))[:5]; print(b)
