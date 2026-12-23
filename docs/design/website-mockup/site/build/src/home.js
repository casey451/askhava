/* Laftly home page: the ZIP check, the film, the services view, the name.
   Rules kept throughout: only transform and opacity move; nothing listens to scroll;
   one thing moves by itself at a time; every tap changes the screen in the same frame. */
(function(){
'use strict';
var d=document,L=LAFTLY,H=L.hero,$=function(s,r){return (r||d).querySelector(s)},$$=function(s,r){return (r||d).querySelectorAll(s)};
var t=L.t,has=function(n){return H.have.indexOf(n)>-1};
var conn=navigator.connection||{},lean=!!conn.saveData||/2g/.test(conn.effectiveType||''),still=L.quiet||lean;

/* ---------- ZIP: five digits, checked on the page. Nothing typed here is sent or stored anywhere but this browser. */
var zipForm=$('#zip-form'),zip=$('#zip'),zipErr=$('#zip-err');
function zipBad(msg){zipErr.textContent=msg;zipForm.classList.toggle('bad',!!msg);msg?zip.setAttribute('aria-invalid','true'):zip.removeAttribute('aria-invalid')}
zip.addEventListener('input',function(){
  var v=zip.value.replace(/\D/g,'').slice(0,5);
  if(v!==zip.value)zip.value=v;
  if(zipErr.textContent)zipBad('');
});
zipForm.addEventListener('submit',function(e){
  e.preventDefault();
  var v=zip.value.trim();
  if(!/^\d{5}$/.test(v)){zipBad(t('zip.err'));zip.focus();return}
  L.set('zip',v);L.showZip(v);film.words();
  $(L.area(v)?'#open-h':'#wait-h').focus({preventScroll:true});
});
function changeZip(){L.set('zip',null);L.showZip('');film.words();zip.value='';zipBad('');zip.focus({preventScroll:true})}
$$('[data-zip-change]').forEach(function(b){b.addEventListener('click',changeZip)});
/* Links to the form (header button, close, the area chip) land on the field, ready to type. */
d.addEventListener('click',function(e){
  var a=e.target.closest('a[href$="#start"]');
  if(!a||a.pathname!==location.pathname)return;
  e.preventDefault();
  if(a.id==='area')changeZip();
  $('#start').scrollIntoView({behavior:L.quiet?'auto':'smooth',block:'center'});
  (zipForm.hidden?$('#job'):zip).focus({preventScroll:true});
});
var tell=$('#tell-form'),tellNote=$('#tell-note'),email=$('#email');
tell.addEventListener('submit',function(e){
  e.preventDefault();
  var ok=email.checkValidity();
  tellNote.textContent=t(ok?'mock':'wait.err');
  ok?email.removeAttribute('aria-invalid'):(email.setAttribute('aria-invalid','true'),email.focus());
});
$('#job-form').addEventListener('submit',function(e){e.preventDefault();$('#job-note').textContent=t('mock')});

/* ---------- Two stacked pictures. Same camera: they cross-fade. A different camera: the caller hides the
   stage first and asks for a hard swap, so two houses are never seen overlapped. A still is fetched and
   decoded on its own element while that element is out of the page, so revealing it never waits. */
/* a clip's first frame comes from hero4 as WebP and is used as it is */
var small=!matchMedia('(min-width:700px)').matches,CLIP=/^\d\d[a-z]?_/;
/* a phone gets the small picture and the small cut of a clip, where there is one */
function ext(f){return CLIP.test(f)?(small&&has(f+'.m')?'.m':'')+'.webp':'.avif'}
function fader(l0,l1){
  var top=null,run=0,z=1;
  return function(file,hard,then){
    var mine=++run,old=top;
    if(!file){[l0,l1].forEach(function(l){l.classList.toggle('cut',!!hard);l.classList.remove('on')});top=null;if(then)then();return}
    var url=H.dir+file+ext(file),next=top===l0?l1:l0;
    next.classList.remove('on');next.hidden=true;
    next.onerror=function(){next.onerror=null;next.src=url.replace('.avif','.webp')};
    next.src=url;
    (next.decode?next.decode():Promise.resolve()).catch(function(){}).then(function(){
      if(mine!==run)return;
      next.hidden=false;next.style.zIndex=++z;top=next;
      next.classList.toggle('cut',!!hard);
      requestAnimationFrame(function(){requestAnimationFrame(function(){
        if(mine!==run)return;
        next.classList.add('on');
        if(old){old.classList.toggle('cut',!!hard);hard?old.classList.remove('on'):setTimeout(function(){if(top!==old)old.classList.remove('on')},480)}
        if(then)then();
      })});
    });
  };
}
var warmed={};
function warm(file){if(file&&!warmed[file]){warmed[file]=new Image();warmed[file].src=H.dir+file+ext(file)}}

/* ---------- The film. It fills the first screen, plays once without sound, and rests on its last picture: the
   timbers, the name and the slogan, above the ZIP box. The words are HTML over the picture, so both languages
   share one film. It is fetched only after the page has loaded; phones get a tall cut that follows the action.
   With reduced motion, a saving connection or no autoplay the page opens on the last picture, with a play button. */
var film=(function(){
  var box=$('#film'),V=$('#fm-v'),last=$('#fm-last'),play=$('#fm-play'),snd=$('#fm-snd'),skip=$('#fm-skip'),again=$('#fm-again'),
      tall=!matchMedia('(min-width:700px)').matches,D='assets/film/',ready=false,held=false,off=false,done=false;
  /* seconds: when each line, the quotes, the pick and the name come and go (runway/web.py prints the scene starts) */
  var CAPS=[[12.05,15.45],[15.95,17.95],[18.2,21.3],[22.1,24.1],[24.3,26.45]],QUOTES=[22.15,26.65],PICK=25.7,NAME=48.35;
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
    if(+box.dataset.cap!==n)box.dataset.cap=n;
    box.classList.toggle('quotes',s>=QUOTES[0]&&s<QUOTES[1]);
    box.classList.toggle('picked',s>=PICK&&s<QUOTES[1]);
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
  return {words:words};
})();

/* ---------- The job. A service button shows an example as a prompt. */
var job=$('#job'),svcChips=$$('#svc-chips .chip'),egKey='';
svcChips.forEach(function(c){c.addEventListener('click',function(){
  var on=c.getAttribute('aria-pressed')!=='true',eg=on?t('eg.'+c.dataset.eg):'';
  svcChips.forEach(function(x){x.setAttribute('aria-pressed',x===c&&on?'true':'false')});
  /* the example is shown as a prompt, never put in the box as her words, so it cannot be sent by mistake */
  egKey=on?c.dataset.eg:'';job.placeholder=eg;
})});

/* ---------- Services: choose one and that part of the home answers with an example request. */
(function(){
  var list=$('#svc-list'),btns=$$('.svc-b',list),show=fader($('#view-1'),$('#view-2')),eg=$('#view-eg'),now=btns[0];
  function file(b){var v=b.dataset.view;return has(v+'-a')?v+'-a':'done-800'}
  function choose(b){
    if(b===now)return;
    now=b;
    btns.forEach(function(x){x.setAttribute('aria-pressed',x===b?'true':'false')});
    eg.setAttribute('data-t','eg.'+b.dataset.eg);eg.textContent=t('eg.'+b.dataset.eg);
    show(b===btns[0]?'':file(b));
  }
  btns.forEach(function(b){
    b.addEventListener('click',function(){choose(b)});
    /* only a mouse that is really moving: a page scrolled under a resting mouse must not change the picture */
    b.addEventListener('pointermove',function(e){if(e.pointerType==='mouse'&&(e.movementX||e.movementY))choose(b)});
  });
  /* "Start with this" carries the example up to the request box. */
  $('#view-use').addEventListener('click',function(){egKey=now.dataset.eg;job.placeholder=t('eg.'+egKey)});
  if('IntersectionObserver' in window){
    var io=new IntersectionObserver(function(es){if(es[0].isIntersecting){io.disconnect();btns.forEach(function(b){warm(file(b))})}});
    io.observe(list);
  }
})();

d.addEventListener('laftly:lang',function(){film.words();job.placeholder=egKey?t('eg.'+egKey):''});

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
