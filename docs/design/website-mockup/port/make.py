import re,os,shutil,html
import gen; from gen import *
gen_clean=gen.clean
def clean(s,lang):
    s=re.sub(r'\sdata-(?:ta|t|soon)(?:="[^"]*")?(?=[\s>/])','',s)
    s=re.sub(r'href="([^"]+)"',lambda m:'href="%s"'%url(m.group(1),lang),s)
    s=re.sub(r'\b(src|srcset|href)="assets/([^"]*)"',lambda m:'%s="%s"'%(m.group(1),', '.join(('/static/site/'+re.sub('^img/','brand/',p.strip().replace('assets/','')) ) for p in m.group(2).split(','))),s)
    s=s.replace(' style="--d:1"',' data-late')
    return s
gen.clean=clean
B='{{ laftly_core::api::brand().display_name() }}';BE='{{ laftly_core::api::brand().es().display_name() }}'
def tok(s,lang,es=None):
    b=B if lang=='en' else BE
    s=re.sub(r'Laftly LLC',(b[:-3]+'').replace('display_name()','legal_name()')+' }}',s)
    s=re.sub(r'\bLaftly\b',b,s)
    return s
FEES=[('$25','${{ fees.small }}'),('$75','${{ fees.medium }}'),('$199','${{ fees.large }}')]
def fees(s):
    for a,b in FEES: s=re.sub(re.escape(a)+r'(?![\d,])',b,s)
    return s
NOTE={}
def write(name,ext,lang,ti,de,css,pre,body,comment):
    ti=re.sub(r'\s*\|\s*Laftly$|^Laftly\s*\|\s*','',ti)
    out='{% extends "'+ext+'" %}\n{#- '+comment+' -#}\n{% block title %}'+tok(ti,lang)+'{% endblock %}\n{% block description %}'+tok(de,lang)+'{% endblock %}\n{% block sheet %}<link rel="stylesheet" href="/static/site/'+css+'">{% endblock %}\n{% block preload %}\n'+'\n'.join(pre)+'\n{% endblock %}\n{% block content %}\n'+body+'\n{% endblock %}\n'
    open(T+name,'w').write(out)
NAMES={'index':'home','how-it-works':'how_it_works','business':'business','about':'about'};CSS={'index':'home.css','how-it-works':'pages.css','business':'business.css','about':'about.css'}
def body(n,l):
    m,p,ti,de,hd,ft=gen.main(n,l)
    m=re.sub(r'<link rel="stylesheet"[^>]*>\n*','',m)
    m=re.sub(r'\s+data-(town|zip)(?=>)',r' data-\1',m)
    return m,p,ti,de,hd,ft
if __name__=='__main__':
    # assets
    for d in ('film','hero','tim'):
        shutil.rmtree(A+d,ignore_errors=True);shutil.copytree(S+'assets/'+d,A+d)
    used=set()
    for n in NAMES:
        for l in ('en','es'):
            m,p,ti,de,hd,ft=body(n,l)
            used|=set(re.findall(r'/static/site/((?:hero|film|tim|brand)/[\w.-]+)',m+' '.join(p)+hd+ft))
    print(len(used),'files named in the pages')
    for d in ('hero',):
        for f in os.listdir(A+d):
            if d+'/'+f not in used: os.remove(A+d+'/'+f)
    for a,b in (('dmsans','dm-sans-latin-ui'),('hanken','hanken-grotesk-latin'),('newsreader','newsreader-latin'),('newsreader-italic','newsreader-latin-italic')): shutil.copy(S+f'assets/fonts/{a}.woff2',A+f'fonts/{b}.woff2')
    shutil.copy(S+'assets/img/laftly-logo-color.svg',A+'brand/logo.svg');shutil.copy(S+'assets/img/laftly-mark-evergreen.svg',A+'brand/mark-evergreen.svg')
