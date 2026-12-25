importScripts('db.js');
const born=Math.random().toString(36).slice(2,7), seen=new Set(), upd=new Set(), nav=new Set();
chrome.webRequest.onCompleted.addListener(d=>seen.add(d.tabId),{urls:['<all_urls>']});
chrome.tabs.onUpdated.addListener(i=>upd.add(i)); chrome.webNavigation.onCompleted.addListener(d=>nav.add(d.tabId));
const t=async f=>{try{return await f()}catch(e){return 'ERR '+String(e.message||e).slice(0,70)}};
const act={
 async signin(){const r=await (await fetch('https://site.test:PORT/ext/signin')).json();await chrome.storage.local.set({token:r.token});await db(r.token);return r.token},
 async renew(){const {token}=await chrome.storage.local.get('token');const r=await fetch('https://site.test:PORT/ext/renew?token='+token);if(!r.ok){await chrome.storage.local.remove('token');return 'SIGNED OUT'}const n=(await r.json()).token;await chrome.storage.local.set({token:n});await db(n);return n},
 async who(m,s){const id=s.tab?.id;return {born,token:(await chrome.storage.local.get('token')).token??null,idb:await t(()=>db()),tab:id,incognito:s.tab?.incognito,
  get:await t(async()=>!!(await chrome.tabs.get(id)).url),send:await t(()=>chrome.tabs.sendMessage(id,'ping')),exec:await t(async()=>(await chrome.scripting.executeScript({target:{tabId:id},func:()=>location.hash}))[0].result),
  query:await t(async()=>(await chrome.tabs.query({})).some(x=>x.id===id)),frame:await t(async()=>!!(await chrome.webNavigation.getFrame({tabId:id,frameId:0}))),webRequest:seen.has(id),onUpdated:upd.has(id),webNav:nav.has(id),
  fromPage:await t(async()=>chrome.extension?.isAllowedIncognitoAccess?.())}}};
chrome.runtime.onMessage.addListener((m,s,a)=>{act[m.t]?.(m,s).then(a,e=>a('ERR '+e));return true});
