set -e
cd /tmp/claude-0/s/471770139541/scratchpad
rm -rf pub3; mkdir -p pub3 pubA; cp -r site3/assets pub3/; for f in site3/*.html; do cp $f pub3/; done
python3 - <<'P'
import re,json
s=open('site3/index.html').read()
h=re.search(r'<head>(.*?)</head>',s,re.S).group(1);m=re.search(r'<body([^>]*)>(.*)</body>',s,re.S)
attrs=dict(re.findall(r'([\w-]+)="([^"]*)"',m.group(1)))
h=re.sub(r'<meta (charset|name="viewport")[^>]*>\n?','',h)
h=re.sub(r'<title>.*?</title>','<title>Laftly website mock-up</title>\n<meta name="claude:search" content="Clickable mock-up of the Laftly website. It opens with a short stop-motion style film of a wooden figure whose home needs repairs, ends on the logo and slogan above a ZIP code box, and shows how requesting quotes works. English and Spanish, home and About pages. A draft design; nothing entered is sent.">',h)
page=h.strip()+"\n<script>document.documentElement.lang=\"en\";(function(a){for(var k in a)document.body.setAttribute(k,a[k])})("+json.dumps(attrs)+")</script>\n"+m.group(2).strip()+'\n'
open('pubA/index.html','w').write(page)
open('pub3/index.html','w').write('<!doctype html><html><head><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1,viewport-fit=cover"><style>:root{color-scheme:light}body{margin:0;font:14px system-ui}img{max-width:100%}[hidden]{display:none!important}</style></head><body>'+page+'</body></html>')
P
