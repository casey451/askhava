/* The coming soon screen. A log is traced, cut and dropped into place; then it lifts, and the password box is waiting in the gap.
   SOON.check(text) says whether the password is right; SOON.open() shows what is behind. Neither the password nor its answer is in this file. */
(function(){'use strict';
var $=function(i){return document.getElementById(i)},R=$('sn'),still=matchMedia('(prefers-reduced-motion:reduce)').matches,O=window.SOON.art,A=.2717,GAP=0,s=1,cy=0,raf,at0=0,ready=false,busy=false,line=$('snm').textContent;
var cl=function(x){return x<0?0:x>1?1:x},io=function(a){return a<.5?2*a*a:1-Math.pow(2-2*a,2)/2},back=function(a){return 1+2.2*Math.pow(a-1,3)+1.2*Math.pow(a-1,2)};
function tiles(src,y,h,off){var o='';for(var i=-3;i<=3;i++){var x=200-260+i*519+off;o+='<image href="'+O+src+'.webp" x="'+x+'" y="'+y+'" width="520" height="'+h+'" preserveAspectRatio="none"'+(i&1?' transform="matrix(-1 0 0 1 '+(2*x+520)+' 0)"':'')+'/>'}return o}
$('snup').innerHTML=tiles('la',29,104,0);$('snlow').innerHTML=tiles('lb',194,108,90)+tiles('la',302,108,-190)+tiles('lb',410,108,-40)+tiles('la',518,108,140);
$('snw').innerHTML=[0,1,2].map(function(i){return '<g><g clip-path="url(#sn'+i+')"><g clip-path="url(#snd)">'+tiles('la',29,104,0).match(/<image[^>]*>/g)[3]+'</g></g></g>'}).join('');
var chips=[].slice.call($('snw').children);
function size(){var w=R.clientWidth,h=R.clientHeight;s=Math.max(.92,Math.min(w/400*1.02,h/575,1.75));if(h<560)s=Math.min(s,.92);cy=h*(h<560?.72:.68);GAP=Math.max(92,50*s+44)/s;
R.style.setProperty('--cy',cy+'px');R.style.setProperty('--k',Math.max(.72,Math.min(h/740,w/360,1.45)));
var top=cy-(215-89+GAP)*s;R.style.setProperty('--fy',(cy-22*s-GAP*s/2)+'px');var tx=R.querySelector('.tx');R.style.setProperty('--ty',Math.max(14,(top-tx.offsetHeight)*.52)+'px');
var g=$('sns');g.style.width=400*s+'px';g.style.height=400*s+'px';g.style.marginLeft=-200*s+'px';g.style.top=cy-215*s+'px'}
/* where everything is: e trace 0-1, c cut 0-1, y drop of the top log (0 raised by 60, 1 seated), g gap opened after that, part 0-1 the wall opening */
function set(e,c,d,g,part){var th=Math.PI-A-e*(Math.PI-2*A);$('snx').setAttribute('transform','translate('+(200+82*Math.cos(th))+' '+(215-82*Math.sin(th))+')');
$('snp').setAttribute('stroke-dashoffset',1-e);$('snp').setAttribute('opacity',e>.004?(1-.3*d):0);$('snn').setAttribute('fill',c>0?'#000':'#fff');$('snw').setAttribute('opacity',c>0?1-cl((c-.8)/.2):0);
chips.forEach(function(k,i){k.setAttribute('transform','translate('+(i-1)*80*c+' '+(-26*c+210*c*c)+') rotate('+((i-1)*60*c||18*c)+' 200 110)')});
$('snu').setAttribute('transform','translate(0 '+(60*d-g-part*900)+')');$('snL').setAttribute('transform','translate(0 '+part*700+')');
var lit=cl(g/GAP);$('snG').setAttribute('opacity',part?1-cl(part*2):lit);$('snlit').setAttribute('opacity',lit);$('snund').setAttribute('opacity',lit);$('snrim').setAttribute('opacity',lit*.8);$('snsh').setAttribute('opacity',d*(1-lit))}
function run(ms,f,done){var z=performance.now();cancelAnimationFrame(raf);if(still){f(1);done&&done();return}(function go(){var a=cl((performance.now()-z)/ms);f(a);if(a<1)raf=requestAnimationFrame(go);else done&&done()})()}
function thud(){if(still)return;R.animate([{transform:'none'},{transform:'translateY(4px)'},{transform:'translateY(-2px)'},{transform:'none'}],{duration:240});
for(var i=0;i<16;i++){var m=document.createElement('i'),z=2+Math.random()*3.5,x=R.clientWidth/2+(Math.random()-.5)*Math.min(R.clientWidth,520*s);m.style.cssText='width:'+z+'px;height:'+z+'px;left:'+x+'px;top:'+(cy-22*s)+'px';R.appendChild(m);
m.animate([{opacity:.9,transform:'none'},{opacity:.7,transform:'translate('+(Math.random()-.5)*60+'px,'+(-14-Math.random()*34)+'px)',offset:.3,easing:'ease-in'},{opacity:0,transform:'translate('+(Math.random()-.5)*110+'px,'+(50+Math.random()*90)+'px)'}],{duration:1100+Math.random()*900,easing:'ease-out'}).onfinish=function(){this.effect.target.remove()}}}
function lift(){run(720,function(a){set(1,1,1,GAP*back(a),0);if(a>.42)R.classList.add('ask')},function(){R.classList.add('ask');ready=true;if(matchMedia('(hover:hover) and (pointer:fine)').matches)$('snpw').focus({preventScroll:true})})}
function skip(){if(ready||R.classList.contains('on')&&!at0)return;at0=0;$('snD').style.opacity=0;R.classList.add('on');$('snx').setAttribute('opacity',0);lift()}
function intro(){size();set(0,0,0,0,0);requestAnimationFrame(function(){$('snD').style.opacity=0});
if(still){$('snx').setAttribute('opacity',0);R.classList.add('on');lift();return}
at0=performance.now()+650;var hit=false;(function go(){if(!at0)return;var t=performance.now()-at0,e=io(cl(t/1650)),c=cl((t-1900)/520),d=cl((t-2450)/240),b=t>2690&&t<2850?Math.sin((t-2690)/160*Math.PI)*2.5:0;
$('snx').setAttribute('opacity',Math.min(cl((t+500)/400),1-cl((t-1680)/200)));set(e,c,d*d,b,0);if(d>=1&&!hit){hit=true;thud();R.classList.add('on')}
if(t<4000)raf=requestAnimationFrame(go);else{at0=0;lift()}})()}
function say(t,er){$('snm').textContent=t;$('snm').className=er?'er':''}
/* wrong: the log comes down on the box, does not fit, and springs back */
function no(t){say(t,1);run(520,function(a){set(1,1,1,GAP-Math.sin(a*Math.PI)*9/s*Math.cos(a*9),0);$('snf').style.marginLeft=still?'':Math.sin(a*Math.PI*6)*9*(1-a)+'px'},function(){$('snf').style.marginLeft='';busy=false;$('sngo').disabled=false;$('snpw').select()})}
/* right: the box slips away, the log drops home, light runs along the seam and the wall opens */
function yes(){$('snpw').blur();R.classList.remove('ask');say('It fits.');
setTimeout(function(){run(230,function(a){set(1,1,1,GAP*(1-a*a),0)},function(){thud();run(620,function(a){$('snbeam').setAttribute('opacity',Math.sin(Math.min(1,a*1.15)*Math.PI*.9));set(1,1,1,0,0)},function(){$('snbeam').setAttribute('opacity',0);R.classList.add('gone');window.SOON.open();run(900,function(a){set(1,1,1,0,a*a*a)},function(){R.remove();window.SOON.done&&window.SOON.done()})})})},still?0:220)}
$('snf').addEventListener('submit',function(e){e.preventDefault();if(busy)return;var v=$('snpw').value;if(!v.trim()){say('Type the password to come in.',1);$('snpw').focus();return}
busy=true;$('sngo').disabled=true;say('Checking the fit…');Promise.resolve(window.SOON.check(v)).then(function(r){r===true?yes():no(r||'That one doesn’t fit. Try again.')},function(){no('That didn’t open. Check your connection and try again.')})});
$('snpw').addEventListener('input',function(){if($('snm').className)say(line)});
R.addEventListener('pointerdown',function(e){if(at0&&!e.target.closest('form'))skip()});document.addEventListener('keydown',function(e){if(at0&&(e.key==='Enter'||e.key===' '||e.key==='Escape')){e.preventDefault();skip()}});
var W=0;addEventListener('resize',function(){var a=document.activeElement===$('snpw');if(a&&R.clientWidth===W)return;W=R.clientWidth;size();if(ready&&!busy)set(1,1,1,GAP,0)});W=R.clientWidth;
window.SOON.start=function(){var im=[].slice.call(document.querySelectorAll('#sns image')).map(function(x){return x.getAttribute('href')}).filter(function(x,i,a){return a.indexOf(x)===i}).map(function(u){return new Promise(function(ok){var g=new Image();g.onload=g.onerror=ok;g.src=u})});
Promise.race([Promise.all(im.concat(document.fonts?document.fonts.ready:0)),new Promise(function(ok){setTimeout(ok,3500)})]).then(intro)};
window.SOON.peek=function(e,c,d,g,p){cancelAnimationFrame(raf);at0=0;size();$('snD').style.opacity=0;set(e,c,d,g*GAP,p||0)};
})();
