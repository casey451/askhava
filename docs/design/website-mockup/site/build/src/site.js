/* Laftly, shared by every page: language switch, menu, one-time entrances, links to pages not built yet.
   No library. Nothing here listens to scroll. */
(function(){
'use strict';
var d=document,L=LAFTLY,$=function(s,r){return (r||d).querySelector(s)},$$=function(s,r){return (r||d).querySelectorAll(s)};
L.quiet=matchMedia('(prefers-reduced-motion: reduce)').matches;

/* EN | ES: one tap swaps every word in place and is remembered. The switch itself changes in the same
   frame as the tap; the words follow in the next one, so a slow phone still answers at once.
   Without script the two links open the other page. */
var langs=$$('.lang a');
langs.forEach(function(a){
  a.addEventListener('click',function(e){
    e.preventDefault();
    var l=a.hreflang;
    if(l===L.now)return;
    langs.forEach(function(x){x===a?x.setAttribute('aria-current','true'):x.removeAttribute('aria-current')});
    requestAnimationFrame(function(){setTimeout(function(){
      L.set('lang',l);L.showLang(l);L.showZip(L.get('zip')||'');
      d.dispatchEvent(new Event('laftly:lang'));
    },0)});
  });
});

/* The phone menu is a native <details>; close it after a choice or with Escape. */
var menu=$('.menu');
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
    fee.classList.toggle('live',!!v);
    rows.forEach(function(r,i){r.classList.toggle('on',!!v&&i===t)});
    out.textContent=v?L.t(m.checked?'calc.saym':'calc.say').replace('{q}','$'+(+v).toLocaleString('en-US')).replace('{b}','$'+b.toLocaleString('en-US')).replace('{f}',$('dd',rows[t]).textContent):'';
  }
  q.addEventListener('input',run);m.addEventListener('change',run);d.addEventListener('laftly:lang',run);run();
});

/* Before and after: the slider moves one picture across the other (transform only). */
var cmp=$('#cmp-r');
if(cmp)cmp.addEventListener('input',function(){cmp.parentNode.style.setProperty('--p',cmp.value)});

/* How it works: the step whose words are at the middle of the screen names the picture beside them. */
var steps=$('.rows[data-step]');
if(steps&&'IntersectionObserver' in window){
  var sio=new IntersectionObserver(function(es){es.forEach(function(e){if(e.isIntersecting)steps.dataset.step=e.target.dataset.n})},{rootMargin:'-45% 0px -45% 0px'});
  $$('.rw-t',steps).forEach(function(e,i){e.dataset.n=i+1;sio.observe(e)});
}

/* About: the reader slides two timbers into the mark and back. It plays once by itself when it comes into
   view (not with reduced motion); a touch on the slider takes over at once. Only transform and opacity change. */
var tale=$('#tale');
if(tale){
  var tr=$('input',tale),raf=0,setq=function(v){tale.style.setProperty('--q',v)};
  tr.addEventListener('input',function(){cancelAnimationFrame(raf);raf=-1;setq(tr.value/100)});
  if(!L.quiet&&'IntersectionObserver' in window){
    setq(0);tr.value=0;
    var tio=new IntersectionObserver(function(es){
      if(!es[0].isIntersecting)return;
      tio.disconnect();
      setTimeout(function(){
        if(raf<0)return;
        var t0=performance.now();
        (function step(n){
          var p=Math.min(1,Math.max(0,(n-t0)/2800)),e=p<.5?2*p*p:1-2*(1-p)*(1-p);
          setq(e);tr.value=e*100;
          if(p<1)raf=requestAnimationFrame(step);
        })(t0);
      },600);
    },{threshold:.6});
    tio.observe(tale);
  }
}

/* Mock only: pages that are not built yet say so instead of opening. */
var toast=$('#toast'),tt;
L.toast=function(key){toast.textContent=L.t(key);toast.classList.add('on');clearTimeout(tt);tt=setTimeout(function(){toast.classList.remove('on')},4200)};
d.addEventListener('click',function(e){var a=e.target.closest('[data-soon]');if(a){e.preventDefault();L.toast('soon')}});
})();
