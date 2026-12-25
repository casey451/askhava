"""Coming soon page plus the whole site, encrypted. python3 build.py <out folder> <base path>; password read from ./password."""
import re,os,sys,json,hashlib,secrets,shutil,mimetypes
from cryptography.hazmat.primitives.ciphers.aead import AESGCM
H=os.path.dirname(os.path.abspath(__file__))+'/';S=H+'../site3/';out,base=sys.argv[1].rstrip('/')+'/',sys.argv[2]
pw=re.sub(r'[\s_\u2010-\u2015-]+','-',open(H+'password').read().strip().lower())   # as gate.js reads it: capitals and spaces do not matter
saltf=H+'salt'
if not os.path.exists(saltf): open(saltf,'wb').write(secrets.token_bytes(16))
salt=open(saltf,'rb').read();key=hashlib.pbkdf2_hmac('sha256',pw.encode(),salt,600000,32);G=AESGCM(key)
os.makedirs(out+'v');os.makedirs(out+'open')
M={'.avif':'image/avif','.webp':'image/webp','.woff2':'font/woff2','.js':'text/javascript; charset=utf-8','.css':'text/css; charset=utf-8','.html':'text/html; charset=utf-8','.svg':'image/svg+xml','.mp4':'video/mp4','.ico':'image/x-icon','.png':'image/png'}
L={}
def enc(b): iv=secrets.token_bytes(12);return iv+G.encrypt(iv,b,None)
todo=[f for f in os.listdir(S) if f.endswith('.html')]+[os.path.relpath(os.path.join(d,f),S) for d,_,fs in os.walk(S+'assets') for f in fs if not f.endswith('.txt')]
for r in sorted(todo):
    n=secrets.token_hex(10)+'.bin';open(out+'v/'+n,'wb').write(enc(open(S+r,'rb').read()));L[r]=[n,M[os.path.splitext(r)[1]]]
open(out+'v/list.bin','wb').write(salt+enc(json.dumps(L).encode()))
for a,b in (('img/laftly-logo-color.svg','logo.svg'),('img/favicon.ico','favicon.ico'),('img/laftly-app-icon-180.png','icon.png'),('fonts/newsreader.woff2','newsreader.woff2'),('fonts/hanken.woff2','hanken.woff2'),('fonts/OFL-Newsreader.txt','OFL-Newsreader.txt'),('fonts/OFL-Hanken-Grotesk.txt','OFL-Hanken-Grotesk.txt')): shutil.copy(S+'assets/'+a,out+'open/'+b)
h=open(H+'src/index.html').read().replace('@BASE',base)
for f in ('index.html','404.html'): open(out+f,'w').write(h)
for f in ('gate.js','sw.js'): shutil.copy(H+'src/'+f,out+f)
open(out+'.nojekyll','w').close();open(out+'robots.txt','w').write('User-agent: *\nDisallow: /site/\nDisallow: /v/\n')
print(len(L),'files')
