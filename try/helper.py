from lab import *
class UI:
    def __init__(s): s.p=tab('meow://ui/index.html',30); s.p.js("if(!window.T){T=[];const o=window.meow.onmessage;window.meow.onmessage=m=>{T.push(JSON.parse(m));o(m)}};1")
    def send(s,**c): return s.p.js('window.meow.send('+json.dumps(json.dumps(c))+');1')
    def acc(s,t,**k): return s.send(type='accounts',command=dict(type=t,**k))
    def state(s): return s.p.js("new Promise(y=>{const n=T.length;window.meow.send('{\"type\":\"ready\"}');const i=setInterval(()=>{const m=T.slice(n).find(m=>m.type==='snapshot');if(m){clearInterval(i);y(m.state)}},5);setTimeout(()=>y(null),4000)})")
    def tabs(s): return {t['url'].split('/',3)[-1]:t for t in (s.state() or {}).get('tabs',[])}
    def said(s,k): return [m for m in s.p.js('T') if m['type']==k]
    def settled(s,h,name,wait_s=15):
        def ok():
            t=s.tabs().get(h); a=t and t.get('account'); return t if a and a['name']==name and not a['paused'] and not t['loading'] else None
        r=wait(ok,wait_s,.1); 
        if not r: say('not settled',h,name,{k:(v.get('account'),v['loading'],v['asleep']) for k,v in s.tabs().items()})
        return r
def page(h):
    def ok():
        for t in targets():
            if t['type']=='page' and t['url'].endswith(h) and 'site.test' in t['url']:
                try:
                    s=S(t)
                    if s.js("location.href.endsWith("+json.dumps(h)+")&&document.readyState")=='complete' and s.js('typeof who')=='function': return s
                except Exception: pass
    return wait(ok,12,.05)
def files():
    r=[]
    for d,_,f in os.walk(D):
        if d.replace('\\','/').endswith('Meow/accounts'): r+=f
    return sorted(r)
def shot(n):
    if WIN:
        from PIL import ImageGrab; ImageGrab.grab().save(os.path.join(SHOTS,n+'.png'))
    else: subprocess.run(['import','-window','root',os.path.join(SHOTS,n+'.png')])

def dev():
    e=go('chrome://extensions','chrome://extensions'); e.js("new Promise(y=>chrome.developerPrivate.updateProfileConfiguration({inDeveloperMode:true},y))"); time.sleep(.3); close([e.id])
