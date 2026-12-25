/* The password turns into a key in this browser only; nothing typed is sent anywhere. The right key opens the
   file list, is kept in this browser, and lets sw.js open the site's files as they are asked for. */
(function(){
'use strict';
var $=function(i){return document.getElementById(i)},es=/^es/i.test(navigator.language||'');
var T=es?{h:'Próximamente',l:'Contraseña',b:'Entrar',w:'Abriendo…',no:'Esa contraseña no es correcta.',e:'Escriba la contraseña.',u:'Abra esta página en Safari o Chrome.',x:'No se pudo abrir. Revise su conexión e intente otra vez.'}
        :{h:'Coming soon',l:'Password',b:'Enter',w:'Opening…',no:'That password isn’t right.',e:'Type the password.',u:'Please open this page in Safari or Chrome.',x:'That didn’t open. Check your connection and try again.'};
if(es){document.documentElement.lang='es';$('h').textContent=T.h;$('l').textContent=T.l;$('b').textContent=T.b;document.title='Laftly | '+T.h}
var HOME='site/'+(es?'index.es.html':'index.html');
function say(t,w){$('m').textContent=t;$('m').className=w?'w':''}
function db(f){return new Promise(function(ok,no){var r=indexedDB.open('laftly-gate',1);r.onupgradeneeded=function(){r.result.createObjectStore('k')};r.onerror=function(){no(r.error)};r.onsuccess=function(){var t=r.result.transaction('k','readwrite'),q=f(t.objectStore('k'));t.oncomplete=function(){r.result.close();ok(q.result)};t.onerror=function(){no(t.error)}}})}
function list(){return fetch('v/list.bin',{cache:'no-cache'}).then(function(r){if(!r.ok)throw Error('net');return r.arrayBuffer()})}
function open(key,buf){return crypto.subtle.decrypt({name:'AES-GCM',iv:new Uint8Array(buf,16,12)},key,new Uint8Array(buf,28))}
function enter(){
  return navigator.serviceWorker.register('sw.js').then(function(){return navigator.serviceWorker.ready}).then(function(reg){
    if(navigator.serviceWorker.controller)return;
    return new Promise(function(ok){navigator.serviceWorker.addEventListener('controllerchange',ok,{once:true});setTimeout(ok,1500)});
  }).then(function(){location.replace(HOME)});
}
var can=window.isSecureContext&&'serviceWorker' in navigator&&window.crypto&&crypto.subtle&&window.indexedDB;
$('f').addEventListener('submit',function(e){
  e.preventDefault();
  var w=$('p').value.trim().toLowerCase().replace(/[\s_\u2010-\u2015-]+/g,'-');
  if(!can)return say(T.u);
  if(!w){say(T.e);$('p').focus();return}
  say(T.w,1);$('b').disabled=true;
  list().then(function(buf){
    return crypto.subtle.importKey('raw',new TextEncoder().encode(w),'PBKDF2',false,['deriveKey'])
      .then(function(k){return crypto.subtle.deriveKey({name:'PBKDF2',hash:'SHA-256',salt:new Uint8Array(buf,0,16),iterations:600000},k,{name:'AES-GCM',length:256},false,['decrypt'])})
      .then(function(key){return open(key,buf).then(function(){return key},function(){throw Error('pw')})})
      .then(function(key){return db(function(s){return s.put(key,'key')})}).then(enter);
  }).catch(function(x){$('b').disabled=false;say(x&&x.message==='pw'?T.no:T.x);$('p').select()});
});
/* someone who already has the key goes straight in, unless the password has changed since */
if(can)db(function(s){return s.get('key')}).then(function(key){if(key)return list().then(function(b){return open(key,b)}).then(enter)}).catch(function(){});
})();
