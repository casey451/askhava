{
const $=i=>document.getElementById(i),esc=s=>String(s).replace(/[&<>"']/g,c=>'&#'+c.charCodeAt(0)+';');
// Languages: each one is a pack in lang/<code>.js. The page switches when the typed words read as that language.
const PACKS=window.LAFTLY_LANG||{};
const T=(s,v)=>{let x=(PACKS[S.lang]?.text[s])??s;if(v)for(const k in v)x=x.replace('{'+k+'}',v[k]);return x};
const words=s=>s.toLowerCase().replace(/'/g,'’').match(/[\p{L}\p{M}’]+/gu)||[];
const EN=new Set('the my a an is are was need needs want wants and to of in on for with it won’t doesn’t isn’t broken fix leak leaking paint room please help not new get this that our i i’m have has install replace repair door water house home back front before after out off'.split(' '));
const DANGER=/\bgas\b|\bsmok(?:e|ing|y)\b|\bfires?\b(?! ?(?:pit|place))|\bspark(?:s|ing)?\b|\bshock(?:s|ed)?\b|\bcarbon mon|\bburning\b|power line|humo|fuego|incendio|chispa|quemado|cable ca[ií]do|mon[oó]xido/i;
const SHARE='This would open your phone’s share menu with a link to laftly.com.';
function guess(raw,done){ // null means not sure yet: keep the page as it is
  let w=words(raw);if(!done&&!/[\s.,!?]$/.test(raw))w=w.slice(0,-1); // a half-typed last word doesn't count
  const n={en:0};for(const x of w)if(EN.has(x))n.en++;
  for(const k in PACKS){n[k]=0;const p=PACKS[k];for(const x of w)n[k]+=p.strong.has(x)?2:p.common.has(x)?1:0;if(p.letters.test(raw))n[k]++}
  const [a,b]=Object.entries(n).sort((x,y)=>y[1]-x[1]);return a[1]>=2&&a[1]>=(b?b[1]:0)*1.5+.5?a[0]:null}
const H=36e5,TZ='America/Phoenix';
const clock=d=>new Date(d).toLocaleTimeString('en-US',{timeZone:TZ,hour:'numeric',minute:'2-digit'}).toLowerCase().replace('am','a.m.').replace('pm','p.m.').replace(' ','\u00a0');
const at=d=>PACKS[S.lang]?PACKS[S.lang].at(clock(d)):clock(d);
const day=d=>new Date(d).toLocaleDateString('en-US',{timeZone:TZ,weekday:'long'});
const hr=d=>+new Date(d).toLocaleString('en-US',{timeZone:TZ,hour:'2-digit',hourCycle:'h23'});
const dayL=d=>new Date(d).toLocaleDateString(S.lang==='en'?'en-US':S.lang,{timeZone:TZ,weekday:'long'});
const when=d=>PACKS[S.lang]?PACKS[S.lang].when(clock(d),day(d)===day(now())?'':dayL(d)):day(d)===day(now())?clock(d)+' today':clock(d)+' '+day(d);
const next8=d=>{d=Math.ceil(d/H)*H;while(hr(d)!==8)d+=H;return d};
const daytime=(d,h)=>{let n=h*4;if(hr(d)>=20||hr(d)<8)d=next8(d);while(n--){d+=H/4;if(hr(d)>=20)d=next8(d)}return d};

const JOBS=[['Plumbing','heater','A leak that needs fixing',/leak|plumb|pipe|toilet|faucet|water heater|drain|sink/i],['AC and heating','ac','The AC blows warm air',/\bac\b|a\/c|air con|heat|furnace|hvac|cooling/i],['Electrical','lamps','Some lights won’t come on',/light|electr|outlet|breaker|ceiling fan|wiring/i],['Painting','paint','A room to paint',/paint|wall|color/i],['Cleaning','clean','The house needs a deep clean',/clean|tidy|maid/i],['Yard care','yard','The yard needs a cleanup',/yard|lawn|hedge|tree|grass|mow|weed/i],['Garage doors','garage','The garage door won’t open',/garage/i],['Handyman','gate','The gate won’t stay shut',/gate|shelf|door|fix|hang|mount/i]];
const Q={
Plumbing:[['Paper Kite Plumbing','$180–260','Find the leak, new parts, test it','Tomorrow, 8 to 10 a.m.',1],['Blue Door Plumbing','$210–320','Find and repair, haul away old parts','Tomorrow afternoon',1],['Teaspoon Plumbing','$150–290','Repair and a check of nearby pipes','In 2 days',1]],
'AC and heating':[['Paper Kite Air','$6,800–7,900','New AC, set up and tested, old one hauled away','Tuesday',1],['Blue Door Air','$6,200–7,400','New AC, set up and tested','Monday',1],['Teaspoon Cooling','$8,100–9,600','New AC, new thermostat, old one hauled away','Friday',1]],
Electrical:[['Paper Kite Electric','$160–240','Find the fault, repair, test every light','Tomorrow, 9 to 11 a.m.',1],['Blue Door Electric','$190–310','Repair and new switches if needed','In 2 days',1],['Teaspoon Electric','$140–280','Find the fault and repair','In 3 days',1]],
Painting:[['Paper Kite Painting','$640–820','One room, two coats, paint included','Tuesday to Wednesday',0],['Blue Door Painting','$560–760','One room, two coats, you buy the paint','Next Monday',0],['Teaspoon Painting','$780–950','One room, two coats, small repairs, paint included','Thursday',0]],
Cleaning:[['Paper Kite Cleaning','$190–260','Whole home, inside the oven and fridge','Friday morning',0],['Blue Door Cleaning','$170–230','Whole home, bring our own supplies','Saturday',0],['Teaspoon Cleaning','$220–300','Whole home and inside windows','Tomorrow',0]],
'Yard care':[['Paper Kite Yards','$220–340','Trim, weed, haul everything away','Friday',0],['Blue Door Yards','$180–290','Trim and weed, bags left at the curb','Tomorrow',0],['Teaspoon Yards','$260–380','Trim, weed, haul away, new mulch','Monday',0]],
'Garage doors':[['Paper Kite Doors','$190–310','Repair the opener, balance the door','Tomorrow, 1 to 3 p.m.',0],['Blue Door Garage','$240–390','New springs if needed, tune-up','In 2 days',0],['Teaspoon Doors','$170–350','Repair and a full check','Friday',0]],
Handyman:[['Paper Kite Repairs','$90–150','Up to two hours, small parts included','Tomorrow',0],['Blue Door Handyman','$110–180','Fix it, plus one more small job','Thursday',0],['Teaspoon Repairs','$80–160','Up to two hours','Friday',0]]};
const cat=()=>{const j=JOBS.find((j,i)=>j[3].test(S.job)||PACKS.es?.jobs[i].test(S.job));return j?j[0]:'Handyman'};
const ORD=JOBS.map(j=>j[0]);
const card=(q,isNew,btn)=>`<article class="qc">${isNew?`<p class="new">${T('New')}</p>`:''}<h3>${q[0]}</h3><p class="pr">${q[1]}</p><dl><div><dt>${T('Includes')}</dt><dd>${T(q[2])}</dd></div><div><dt>${T('Can come')}</dt><dd>${T(q[3])}</dd></div>${q[4]?`<div><dt>${T('License')}</dt><dd>${T('Number shown here')}</dd></div>`:''}<div><dt>${T('Reviews')}</dt><dd><button class="lk" style="min-height:28px" data-soon="Opens the reviews for this business on other sites.">${T('Read their reviews')}</button></dd></div></dl>${btn||''}</article>`;

const blank=()=>({v:'home',lang:'en',stay:0,job:'',zip:'',soon:'',how:'text',sent:0,skip:0,n:0,out:[],pick:-1,by:0,why:'',seen:{}});
let S=blank();
const now=()=>Date.now()+S.skip*H,start=()=>S.goes||S.sent,end=()=>start()+24*H;
const area=z=>/^864/.test(z);

const joint=(st,name)=>{const k=st+S.pick+'-'+S.out.length+'-'+S.sent,go=!S.seen[k];S.seen[k]=1;
 return `<div><div class="jt ${st}${go?' go':''}" aria-hidden="true"><img class="r" src="a/jr.webp" alt=""><img class="l" src="a/jl.webp" alt=""></div><p class="who"><span>${T('You')}</span><span>${name||''}</span></p></div>`};
const said=()=>`<p class="said"><b>${T('Your request')}</b>${esc(S.job)}</p>`;
const goLab=()=>T(S.how==='text'?'Text it to us':'Send my request'),goNote=()=>T(S.how==='text'?'Your texting app will open. Press Send there. We don’t have your request until you do.':'We’ll email you a private link to your request.');
const copper=()=>{const a=Math.max(0,Math.min(1,(now()-start())/(24*H)));return `<div><div class="cu" aria-hidden="true"><img src="a/cu0.webp" alt=""><img src="a/cu1.webp" alt="" style="opacity:${(Math.round(a*12)/12).toFixed(2)}"></div><p class="cul"><span>${T(S.goes&&now()<S.goes?'Goes out':'Sent')}<br><b>${clock(start())}</b></span><span>${T('Quotes can come in until')}<br><b>${when(end())}</b></span></p></div>`};

const V={
ask(){const danger=DANGER.test(S.job),t=S.how==='text';return `<h1 tabindex="-1">${T('Two quick questions')}</h1>${said()}
${danger?`<p class="warn">${T('Gas or a burning smell? Smoke, fire, sparks or a shock? Get out, stay clear and call 911 first.')}</p>`:''}
<fieldset class="opts" data-k="soon"><legend>${T('How soon?')}</legend>${[['urgent','Urgent'],['week','This week'],['any','No rush']].map(([k,l])=>`<label><input type="radio" name="soon" value="${k}" ${S.soon===k?'checked':''}>${T(l)}</label>`).join('')}</fieldset>
<p class="warn" id="urg" ${S.soon==='urgent'?'':'hidden'}>${T('Quotes can still take up to 24 hours. In an emergency, call 911.')}</p>
<fieldset class="opts" data-k="how"><legend>${T('How should we send your quotes?')}</legend>${[['text','Text me'],['email','Email me']].map(([k,l])=>`<label><input type="radio" name="how" value="${k}" ${S.how===k?'checked':''}>${T(l)}</label>`).join('')}</fieldset>
<p class="note" style="margin-top:-8px">${T('Only the business you pick gets your contact info.')}</p>
<input class="mail" id="mail" type="email" autocomplete="email" aria-label="${T('Your email')}" placeholder="${T('Your email')}" value="${esc(S.mail||'')}" ${t?'hidden':''}>
<p class="er" id="er" role="alert"></p><div class="row"><button class="btn" data-a="next">${goLab()}</button><p class="note" id="hw">${goNote()}</p>
<p class="note" id="con" ${t?'':'hidden'}>${T('Texting us is your OK to get automated texts about your own request. Message and data rates may apply. Reply STOP to stop, HELP for help. You must be 18 or older.')}</p></div>`},
text(){return `<h1 tabindex="-1">${T('Press Send in your texting app')}</h1><p class="soft">${T('Your words are already filled in. We don’t have your request until you press Send.')}</p><div class="ph"><p class="to">Laftly</p><div class="bb"></div><div class="cmp"><p>${esc(S.job)}. ZIP ${esc(S.zip)}.</p><button data-a="send">${T('Send')}</button></div></div><button class="lk" data-a="back">${T('Go back')}</button>`},
wait(){const nt=S.goes&&now()<S.goes;return `${joint('sent')}<div><h1 tabindex="-1">${T(nt?'We’ve got your request.':'Your request is on its way.')}</h1><p style="margin-top:12px">${nt?T(day(S.goes)===day(now())?'It goes out at 8 a.m. today, when businesses are up.':'It goes out at 8 a.m. tomorrow, when businesses are up.'):T('We sent it to 4 local businesses at {t}',{t:at(start())})}</p></div>
${copper()}<p><b>${T(S.how==='text'?'We’ll text you when a quote comes in, and again when the 24 hours are up.':'We’ll email you when a quote comes in, and again when the 24 hours are up.')}</b> ${T('You can close this page.')}</p>
<div class="porch"><img src="a/porch.webp" alt="${T('Frankie waiting on the porch steps with a mug')}" width="900" height="600"><svg class="steam" viewBox="0 0 20 60"><path d="M10 58C2 44 18 34 10 20S12 6 10 2"/></svg><svg class="steam" viewBox="0 0 20 60"><path d="M10 58C18 44 2 34 10 20S8 6 10 2"/></svg></div>
${said()}<button class="btn q" data-soon="Here you’d add a photo or more detail, and every business would see it.">${T('Add a photo or detail')}</button>
<div><h3>${T('What’s next')}</h3><ol class="nx">${['Quotes show up on this page.','You pick the one that fits.','If they say yes, they get your contact info and reach out.'].map((x,i)=>`<li><b>${i+1}</b><span>${T(x)}</span></li>`).join('')}</ol></div><button class="lk" data-a="close">${T('Close my request')}</button>`},
quotes(){const q=Q[cat()].slice(0,S.n),left=q.filter((_,i)=>!S.out.includes(i)).length;return `<div><h1 tabindex="-1">${left===1?T('You have a quote.'):T('You have {n} quotes.',{n:left})}</h1><p class="soft" style="margin-top:10px">${S.n<3?T('More can come in until {t}.',{t:when(end())}).replace('..','.')+' ':''}${T('Shown in the order they came in. Pick the one that fits.')}</p></div>
<div class="qf"><div class="qs">${q.map((x,i)=>S.out.includes(i)?'':card(x,i===S.n-1&&S.n<3,`<button class="btn" style="width:calc(100% - 74px)" data-a="ask1" data-i="${i}">${T('Pick this one')}</button>`)).join('')}</div></div><p class="note">${T('Made-up quotes for this preview. The final price is between you and the business.')}</p>${said()}<button class="lk" data-a="close">${T('Close my request')}</button>`},
picked(){const q=Q[cat()][S.pick];return `${joint('pick',q[0])}<div><h1 tabindex="-1">${T('You picked. Now it’s their turn.')}</h1><p style="margin-top:12px">${T('{b} has until {t} to say yes.',{b:q[0],t:`<b>${when(S.by)}</b>`})} ${T(S.how==='text'?'We’ll text you either way.':'We’ll email you either way.')}</p></div><p class="soft">${T('They’ll get your contact info once they say yes.')}</p>${said()}<p class="said"><b>${T('Their quote')}</b>${q[1]}. ${T(q[3])}.</p><button class="lk" data-a="undo">${T('Change my mind')}</button>`},
yes(){const q=Q[cat()][S.pick];return `${joint('yes',q[0])}<div><h1 tabindex="-1">${T('They said yes.')}</h1><p style="margin-top:12px">${T('{b} has your contact info now and will reach out.',{b:`<b>${q[0]}</b>`})}</p></div><img src="a/thanks.webp" alt="" style="border-radius:18px" width="1000" height="667"><p class="said"><b>${T('Their quote')}</b>${q[1]}. ${T(q[2])}. ${T(q[3])}.</p><p class="soft">${T('Agree on the price and the day with them. You hire them directly.')}</p><div class="row"><button class="btn" data-a="home">${T('Need something else done?')}</button><button class="btn q" data-soon="${SHARE}">${T('Send Laftly to a neighbor')}</button></div>`},
no(){const left=S.n-S.out.length;return `<h1 tabindex="-1">${T(S.why==='late'?'They didn’t answer in time.':'They can’t take this job.')}</h1><p>${T(left?'Your other quotes are still here.':'You can ask again, free.')}</p>${joint('no')}<button class="btn" data-a="${left?'quotes':'again'}">${left?(left===1?T('See your other quote'):T('See your other {n} quotes',{n:left})):T('Ask again')}</button>${said()}`},
none(){return `<h1 tabindex="-1">${T('No quotes this time.')}</h1><p>${T('We asked 4 local businesses, and none sent a quote this time. A photo or the size of the job can help. Asking again is free.')}</p><img src="a/none.webp" alt="" style="border-radius:18px" width="1000" height="667">${said()}<div class="row"><button class="btn" data-a="again">${T('Add details and ask again')}</button><p class="note">${T('Asking again gives businesses a new 24 hours.')}</p></div><button class="lk" data-a="close">${T('Close my request')}</button>`},
far(){return `<h1 tabindex="-1">${T('We’re not in {z} yet.',{z:esc(S.zip)})}</h1><p>${T('We’re growing one area at a time.')}</p><img src="a/far.webp" alt="" style="border-radius:18px" width="1000" height="667"><button class="btn" data-a="zip">${T('Check another ZIP')}</button><button class="btn q" data-soon="${SHARE}">${T('Send Laftly to a neighbor')}</button>`},
about(){return `<div class="two"><img class="pic" src="a/ab1.webp" alt="${T('Two wooden figures shake hands at a front door')}" width="1280" height="853"><div><h1 tabindex="-1">${T('Finding help shouldn’t be a second job')}</h1><p>${T('Calling around. Explaining the same leak again and again. Waiting to hear back. We built Laftly to take that off your hands.')}</p><p>${T('Tell us once what you need done, big or small. We take it to local businesses that do that kind of work, and they have 24 hours to send you a price. You compare, and you pick.')}</p></div></div>
<div class="two flip"><img class="pic low" src="a/ab2.webp" alt="${T('A tradesperson with a phone and a coffee outside a neat workshop')}" width="1280" height="853"><div><h2>${T('Good for both sides of the door')}</h2><div class="bo"><h3>${T('For you')}</h3><p>${T('It’s free. You see prices before you talk to anyone, and you only hear from the business you picked.')}</p><h3>${T('For local businesses')}</h3><p>${T('They hear about jobs nearby, quote the ones they want, and talk with someone who already picked them.')}</p></div></div></div>
<div class="see3"><h2>${T('How we see it')}</h2><ul><li><h3>${T('The choice is yours')}</h3><p>${T('Quotes show up in the order they come in. We don’t push one over another.')}</p></li><li><h3>${T('A quote should be easy to read')}</h3><p>${T('What it costs, what’s included and when they can come. All in one place.')}</p></li><li><h3>${T('Then we get out of the way')}</h3><p>${T('Once they say yes, it’s between the two of you. You hire them and pay them directly.')}</p></li></ul></div>
<div class="ms"><h2>${T('Our mission')}</h2><p>${T('To make hiring local help as easy as asking a neighbor.')}</p></div>
<div class="nm"><svg viewBox="0 0 447 412" aria-hidden="true"><path d="M1 119.6A78.7 78.7 0 0 1 42.64 50.17L125.25 6.07A50 50 0 0 1 198.8 50.17L198.8 158.42A8 8 0 0 1 194.46 165.53L106.32 210.82A15.7 15.7 0 0 0 97.8 224.78L97.8 285.83A11.6 11.6 0 0 0 104.86 296.5L159.44 319.71A4.2 4.2 0 0 1 162 323.58L162 373.37A25.5 25.5 0 0 1 126.48 396.82L41.37 360.45A66.5 66.5 0 0 1 1 299.3Z"/><path d="M133 248.18A5 5 0 0 1 136 243.59L371.85 140.96A53 53 0 0 1 446 189.56L446 225.32A41.5 41.5 0 0 1 422.76 262.59L198.88 372.29A2 2 0 0 1 196 370.49L196 300.25A11 11 0 0 0 189.33 290.14L136.03 267.3A5 5 0 0 1 133 262.7Z"/></svg><div><h2>${T('Where the name comes from')}</h2><p>${T('{l} is a Norwegian way of building with logs. Each one is cut to fit the one beneath it, so the wall holds together. Our logo is two pieces that fit the same way.',{l:'<em lang="no">Laft</em>'})}</p></div></div>
<div class="cl"><p>${T('Good work starts with a good fit.')}</p><button class="btn" data-go="start">${T('Get free quotes')}</button></div>`},
bye(){return `<h1 tabindex="-1">${T('Your request is closed.')}</h1><p>${T('All done. Come back any time.')}</p><button class="btn" data-a="home">${T('Ask for something else')}</button>`}};

const P={home:['Preview. Nothing is sent.',[['Fill it in','fill'],['In Spanish','es'],['Closed ZIP','farfill']]],ask:['Preview. Answer both, then keep going.',[['Start over','over']]],text:['This stands in for your own texting app.',[]],
wait:['Preview. What happens next?',[['Get a quote','q1'],['Skip 8 hrs','skip'],['No quotes','nobody']]],quotes:['Preview. Pick one to see the joint.',[['More quotes come in','q3']]],picked:['Preview. What do they say?',[['They say yes','yes'],['They can’t','cant'],['No answer','late']]],yes:['That’s the whole trip.',[['Start over','over']]],no:['Preview.',[['Start over','over']]],none:['Preview.',[['Start over','over']]],far:['Preview.',[['Start over','over']]],bye:['Preview.',[['Start over','over']]],about:['Preview. Nothing is sent.',[['Back to the start','over']]]};

const keep=()=>{try{sessionStorage.laftly=JSON.stringify(S)}catch(e){}};
function pre(){let [t,b]=P[S.v];if(S.v==='quotes'&&(S.n>2))b=[];$('pt').textContent=t;$('pn').innerHTML=b.map(([l,a])=>`<button data-a="${a}">${l}</button>`).join('');$('pn').hidden=!b.length;$('hid').textContent=$('pre').classList.contains('min')?'Preview':'Hide';document.body.style.paddingBottom=$('pre').classList.contains('min')?'0px':$('pre').offsetHeight+'px';document.body.style.setProperty('--pre',$('pre').offsetHeight+'px')}
// The Back button steps through the pages. Everything after sending is one page, so Back never sends twice.
const EARLY=['home','about','ask','text','far','bye'],sent=v=>!EARLY.includes(v);
const trail=v=>{try{const h=history.state&&history.state.v;history[h&&h!==v&&!(sent(v)&&(sent(h)||h==='text')||v==='bye')?'pushState':'replaceState']({v},'')}catch(e){}};
addEventListener('popstate',e=>{const t=e.state&&e.state.v||'home';$('dlg').open&&$('dlg').close();const q=t==='ask'||t==='text';if(q&&S.now&&sent(S.v)){history.back();return}show(sent(t)||q&&(S.now||S.done)?S.now||'home':q&&(!S.job||S.zip.length<5)?'home':t,{},1)});
try{history.scrollRestoration='manual'}catch(e){}
let homeY=0;
function show(v,o={},quiet){if(S.v==='home'&&v!=='home'&&!$('home').hidden)homeY=scrollY;Object.assign(S,o,{v});if(sent(v))S.now=v;if(!quiet)trail(v);const h=v==='home',calm=h||v==='about';$('pre').classList.toggle('min',calm);$('pre').classList.toggle('off',calm);$('ft').hidden=!calm;menu(false);$('home').hidden=!h;$('app').hidden=h;if(!h){$('v').pause();$('app').innerHTML=`<div class="pg st${v==='about'?' ab':''}">${V[v]()}</div>`;scrollTo(0,0);$('app').querySelector('h1').focus({preventScroll:true})}else if(quiet)scrollTo(0,homeY);pre();keep()}
// The menu: opens under the bar on phones, sits in the bar on wide screens.
const menu=on=>{$('mn').classList.toggle('on',on);$('mb').setAttribute('aria-expanded',on)};
$('mb').onclick=()=>menu(!$('mn').classList.contains('on'));
addEventListener('keydown',e=>{if(e.key==='Escape'&&$('mn').classList.contains('on')){menu(false);$('mb').focus()}});
document.addEventListener('click',e=>{const g=e.target.closest('[data-go]');if(!e.target.closest('header')||g||e.target.closest('#mn [data-soon]'))menu(false);if(!g)return;const to=g.dataset.go;
 if(to==='about'){show('about');return}if(to==='pre'){$('pre').classList.remove('off');$('pre').classList.toggle('min',false);pre();return}
 const was=S.v==='home';if(!was)show('home');const el=to==='start'?null:document.querySelector(to==='how'?'.lin':'#jobs');if(el)el.scrollIntoView({behavior:was&&!matchMedia('(prefers-reduced-motion:reduce)').matches?'smooth':'auto'});else{was?glide():scrollTo(0,0);$('job').focus({preventScroll:true})}});
let st;function sms(t,k){clearTimeout(st);$('sms').innerHTML=`<b>${k||T(S.how==='text'?'Text from Laftly':'Email from Laftly')}</b>${esc(t)}`;$('sms').classList.add('on');st=setTimeout(()=>$('sms').classList.remove('on'),k?3600:5200)}
function send(){const n=now(),night=S.soon!=='urgent'&&(hr(n)>=20||hr(n)<8);S.goes=night?next8(n):0;S.sent=n;show('wait',{n:0,out:[],pick:-1});setTimeout(()=>sms(T(night?'We’ve got your request. It goes out at 8 a.m. Your private page: laftly.com/r/sample':'Your request is out. Your private page: laftly.com/r/sample')),900)}
function zs(){const z=$('zip').value.replace(/\D/g,''),p=$('zs');if($('zip').value!==z)$('zip').value=z;S.zip=z;S.job=$('job').value.trim();if(!window.CSS?.supports?.('field-sizing','content')){const t=$('job');t.style.height='auto';t.style.height=Math.min(150,t.scrollHeight)+'px'}p.className='';if(z.length<5)p.textContent=T('Enter your ZIP to see if we’re in your area.');else if(area(z)){p.className='ok';p.textContent=T('Yes, we’re in {z}.',{z})}else p.className='far',p.textContent=T('We’re not in {z} yet.',{z})+' '+T('We’re opening one area at a time.');keep()}
const glide=()=>scrollTo({top:0,behavior:matchMedia('(prefers-reduced-motion:reduce)').matches?'auto':'smooth'});
const top=()=>{const h=S.v==='home';show('home');h?glide():scrollTo(0,0)};
function fill(j,z){if(j!=null)$('job').value=j;if(z)$('zip').value=z;zs()}

// ---- language: swap the words in place. What the person typed, the cursor and the scroll spot stay put.
const src=new Map();
{const w=document.createTreeWalker(document.body,4);let n;while(n=w.nextNode()){const s=n.data.trim(),p=n.parentElement;if(s&&!/SCRIPT|STYLE/.test(p.tagName)&&!p.closest('#pre,#tiles,#egq,#app,#zs,#en'))src.set(n,s)}}
const attrs=[...document.querySelectorAll('#home [aria-label],#home [placeholder],#home [alt],header [aria-label],footer [aria-label]')].flatMap(e=>['aria-label','placeholder','alt'].filter(a=>e.getAttribute(a)).map(a=>[e,a,e.getAttribute(a)]));
function speak(l){if(l===S.lang&&document.documentElement.lang===l)return;const f=$('f').querySelector('.box'),y=f.getBoundingClientRect().top,was=document.documentElement.lang;S.lang=l;document.documentElement.lang=l;
 for(const [n,s] of src)n.data=T(s);for(const [e,a,s] of attrs)e.setAttribute(a,T(s));paint();zs();$('en').hidden=l==='en';lab();
 const v=$('v'),film=PACKS[l]?.film||'a/film.mp4';if(!v.src.endsWith(film)){const t=v.currentTime,on=!v.paused;v.src=film;if(t>.1||on){v.currentTime=t;if(on)v.play().catch(()=>{})}}
 if(!$('home').hidden&&was!==l)scrollBy(0,f.getBoundingClientRect().top-y);if(was!==l)$('say').textContent=PACKS[l]?.now||'Now in English.';
 if(S.v!=='home')show(S.v);keep()}
function hear(done){if(S.stay)return;const g=guess($('job').value,done);if(g&&g!==S.lang)speak(g)}
let tt;function typeIt(s,z){clearTimeout(tt);fill('',z);scrollTo({top:0});let i=0;(function k(){$('job').value=s.slice(0,++i);hear(i===s.length);S.job=$('job').value;if(i<s.length)tt=setTimeout(k,65);else zs()})()}
const A={
next(){if(!S.soon){$('er').textContent=T('Pick how soon.');return}if(S.how==='email'){S.mail=$('mail').value.trim();if(!/^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(S.mail)){$('er').textContent=T('Add your email.');$('mail').focus();return}}S.how==='text'?show('text'):send()},send,back(){show('ask')},close(){show('bye',{now:'',done:1})},home(){S=Object.assign(blank(),{lang:S.lang,stay:S.stay});fill('','');$('zip').value='';zs();top()},over(){speak('en');S.stay=0;A.home()},
zip(){top();$('zip').value='';zs();$('zip').focus()},es(){typeIt('Quiero pintar la sala antes de que llegue mi familia','86403')},fill(){fill('Paint the living room before my family gets here','86403');scrollTo({top:0})},farfill(){fill('Paint the living room before my family gets here','75201');show('far')},
skip(){S.skip+=8;if(now()>=end())return A.nobody();show('wait')},
q1(){if(now()<start())S.skip+=(start()-now())/H;S.skip+=1.2;show('quotes',{n:1});sms(T('You have a quote. See it on your private page.'))},q3(){S.skip+=2;show('quotes',{n:3});sms(T('You have new quotes. See them on your private page.'))},
nobody(){S.skip+=Math.max(0,(end()-now())/H);show('none');sms(T('No quotes came in this time. Asking again is free.'))},
again(){show('home');scrollTo(0,0);$('job').focus()},quotes(){show('quotes')},
ask1(e){const i=+e.dataset.i,q=Q[cat()][i],d=$('dlg');d.innerHTML=`<h2 id="dh">${T('Pick {b}?',{b:q[0]})}</h2><p>${q[1]}. ${T(q[3])}.</p><p>${T('Once they say yes, they get your contact info. No other business does.')}</p><p class="note">${T('Read their reviews first. Laftly doesn’t check a business’s work, background or insurance.')}</p><button class="btn" data-a="ok" data-i="${i}">${T('Yes, pick them')}</button><button class="btn q" data-a="shut">${T('Not yet')}</button>`;d.showModal()},
shut(){$('dlg').close()},ok(e){$('dlg').close();S.pick=+e.dataset.i;show('picked',{by:S.soon==='urgent'?now()+H:daytime(now(),4)})},undo(){show('quotes',{pick:-1})},
yes(){show('yes');sms(T('{b} said yes. They have your contact info and will reach out.',{b:Q[cat()][S.pick][0]}))},
cant(){const n=Q[cat()][S.pick][0];S.out.push(S.pick);show('no',{why:'cant'});sms(T('{b} can’t take this job.',{b:n}))},late(){const n=Q[cat()][S.pick][0];S.out.push(S.pick);show('no',{why:'late'});sms(T('{b} didn’t answer in time.',{b:n}))}};

document.addEventListener('click',e=>{const b=e.target.closest('[data-a],[data-soon]');if(!b)return;if(b.dataset.a)A[b.dataset.a](b);else sms(b.dataset.soon||'This page isn’t part of the preview.','Preview')});
$('app').addEventListener('input',e=>{if(e.target.id==='mail'){S.mail=e.target.value;$('er').textContent=''}});
$('app').addEventListener('change',e=>{const f=e.target.closest('[data-k]');if(!f)return;S[f.dataset.k]=e.target.value;$('urg').hidden=S.soon!=='urgent';const t=S.how==='text';$('app').querySelector('[data-a=next]').textContent=goLab();$('hw').textContent=goNote();$('con').hidden=!t;$('mail').hidden=t;$('er').textContent='';keep()});
$('f').addEventListener('submit',e=>{e.preventDefault();zs();const p=$('zs');if(!S.job){p.className='no';p.textContent=T('Tell us what you need done first.');$('job').focus();return}if(S.zip.length<5){p.className='no';p.textContent=T('Add your 5-digit ZIP.');$('zip').focus();return}S.now='';S.done=0;show(area(S.zip)?'ask':'far')});
$('zip').addEventListener('input',zs);
let pause;$('job').addEventListener('input',()=>{zs();clearTimeout(pause);hear(false);pause=setTimeout(()=>hear(true),900)});$('job').addEventListener('blur',()=>hear(true));
const paint=()=>{$('tiles').innerHTML=JOBS.map((j,i)=>`<li><button data-i="${i}"><img src="a/t-${j[1]}.webp" alt="" width="400" height="320" loading="lazy" decoding="async">${i?'':'<img class="duck" src="a/duck.webp" alt="">'}<span>${T(j[0])}</span></button></li>`).join('')+'<li class="all"><button data-i="-1"><img src="a/t-else.webp" alt="" width="400" height="320" loading="lazy" decoding="async"><span>'+T('Something else')+'<small>'+T('Moving, patio pavers, holiday lights, and more.')+'</small></span></button></li>';$('rooms').innerHTML=ROOMS.map(r=>`<button data-i="${r[4]}" aria-label="${T(JOBS[r[4]][0])}" style="left:${r[0]}%;top:${r[1]}%;width:${r[2]}%;height:${r[3]}%"></button>`).join('');$('egq').innerHTML=card(Q.Painting[0])};
$('tiles').addEventListener('click',e=>{const b=e.target.closest('button');if(!b)return;const j=JOBS[b.dataset.i];fill(j?T(j[2]):'');glide();(j?$('zip'):$('job')).focus({preventScroll:true})});
$('seg').addEventListener('click',e=>{const b=e.target.closest('button');if(!b)return;[...$('seg').children].forEach(x=>x.setAttribute('aria-pressed',x===b));$('see').classList.toggle('open',b===$('seg').lastElementChild)});
$('hid').onclick=()=>{$('pre').classList.toggle('min');if(S.v==='home'||S.v==='about')$('pre').classList.add('off');pre()};$('up').onclick=()=>{glide();$('job').focus({preventScroll:true})};$('logo').onclick=top;$('en').onclick=()=>{S.stay=1;speak('en')};
{const h=hr(Date.now());const k=h>=20||h<5?'night':h<10?'morning':h<17?'noon':'evening';if(k!=='noon'){$('house').src='a/house-'+k+'.webp';$('hi').src='a/hero-'+k+'.webp'}
else if(matchMedia('(max-width:759px)').matches&&!matchMedia('(prefers-reduced-motion:reduce)').matches&&!navigator.connection?.saveData)addEventListener('load',()=>{const v=document.createElement('video');Object.assign(v,{muted:true,loop:true,playsInline:true,src:'a/hero.mp4'});v.oncanplay=()=>{v.oncanplay=null;$('hi').after(v);v.play().catch(()=>v.remove())};v.load()})}
// Nothing at the top keeps moving once it is off the screen.
if(window.IntersectionObserver)new IntersectionObserver(([e])=>{const h=e.target,v=h.querySelector('video');h.classList.toggle('off',!e.isIntersecting);if(v)e.isIntersecting?v.play().catch(()=>{}):v.pause()}).observe(document.querySelector('.hero'));
// Fetch the pictures further down before anyone gets there, so none pop in mid-scroll.
const warm=[];addEventListener('load',()=>setTimeout(()=>{document.querySelectorAll('#home img[loading]').forEach(i=>{if(i.offsetParent)i.loading='eager'});['ab1','ab2','porch','far'].forEach(n=>{const i=new Image();i.src='a/'+n+'.webp';i.decode?.().catch(()=>{});warm.push(i)})},600));
const ROOMS=[[40.5,21,20,27,0],[14,53,29,30,1],[14,21,25,28,2],[62,21,25,28,3],[57,56,11,27,4],[1,84,38,14,5],[69,53,18,29,6]];
const start1=j=>{fill(j?T(j[2]):'');glide();(j?$('zip'):$('job')).focus({preventScroll:true})};
$('rooms').addEventListener('click',e=>{const b=e.target.closest('button');if(b)start1(JOBS[b.dataset.i])});
// The question stays on one line, even when the phone's text size is turned up.
// Phones multiply any size set here, so it measures the result each time instead of trusting the number.
const one=()=>{const h=$('f').querySelector('h1');h.style.fontSize=h.style.whiteSpace='';if(getComputedStyle(h).whiteSpace!=='nowrap')return;let px=parseFloat(getComputedStyle(h).fontSize);for(let i=0;i<6&&h.scrollWidth>h.clientWidth;i++){px*=i?h.clientWidth/h.scrollWidth*.985:.985;h.style.fontSize=px+'px'}if(h.scrollWidth>h.clientWidth)h.style.whiteSpace='normal'};
// A phone's address bar sliding away counts as a resize, so only a change in width matters.
let wide=innerWidth;const wides=[],onWide=f=>wides.push(f);addEventListener('resize',()=>{if(innerWidth!==wide){wide=innerWidth;wides.forEach(f=>f())}});
one();document.fonts?.ready.then(one);onWide(one);
const tall=()=>{const d=document.createElement('i');d.style.cssText='position:fixed;height:100svh;visibility:hidden';document.body.append(d);const h=d.offsetHeight;d.remove();if(h)document.documentElement.style.setProperty('--h',h+'px')};tall();onWide(tall);new MutationObserver(one).observe($('f').querySelector('h1'),{childList:true,characterData:true,subtree:true});
{const s=$('hs'),c=()=>{s.scrollLeft=(s.scrollWidth-s.clientWidth)*.5};c();onWide(c)}
// The little handyman pushes the logo together once it is in view, and again on a tap.
{const k=$('wk'),run=()=>{k.classList.remove('wait','go');void k.offsetWidth;k.classList.add('go')};k.onclick=run;if(!matchMedia('(prefers-reduced-motion:reduce)').matches&&window.IntersectionObserver){k.classList.add('wait');const o=new IntersectionObserver(e=>{if(e[0].isIntersecting){o.disconnect();setTimeout(run,250)}},{threshold:.9});o.observe(k)}}
{const v=$('v'),b=$('pb');let mine=false;$('snd').onclick=()=>{v.muted=!v.muted;if(v.paused){v.currentTime=0;v.play().catch(()=>{});mine=true}lab()};const l=lab;['play','pause','ended'].forEach(k=>v.addEventListener(k,l));
b.onclick=()=>{mine=true;v.paused?v.play().catch(()=>{}):v.pause()};let once=false,auto=false;
const still=matchMedia('(prefers-reduced-motion:reduce)').matches||navigator.connection?.saveData;
new IntersectionObserver(([e])=>{if(!e.isIntersecting&&!v.paused){v.pause();auto=true}else if(e.intersectionRatio>=.5&&!still&&((!once&&!mine)||auto)&&!v.ended){once=true;auto=false;v.play().catch(()=>{})}},{threshold:[0,.5]}).observe($('film'))}
function lab(){const v=$('v'),f=$('film');f.classList.toggle('still',v.paused);f.classList.toggle('loud',!v.muted);$('pb').setAttribute('aria-label',T(v.paused?'Play the film':'Pause the film'));$('snd').setAttribute('aria-label',T(v.muted?'Turn sound on':'Turn sound off'))}
paint();lab();
const boot=d=>{let o=d&&d.v?d:null;if(!o)try{o=JSON.parse(sessionStorage.laftly||'null')}catch(e){}if(o&&V[o.v]||o&&o.v==='home'){S=Object.assign(blank(),o);$('job').value=S.job;$('zip').value=S.zip;zs()}const l=S.lang;if(l!=='en')speak(l);show(S.v)};
window.claude?.hot?.snapshot?.(()=>S);window.claude?.hot?.ready?window.claude.hot.ready(boot):boot(window.claude?.hot?.data);
}
