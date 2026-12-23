/* ================= THE ONE CONFIG BLOCK =================
   areas: PROVISIONAL launch data for the mock. In the build this comes from
   docs/catalog/markets.yaml (INT-048). To try Phoenix, replace the one entry.
   hero: "dir" holds the page's pictures, <scene>-a as found and <scene>-b after the work; "lead" is the example job;
   "have" is filled in by build.py from the files that exist. The film's own times are in home.js; its files are
   assets/film, made by house/film/web.py. */
var LAFTLY={
  areas:[{town:'Lake Havasu City',state:'AZ',zips:['86403','86404','86405','86406']}],
  hero:{
    dir:'assets/hero/',
    lead:'garage',
    scenes:['garage','heater','fan','lamps','ac','gate'],
    have:@have
  }
};
/* ================= end of config ================= */

/* Runs before first paint: puts back the reader's language and ZIP so the page never shows one state and
   then jumps to another. Nothing here reads an attribute of <html> or <body>: a host page may drop them,
   so the page's own language and title key travel inside the copy data ("_page"). */
LAFTLY.copy=JSON.parse(document.getElementById('copy').textContent);
LAFTLY.now=LAFTLY.copy._page.lang;
LAFTLY.get=function(k){try{return localStorage.getItem('laftly-'+k)}catch(e){return null}};
LAFTLY.set=function(k,v){try{v==null?localStorage.removeItem('laftly-'+k):localStorage.setItem('laftly-'+k,v)}catch(e){}};
LAFTLY.t=function(k){return (LAFTLY.copy[LAFTLY.now]||LAFTLY.copy.en)[k]};
LAFTLY.area=function(zip){
  for(var i=0;i<LAFTLY.areas.length;i++)if(LAFTLY.areas[i].zips.indexOf(zip)>-1)return LAFTLY.areas[i];
  return null;
};
/* Shows the ZIP state everywhere it appears: the header chip and, on the home page, the three panels. */
LAFTLY.showZip=function(zip){
  var a=zip&&LAFTLY.area(zip),d=document,chip=d.getElementById('area'),on=function(id,v){var e=d.getElementById(id);if(e)e.hidden=!v};
  d.querySelectorAll('[data-town]').forEach(function(e){e.textContent=a?a.town:''});
  d.querySelectorAll('[data-zip]').forEach(function(e){e.textContent=zip||''});
  d.querySelectorAll('input[name=zip][type=hidden]').forEach(function(e){e.value=zip||''});
  chip.hidden=!zip;
  on('zip-form',!zip);on('zip-open',a);on('zip-wait',zip&&!a);
  d.documentElement.classList.toggle('has-zip',!!zip);
};
LAFTLY.showLang=function(l){
  var d=document,c=LAFTLY.copy[l];
  if(!c)return;
  if(LAFTLY.now!==l){
    /* The words of the language the page was written in are not sent twice: before they are replaced they
       are read back from the page itself, once, so the way back needs no download. */
    var own=LAFTLY.copy[LAFTLY.now],T=d.querySelectorAll('[data-t]'),A=d.querySelectorAll('[data-ta]');
    if(!own._all){
      own._all=1;
      T.forEach(function(e){var k=e.getAttribute('data-t');if(!(k in own))own[k]=e.innerHTML});
      A.forEach(function(e){e.getAttribute('data-ta').split(' ').forEach(function(p){p=p.split('=');if(!(p[1] in own))own[p[1]]=e.getAttribute(p[0])})});
    }
    LAFTLY.now=l;
    T.forEach(function(e){e.innerHTML=c[e.getAttribute('data-t')]});
    A.forEach(function(e){e.getAttribute('data-ta').split(' ').forEach(function(p){p=p.split('=');e.setAttribute(p[0],c[p[1]])})});
    /* the two sample business names follow the language too */
    d.querySelectorAll('[data-qn]').forEach(function(e){var n=c['qn.'+LAFTLY.hero.lead];if(n)e.textContent=n.split('|')[+e.getAttribute('data-qn')]});
    d.title=c[LAFTLY.copy._page.title];
  }
  d.documentElement.lang=l;
  d.querySelectorAll('.lang a').forEach(function(a){a.hreflang===l?a.setAttribute('aria-current','true'):a.removeAttribute('aria-current')});
};
(function(){
  var l=LAFTLY.get('lang'),z=LAFTLY.get('zip');
  LAFTLY.showLang(LAFTLY.copy[l]?l:LAFTLY.now);
  LAFTLY.showZip(/^\d{5}$/.test(z||'')?z:'');
})();
