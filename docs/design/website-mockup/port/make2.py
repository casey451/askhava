"""Writes the front layout, the eight page templates and the stylesheets into the app."""
from make import *
src=open(S+'build/src/site.css').read();parts={};n=None
for l in src.split('\n'):
    m=re.match(r'/\*@([\w-]+)\*/',l)
    if m:n=m.group(1);parts[n]=[];continue
    parts[n].append(l)
def u(s):
    for a,b in (('dmsans','dm-sans-latin-ui'),('newsreader-italic','newsreader-latin-italic'),('hanken','hanken-grotesk-latin'),('newsreader.','newsreader-latin.')): s=s.replace('fonts/'+a,'fonts/'+b)
    return s.replace('assets/img/','/static/site/brand/').replace('assets/','/static/site/')
P={k:u('\n'.join(v)).replace('[data-t]','[data-t]') for k,v in parts.items()}
def sheet(f,head,*ks): open(A+f,'w').write('/* '+head+' */\n'+'\n'.join(P[k].strip('\n') for k in ks)+'\n')
late='\n[data-late]{--d:1}\n.site-banner{background:var(--ink);color:var(--ivory);padding:10px var(--pad)}\n'
P['base']+=late
sheet('front.css','The front pages (home, how it works, for businesses, about; WEB-027, DESIGN_SPEC section 9): tokens, type, header, footer and what every one of them shares. Each page adds its own sheet.','base','below')
sheet('home.css','The home page: the film, the request box, the job tiles, the steps and what a business sees (WEB-027, WEB-031).','home-top','home')
sheet('about.css','The about page: the timbers, the mission, the name and what to expect (WEB-027, WEB-033).','about-top','about')
sheet('pages.css','How it works and For businesses (WEB-027).','page-top','pages')
sheet('business.css','For businesses only: its first screen and the fee calculator (WEB-027).','biz-top')
def bodies(n,l):
    m,p,ti,de,hd,ft=body(n,l)
    m=fees(tok(m,l))
    return m,[tok(x,l) for x in p],ti,de,hd,ft
FORM_START='<form class="ask" id="ask"'
C={'index':'The home page (WEB-001, WEB-005, WEB-009, WEB-022, WEB-028, WEB-031): the film, the request box, the job tiles, three steps and what a business sees. Works with no script: the first picture stands, and the box posts her words and ZIP to /request.','how-it-works':'How it works (WEB-002, WEB-026): each step, what stays private and who pays.','business':'For businesses (WEB-018, WEB-019, WEB-024, BIZ-030): the job card, the fees by job size and the deadlines.','about':'About (WEB-021, WEB-033): why the service exists, its name, what to expect and the area check.'}
def go():
  for n in NAMES:
    for l in ('en','es'):
        m,p,ti,de,hd,ft=bodies(n,l)
        if n=='index':
            # the request box: one real form; the steps after it are the chat's
            a=m.index(FORM_START);b=m.index('</form>',a)+7;f=m[a:b]
            c=m.index('</form>',m.index('id="ask-wait"'))+7
            f=re.sub(r'<form class="ask" id="ask"[^>]*>','<form class="ask" id="ask" action="/request" method="post" novalidate>\n        <input type="hidden" name="csrf" value="{{ csrf }}">',f)
            f=f.replace('id="job" name="job" rows="2" maxlength="600"','id="job" name="words" rows="2" maxlength="{{ words_max }}"')
            f=re.sub(r'<span class="hint" id="ask-lang".*?</button></span>','<a class="hint tl" id="ask-lang" href="'+('/es#start' if l=='en' else '/#start')+'" hreflang="'+('es' if l=='en' else 'en')+'" lang="'+('es' if l=='en' else 'en')+'" hidden>'+('¿Prefiere español?' if l=='en' else 'Prefer English?')+'</a>',f,flags=re.S)
            m=m[:a]+f+m[c:]
        m=m.replace('<bown>','<b data-town>')
        name=NAMES[n] if l=='en' else 'es_'+NAMES[n]
        css=CSS[n]
        write(name+'.html','front_layout.html' if l=='en' else 'es_front_layout.html',l,ti,de,css,p,m,C[n]+(' In Spanish; a draft for a native reader (WEB-002, WORD-013).' if l=='es' else ''))
        if n=='business':
            q=T+name+'.html';x=open(q).read().replace('<link rel="stylesheet" href="/static/site/business.css">','<link rel="stylesheet" href="/static/site/pages.css">\n<link rel="stylesheet" href="/static/site/business.css">');open(q,'w').write(x)
  # layout from the home page's header and footer
  for l,name in (('en','front_layout.html'),('es','es_front_layout.html')):
    m,p,ti,de,hd,ft=bodies('about',l);hd,ft=tok(hd,l),tok(ft,l)
    hd=hd.replace('laftly-logo-color.svg','logo.svg');ft=ft.replace('laftly-logo-color.svg','logo.svg')
    for a,b in (('/es/about','{{ front.es }}'),): 
        hd=re.sub(r'<a href="[^"]*" hreflang="es"','<a href="{{ front.es }}" hreflang="es"',hd);hd=re.sub(r'<a href="[^"]*" hreflang="en"','<a href="{{ front.en }}" hreflang="en"',hd)
        ft=re.sub(r'<a href="[^"]*" hreflang="es"','<a href="{{ front.es }}" hreflang="es"',ft);ft=re.sub(r'<a href="[^"]*" hreflang="en"','<a href="{{ front.en }}" hreflang="en"',ft)
    ft=ft.replace('<footer class="ftr">','<footer class="ftr">\n{% block foot_top %}{% endblock %}')
    skip='Skip to main content' if l=='en' else 'Ir al contenido principal'
    if l=='en':
        o='''<!DOCTYPE html>
{#- The layout of the front pages: home, how it works, for businesses and about, in English; es_front_layout.html
    fills the same blocks in Spanish (WEB-001, WEB-002, WEB-027, DESIGN_SPEC section 9). Every other page extends
    base.html. A page gives `front` (its address in each language), `banner_shown` (WEB-007), `title`,
    `description`, `sheet`, `preload` and `content`. No script is needed: `front.js` adds the film, the fee
    calculator, the timbers and the ZIP check to pages that already say everything (WEB-030, WEB-031). -#}
<html lang="{% block lang %}en{% endblock %}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{% block title %}{% endblock %} | BRAND</title>
<meta name="color-scheme" content="light">
<meta name="theme-color" content="#F7F5F0">
<meta name="description" content="{% block description %}{% endblock %}">
<meta property="og:title" content="BRAND">
<meta property="og:description" content="Good work starts with a good fit.">
<meta property="og:type" content="website">
<meta property="og:image" content="https://{{ laftly_core::api::brand().domain() }}/static/site/brand/share.png">
<link rel="alternate" hreflang="en" href="{{ front.en }}">
<link rel="alternate" hreflang="es" href="{{ front.es }}">
<link rel="icon" href="/static/site/brand/mark.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="/static/site/brand/touch-icon.png">
<link rel="preload" as="font" type="font/woff2" crossorigin href="/static/site/fonts/newsreader-latin.woff2">
<link rel="preload" as="font" type="font/woff2" crossorigin href="/static/site/fonts/hanken-grotesk-latin.woff2">
{% block preload %}{% endblock %}
<link rel="stylesheet" href="/static/site/front.css">
{% block sheet %}{% endblock %}
<script type="module" src="/static/portals/front.js"></script>
</head>
<body>
{% block skip %}<a class="skip" href="#main">SKIP</a>{% endblock %}
{%- if banner_shown %}
<section class="site-banner" aria-label="Site status" role="status">
<p>Texting is temporarily unavailable. You can still use the chat on this site and your quote page.</p>
</section>
{%- endif %}
{% block header %}
HEADER
{% endblock %}
<main id="main" tabindex="-1">
{% block content %}{% endblock %}
</main>
{% block footer %}
FOOTER
{% endblock %}
</body>
</html>
'''.replace('BRAND',B).replace('SKIP',skip).replace('HEADER',hd).replace('FOOTER',ft)
    else:
        o='{% extends "front_layout.html" %}\n{#- The front layout in Spanish (WEB-002; a draft for a native reader, WORD-013). -#}\n{% block lang %}es{% endblock %}\n{% block skip %}<a class="skip" href="#main">'+skip+'</a>{% endblock %}\n{% block header %}\n'+hd+'\n{% endblock %}\n{% block footer %}\n'+ft+'\n{% endblock %}\n'
    open(T+name,'w').write(o)
if __name__=='__main__': go()
