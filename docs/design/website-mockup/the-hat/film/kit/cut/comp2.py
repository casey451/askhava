import sys,json,os,subprocess,threading,functools,http.server,glob
from mk import P,C,X,L,CX
import tl4 as tl
from playwright.sync_api import sync_playwright as PW
cut,shape,out=sys.argv[1:4];st=[float(x) for x in sys.argv[4].split(',')] if len(sys.argv)>4 else None
W=shape=='wide';ES=bool(os.environ.get('ES'));VW,VH=(1920,1080) if W else (1080,1150);ad=cut=='ad'
j=P[0];day=dict(Mon=('Can come Monday','Puede ir el lunes'),Tue=('Can come Tuesday','Puede ir el martes'),Fri=('Can come Friday','Puede ir el viernes'))
T=dict(head=['Your request is out.','1 quote','2 quotes','3 quotes'],pick='You picked them.',yes='They said yes.') if not ES else dict(head=['Su solicitud ya salió.','1 cotización','2 cotizaciones','3 cotizaciones'],pick='Los eligió.',yes='Dijeron que sí.')
en=lambda a,b:b if ES else a
D=dict(P=P,C=C,X=X,L=L,CX=CX['ad'] if ad else [],ad=ad,W=W,ES=ES,T=T,fy1=59.5,fy2=61.5)
q=''.join(f'<div class="q" id="q{i}" style="top:{20.4+i*17.1}cqh"><s>{c[3]}</s><b>{c[0]}</b><p><span>{day[c[1]][ES]}</span><u>{en("Reviews","Reseñas")}</u></p></div>' for i,c in enumerate(j['q']))+f'<div id="ex">{en("Example quotes, new AC","Ejemplo: aire nuevo")}</div>'
html=f'''<!DOCTYPE html><html class="{'wide' if W else ''}"><head><meta charset="utf-8"><style>{open('ui.css').read()}#st{{width:{VW}px;height:{VH}px}}</style></head><body><div id="st"><canvas id="cv" width="{VW}" height="{VH}"></canvas><div id="vg"></div>
<div id="ph"><img id="hd" src="img/phone.webp"><div id="sr"><div class="pg" id="p1"><img class="lg" src="img/logo.svg"><h2>{en('What do you need done?','¿Qué trabajo necesita?')}</h2><div class="bx"><p><span id="mt"></span><i id="ca"></i></p><div class="r"><div class="z">ZIP</div><div id="go">{en('Get quotes','Cotizar')}</div></div></div><div class="fr">{en('Free for you.','Gratis para usted.')}</div></div>
<div class="pg" id="p2"><img class="lg" src="img/logo.svg"><h2 id="h2"></h2></div></div><div id="qs">{q}</div><div id="sr" style="background:none"><div class="pg" id="jp"><div class="jt"><img id="jr" src="img/jr.webp"><img id="jl" src="img/jl.webp"></div><div><div class="n">{j['q'][j['pick']][3]}</div><h2 id="jh"></h2></div></div></div><img id="fg" src="img/finger.webp"></div>
<div id="bm"></div><div id="cap"></div><div id="ring"><span><svg viewBox="0 0 24 24"><path d="M6.6 10.8a15.1 15.1 0 0 0 6.6 6.6l2.2-2.2c.3-.3.7-.4 1-.2 1.1.4 2.3.6 3.6.6.6 0 1 .4 1 1V20c0 .6-.4 1-1 1A17 17 0 0 1 3 4c0-.6.4-1 1-1h3.5c.6 0 1 .4 1 1 0 1.3.2 2.5.6 3.6.1.3 0 .7-.2 1z"/></svg></span><div><b>{j['q'][j['pick']][3]}</b><em>{en('calling you','le está llamando')}</em></div></div>
<div id="tag"><img src="img/logo.svg"></div><div id="nm"><b>Laftly</b><span>{en('Good work starts with a good fit.','El buen trabajo empieza cuando todo encaja.')}</span><em>{en('Free quotes at laftly.com','Cotizaciones gratis en laftly.com') if ad else ''}</em></div></div><script>{open('ui.js').read().replace('__D__',json.dumps(D,ensure_ascii=False))}
window.go=async(u,t,o)=>{{if(window.U!==u){{const i=new Image;i.src=u;await i.decode();window.FR=i;window.U=u}}draw(t,o);await new Promise(r=>requestAnimationFrame(r))}}</script></body></html>'''
pg=f'q_{cut}_{shape}{"_es" if ES else ""}.html';open(pg,'w').write(html)
class H(http.server.SimpleHTTPRequestHandler):
    def log_message(s,*a):pass
sv=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(H,directory='.'));threading.Thread(target=sv.serve_forever,daemon=True).start()
NF={s[0]:len(glob.glob(f'f/{s[0]}_*.jpg'))-1 for s in tl.S}
def src(n):
    if n>=tl.LN:return f'f/e_{min(1190,tl.F0+int(round((n-tl.LN)*24))):04d}.jpg'
    q,c=tl.clip(n);return f'f/{q}_{min(NF[q],int(round(c*24))):03d}.jpg'
def var(n):
    e=n>=tl.LN;q=None if e else tl.shot(n);z=tl.ZOOM.get(q,(1,.3 if W else .4,.3 if W else .4,.45))
    return dict(NT=n,ZZ=1 if e else z[0]*(1+(.02 if q=='s20' and W else .0045)*(n-tl.ST[q])),FX=z[1] if W else z[2],FY=z[3])
TT=sum(b-a for a,b in tl.segs(cut));F=24
with PW() as p:
    b=p.chromium.launch(executable_path='/opt/pw-browsers/chromium');g=b.new_page(viewport=dict(width=VW,height=VH));g.on('pageerror',lambda e:print('ERR',e))
    g.goto(f'http://127.0.0.1:{sv.server_port}/{pg}');g.wait_for_load_state('load');g.evaluate("Promise.all([document.fonts.load('20px NR'),document.fonts.load('20px HK'),document.fonts.load('600 20px \"DM Sans\"'),...[...document.images].map(i=>i.decode())])")
    def fr(x):n=tl.at(cut,x);g.evaluate('([u,t,o])=>go(u,t,o)',[src(n),tl.old(n),var(n)])
    if st:
        for x in st:fr(x);g.screenshot(path=f'{out}_{x:05.2f}.jpg',type='jpeg',quality=92)
    else:
        f=subprocess.Popen(['ffmpeg','-y','-v','error','-f','image2pipe','-framerate',str(F),'-c:v','mjpeg','-i','-','-an','-vf','scale=in_range=full:out_range=tv:out_color_matrix=bt709','-c:v','libx264','-crf','12','-pix_fmt','yuv420p','-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709',out],stdin=subprocess.PIPE)
        for k in range(int(TT*F+.5)):fr(k/F);f.stdin.write(g.screenshot(type='jpeg',quality=98))
        f.stdin.close();f.wait()
