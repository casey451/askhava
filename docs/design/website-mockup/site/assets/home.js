(function(){
'use strict';
var d=document,L=LAFTLY,H=L.hero,$=function(s,r){return (r||d).querySelector(s)},$$=function(s,r){return (r||d).querySelectorAll(s)};
var t=L.t,has=function(n){return H.have.indexOf(n)>-1};
var conn=navigator.connection||{},lean=!!conn.saveData||/2g/.test(conn.effectiveType||''),still=L.quiet||lean;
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
L.set('zip',v);L.showZip(v);story.words();
$(L.area(v)?'#open-h':'#wait-h').focus({preventScroll:true});
});
function changeZip(){L.set('zip',null);L.showZip('');story.words();zip.value='';zipBad('');zip.focus({preventScroll:true})}
$$('[data-zip-change]').forEach(function(b){b.addEventListener('click',changeZip)});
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
function ext(f){return /^\d\d_/.test(f)?'.webp':'.avif'}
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
var story=(function(){
var box=$('#stage'),plate=$('#st-plate'),veil=$('#st-veil'),V=$('#st-v'),cap=$('#st-cap'),prog=$('#st-prog'),
say=$('#st-say'),pause=$('#st-pause'),msg=$('#ov-msg'),chips=$$('#st-chips [data-scene]'),layers=fader($('#st-a'),$('#st-b'));
var scenes=H.scenes.filter(function(s){return has(s+'-a')&&has(s+'-b')});
var lead=scenes.indexOf(H.lead)>-1?H.lead:scenes[0];
var big=matchMedia('(min-width:700px)').matches,done=big?'done-1200':'done-800';
var filmed=H.film===lead,S=filmed&&H.stills||{};
function clipList(key){
if(!filmed)return [];
var l=(H.clips[key]||[]).filter(function(n){return has(n.replace('*','')+'.mp4')});
if(!l.length&&H.scenes.indexOf(key)>-1)H.have.some(function(n){var m=/^(\d\d_\w*)\.mp4$/.exec(n);return m&&m[1].split('_').pop()===key&&l.push(m[1])});
return l;
}
function st(kind,other){return S[kind]&&has(S[kind])?S[kind]:other}
function key(b){return b[2]||b[0]}
var beats=[['open',''],['say',st('say',lead+'-a')],['quotes',st('quotes',lead+'-a')],['pick',st('pick',lead+'-a')],
['work',st('work',has(lead+'-w')?lead+'-w':lead+'-a')],['done',st('done',has(lead+'-d')?lead+'-d':lead+'-b')]];
beats.push(['more','']);
scenes.filter(function(s){return s!==lead}).slice(0,H.also).forEach(function(s){beats.push(['also','',s])});
if(H.yard)beats.push(['yard','',H.yard]);
beats.push(['home','']);
var at=-1,seeing='',side='',timers=[],paused=false,wait=false,asked='',spoke=false,seen=false,fixed={},patch={},cur='',cuts=0,playing='',clipRun=0,all;
var segA=$('#see-a'),segB=$('#see-b');
beats.forEach(function(){prog.appendChild(d.createElement('i')).appendChild(d.createElement('b'))});
var segs=$$('i',prog);
function later(f,ms){timers.push(setTimeout(f,ms))}
function clear(){timers.forEach(clearTimeout);timers=[]}
function cam(f){return !f?'wide':/^\d\d_/.test(f)?'story':/-[ab]$/.test(f)?f.slice(0,-2):f}
function pic(file){
if(file===cur)return;
var same=cam(file)===cam(cur)||still,mine=++cuts;
cur=file;
if(same){layers(file);return}
veil.classList.add('on');
setTimeout(function(){if(mine===cuts)layers(file,true,function(){if(mine===cuts)veil.classList.remove('on')})},170);
}
function view(id){
var f=H.fit,s=H.spots[id],x=f[0],y=f[1],w=f[2];
if(s&&!still){w=f[2]/1.7;x=Math.min(Math.max(s[0]+s[2]/2-w/2,f[0]),f[0]+f[2]-w);y=Math.min(Math.max(s[1]+s[3]/2-w/2,f[1]),f[1]+f[2]-w)}
plate.style.transform='scale('+1/w+') translate('+-x*100+'%,'+-y*100+'%)';
}
function layer(id,n){
var s=H.spots[id];
if(patch[id]||!s||!has('fix-'+id))return;
var img=new Image(),pin=d.createElement('i');
img.className='fx';img.alt='';img.decoding='async';
img.style.cssText='left:'+s[0]*100+'%;top:'+s[1]*100+'%;width:'+s[2]*100+'%;height:'+s[3]*100+'%';
img.onerror=function(){img.onerror=null;img.src=H.dir+'fix-'+id+'.webp'};
img.src=H.dir+'fix-'+id+'.avif';
pin.className='pin';pin.style.cssText='left:'+(s[0]+s[2]/2)*100+'%;top:'+(s[1]+s[3]*.3)*100+'%;--n:'+n;
plate.append(img,pin);patch[id]=[img,pin];
}
function fix(id,on){
fixed[id]=on;
if(patch[id]){patch[id][0].classList.toggle('on',on);patch[id][1].classList.toggle('ok',on)}
chips.forEach(function(c){if(c.dataset.scene===id)c.classList.toggle('ok',on)});
}
function pristine(on){
if(on&&!all&&has(done)){all=new Image();all.className='fx all';all.alt='';all.src=H.dir+done+'.avif';plate.append(all)}
if(all)requestAnimationFrame(function(){all.classList.toggle('on',on)});
}
function tell(s){say.textContent=s}
var yardPics=!!H.yard&&has('yard-a')&&has('yard-b')&&!!t('eg.'+H.yard);
function pid(id){return id===H.yard?'yard':id}
function tappable(id){return scenes.indexOf(id)>-1||(yardPics&&id===H.yard)}
function place(){var z=L.get('zip');return z?L.area(z)?'1':'0':''}
function caption(){
var b=beats[at];
return asked?'':seeing?t((side==='a'?'eg.':'fx.')+seeing):!b?'':b[2]?t('fx.'+b[2]):t('st.'+b[0]+(b[0]==='home'?place():''));
}
function words(){
var names=t('qn.'+lead).split('|');
msg.textContent=t('eg.'+(asked||lead));
$$('[data-qn]',box).forEach(function(e){e.textContent=names[+e.dataset.qn]});
cap.textContent=caption();
pause.setAttribute('aria-label',t(paused?'stage.play':'stage.pause'));
}
function clip(k,shown){
var list=clipList(k),i=0,mine=++clipRun;
if(still||!list.length){V.pause();V.classList.remove('on');playing='';return 0}
if(V.loop&&list[0]===playing)return 2;
(function go(){
var n=list[i],f=n.replace('*','');playing=n;
V.loop=n!==f;V.hidden=false;V.poster=H.dir+f+'.webp';V.src=H.dir+cut(f);
V.onplaying=function(){V.classList.add('on');if(shown){shown();shown=null}};
V.onended=function(){if(mine===clipRun&&++i<list.length)go()};
V.onerror=function(){if(mine===clipRun){V.classList.remove('on');playing=''}};
if(!paused){var p=V.play();if(p&&p.catch)p.catch(function(){})}
})();
return 1;
}
function cut(f){return f+(!big&&has(f+'.m.mp4')?'.m.mp4':'.mp4')}
function dur(b){
var sum=0;
if(!still)clipList(key(b)).forEach(function(n){sum+=(H.secs[n.replace('*','')]||0)*1000});
return Math.max(H.ms[b[0]],sum&&sum+(b[2]?H.hold:350));
}
function ahead(b){
if(!b)return;
warm(b[1]);
if(still)return;
if(d.readyState!=='complete'){addEventListener('load',function(){ahead(b)},{once:true});return}
clipList(key(b)).forEach(function(n){
var f=n.replace('*','');
if(warmed['v'+f])return;
warmed['v'+f]=1;warm(f);
if(window.fetch)fetch(H.dir+cut(f)).catch(function(){});
});
}
function press(id){chips.forEach(function(c){c.setAttribute('aria-pressed',c.dataset.scene===id?'true':'false')})}
function beat(i){
clear();seeing='';asked='';press('');scenes.forEach(layer);
if(!spoke){spoke=true;tell(t('st.live'))}
if(i<=at){scenes.concat(H.yard||[]).forEach(function(s){fix(s,false)});pristine(false)}
at=i;var b=beats[i],kind=b[0],wide=!b[1];
box.dataset.beat=kind;setTimeout(function(){box.classList.add('marked')},60);   
if(i>5)fix(lead,true);   
if(kind==='yard'||kind==='home')scenes.forEach(function(s){fix(s,true)});
if(kind==='home'){fix(H.yard,true);pristine(true);$('#start').classList.add('nudge')}
var c=clip(key(b),function(){
if(at!==i||seeing)return;
if(cur!==b[1]){cur=b[1];++cuts;layers(b[1],true)}
box.classList.remove('hold');
if(wait){var f0=clipList(b[2])[0];later(land,(H.cues[f0]!=null?H.cues[f0]:(H.secs[f0]||1.5)*H.cue)*1000)}
});
function land(){if(at!==i||!wait)return;wait=false;fix(b[2],true);if(kind==='yard')pristine(true)}
wait=!!b[2]&&c===1;
if(b[2])wait?later(land,1800):(fix(b[2],true),kind==='yard'&&pristine(true));
view(wide||c?'':lead);
box.classList.toggle('hold',c===1);
c===1?later(function(){box.classList.remove('hold');pic(b[1])},1500):pic(b[1]);
side='';
segs.forEach(function(s,n){s.className=n<i?'was':n===i?'now':'';s.firstChild.style.animationDuration=dur(beats[n])+'ms'});
words();
ahead(beats[i+1]);
}
function next(){beat(at<beats.length-1?at+1:0)}
function face(s,note){
side=s;pic(pid(seeing)+'-'+s);
segA.setAttribute('aria-pressed',s==='a'?'true':'false');segB.setAttribute('aria-pressed',s==='b'?'true':'false');
cap.textContent=caption();tell(caption()+' '+t(note||(s==='a'?'see.a':'see.b')));
}
function see(id){
if(!tappable(id)||seeing===id)return;
if(seeing)fix(seeing,true);
clear();seeing=id;asked='';press(id);scenes.forEach(layer);box.classList.remove('hold');
box.dataset.beat='see';box.classList.add('marked');clip('');
view(id);warm(pid(id)+'-b');
if(fixed[id]){face('b','see.fixed');return}
face('a');
later(function(){face('b');fix(id,true)},still?900:2100);
}
function ask(eg){
clear();if(seeing)fix(seeing,true);
seeing='';side='';press('');wait=false;clip('');pic('');view('');
box.dataset.beat='ask';box.classList.remove('hold');asked=eg;
msg.textContent=t('eg.'+eg);cap.textContent='';tell(t('eg.'+eg));
}
function home(){
if(box.dataset.beat==='ask'){box.dataset.beat='';asked='';return}
if(!seeing)return;
var id=seeing;
clear();seeing='';side='';press('');pic('');view('');fix(id,true);
if(scenes.every(function(s){return fixed[s]}))later(function(){beat(beats.length-1)},800);
else{box.dataset.beat='';cap.textContent=''}
}
prog.addEventListener('animationend',function(){if(at<beats.length-1)next()});
pause.addEventListener('click',function(){
paused=!paused;box.classList.toggle('paused',paused);pause.setAttribute('aria-pressed',paused?'true':'false');
if(paused)V.pause();else if(playing){var p=V.play();if(p&&p.catch)p.catch(function(){})}
words();
});
$('#st-next').addEventListener('click',function(){next();tell(caption())});
segA.addEventListener('click',function(){clear();face('a')});
segB.addEventListener('click',function(){clear();fix(seeing,true);face('b')});
$('#see-x').addEventListener('click',home);
$('#st-replay').addEventListener('click',function(){beat(0)});
chips.forEach(function(c){c.addEventListener('click',function(){
if(c.dataset.scene!==H.yard||yardPics)return see(c.dataset.scene);
for(var n=0;n<beats.length;n++)if(beats[n][0]==='yard'){beat(n);tell(t('fx.'+H.yard))}
})});
view('');
if(still){box.classList.add('still');pause.hidden=true}
if('IntersectionObserver' in window)new IntersectionObserver(function(es){
var on=es[0].isIntersecting;
box.classList.toggle('off',!on);
if(on&&!seen){seen=true;if(!still)later(function(){if(at<0&&!seeing)beat(0)},900)}
if(!on)V.pause();else if(playing&&!paused){var p=V.play();if(p&&p.catch)p.catch(function(){})}
},{threshold:.35}).observe($('.stage-pic',box));
return {see:see,home:home,ask:ask,words:words};
})();
var WORDS=[
['heater',/water heater|hot water|leak|drip|pipe|faucet|toilet|drain|plumb|calentador|b[oó]iler|gote|fuga|tuber|llave|inodoro|plomer/],
['garage',/garage|opener|garaje|cochera/],
['fan',/\bfan\b|ventilador|abanico/],
['lamps',/light|lamp|bulb|fixture|outlet|breaker|switch|electric|luz|luces|foco|lámpara|enchufe|apagador|eléctric/],
['ac',/\bac\b|a\/c|air cond|hvac|cooling|warm air|furnace|thermostat|aire|clima|calefac|termostato/],
['gate',/gate|fence|latch|portón|cerca|barda|reja/]
];
var job=$('#job'),svcChips=$$('#svc-chips .chip'),typed=false,jobTimer,egKey='';
job.addEventListener('input',function(){
typed=!!job.value.trim();
clearTimeout(jobTimer);jobTimer=setTimeout(function(){
var s=job.value.toLowerCase();
for(var i=0;i<WORDS.length;i++)if(WORDS[i][1].test(s)){story.see(WORDS[i][0]);break}
},220);
});
svcChips.forEach(function(c){c.addEventListener('click',function(){
var on=c.getAttribute('aria-pressed')!=='true',eg=on?t('eg.'+c.dataset.eg):'';
svcChips.forEach(function(x){x.setAttribute('aria-pressed',x===c&&on?'true':'false')});
egKey=on?c.dataset.eg:'';job.placeholder=eg;
on?c.dataset.scene?story.see(c.dataset.scene):story.ask(c.dataset.eg):story.home();
})});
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
b.addEventListener('pointerenter',function(e){if(e.pointerType==='mouse')choose(b)});
});
$('#view-use').addEventListener('click',function(){egKey=now.dataset.eg;job.placeholder=t('eg.'+egKey)});
if('IntersectionObserver' in window){
var io=new IntersectionObserver(function(es){if(es[0].isIntersecting){io.disconnect();btns.forEach(function(b){warm(file(b))})}});
io.observe(list);
}
})();
d.addEventListener('laftly:lang',function(){story.words();job.placeholder=egKey?t('eg.'+egKey):''});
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