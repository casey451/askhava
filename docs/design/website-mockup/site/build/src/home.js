/* Laftly home page: the request box, the film, the privacy card.
   Rules kept throughout: only transform and opacity move; nothing listens to scroll;
   one thing moves by itself at a time; every tap changes the screen in the same frame. */
(function(){
'use strict';
var d=document,L=LAFTLY,$=function(s,r){return (r||d).querySelector(s)},$$=function(s,r){return (r||d).querySelectorAll(s)};
var t=L.t;
var conn=navigator.connection||{},lean=!!conn.saveData||/2g|3g/.test(conn.effectiveType||''),still=L.quiet||lean;

/* ---------- The request box: what is needed, the ZIP, one button. Checked on the page; nothing typed is sent. */
var ask=$('#ask'),job=$('#job'),zip=$('#zip'),err=$('#ask-err'),open=$('#ask-open'),wait=$('#ask-wait'),small=!matchMedia('(min-width:700px)').matches;
function bad(msg,at){err.textContent=msg;ask.classList.toggle('bad',!!msg);[job,zip].forEach(function(f){f===at?f.setAttribute('aria-invalid','true'):f.removeAttribute('aria-invalid')});if(at)at.focus({preventScroll:true})}
function panel(p){[ask,open,wait].forEach(function(x){x.hidden=x!==p});$('#services').hidden=p!==ask;$('#soon-err').textContent=''}
function toBox(f){$('#start').scrollIntoView({behavior:L.quiet?'auto':'smooth',block:small?'start':'center'});f.focus({preventScroll:true})}
zip.value=L.get('zip')||'';
zip.addEventListener('input',function(){
  var v=zip.value.replace(/\D/g,'').slice(0,5);
  if(v!==zip.value)zip.value=v;
  if(err.textContent)bad('');
});
/* on a phone the box comes to the top as the keyboard opens, so the words, the ZIP and the button stay in view */
/* Once she is typing, the page stops settling on whole screens until she scrolls on. Leaving a field to tap the
   button used to bring the settling back, and the page jumped out from under the tap. */
[job,zip].forEach(function(f){f.addEventListener('focus',function(){d.documentElement.classList.add('typing');if(small)setTimeout(function(){$('#start').scrollIntoView({behavior:L.quiet?'auto':'smooth',block:'start'})},60)})});
/* Words that mean danger now, not a job for next week. Ordinary jobs that share a word (a new smoke detector, spark
   plugs, a fireplace) are taken out first; an alarm that is sounding is checked before that. */
function danger(w){
  w=w.toLowerCase().replace(/[’']/g,"'");
  if(/(alarm|detector)[^.]{0,30}(going off|went off|won't stop|sounding|beeping nonstop)|(suena|sonando|sonar)[^.]{0,20}(alarma|detector)|(alarma|detector)[^.]{0,30}(suena|sonando|sonar)/.test(w)&&!/(door|car|burglar|security) alarm|alarma (del? )?(carro|auto|puerta)/.test(w))return 'fire';
  w=w.replace(/(smoke|fire|carbon monoxide|co)( and (carbon monoxide|smoke|co))? (detectors?|alarms?)|spark ?plugs?|smoke damage|fire ?(place|pit|wood|extinguisher)s?|gas ?(fireplace|grill|stove|station|range)|(detector|detectores|alarma|alarmas) de (humo|gas|incendios?|mon[oó]xido( de carbono)?)|bujías?|chimenea|dañ[oa]s? (por|de) humo|foco quemado/g,' ');
  w=w.replace(/propan[eo]/g,'gas').replace(/pilot lights?|(hot|warm) (water|tub)|agua (caliente|tibia)/g,' ');
  /* a gas appliance that leaks water is plumbing; one that smells or hisses is not */
  if(!/smell|odou?r|huele|olor|oler|hiss|fuga de gas|leaking gas|gas leak/.test(w))w=w.replace(/gas (hot )?(water )?(heater|furnace|dryer|boiler)|(calentador|calent[oó]n|boiler|secadora|calefacci[oó]n)( de agua)? (de|a) gas/g,' heater ');
  var has=function(a,b){return a.test(w)&&b.test(w)};
  if(has(/\b(outlets?|sockets?|(breaker|electric(al)?|fuse) (box|panel)|panel|breakers?|switch(es)?|wir(e|es|ing)|plugs?|contactos?|enchufes?|apagador(es)?|interruptor(es)?|cables?|pastillas?|tablero)\b/,/\b(hot|warm to the touch|buzz(es|ing)?|sizzl(es|ing)|melt(s|ed|ing)?|scorched|burn(t|ed)|smok(es|y)|caliente|zumba(ndo)?|derreti(d[oa]|endo)?|quemad[oa]s?)\b/)||
    /\b(shocked|electrocuted|shocks? me|got (a |an )?(electric(al)? )?shock)\b|se cay[oó] (un|el) cable|cables?[^.]{0,20}(tirado|colgando)|\b(da|dan|dio|dando) toques\b/.test(w))return 'fire';
  if(has(/\bgas\b/,/\b(leak(s|ing|ed)?|hiss(es|ing)?|smell(s|ing|ed)?|odou?r|fuga|huele|olor|oler|tira|tirando|sale|saliendo|goteando|gotea|escap[ae])\b/)||
    has(/\b(smell(s|ing|ed)?|odou?r)\b/,/\b(burn(s|t|ing)?|smoky|rotten eggs?|gas)\b/)||has(/\b(huele|olor|oler)\b/,/(gas|quemad|humo|huevos? podrido)/)||
    /\b(smoke|smoking|on fire|caught fire|flames?|sparks?|sparked|sparking|carbon monoxide|downed (power )?lines?|(power )?lines? (is |are )?down|(kitchen|house|electrical|grease|dryer|garage|attic|bedroom|stove|oven) fire|fire in)\b/.test(w)||
    /(\bhumo\b|humeando|\bfuego\b|incendi|\bllamas\b|chispa|chispea|quem[aá]ndo|\blumbre\b|mon[oó]xido|cables? (de (la )?luz )?(ca[ií]do|en el suelo))/.test(w))return 'fire';
  var E='(lights?|outlets?|sockets?|electric(al)? (panel|box)|breaker( box)?|light fixture|wiring|contactos?|enchufes?|focos?|l[aá]mparas?|panel el[eé]ctrico)\\b';
  w=w.replace(/water (heater|filter|line|softener)s?/g,' ');
  if(new RegExp('\\b(water|flood(ed|ing)?|leak(s|ing)?|dripping|pouring|agua|gotea|goteando|fuga)\\b.{0,40}\\b(near|on|onto|over|into|inside|by|through|from|next to|cerca de|sobre|en|dentro de|por|junto a)\\b.{0,16}\\b'+E).test(w)||new RegExp('\\b'+E+'.{0,14}\\b(is |are |got |est[aá] )?(wet|leaking|dripping|mojad[oa]s?)\\b').test(w))return 'wet';
  return '';
}
ask.addEventListener('submit',function(e){
  e.preventDefault();
  var w=job.value.trim(),v=zip.value;
  if(!own(w))return bad(t(w?'ask.err2':'ask.err'),job);
  if(!/^\d{5}$/.test(v))return bad(t('zip.err'),zip);
  bad('');L.zip=v;L.set('zip',v);L.showZip(v);$('#said').textContent='“'+w+'”';
  var on=L.area(v);panel(on?open:wait);
  var risk=danger(w);$('#danger').hidden=risk!=='fire';$('#wet').hidden=risk!=='wet';open.classList.toggle('risk',!!risk);
  /* the phone's Back button returns to the box, still filled in; the film rests while she finishes */
  if(!(history.state||{}).ask)history.pushState({ask:1},'');
  d.dispatchEvent(new Event('laftly:busy'));
  $(on?'#open-h':'#wait-h').focus({preventScroll:true});
});
$$('[data-ask-change]').forEach(function(b){b.addEventListener('click',function(){panel(ask);$('#job-note').textContent=$('#tell-note').textContent='';(b.closest('#ask-wait')?zip:job).focus({preventScroll:true})})});
addEventListener('popstate',function(){if(ask.hidden){panel(ask);job.focus({preventScroll:true})}});
open.addEventListener('submit',function(e){
  e.preventDefault();
  var on=$('input[name=soon]:checked',open);
  $('#soon-err').textContent=on?'':t('ask.pick');$('#job-note').textContent=on?t('mock'):'';
  if(!on)$('input[name=soon]',open).focus({preventScroll:true});
});
open.addEventListener('change',function(){$('#job-note').textContent=$('#soon-err').textContent=''});
/* the whole first screen, film and box, is where a request starts; asked for again once the letters and the layout have settled */
function home(){
  var go=function(){if(scrollY>4&&ask.hidden===false&&d.activeElement!==job&&d.activeElement!==zip){d.documentElement.classList.remove('snap');small?scrollTo(0,0):$('#start').scrollIntoView({block:'center'});if(typeof fit==='function')fit()}};
  go();setTimeout(go,60);setTimeout(go,400);if(d.fonts&&d.fonts.ready)d.fonts.ready.then(function(){setTimeout(go,30)});
}
/* coming back from another page, or after a reload, the words are still there and the box is what she sees */
try{
  job.addEventListener('input',function(){sessionStorage.setItem('laftly-job',job.value)});
  addEventListener('pagehide',function(){sessionStorage.setItem('laftly-job',job.value)});
  addEventListener('pageshow',function(){
    if(!own(job.value))job.value=sessionStorage.getItem('laftly-job')||'';
    if(own(job.value)||location.hash==='#start')home();
  });
}catch(e){}
wait.addEventListener('submit',function(e){
  e.preventDefault();
  var m=$('#email'),ok=m.value&&m.checkValidity();
  $('#tell-note').textContent=t(ok?'mock':'wait.err');
  ok?m.removeAttribute('aria-invalid'):(m.setAttribute('aria-invalid','true'),m.focus());
});
d.addEventListener('click',function(e){
  var a=e.target.closest('a[href$="#start"]');
  if(!a||a.pathname!==location.pathname)return;
  e.preventDefault();panel(ask);toBox(job);
});
/* A picture starts the request with that service's name; her own words follow it, or stay if already there. */
var tag='';
function own(w){
  w=w.trim();
  for(var hit=1;hit;){hit=0;names().forEach(function(n){if(n&&w.toLowerCase().indexOf(n)===0){w=w.slice(n.length).trim();hit=1}})}
  return w;
}
/* any service name at the front of the box, in either language, so names never pile up after coming back to the page */
function names(){return [tag.trim().toLowerCase()].concat([].map.call($$('.tile[data-svc]'),function(b){return b.dataset.svc?t('svc.'+b.dataset.svc).toLowerCase()+':':''}))}
$$('.tile').forEach(function(b){b.addEventListener('click',function(){
  var rest=own(job.value);
  if(!b.dataset.svc){tag='';job.value=rest;panel(ask);toBox(job);return}
  $('#ask-hint').textContent=t(b.dataset.svc==='cleaning'?'ask.hcl':'ask.hint');
  tag=t('svc.'+b.dataset.svc)+': ';job.value=tag+rest;bad('');panel(ask);toBox(job);
  job.setSelectionRange(job.value.length,job.value.length);
})});
/* the header's button is there only while the box is out of sight */
if('IntersectionObserver' in window)new IntersectionObserver(function(es){d.documentElement.classList.toggle('box-in',es[0].isIntersecting);if(!es[0].isIntersecting)d.documentElement.classList.remove('typing')}).observe($('#start'));

/* ---------- Phones: each part of the page is one screen, and scrolling settles on a whole one. Only while every part
   really fits (very large text or a very small phone can make one taller): then the page scrolls freely instead. */
var parts=$$('.hero,main>section:not(.hero),.ftr'),de=d.documentElement;
function fit(){
  de.classList.remove('snap');
  parts.forEach(function(p){var s=$('.shell',p);if(s)s.style.zoom=''});
  if(!small)return;
  var room=innerHeight-$('.hdr').offsetHeight+4,ok=true;
  parts.forEach(function(p){
    var s=$('.shell',p),z=1;
    if(p.id==='film'){   /* the film gives way until the whole request box is on the first screen */
      var w=$('.fm',p).offsetWidth,f=w*1.06;
      p.style.setProperty('--film',f+'px');
      if(p.offsetHeight>room)p.style.setProperty('--film',Math.max(w*.5,f-(p.offsetHeight-room))+'px');
    }
    /* a small phone, or large text: the part is drawn a little smaller, never below 86% */
    while(s&&p.offsetHeight>room&&z>.87){z-=.035;s.style.zoom=z.toFixed(3)}
    if(p.offsetHeight>room)ok=false;
  });
  de.classList.toggle('snap',ok);
}
addEventListener('resize',fit);d.addEventListener('laftly:lang',fit);
d.fonts&&d.fonts.ready?d.fonts.ready.then(fit):fit();

/* ---------- The page answers in the language she writes in. Common short words of each language are counted, on the
   page only; two or more, and clearly ahead, and every word on the page changes over. A new language is one more
   list here and one more set of words in copy.py. One tap goes back, and then it stays. */
var WORDS={
  es:'el la los las un una unos unas mi mis su del de en con para por que se es está esta estoy hay al y pero muy necesito necesita quiero quisiera tengo tiene puedo ayuda favor hola casa puerta agua aire luz luces baño cocina techo jardín pasto césped garaje cochera calentador tubería fuga gotea goteando roto rota descompuesto descompuesta sirve funciona prende enciende abre cierra sale arreglar reparar limpiar limpieza instalar cambiar pintar cortar',
  en:'the my is are was it its this that and but of to for with in on at not isn’t won’t doesn’t need needs want have has can please help hello house door water light lights bathroom kitchen roof yard lawn garage heater pipe leak leaks leaking broken broke works working fix repair clean cleaning install replace paint mow open close'
},SET={},stay=false;
for(var k in WORDS){SET[k]={};WORDS[k].split(' ').forEach(function(w){SET[k][w]=1})}
function guess(s){
  var n={},best=L.now;
  s=s.toLowerCase().replace(/'/g,'’');
  for(var k in SET)n[k]=0;
  (s.match(/[a-zà-ÿ’]+/g)||[]).forEach(function(w){for(var k in SET)if(SET[k][w])n[k]++});
  if(/[ñ¿¡]/.test(s))n.es+=2;
  for(k in n)if(n[k]>=2&&n[k]>n[best]*1.5)best=k;
  return best;
}
job.addEventListener('input',function(){
  if(err.textContent)bad('');
  if(stay)return;
  var l=guess(own(job.value));
  if(l!==L.now){L.setLang(l);$('#ask-lang').hidden=false;$('#ask-hint').hidden=true}
});
$('#lang-back').addEventListener('click',function(){stay=true;L.setLang(L.now==='es'?'en':'es');$('#ask-lang').hidden=true;$('#ask-hint').hidden=false;job.focus({preventScroll:true})});

/* ---------- The film. It fills the first screen, plays once without sound, and rests on its last picture: the
   timbers, the name and the slogan, above the ZIP box. The words are HTML over the picture, so both languages
   share one film. It is fetched only after the page has loaded; phones get a tall cut that follows the action.
   With reduced motion, a saving connection or no autoplay the page opens on the last picture, with a play button. */
var film=(function(){
  var box=$('#film'),V=$('#fm-v'),last=$('#fm-last'),play=$('#fm-play'),snd=$('#fm-snd'),skip=$('#fm-skip'),again=$('#fm-again'),
      tall=!matchMedia('(min-width:700px)').matches,D='assets/film/',ready=false,held=false,off=false,done=false;
  /* on a phone the three prices stand in line above the words, so neither can ever lie on the other */
  if(tall)$('.fm-low',box).insertBefore($('.fm-q',box),$('.fm-cap',box));
  /* seconds: when each line, the quotes, the pick and the name come and go (runway/web.py prints the scene starts) */
  var CAPS=[[0.5,3.7],[4.9,7.7],[8.5,11.25],[12.1,15.4],[15.9,18.3],[18.65,21.35],[22.0,23.7],[24.05,25.65],[26.0,28.0],[28.35,30.6],[30.95,33.25],[33.7,36.15],[36.6,39.2],[39.85,42.55]],QUOTES=[22.15,27.85],PICK=26.95,SAY=[12.6,15.4],NAG=[5,5.8,6.6,7.7],CHIP=[0.8,1.8,2.7,3.8],NAME=46.15;
  /* The film plays clean. A tap on it (or a mouse moving over it, or the keyboard reaching a button) brings the
     buttons up; they go again after three seconds, and stay as long as the film is paused. */
  var ctlT=0;
  function ctl(on){
    clearTimeout(ctlT);box.classList.toggle('ctl',on);
    if(on)ctlT=setTimeout(function(){ctl(held||!!$('.fm-ctl :focus-visible',box))},3000);
  }
  $('.fm',box).addEventListener('click',function(e){ctl(e.target.closest('.fb')?true:!box.classList.contains('ctl')||held)});
  $('.fm',box).addEventListener('pointermove',function(e){if(e.pointerType==='mouse')ctl(true)});
  $('.fm-ctl',box).addEventListener('focusin',function(e){if(e.target.matches(':focus-visible'))ctl(true)});
  function lastPic(){
    if(last.src)return;
    var f=D+'last'+(tall?'.m':innerWidth*(devicePixelRatio||1)>1100?'-1920':'-1000');
    last.onerror=function(){last.onerror=null;last.src=f+'.webp'};
    last.src=f+'.avif';
  }
  function words(){
    play.setAttribute('aria-label',t(V.paused?'film.play':'film.pause'));
    snd.setAttribute('aria-label',t(V.muted?'film.snd':'film.mute'));
  }
  function tick(){show();if(!V.paused)requestAnimationFrame(tick)}
  function show(){
    var s=V.currentTime,n=0;
    CAPS.forEach(function(c,i){if(s>=c[0]&&s<c[1])n=i+1});
    if(+box.dataset.cap!==n){box.dataset.cap=n;$$('.fm-cap span',box).forEach(function(e,i){e.classList.toggle('on',i===n-1)})}
    box.classList.toggle('quotes',s>=QUOTES[0]&&s<QUOTES[1]);
    box.classList.toggle('picked',s>=PICK&&s<QUOTES[1]);
    [['.fm-rep p',NAG],['.fm-chip p',CHIP]].forEach(function(g){$$(g[0],box).forEach(function(e,i){e.classList.toggle('on',s>=g[1][i]&&s<g[1][3])})});
    box.classList.toggle('said-it',s>=SAY[0]&&s<SAY[1]);
    box.classList.toggle('named',done||s>=NAME);
    if(s>30)lastPic();
  }
  function state(f){box.dataset.f=f;play.hidden=skip.hidden=snd.hidden=f==='end';again.hidden=f!=='end'}
  function end(){
    done=true;V.pause();lastPic();
    var go=function(){last.hidden=false;state('end');show();words()};
    last.decode?last.decode().then(go,go):go();
  }
  function go(){var p=V.play();if(p&&p.catch)p.catch(function(){if(!V.currentTime&&!done)end()})}
  function load(){if(ready)return;ready=true;V.src=D+(tall?'film.m.mp4':'film.mp4')}
  function begin(){done=false;load();V.currentTime=0;last.hidden=true;state('play');show();go()}
  V.addEventListener('seeked',show);
  V.addEventListener('playing',function(){box.classList.add('live');words();tick()});
  V.addEventListener('pause',words);
  V.addEventListener('ended',end);
  V.addEventListener('error',function(){if(ready&&!done)end()});
  ['playing','pause'].forEach(function(e){V.addEventListener(e,function(){box.classList.toggle('paused',V.paused)})});
  play.addEventListener('click',function(){held=!V.paused;held?V.pause():go()});
  snd.addEventListener('click',function(){V.muted=!V.muted;box.classList.toggle('loud',!V.muted);words();if(V.paused){held=false;go()}});
  skip.addEventListener('click',function(){end();again.hidden=false;again.focus({preventScroll:true})});
  /* watched on purpose, it plays with its sound */
  again.addEventListener('click',function(){V.muted=false;box.classList.add('loud');held=false;begin();play.focus({preventScroll:true})});
  if(still)end();
  else{
    var first=function(){if(ready||done)return;state('play');load();if(!off)go()};
    if('IntersectionObserver' in window)new IntersectionObserver(function(es){
      off=!es[0].isIntersecting;
      if(done||!ready)return;
      off?V.pause():held||go();
    },{threshold:.3}).observe($('.fm',box));
    d.readyState==='complete'?first():addEventListener('load',function(){setTimeout(first,300)},{once:true});
  }
  return {words:words,rest:function(){if(ready&&!done&&!V.paused){held=true;V.pause()}}};
})();

d.addEventListener('laftly:lang',function(){film.words()});
d.addEventListener('laftly:busy',function(){film.rest()});

/* ---------- What a business sees: before the pick, and after it. */
(function(){
  var card=$('#pcard'),b0=$('#p-0'),b1=$('#p-1');
  function set(on){
    card.classList.toggle('picked',on);
    b0.setAttribute('aria-pressed',on?'false':'true');b1.setAttribute('aria-pressed',on?'true':'false');
    $$('.c-open',card).forEach(function(c){c.firstElementChild.hidden=on;c.lastElementChild.setAttribute('aria-hidden',on?'false':'true')});
  }
  b0.addEventListener('click',function(){set(false)});b1.addEventListener('click',function(){set(true)});
})();

})();
