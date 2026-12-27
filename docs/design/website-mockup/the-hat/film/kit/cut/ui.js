const D=__D__,$=i=>document.getElementById(i),W=D.W,cv=$('cv'),cx=cv.getContext('2d'),{P,C,X}=D,ES=D.ES;
const cl=x=>Math.min(1,Math.max(0,x)),p=(t,a,d)=>cl((t-a)/d),io=x=>x*x*(3-2*x),out=x=>1-Math.pow(1-x,4);
const show=(e,o)=>{e.style.visibility=o>0.001?'visible':'hidden';e.style.opacity=o};
const at=(L,t)=>{let k=0;while(k<L.length-1&&L[k+1][0]<=t)k++;return k};
// a card that eases in from a little above and leaves softly
const fit=(e,s)=>{const k=s+W;if(e.dataset.k===k)return;e.dataset.k=k;e.style.width='';e.textContent=s;const r=document.createRange();r.selectNodeContents(e);const w=Math.max(...[...r.getClientRects()].map(q=>q.width))/e.getBoundingClientRect().width*e.offsetWidth,c=getComputedStyle(e);e.style.width=Math.ceil(w+parseFloat(c.paddingLeft)*2+2)+'px'};
const card=(e,t,a,b,dy=-3.2,x='translateX(-50%) ')=>{const i=out(p(t,a,.34)),o=io(p(t,b-.18,.18));show(e,t<a||t>=b?0:Math.min(1,p(t,a,.2))*(1-o));e.style.transform=`${x}translateY(${(1-i)*dy}cqh) scale(${.975+.025*i})`};
function draw(t,o){const L=D.L,end=t>=L,cw=cv.width,ch=cv.height,q=window.FR,s=q.naturalWidth/1280;cx.imageSmoothingQuality='high';
 if(end&&!W){const S=.665,dw=cw/S,dh=dw*9/16,x=-dw*.045,y=ch-dh;cx.drawImage(q,x,y,dw,dh);const X0=-x/dw*1280,X1=cw/dw*1280;cx.save();cx.scale(1,-1);cx.drawImage(q,X0*s,0,X1*s,90*s,0,-y-1,cw,y+1);cx.restore()}
 else{let sx=W||end?0:0;if(!W){const a=at(X,t),b=X[Math.min(a+1,X.length-1)],A=X[a];sx=A[1]+(b[1]-A[1])*(b[0]>A[0]?io(p(t,A[0],b[0]-A[0])):0)}const w=W?1280:677,sw=w/o.ZZ,sh=720/o.ZZ;cx.drawImage(q,(sx+(w-sw)*o.FX)*s,(720-sh)*o.FY*s,sw*s,sh*s,0,0,cw,ch)}
 if(end&&t<L+.35){cx.fillStyle=`rgba(22,53,43,${1-p(t,L,.2)})`;cx.fillRect(0,0,cw,ch)}
 $('vg').style.opacity=end?0:1;
 // phone
 const j=P[0],on=!end&&t>=j.up&&t<j.down+.3,u=out(p(t,j.up,.5)),d=io(p(t,j.down,.3)),z=io(p(t,j.push[0],.45))*(1-io(p(t,j.push[1],.4)));$('ph').style.visibility=on?'visible':'hidden';
 for(const e of $('ph').querySelectorAll('*'))e.style.visibility=on?'':'hidden';
 $('ph').style.transform=`translate(${-21*z}cqh,${(1-u)*108+d*112-15*z}cqh) rotate(${(1-u)*4+Math.sin(o.NT*1.5)*.28}deg) scale(${1+.32*z})`;
 if(on){const m=ES?j.es:j.en,n=Math.round(m.length*p(t,j.ty[0],j.ty[1]-j.ty[0]));$('mt').textContent=m.slice(0,n);$('ca').style.opacity=t<j.send&&(o.NT*1.6%1)<.6?1:0;
  const go=$('go'),pr=t>j.send-.1&&t<j.send+.12;go.style.opacity=t<j.ty[1]?.42:1;go.style.transform=`scale(${pr?.95:1})`;
  const s1=io(p(t,j.send+.14,.3)),s3=io(p(t,j.call+.05,.28));$('p1').style.transform=`translateX(${-30*s1}cqh)`;$('p1').style.opacity=1-s1;$('p2').style.transform=`translateX(${(1-s1)*37.3}cqh)`;$('p2').style.opacity=s1;
  const k=j.cards.filter(c=>t>=c).length;$('h2').textContent=D.T.head[k];$('h2').style.opacity=1-Math.min(1,z*4);$('p2').querySelector('.lg').style.opacity=1-Math.min(1,z*4);
  j.q.forEach((c,i)=>{const e=$('q'+i),a=j.cards[i],I=out(p(t,a,.42)),pk=io(p(t,j.tap,.22)),me=i===j.pick,go=io(p(t,j.tap+.18+i*.04,.34));show(e,t<a?0:Math.min(1,p(t,a,.22))*(me?1-io(p(t,j.call+.02,.2)):1-go));e.style.transform=`translateY(${(1-I)*7}cqh) scale(${me?1+.045*pk:1-.05*pk})`;e.classList.toggle('on',me&&t>=j.tap)});
  $('jp').style.opacity=s3;$('jp').style.visibility=s3>0?'visible':'hidden';const yes=t>=10.45,lk=io(p(t,10.45-.16,.2));$('jr').style.transform=`translateX(${(1-out(p(t,j.call+.1,.5)))*34+9*(1-lk)}%)`;$('jl').style.transform=`translateY(${(1-out(p(t,j.call,.4)))*-14}%)`;$('jh').textContent=yes?D.T.yes:D.T.pick;$('jh').style.opacity=yes?p(t,10.45,.18):1;
  const tp=t<7?j.send:j.tap,y=t<7?D.fy1:D.fy2,f=out(p(t,tp-.42,.38)),fo=io(p(t,tp+.3,.26)),pd=t>tp-.05&&t<tp+.09?.9:0;show($('fg'),t<tp-.42||fo>=1?0:1);$('fg').style.left=(t<7?-3:-7)+'cqh';$('fg').style.top=y+(1-f)*60+fo*62+pd+'cqh'}
 // big message from other people
 const b=P.slice(1).find(q=>t>=q.big&&t<q.down+.01);if(b){fit($('bm'),ES?b.es:b.en);card($('bm'),t,b.big,b.down)}else show($('bm'),0);
 const c=(D.CX||[]).concat(C).find(c=>t>=c[0]&&t<c[1]);if(c&&!end){fit($('cap'),c[ES?3:2]);const low=c[4]===1;$('cap').classList.toggle('low',low);card($('cap'),t,c[0],c[1],low?3.2:-3.2)}else show($('cap'),0);
 if(t>=11.7&&t<12.36){card($('ring'),t,11.7,12.36);$('ring').firstElementChild.style.transform=`rotate(${Math.sin(o.NT*42)*(o.NT%.9<.45?9:0)}deg)`}else show($('ring'),0);
 show($('ex'),on&&t>=5.6&&t<9.45?Math.min(p(t,5.6,.3),1-p(t,9.25,.2)):0);show($('tag'),D.ad&&!end?1:0);
 const e1=io(p(t,L+.75,.3));show($('nm'),end?e1:0);$('nm').style.transform=`translateY(${(1-out(p(t,L+.75,.3)))*2}cqh)`}
