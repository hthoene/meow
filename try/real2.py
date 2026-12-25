from helper import *
import lab
PART=NAME.split('-')[1]
def work():
    a=start(U+'/#a'); a.js("login('u1')"); dev(); u=UI(); A=u.tabs()['#a']['id']; u.send(type='activateTab',id=A); u.acc('add',tab=A,name='Work',first='Home'); u.settled('#a','Work'); a=page('#a'); a.js("login('u2')"); return u,A,a
def tabs_():
    u,A,a=work(); ext=[t['url'].split('/')[2] for t in targets() if t['url'].startswith('chrome-extension')][0]; a.js("ext('signin')")
    box=dict(x=600,y=20,width=30,height=30); u.send(type='activateExtension',id=ext,anchor=dict(button=box,pressedAt=None)); p=tab('popup.html',8); wait(lambda: p.js('typeof report')=='function',8); r=p.js('report()'); print('popup said',str(r)[:200]); check('popup of an extension knows the tab with an account',r and r.get('url','').endswith('#a') and r['token']=='u2' and r['stored'],r); shot('popup'); close([p.id])
    b=go('chrome://bookmarks','chrome://bookmarks'); u=UI(); time.sleep(.5); say('bookmarks sees',b.js("chrome.tabs.query({}).then(t=>t.map(x=>[x.url.slice(0,40),x.windowId,x.incognito]))")); u.send(type='activateTab',id=A); time.sleep(.5)
    u.send(type='transfer',command=dict(type='move',id=A,window=None)); time.sleep(1.5); a=page('#a'); check('moves to another window with its account',tagged(a.js('who()'))=={'u2'}); n=[S(t) for t in targets() if t['url']=='meow://ui/index.html']; check('two windows',len(n)==2); shot('moved')
    u.send(type='transfer',command=dict(type='merge',window=None)); time.sleep(1.5); 
    v=UI(); T_=v.tabs(); check('and back',T_.get('#a',{}).get('account',{}) and T_['#a']['account']['name']=='Work',list(T_)); check('with its page',tagged(page('#a').js('who()'))=={'u2'})
    v.send(type='pinTab',id=T_['#a']['id'],pinned=True); time.sleep(.3); go(U+'/#a2'); go(U+'/#a'); time.sleep(.5); st=[(t['url'].split('/')[-1],t['account'] and t['account']['name']) for t in v.state()['tabs']]; check('the same address of the first account is another tab',st.count(('#a','Work'))==1 and st.count(('#a','Home'))==1,st)
    v.send(type='closeTab',id=T_['#a']['id']); time.sleep(1); v.send(type='reopenTab',id=None); check('a closed tab returns with its account',wait(lambda: any(t['url'].endswith('#a') and t['account'] and t['account']['name']=='Work' and not t['account']['paused'] and not t['loading'] for t in v.state()['tabs']),8,.1),[(t['url'],t['account'],t['asleep']) for t in v.state()['tabs']])
    time.sleep(.5); ps=[S(t).js('localStorage.token') for t in targets() if t['url'].endswith('#a') and t['type']=='page']; check('one page each',sorted(map(str,ps))==['u1','u2'],ps)
    pr=v.send(type='openPrivateWindow'); time.sleep(2); say([(t['type'],t['url'][:50]) for t in targets()]); check('alive',lab.PROC.poll() is None); [S(t).js('window.meow.send(JSON.stringify({type:"closeWindow"}));1') for t in targets() if t['url']=='meow://ui/index.html']; check('ends',wait(lambda: lab.PROC.poll() is not None,15) and lab.PROC.poll()==0,lab.PROC.poll())
def spy():
    def run():
        seen=False
        while not seen:
            f=D+'/profiles/Default/Service Worker/ScriptCache'
            if os.path.isdir(f) and any(b'site.test' in open(os.path.join(f,x),'rb').read() for x in os.listdir(f)):
                seen=True; import urllib.request as r
                v=json.load(r.urlopen(f'http://127.0.0.1:{P}/json/version'))['webSocketDebuggerUrl']; c=websocket.create_connection(v,suppress_origin=True); c.send(json.dumps(dict(id=1,method='Target.getTargets'))); 
                m=json.loads(c.recv()); say('SPY',[(t['type'],t['url'][:70],t.get('browserContextId','')[:6]) for t in m['result']['targetInfos']])
            time.sleep(.02)
    threading.Thread(target=run,daemon=True).start()
def prot():
    spy()
    a=start(U+'/#before'); u=UI(); u.send(type='createProfile',look=dict(name='Locked'),password='correct horse'); wait(lambda: len([t for t in targets() if t['url']=='meow://ui/index.html'])==2,15)
    n=[d for d in os.listdir(D+'/protected') if d.startswith('profile-')][0].split('-')[1]; subprocess.run([EXE,*flags(),'--profile='+n,U+'/#p'],env=env(),timeout=20); s=page('#p'); s.js("login('u1')")
    for t in [t for t in targets() if t['url'].endswith('#before')]: close([t['id']])
    wait(lambda: len([t for t in targets() if t['url']=='meow://ui/index.html'])==1,10); u=UI(); A=u.tabs()['#p']['id']; u.send(type='activateTab',id=A); u.acc('add',tab=A,name='SecretName',first='Home'); check('account in a protected profile',u.settled('#p','SecretName')); s=page('#p'); s.js("login('u2')"); s.js("localStorage.s='plainly-visible';1"); u.acc('add',tab=A,name='Other'); check('another one',u.settled('#p','Other')); check('empty',not tagged(page('#p').js('who()'))); M=[x['id'] for x in (u.acc('describe'),time.sleep(.3),u.said('accounts')[-1]['menu']['accounts'])[2] if x['name']=='SecretName'][0]; u.acc('use',tab=A,account=M); check('back',u.settled('#p','SecretName')); check('with its data',page('#p').js('localStorage.s')=='plainly-visible'); check('ends',quit_()==0)
    bad=[]
    for d,_,f in os.walk(D):
        for x in f:
            b=open(os.path.join(d,x),'rb').read()
            for w in (b'plainly-visible',b'SecretName',b'site.test'):
                if w in b and 'profile-1' not in d and not (w==b'site.test' and 'Default' in d and b'/ext/signin' in b): bad.append((os.path.join(d,x)[len(D):],w.decode()))
    for x,w in bad[:3]:
        b=open(D+x,'rb').read(); k=b.find(w.encode()); say('around',x,repr(b[max(0,k-60):k+160]))
    say('default',[(os.path.join(d,x)[len(D)+18:],os.path.getsize(os.path.join(d,x))) for d,_,f in os.walk(D+'/profiles/Default') for x in f if 'Service' in d or 'Storage' in d][:20])
    check('nothing readable on the disk',not bad,bad[:8]); say([x for d,_,f in os.walk(D+'/protected') for x in f][:0], sum(len(f) for d,_,f in os.walk(D+'/protected')))
main({'tabs':tabs_,'prot':prot}[PART])
