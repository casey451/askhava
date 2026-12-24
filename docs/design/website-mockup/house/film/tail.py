"""film/score2.mp3 -> film/score2t.wav: the last chord rings on in a warm room, so it holds under the name and the slogan."""
import subprocess,numpy as np,wave
sr=48000;x=np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i','film/score2.mp3','-ac','2','-ar',str(sr),'-f','f32le','-'],capture_output=True).stdout,np.float32).reshape(-1,2)
x=np.vstack([x,np.zeros((5*sr,2),np.float32)]);a=int((2.191+15*240/109-.012)*sr)
r=np.random.default_rng(3);n=int(4.2*sr);t=np.arange(n)/sr
ir=r.standard_normal((n,2))*np.exp(-t*6.9/8)[:,None]*np.minimum(1,t/.03)[:,None]
F=np.fft.rfft(ir,axis=0);f=np.fft.rfftfreq(n,1/sr);F*=(1/(1+(f/2600)**2)*(f/(f+120)))[:,None];ir=np.fft.irfft(F,n,axis=0)
d=x[a:].copy();m=len(d)+n;w=np.fft.irfft(np.fft.rfft(d,m,axis=0)*np.fft.rfft(ir,m,axis=0),m,axis=0)[:len(d)]
w*=1.0*np.sqrt((d[:sr]**2).mean())/np.sqrt((w[:sr]**2).mean());y=x.copy();y[a:]+=w
o=wave.open('film/score2t.wav','wb');o.setnchannels(2);o.setsampwidth(2);o.setframerate(sr);o.writeframes((np.clip(y*.8,-1,1)*32767).astype('<i2').tobytes());o.close()
