chrome.runtime.onMessage.addListener((m,s,a)=>{a('pong')});
document.addEventListener('ext',async e=>{let r;try{r=await chrome.runtime.sendMessage({t:e.detail})}catch(x){r='ERR '+x.message}document.documentElement.dataset.ext=JSON.stringify(r)});
