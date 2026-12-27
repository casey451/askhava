/* The password turns into a key in this browser only; nothing typed is sent anywhere. The right key opens the
   file list, is kept in this browser, and lets sw.js open the site's files as they are asked for. */
(function(){'use strict';
if(location.protocol==='http:'&&!window.isSecureContext)location.replace('https:'+location.href.slice(5));   // the lock only works on https
function db(f){return new Promise(function(ok,no){var r=indexedDB.open('laftly-gate',1);r.onupgradeneeded=function(){r.result.createObjectStore('k')};r.onerror=function(){no(r.error)};r.onsuccess=function(){var t=r.result.transaction('k','readwrite'),q=f(t.objectStore('k'));t.oncomplete=function(){r.result.close();ok(q.result)};t.onerror=function(){no(t.error)}}})}
function list(){return fetch('v/list.bin?'+Date.now(),{cache:'no-store'}).then(function(r){if(!r.ok)throw Error('net');return r.arrayBuffer()})}
function open(key,buf){return crypto.subtle.decrypt({name:'AES-GCM',iv:new Uint8Array(buf,16,12)},key,new Uint8Array(buf,28))}
function worker(){return navigator.serviceWorker.register('sw.js').then(function(){return navigator.serviceWorker.ready}).then(function(){
  if(navigator.serviceWorker.controller)return;
  return new Promise(function(ok){navigator.serviceWorker.addEventListener('controllerchange',ok,{once:true});setTimeout(ok,1500)})})}
function go(){location.replace('site/index.html')}
var can=window.isSecureContext&&'serviceWorker' in navigator&&window.crypto&&crypto.subtle&&window.indexedDB;
window.SOON={art:'open/',check:function(v){
  if(!can)return 'Please open this page in Safari or Chrome.';
  var w=v.normalize('NFKC').toLowerCase().replace(/[^a-z0-9]+/g,'');
  return list().then(function(buf){
    return crypto.subtle.importKey('raw',new TextEncoder().encode(w),'PBKDF2',false,['deriveKey'])
      .then(function(k){return crypto.subtle.deriveKey({name:'PBKDF2',hash:'SHA-256',salt:new Uint8Array(buf,0,16),iterations:600000},k,{name:'AES-GCM',length:256},false,['decrypt'])})
      .then(function(key){return open(key,buf).then(function(){return db(function(s){return s.put(key,'key')}).then(worker).then(function(){return true})},function(){return false})})})},
  open:function(){},done:go};
/* someone who already has the key goes straight in, unless the password has changed since */
window.SOON.known=can?db(function(s){return s.get('key')}).then(function(key){return key?list().then(function(b){return open(key,b)}).then(worker).then(function(){return true}):false}).catch(function(){return false}):Promise.resolve(false);
window.SOON.go=go;
})();
