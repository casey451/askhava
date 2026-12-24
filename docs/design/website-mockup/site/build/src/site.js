/* Laftly, shared by every page: language switch, menu, one-time entrances, links to pages not built yet.
   No library. Nothing here listens to scroll. */
(function(){
'use strict';
var d=document,L=LAFTLY,$=function(s,r){return (r||d).querySelector(s)},$$=function(s,r){return (r||d).querySelectorAll(s)};
L.quiet=matchMedia('(prefers-reduced-motion: reduce)').matches;

/* The language link (menu and footer) swaps every word in place and is remembered. Without script it opens the other page. */
L.setLang=function(l){L.set('lang',l);L.showLang(l);L.showZip(L.zip||'');d.dispatchEvent(new Event('laftly:lang'))};
$$('.lang a').forEach(function(a){a.addEventListener('click',function(e){e.preventDefault();L.setLang(a.hreflang)})});

/* The phone menu is a native <details>; close it after a choice or with Escape. */
var menu=$('.menu');
/* while it is open, Tab stays in it */
menu.addEventListener('toggle',function(){[$('main'),$('.ftr')].forEach(function(e){e.inert=menu.open})});
menu.addEventListener('click',function(e){if(e.target.closest('a'))menu.open=false});
d.addEventListener('keydown',function(e){if(e.key==='Escape'&&menu.open){menu.open=false;$('summary',menu).focus()}});

/* Entrances run once, when a block first comes into view. */
if('IntersectionObserver' in window&&!L.quiet){
  var io=new IntersectionObserver(function(es){
    es.forEach(function(e){if(e.isIntersecting){e.target.classList.add('in');io.unobserve(e.target)}});
  },{rootMargin:'0px 0px -12% 0px'});
  $$('[data-r]').forEach(function(e){io.observe(e)});
}else $$('[data-r]').forEach(function(e){e.classList.add('in')});

/* A block marked data-go plays its one moment (the timbers becoming the mark) when it is well into view. */
var go=$$('[data-go]');
if(L.quiet||!('IntersectionObserver' in window))go.forEach(function(e){e.classList.add('go')});
else{var gio=new IntersectionObserver(function(es){es.forEach(function(e){if(e.isIntersecting){e.target.classList.add('go');gio.unobserve(e.target)}})},{threshold:.5});go.forEach(function(e){gio.observe(e)})}

/* Fee calculator: a quote in, its tier lit. Under $500, $500 to $1,500, over $1,500; a monthly price counts
   as four months and its fee never passes the middle tier (FEE-001, FEE-015). Nothing typed is sent or kept. */
$$('[data-calc]').forEach(function(c){
  var q=$('.calc-in input',c),m=$('.calc-m input',c),fee=c.parentNode,rows=$$('.fee-rows div',fee),out=$('output',c);
  function run(){
    var v=q.value.replace(/\D/g,'');
    if(v!==q.value)q.value=v;
    var b=(+v||0)*(m.checked?4:1),t=b<500?0:b<=1500?1:2;
    if(m.checked&&t>1)t=1;
    v=+v?v:'';fee.classList.toggle('live',!!v);
    rows.forEach(function(r,i){r.classList.toggle('on',!!v&&i===t)});
    out.textContent=v?L.t(m.checked?'calc.saym':'calc.say').replace('{q}','$'+(+v).toLocaleString('en-US')).replace('{b}','$'+b.toLocaleString('en-US')).replace('{f}',$('dd',rows[t]).textContent):'';
  }
  q.addEventListener('input',run);m.addEventListener('change',run);d.addEventListener('laftly:lang',run);run();
});

/* Before and after: the slider moves one picture across the other (transform only). */
var cmp=$('#cmp-r');
if(cmp)cmp.addEventListener('input',function(){cmp.parentNode.style.setProperty('--p',cmp.value)});

/* How it works: the step being read is the last one whose words have passed the middle of the screen. Counted from
   the page's position every time that changes, so a jump down the page lands on the right picture too. */
var steps=$('.rows[data-step]');
if(steps&&'IntersectionObserver' in window){
  var past={},sio=new IntersectionObserver(function(es){
    es.forEach(function(e){past[e.target.dataset.n]=e.isIntersecting});
    steps.dataset.step=past[3]?3:past[2]?2:1;
  },{rootMargin:'99999px 0px -50% 0px'});
  $$('.rw-t',steps).forEach(function(e,i){e.dataset.n=i+1;sio.observe(e)});
}

/* About: the reader slides two timbers together and into the mark, and back. Twenty pictures of the move are
   stacked; the slider shows one and eases the next in over it, so only opacity changes and no frame flickers.
   The first and last come with the page, the rest after the page has loaded or at the first touch. It plays
   once by itself (not with reduced motion), and a touch on the slider takes over at once. */
var tale=$('#tale');
if(tale){
  var tr=$('input',tale),seq=$('.seq-w',tale),fr=[],raf=0,asked=0,N=0,
  setq=function(q){
    tale.style.setProperty('--q',q);
    if(!N)return;
    var f=Math.min(1,q/.85)*(N-1),k;
    if(Math.abs(f-Math.round(f))<.03)f=Math.round(f);
    k=Math.floor(f);
    /* only the picture showing and the one easing in over it are drawn; those under and over are switched off */
    for(var i=0;i<N;i++)if(fr[i]){var o=i<=k?1:i===k+1?(f-k).toFixed(3):0,s=i<k||!+o?'hidden':'visible';if(fr[i].o!==o)fr[i].style.opacity=fr[i].o=o;if(fr[i].s!==s)fr[i].style.visibility=fr[i].s=s}
  },
  frames=function(){
    if(asked||!N)return Promise.resolve();
    asked=1;
    var src=$('img',fr[0]).currentSrc,all=[];
    for(var i=1;i<N-1;i++){
      var im=new Image();im.className='fr';im.alt='';im.style.zIndex=i;im.style.opacity=0;
      im.src=src.replace('/00.','/'+(i<10?'0':'')+i+'.');
      seq.appendChild(im);fr[i]=im;all.push(im.decode?im.decode().catch(function(){}):0);
    }
    return Promise.all(all);
  };
  if(seq){
    N=+seq.dataset.n;fr[N-1]=seq.children[0];fr[0]=seq.children[1];
    fr[0].style.zIndex=0;fr[N-1].style.zIndex=N-1;
    ['pointerdown','focus','keydown'].forEach(function(e){tr.addEventListener(e,frames)});
  }
  /* While it is dragged the picture follows the finger; the moment the finger rests, the picture eases to the
     nearest whole position, so two are never left half shown. */
  var rest;
  tr.addEventListener('input',function(){
    cancelAnimationFrame(raf);raf=-1;clearTimeout(rest);setq(tr.value/1000);
    if(N)rest=setTimeout(function(){
      var from=tr.value/1000,to=stop(near())/1000,t0=performance.now();
      (function step(n){var p=Math.min(1,Math.max(0,(n-t0)/70));setq(from+(to-from)*p);raf=p<1?requestAnimationFrame(step):-1})(t0);
    },45);
  });
  /* At rest the picture is always one whole position, never two half shown: on letting go the slider glides to
     the nearest one, and an arrow key moves one position at a time. */
  var stop=function(i){return i>=N?1000:Math.round(i*850/(N-1))},near=function(){var v=+tr.value;return v>925?N:Math.round(v*(N-1)/850)},
  glide=function(to){
    var from=+tr.value,t0=performance.now();
    cancelAnimationFrame(raf);clearTimeout(rest);
    (function step(n){var p=Math.min(1,Math.max(0,(n-t0)/110)),v=from+(to-from)*p;tr.value=v;setq(v/1000);if(p<1)raf=requestAnimationFrame(step);else raf=-1})(t0);
  };
  if(N){
    tr.addEventListener('change',function(){glide(stop(near()))});
    tr.addEventListener('keydown',function(e){
      var k=e.key,dir=k==='ArrowRight'||k==='ArrowUp'?1:k==='ArrowLeft'||k==='ArrowDown'?-1:0;
      if(dir){e.preventDefault();frames();glide(stop(Math.max(0,Math.min(N,near()+dir))))}
    });
  }
  if(L.quiet||!('IntersectionObserver' in window)){setq(N?.85:1);tr.value=N?850:1000}
  else{
    setq(0);tr.value=0;
    var tio=new IntersectionObserver(function(es){
      if(!es[0].isIntersecting)return;
      tio.disconnect();
      var play=function(){
        frames().then(function(){
          if(raf<0)return;
          var t0=performance.now(),ms=N?4200:2800;
          (function step(n){
            var p=Math.min(1,Math.max(0,(n-t0-500)/ms)),e=p<.5?2*p*p:1-2*(1-p)*(1-p);
            /* it ends on the real timbers, joined; the flat mark is the reader's own last step */
            if(N)e*=.85;
            setq(e);tr.value=e*1000;
            if(p<1)raf=requestAnimationFrame(step);
          })(t0);
        });
      };
      d.readyState==='complete'?play():addEventListener('load',play,{once:true});
    },{threshold:.4});
    tio.observe(tale);
  }
}

/* Mock only: pages that are not built yet say so instead of opening. */
var toast=$('#toast'),tt;
L.toast=function(key){toast.textContent=L.t(key);toast.classList.add('on');clearTimeout(tt);tt=setTimeout(function(){toast.classList.remove('on')},4200)};
d.addEventListener('click',function(e){var a=e.target.closest('[data-soon]');if(a){e.preventDefault();L.toast(a.dataset.soon||'soon')}});
/* About: "Are we in your area?" is answered in place */
var zc=$('#zchk');
if(zc){
  var zi=$('#zchk-in'),ze=$('#zchk-err'),zy=$('#zchk-yes'),zn=$('#zchk-no');
  zi.value=L.get('zip')||'';
  zi.addEventListener('input',function(){zi.value=zi.value.replace(/\D/g,'').slice(0,5);ze.textContent='';zi.removeAttribute('aria-invalid');zy.hidden=zn.hidden=true});
  zc.addEventListener('submit',function(e){
    e.preventDefault();
    if(!/^\d{5}$/.test(zi.value)){ze.textContent=L.t('zip.err');zi.setAttribute('aria-invalid','true');zi.focus();return}
    L.zip=zi.value;L.set('zip',zi.value);L.showZip(zi.value);
    var on=L.area(zi.value);zy.hidden=!on;zn.hidden=!!on;
  });
  zn.addEventListener('submit',function(e){
    e.preventDefault();
    var m=$('#zchk-em');$('#zchk-note').textContent=L.t(m.value&&m.checkValidity()?'mock':'wait.err');
  });
}
})();
