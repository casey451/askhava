import re,os,shutil,json
S='/tmp/claude-0/s/471770139541/scratchpad/site3/';W='/tmp/claude-0/wt-site/app/site/';T=W+'templates/';A=W+'static/'
URL={'index.html':'/','how-it-works.html':'/how-it-works','business.html':'/business','about.html':'/about','help.html':'/help','terms.html':'/terms','privacy.html':'/privacy','accessibility.html':'/accessibility','business-signup.html':'/b/signup','request.html':'/request'}
ES={'index.es.html':'/es','how-it-works.es.html':'/es/how-it-works','business.es.html':'/es/business','about.es.html':'/es/about'}
VOID='img|source|input|br|link|meta|path'
def url(u,lang):
    b,h=(u.split('#')+[''])[:2] if '#' in u else (u,'')
    h='#'+h if h else ''
    b0=re.sub(r'\.es\.html$','.html',b)
    if b in ES: return ES[b]+h
    if b0 in URL: return URL[b0]+('?lang=es' if lang=='es' and b0=='business-signup.html' else '')+h
    return u
def clean(s,lang):
    s=re.sub(r'\sdata-(?:t|ta|soon)(?:="[^"]*")?','',s)
    s=re.sub(r'href="([^"]+)"',lambda m:'href="%s"'%url(m.group(1),lang),s)
    s=re.sub(r'\b(src|srcset|href)="assets/([^"]+)"',lambda m:'%s="%s"'%(m.group(1),('assets/'+m.group(2)).replace('assets/img/','/static/site/brand/').replace('assets/','/static/site/')),s)
    s=s.replace('{{','{ {').replace('{%','{ %')
    return s
def main(n,lang):
    h=open(S+n+('.es' if lang=='es' else '')+'.html').read()
    m=re.search(r'<main id="main">(.*?)</main>',h,re.S).group(1)
    pre=re.findall(r'<link rel="preload" as="image"[^>]*>',h)
    ti=re.search(r'<title>(.*?)</title>',h).group(1);de=re.search(r'name="description" content="([^"]*)"',h).group(1)
    ft=re.search(r'<footer class="ftr">.*?</footer>',h,re.S).group(0);hd=re.search(r'<header class="hdr">.*?</header>',h,re.S).group(0)
    return clean(m,lang).strip('\n'),[clean(x,lang) for x in pre],ti,de,clean(hd,lang),clean(ft,lang)
if __name__=='__main__':
    O=os.path.dirname(__file__)+'/raw/';os.makedirs(O,exist_ok=True)
    for n in ('index','how-it-works','business','about'):
        for l in ('en','es'):
            m,p,ti,de,hd,ft=main(n,l);open(O+f'{n}.{l}.html','w').write(f'<!--{ti}|{de}-->\n'+'\n'.join(p)+'\n@@MAIN\n'+m+'\n@@HD\n'+hd+'\n@@FT\n'+ft+'\n')
            print(n,l,len(m),sorted(set(re.findall(r'\sdata-[\w-]+',m))),len(re.findall(r'style="',m)))
