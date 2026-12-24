import re,json
S='/tmp/claude-0/s/471770139541/scratchpad/'
L=[('Something breaks. You call around.', 'Algo falla. A llamar a medio mundo.', 0.5, 3.7),
('You explain it again. And again.', 'Lo explica una vez. Y otra. Y otra.', 4.9, 7.7),
('And then you wait.', 'Y después, a esperar.', 8.5, 11.25),
('Tell Laftly once.', 'Dígaselo a Laftly una\u00a0vez.', 12.1, 15.4),
('We’ll do the legwork.', 'Nosotros buscamos.', 15.9, 18.3),
('We ask local businesses to quote your job.', 'Pedimos cotizaciones a negocios locales.', 18.65, 21.35),
('Every quote, in one place.', 'Sus cotizaciones, juntas.', 22.0, 23.7),
('Pick the one that fits.', 'Elija la que le convenga.', 24.05, 25.65),
('Go by price, timing or reviews.', 'Por precio, fecha o reseñas.', 26.0, 28.0),
('Only your pick gets your address.', 'Solo el que elija recibe su dirección.', 28.35, 30.6),
('And only they can call you.', 'Y solo ese negocio puede llamarle.', 30.95, 33.25),
('So your day stays yours.', 'Así, su día sigue siendo suyo.', 33.7, 36.15),
('Whatever\u00a0breaks\u00a0next, just\u00a0ask.', 'Si falla otra cosa, nada más díganos.', 36.6, 39.2),
('And Laftly costs you nothing!', '¡Y Laftly no le cuesta nada!', 39.85, 42.9)]
p=S+'site3/build/src/copy.py';c=open(p).read();i=c.index('ES={');E,Q=c[:i],c[i:]
def cap(t,n):
    t=re.sub(r"'film\.c\d+':'[^']*',\n",'',t);assert "film.c1" not in t
    return t.replace("'film.note':",''.join("'film.c%d':'%s',\n"%(k+1,x[n]) for k,x in enumerate(L))+"'film.note':",1)
E=cap(E,0);Q=cap(Q,1);open(p,'w').write(E+Q)
p=S+'site3/build/src/index.html';h=open(p).read()
h=re.sub(r'(<p class="fm-cap" aria-hidden="true">).*?(</p>)',lambda m:m[1]+''.join(f'<span data-t="film.c{k+1}"></span>' for k in range(len(L)))+m[2],h);open(p,'w').write(h)
p=S+'site3/build/src/home.js';b=open(p).read()
b=re.sub(r'var CAPS=\[\[.*?\]\],','var CAPS='+json.dumps([[x[2],x[3]] for x in L],separators=(',',':'))+',',b,1)
a="    if(+box.dataset.cap!==n)box.dataset.cap=n;"
b=b.replace(a,"    if(+box.dataset.cap!==n){box.dataset.cap=n;$$('.fm-cap span',box).forEach(function(e,i){e.classList.toggle('on',i===n-1)})}");open(p,'w').write(b)
p=S+'site3/build/src/site.css';s=open(p).read()
s,k=(s,1) if '.fm-cap .on{' in s else re.subn(r'\[data-cap="1"\] \[data-c="1"\][^\n]*\n','.fm-cap .on{opacity:1}\n',s);assert k==1;open(p,'w').write(s)
# the standalone film: the same lines, burned in. Scene starts in the master are the web film's.
p=S+'runway/film/shots.json';J=json.load(open(p));t=0
for j in J:
    n=j['len']; mine=[x for x in L if t<=x[2]<t+n]; j.pop('cap',None);j.pop('capin',None);j.pop('caps',None)
    if mine: j['caps']=[[x[0],round(x[2]-t,2),round(x[3]-t,2)] for x in mine]
    print(j['clip'],round(t,2),j.get('caps')); t+=n
json.dump(J,open(p,'w'),indent=1,ensure_ascii=False)
