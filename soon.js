/* The coming soon screen. A filmed scene plays once: the second half of the logo is pushed home, then knocked tight.
   "Laftly" lands on the first knock, "Coming soon" on the second, and a small password box waits at the bottom.
   SOON.check(text) says whether the password is right; SOON.open() shows what is behind. Neither the password nor its answer is in this file. */
(function(){'use strict';
var $=function(i){return document.getElementById(i)},R=$('sn'),V=$('snv'),O=window.SOON.art,busy=false,ended=false,W=0,gx=0,gy=0;
var still=matchMedia('(prefers-reduced-motion:reduce)').matches,CUES=[[4.21,'a'],[5.04,'b'],[5.45,'c'],[5.95,'ask']];
function tall(){return R.clientWidth/R.clientHeight<.95}
var T=tall();V.style.left=T?'60px':'0';V.style.width=T?'1340px':'1920px';V.src=O+(T?'phone.mp4':'wide.mp4');
/* lay the scene out: phones get the words above it, wide screens beside it on the empty wall */
function size(){var w=R.clientWidth,h=R.clientHeight,t=$('snt'),s,x,y;W=w;
if(tall()){R.style.setProperty('--k',Math.max(.74,Math.min(w/345,h/640,1.8)));t.style.width=Math.min(w-40,440)+'px';t.style.left=(w-Math.min(w-40,440))/2+'px';
s=w/1300;var c=800*s,th=t.offsetHeight;h-=72;var free=h-th-c;if(free<60){s=Math.max(.2,(h-th-60)/800);s=Math.max(s,w/1900);c=800*s;free=Math.max(24,h-th-c)}
var a=Math.max(16,free*.42);t.style.top=a+'px';y=a+th+Math.max(12,free*.3)-190*s;x=w/2-715*s;if(x>0)x=0}
else{s=w/1920;var v=1080*s,l=1330*s;y=v>h?(h-v)*.62:(h-v)*.62;x=0;t.style.left=l+'px';t.style.width=w-l-Math.max(16,w*.025)+'px';R.style.setProperty('--k',Math.max(.6,Math.min((w-l)/330,h/560,1.7)));t.style.top=Math.max(12,(h-t.offsetHeight)*.38)+'px'}
var cx=tall()?w/2:parseFloat(t.style.left)+parseFloat(t.style.width)/2,mw=Math.min(300,2*(w-cx)-16);$('snf').style.left=cx+'px';$('snm').style.width=mw+'px';$('snm').style.marginLeft=-mw/2+'px';
$('sns').style.transform='translate('+x+'px,'+(y-1500*s)+'px) scale('+s+')';gx=x+575*s;gy=y+640*s;$('snz').style.transformOrigin=gx+'px '+gy+'px'}
function all(){CUES.forEach(function(c){R.classList.add(c[1])});ended=true;}
/* the finished scene, for anyone who skips it or whose phone won't play it */
function finish(){if(ended)return;try{V.pause()}catch(e){}V.style.opacity=0;all()}
function watch(){if(ended)return;var t=V.currentTime,k=true;CUES.forEach(function(c){if(t>=c[0])R.classList.add(c[1]);else k=false});if(k||V.ended){all();return}requestAnimationFrame(watch)}
function intro(){size();$('snD').style.opacity=0;if(still){finish();return}var p=V.play(),go=false;
V.addEventListener('playing',function(){if(go||ended)return;go=true;V.style.opacity=1;watch()});if(p&&p.catch)p.catch(finish);
setTimeout(function(){if(!go)finish()},4000);var last=-1,z=setInterval(function(){if(ended){clearInterval(z);return}if(go&&V.currentTime===last){clearInterval(z);finish()}last=V.currentTime},2500)}
function say(t,er){$('snm').textContent=t;$('snm').className=er?'er':''}
function no(t){say(t,1);R.classList.remove('no');void R.offsetWidth;R.classList.add('no');busy=false;$('sngo').disabled=false;$('snpw').select()}
function yes(){$('snpw').blur();say('It fits.');setTimeout(function(){R.classList.add('gone');window.SOON.open();setTimeout(function(){R.remove();window.SOON.done&&window.SOON.done()},still?50:900)},still?0:450)}
$('snf').addEventListener('submit',function(e){e.preventDefault();if(busy)return;var v=$('snpw').value;if(!v.trim()){say('Type the password to come in.',1);$('snpw').focus();return}
busy=true;$('sngo').disabled=true;say('Checking the fit…');Promise.resolve(window.SOON.check(v)).then(function(r){r===true?yes():no(r||'That one doesn’t fit. Try again.')},function(){no('That didn’t open. Check your connection and try again.')})});
$('snpw').addEventListener('input',function(){if($('snm').className)say('')});
R.addEventListener('pointerdown',function(e){if(!ended&&!e.target.closest('form'))finish()});document.addEventListener('keydown',function(e){if(!ended&&document.body.contains(R)&&(e.key==='Enter'||e.key===' '||e.key==='Escape')){e.preventDefault();finish()}});
/* keep the box above the phone's keyboard */
var vv=window.visualViewport;function up(){var f=$('snf');if(!f)return;f.style.bottom='';if(document.activeElement!==$('snpw'))return;var gap=innerHeight-(vv.offsetTop+vv.height);if(gap>60)f.style.bottom=gap+14+'px'}
if(vv){vv.addEventListener('resize',up);vv.addEventListener('scroll',up)}R.addEventListener('scroll',function(){R.scrollTop=R.scrollLeft=0});$('snpw').addEventListener('blur',function(){$('snf').style.bottom=''});
addEventListener('resize',function(){if(document.activeElement===$('snpw')&&R.clientWidth===W)return;size()});
window.SOON.start=function(){var pl=new Promise(function(ok){var g=new Image();g.onload=g.onerror=ok;g.src=O+'plate.webp'}),vd=new Promise(function(ok){if(still||V.readyState>=3)return ok();V.addEventListener('canplay',ok,{once:true});V.addEventListener('error',ok,{once:true});V.load()});
Promise.race([Promise.all([pl,vd,document.fonts?document.fonts.ready:0]),new Promise(function(ok){setTimeout(ok,5000)})]).then(intro)};
})();
