"""The coming soon page in front of the whole site, encrypted.
python3 build.py <out folder> <base path> <site folder> <password file>. Never commit the password file."""
import unicodedata,re,os,sys,json,hashlib,secrets,shutil
from cryptography.hazmat.primitives.ciphers.aead import AESGCM
ver=secrets.token_hex(4);H=os.path.dirname(os.path.abspath(__file__))+'/';out,base,S,pf=sys.argv[1].rstrip('/')+'/',sys.argv[2],sys.argv[3].rstrip('/')+'/',sys.argv[4]
pw=re.sub(r'[^a-z0-9]+','',unicodedata.normalize('NFKC',open(pf).read()).lower())   # letters and numbers only, as gate.js reads it
salt=secrets.token_bytes(16);G=AESGCM(hashlib.pbkdf2_hmac('sha256',pw.encode(),salt,600000,32))
os.makedirs(out+'v')
M={'.webp':'image/webp','.woff2':'font/woff2','.js':'text/javascript; charset=utf-8','.html':'text/html; charset=utf-8','.svg':'image/svg+xml','.mp4':'video/mp4'}
L={}
def enc(b): iv=secrets.token_bytes(12);return iv+G.encrypt(iv,b,None)
for d,_,fs in os.walk(S):
    for f in sorted(fs):
        r=os.path.relpath(os.path.join(d,f),S);n=secrets.token_hex(10)+'.bin';open(out+'v/'+n,'wb').write(enc(open(S+r,'rb').read().replace(b'<title>Laftly tap-through','<title>Laftly | Free quotes from local businesses'.encode())));L[r]=[n,M[os.path.splitext(r)[1]]]
open(out+'v/list.bin','wb').write(salt+enc(json.dumps(L).encode()))
shutil.copytree(H+'o',out+'open')
page='''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="robots" content="noindex,nofollow"><meta name="theme-color" content="#07130E">
<title>Laftly | Coming soon</title><base href="'''+base+'''"><link rel="icon" href="open/laftly-logo-color.svg" type="image/svg+xml">
<style>@font-face{font-family:Newsreader;src:url(open/newsreader.woff2) format("woff2");font-display:swap}@font-face{font-family:Hanken;src:url(open/hanken.woff2) format("woff2");font-weight:400 650;font-display:swap}html,body{margin:0;height:100%;background:#F7F5F0;overflow:hidden;-webkit-text-size-adjust:100%}</style></head>
<body>'''+open(H+'soon.html').read().replace('@O','open')+'''
<noscript><p style="position:fixed;z-index:100;left:0;right:0;bottom:24px;text-align:center;color:#fff;font:18px sans-serif">Laftly is coming soon.</p></noscript>
<script src="gate.js?'''+ver+'''"></script><script src="soon.js?'''+ver+'''"></script><script>SOON.known.then(function(k){k?SOON.go():SOON.start()})</script></body></html>
'''
for f in('index.html','404.html'):open(out+f,'w').write(page)
for f in('gate.js','sw.js','soon.js'):shutil.copy(H+f,out+f)
open(out+'.nojekyll','w').close();open(out+'robots.txt','w').write('User-agent: *\nDisallow: /site/\nDisallow: /v/\n');print(len(L),'files locked')
