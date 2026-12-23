/* ================= THE ONE CONFIG BLOCK =================
   areas: PROVISIONAL launch data for the mock. In the build this comes from
   docs/catalog/markets.yaml (INT-048). To try Phoenix, replace the one entry.

   hero: the home and its story. Pictures live in "dir" (made by build/art/encode.py) and are named by scene:
     <scene>-a  as found      <scene>-b  after the work
     <lead>-w   the business at work      <lead>-d  the lead job done (both optional)
     home-800 / home-1200  the whole home as the story opens      done-800 / done-1200  with nothing wrong
   "lead" is the job the story follows from start to finish. Garage doors are a launch service
   (owner, December 23, 2026). To tell the story with another job, change the one word, for example to 'heater'.
   "scenes" is the order of the buttons; "also" is the order of the quick fixes the story shows after the lead
   job (round 28: the fan keeps its button and is not in the story).
   "clips" lists, for a beat (open, say, quotes, pick, work, done, end, home, or a scene id for its quick fix),
   the videos to play in order, by hero4's file names without ".mp4"; a star means it loops until the beat ends.
   "new|old" plays the first of the two that is in the folder, and a clip that does not loop is only ever played
   by the first beat that names it, so the list holds the old film and the new one at once and each new clip
   takes its place the day it lands. A clip that is in no folder is skipped and the beat shows its still.
   hero4's manifest can replace any of this ("_story", see build/art/encode.py); it arrives as "film_".
   "end" is the closing piece of the film. It plays once a visit, only when the story ran to its end by itself,
   and any tap, key or scroll away goes straight back to the home. With no such clip there is no such beat.
   "cards" is when each quote arrives, in seconds from the start of its beat. "cams" (made by encode.py) says for
   each clip whether it opens and closes on the whole home (a cut-out on the page) or in the rounded frame, and
   when that changes. "film" is the lead job the clips were shot for; with another lead they are not used. "stills"
   names, per beat, the clip whose first frame stands in for it (under the clip, and instead of it with reduced
   motion or on a slow or saving connection). "secs" is each clip's length, filled in by the build from hero4's
   manifest. "ms" is how long each beat stays up; a beat with clips stays at least as long as they run.
   "cue" is how far into a quick fix's clip its cure begins (hero4: glide 20 frames, cure 22, hold 12 of 54);
   the fix's words and its tick appear then, not when the camera starts to move. "hold" is how long, in ms,
   the page stays on a quick fix's last frame before the next clip (hero4 asks for 0.8 s).
   A beat always lasts its clips, so nothing here needs changing when a clip's length does.
   "yard" names the seventh repair, the lawn: it has no close-up; its clip is the finale, where the
   sprinklers come on, and it gets its own words, mark and button.
   A clip may have a phone cut beside it, "NN_name.m.mp4"; screens under 700 px wide play that one.
   To bring in new clips with the same names (rough or final):  python3 build/build.py --art
   "fit" is the part of the whole-home picture the model itself fills (left, top, width as fractions); the
   stage shows just that part, so the model fills the stage. With a tighter render set it to [0,0,1].
   "spots" (from build/art/spots.json) is where each problem sits on the whole-home picture: left, top,
   width, height as fractions. A patch of the pristine picture is laid there once that problem is fixed.
   "have" is filled in by build.py from the files that exist, so a missing render is skipped, not broken. */
var LAFTLY={
  areas:[{town:'Lake Havasu City',state:'AZ',zips:['86403','86404','86405','86406']}],
  hero:{
    dir:'assets/hero/',
    lead:'garage',
    scenes:['garage','heater','fan','lamps','ac','gate'],
    also:['heater','lamps','ac','gate'],
    film:'garage',
    clips:{say:['01_pushin','02_say|02_stuck_loop*'],quotes:['02b_quotes|02_stuck_loop*'],pick:['02c_pick|03_van'],
           work:['03_van','04_door','05_repair'],done:['05b_fit','06_carin'],more:['07_pullback'],
           heater:['08_fix_heater'],fan:['09_fix_fan'],lamps:['10_fix_lamps'],ac:['11_fix_ac'],gate:['14_fix_gate'],
           lawn:['15_yard','12_finale'],end:['15_ending_site'],home:['13_idle_loop*']},
    cards:[.2,1.1,2.3],
    film_:@story,
    cams:@cams,
    yard:'lawn',
    cue:.37,
    hold:1000,
    stills:{say:'02_stuck_loop',quotes:'02_stuck_loop',pick:'04_door',work:'05_repair',done:'07_pullback',more:''},
    secs:@secs,
    cues:@cues,
    ms:{open:2600,say:3200,quotes:4600,pick:3000,work:2800,done:2800,more:2200,also:2800,yard:2400,rest:1400,end:1000,home:4200},
    fit:[0,0,1],
    have:@have,
    spots:@spots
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
