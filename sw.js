/* Opens the site's encrypted files with the key gate.js keeps in this browser. Anything else goes to the network. */
'use strict';
var BASE=new URL('./',self.location).pathname,SITE=BASE+'site/',map=null,held=new Map();
self.addEventListener('install',function(){self.skipWaiting()});
self.addEventListener('activate',function(e){e.waitUntil(self.clients.claim())});
function key(){return new Promise(function(ok,no){var r=indexedDB.open('laftly-gate',1);r.onupgradeneeded=function(){r.result.createObjectStore('k')};r.onerror=function(){no(r.error)};r.onsuccess=function(){var q=r.result.transaction('k').objectStore('k').get('key');q.onsuccess=function(){r.result.close();ok(q.result)};q.onerror=function(){no(q.error)}}})}
async function bytes(name,at,fresh){
  var k=await key();if(!k)throw Error('locked');
  var r=await fetch(BASE+'v/'+name+(fresh?'?'+Date.now():''),fresh?{cache:'no-store'}:{});if(!r.ok)throw Error('net');
  var b=await r.arrayBuffer();
  return crypto.subtle.decrypt({name:'AES-GCM',iv:new Uint8Array(b,at,12)},k,new Uint8Array(b,at+12));
}
async function files(fresh){if(!map||fresh)map=JSON.parse(new TextDecoder().decode(await bytes('list.bin',16,true)));return map}
async function answer(req){
  var path=decodeURIComponent(new URL(req.url).pathname.slice(SITE.length))||'index.html',m;
  try{m=await files(req.mode==='navigate')}catch(e){return req.mode==='navigate'?Response.redirect(BASE,302):new Response('',{status:403})}
  var f=m[path];
  if(!f)return req.mode==='navigate'?Response.redirect(SITE,302):new Response('',{status:404});
  var big=/^video\//.test(f[1]),b=held.get(f[0]);
  if(!b){b=bytes(f[0],0);if(big){held.clear();held.set(f[0],b);b.catch(function(){held.delete(f[0])})}}
  b=await b;
  var h={'Content-Type':f[1],'Cache-Control':'no-store','Accept-Ranges':'bytes'},rg=/^bytes=(\d*)-(\d*)$/.exec(req.headers.get('range')||'');
  if(!rg)return new Response(b,{headers:h});
  var n=b.byteLength,s=rg[1]?+rg[1]:Math.max(0,n-+rg[2]),t=rg[1]&&rg[2]?Math.min(+rg[2],n-1):n-1;
  if(s>=n)return new Response('',{status:416,headers:{'Content-Range':'bytes */'+n}});
  h['Content-Range']='bytes '+s+'-'+t+'/'+n;
  return new Response(b.slice(s,t+1),{status:206,headers:h});
}
self.addEventListener('fetch',function(e){var u=new URL(e.request.url);if(u.origin===location.origin&&u.pathname.startsWith(SITE)&&e.request.method==='GET')e.respondWith(answer(e.request))});
