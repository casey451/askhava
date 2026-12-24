/* Laftly home page: the request box, the film, the privacy card.
   Rules kept throughout: only transform and opacity move; nothing listens to scroll;
   one thing moves by itself at a time; every tap changes the screen in the same frame. */
(function(){
'use strict';
var d=document,L=LAFTLY,$=function(s,r){return (r||d).querySelector(s)},$$=function(s,r){return (r||d).querySelectorAll(s)};
var t=L.t;
var conn=navigator.connection||{},lean=!!conn.saveData||/2g/.test(conn.effectiveType||''),still=L.quiet||lean;

/* ---------- The request box: what is needed, the ZIP, one button. Checked on the page; nothing typed is sent. */
var ask=$('#ask'),job=$('#job'),zip=$('#zip'),err=$('#ask-err'),open=$('#ask-open'),wait=$('#ask-wait'),small=!matchMedia('(min-width:700px)').matches;
function bad(msg,at){err.textContent=msg;ask.classList.toggle('bad',!!msg);[job,zip].forEach(function(f){f===at?f.setAttribute('aria-invalid','true'):f.removeAttribute('aria-invalid')});if(at)at.focus({preventScroll:true})}
function panel(p){[ask,open,wait].forEach(function(x){x.hidden=x!==p})}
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
/* words that mean danger now, not a job for next week; asking for a new detector is an ordinary job */
function danger(w){
  w=w.replace(/smoke (and carbon monoxide )?detectors?|smoke alarms?|carbon monoxide detectors?|(detector|detectores|alarma|alarmas) de (humo|mon[oó]xido de carbono)/gi,'');
  return /\b(gas (leak|smell|odou?r)|(smell|odou?r)( of| like)? gas|leaking gas|smell(s|ing)?( of| like)? (gas|smoke|burning)|burn(ing|t) (smell|odou?r)|smoke|smoking|on fire|fire in|caught fire|flames?|sparks?|sparking|carbon monoxide|rotten eggs?|fuga de gas|(huele|olor|oler) (como )?a (gas|humo|quemado|huevos? podridos?)|humo|humeando|fuego|incendio|llamas|chispas?|chispea|mon[oó]xido de carbono)\b/i.test(w)||/alarma de mon[oó]xido/i.test(arguments[0]);
}
ask.addEventListener('submit',function(e){
  e.preventDefault();
  var w=job.value.trim(),v=zip.value;
  if(!own(w))return bad(t(w?'ask.err2':'ask.err'),job);
  if(!/^\d{5}$/.test(v))return bad(t('zip.err'),zip);
  bad('');L.zip=v;L.set('zip',v);L.showZip(v);$('#said').textContent='“'+w+'”';
  var on=L.area(v);panel(on?open:wait);
  $('#danger').hidden=!danger(w);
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
  $('#job-note').textContent=t(on?'mock':'ask.pick');
  if(!on)$('input[name=soon]',open).focus({preventScroll:true});
});
open.addEventListener('change',function(){$('#job-note').textContent=''});
/* coming back from another page, or after a reload, the words are still there and the box is what she sees */
try{
  job.addEventListener('input',function(){sessionStorage.setItem('laftly-job',job.value)});
  addEventListener('pagehide',function(){sessionStorage.setItem('laftly-job',job.value)});
  addEventListener('pageshow',function(){
    if(!own(job.value))job.value=sessionStorage.getItem('laftly-job')||'';
    if(own(job.value)&&!location.hash)setTimeout(function(){$('#start').scrollIntoView({block:'end'});if(small)scrollTo(0,0)},60);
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
      var w=$('.fm',p).offsetWidth,f=w*1.24;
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
  var CAPS=[[0.5,3.7],[4.9,7.7],[8.5,11.25],[12.1,15.4],[15.9,18.3],[18.65,21.35],[22.0,23.7],[24.05,25.65],[26.0,28.0],[28.35,30.6],[30.95,33.25],[33.7,36.15],[36.6,39.2],[39.85,42.9]],QUOTES=[22.15,27.85],PICK=26.95,SAY=[12.6,15.4],NAG=[5,5.8,6.6,7.7],NAME=48.35;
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
    $$('.fm-nag p',box).forEach(function(e,i){e.classList.toggle('on',s>=NAG[i]&&s<NAG[3])});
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
