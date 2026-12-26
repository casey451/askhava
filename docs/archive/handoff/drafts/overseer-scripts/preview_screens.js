const { chromium } = require('playwright');
(async()=>{const b=await chromium.launch();
for (const [w,h,tag] of [[1440,900,'desktop'],[390,844,'phone']]){
const c=await b.newContext({httpCredentials:{username:'preview',password:'fake-preview-pass'},viewport:{width:w,height:h},deviceScaleFactor:1});
const p=await c.newPage();
const ph=await c.newPage(); await ph.goto('http://localhost:8090/'); const links=await ph.$$eval('a',as=>as.map(a=>[a.textContent.trim(),a.href]).filter(([t,h])=>h.startsWith('http://localhost:8080/')&&t.includes('demo')));
const pages=[['home','/'],['how','/how-it-works'],['cover','/what-we-cover'],['business','/business'],['help','/help'],['request','/request'],['terms','/terms'],['privacy','/privacy'],['h-sign-in','/h/sign-in'],['b-sign-in','/b/sign-in'],['owner-sign-in','/owner/sign-in'],['es-home','/es']];
links.forEach(([t,h],i)=>pages.push(['demo'+i,h.replace('http://localhost:8080','')]));
for(const [n,u] of pages){try{const r=await p.goto('http://localhost:8080'+u,{waitUntil:'networkidle',timeout:20000});await p.screenshot({path:`ui/${tag}-${n}.png`,fullPage:true});console.log(tag,n,u,r.status());}catch(e){console.log(tag,n,'ERR');}}
await c.close();}
await b.close();})();
