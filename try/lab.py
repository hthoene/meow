import http.server,json,os,re,secrets,shutil,ssl,subprocess,sys,tempfile,threading,time,urllib.parse,urllib.request
import websocket
WIN=os.name=='nt'; EXE,NAME,P=sys.argv[1],sys.argv[2],int(sys.argv[3]); SITE=P+1; U=f'https://site.test:{SITE}'; HERE=os.path.dirname(os.path.abspath(__file__))
W=tempfile.mkdtemp(prefix='acct-'); D=os.path.join(W,'data'); LOG=os.path.join(W,'log'); SHOTS=os.environ.get('SHOTS',os.path.join(HERE,'out',NAME)); os.makedirs(SHOTS,exist_ok=True)
shutil.copytree(os.path.join(HERE,'ext'),os.path.join(W,'ext')); b=open(os.path.join(W,'ext','bg.js')).read().replace('PORT',str(SITE)); open(os.path.join(W,'ext','bg.js'),'w').write(b)
T0=time.time(); PROC=None; valid=set(); results=[]; LATE=[]
def say(*a): print(f'{time.time()-T0:6.1f}',*[json.dumps(x) if isinstance(x,(dict,list)) else x for x in a],flush=True)
def check(n,ok,*i): results.append((n,bool(ok))); say('PASS' if ok else 'FAIL',n,*([] if ok and not i else i))
openssl=shutil.which('openssl') or r'C:\Program Files\Git\usr\bin\openssl.exe'
subprocess.run([openssl,'req','-x509','-newkey','rsa:2048','-nodes','-keyout',W+'/k.pem','-out',W+'/c.pem','-subj','/CN=site.test','-addext','subjectAltName=DNS:*.test,DNS:*.site.test','-days','9'],capture_output=True,check=True)
class H(http.server.BaseHTTPRequestHandler):
    protocol_version='HTTP/1.1'
    def go(s):
        s.rfile.read(int(s.headers.get('Content-Length') or 0)); u=urllib.parse.urlparse(s.path); q=dict(urllib.parse.parse_qsl(u.query)); c=[]; h={}; t='application/json'; code=200; ck=dict(x.split('=',1) for x in (s.headers.get('Cookie') or '').split('; ') if '=' in x); b='{}'; host=s.headers['Host'].split(':')[0]
        if u.path=='/login': c=['sid='+q['u']+'; HttpOnly; Secure; Max-Age=99999; Path=/','dom='+q['u']+'; Domain=site.test; Secure; HttpOnly; Path=/; Max-Age=99999']
        elif u.path=='/wlogin': c=['chips='+q['u']+'; Secure; HttpOnly; SameSite=None; Partitioned; Path=/; Max-Age=99999']
        elif u.path=='/me': b=json.dumps(ck)
        elif u.path=='/private': b=json.dumps({'sid':ck.get('sid')}); h['Cache-Control']='private, max-age=3600'
        elif u.path=='/late': LATE.append(q['u']+q['ms']); time.sleep(int(q['ms'])/1000); c=['late='+q['u']+'; Secure; Path=/; Max-Age=99999']
        elif u.path=='/ext/signin': k=secrets.token_hex(3); valid.add(k); b=json.dumps({'token':k})
        elif u.path=='/ext/renew':
            if q.get('token') in valid: valid.discard(q['token']); k=secrets.token_hex(3); valid.add(k); b=json.dumps({'token':k})
            else: code=401
        elif u.path=='/sw.js': t='text/javascript'; b='addEventListener("install",()=>skipWaiting());addEventListener("activate",e=>e.waitUntil(clients.claim()));addEventListener("fetch",()=>{})'
        elif u.path=='/auth':
            if 'idp' in ck: code=302; h['Location']=q['back']+'?u='+ck['idp']
            else: t='text/html'; b='<!doctype html><title>IdP</title>choose'
        elif u.path=='/authlogin': code=302; c=['idp='+q['u']+'; Secure; HttpOnly; SameSite=None; Path=/; Max-Age=99999']; h['Location']=q['back']+'?u='+q['u']
        elif u.path=='/cb': code=302; c=['sid='+q['u']+'; HttpOnly; Secure; Max-Age=99999; Path=/']; h['Location']='/done'
        elif u.path=='/start': code=302; h['Location']=f'https://idp.test:{SITE}/auth?back=https://{host}:{SITE}/cb'
        else: t='text/html'; b=open(os.path.join(HERE,'widget.html' if u.path=='/widget' else 'mail.html' if u.path=='/mail' else 'site.html')).read()
        b=b.encode()
        try:
            s.send_response(code); s.send_header('Content-Type',t); s.send_header('Content-Length',str(len(b))); [s.send_header('Set-Cookie',x) for x in c]; [s.send_header(*x) for x in h.items()]; s.end_headers(); s.wfile.write(b)
        except OSError: pass
    do_GET=do_POST=go
    def log_message(s,*a): pass
class Srv(http.server.ThreadingHTTPServer):
    daemon_threads=True
    def handle_error(s,*a): pass
srv=Srv(('127.0.0.1',SITE),H); ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); ctx.load_cert_chain(W+'/c.pem',W+'/k.pem'); srv.socket=ctx.wrap_socket(srv.socket,server_side=True,do_handshake_on_connect=False); threading.Thread(target=srv.serve_forever,daemon=True).start()
def get(p): return json.load(urllib.request.urlopen(f'http://127.0.0.1:{P}{p}',timeout=5))
def targets():
    try: return get('/json/list')
    except OSError: return []
class S:
    def __init__(s,t): s.id=t['id']; s.w=websocket.create_connection(t['webSocketDebuggerUrl'],suppress_origin=True,timeout=20); s.n=0; s.blank=False
    def cmd(s,m,**p):
        s.n+=1; me=s.n; s.w.send(json.dumps(dict(id=me,method=m,params=p)))
        while True:
            r=json.loads(s.w.recv())
            if r.get('method')=='Fetch.requestPaused':
                s.n+=1; url=r['params']['request']['url']; html='<!doctype html>' if '/.meow' in url else ''
                s.w.send(json.dumps(dict(id=s.n,method='Fetch.fulfillRequest',params=dict(requestId=r['params']['requestId'],responseCode=200,responseHeaders=[dict(name='Content-Type',value='text/html')],body=__import__('base64').b64encode(html.encode()).decode()))))
            if r.get('id')==me: return r.get('result',r)
    def js(s,e,**k):
        r=s.cmd('Runtime.evaluate',expression=e,returnByValue=True,awaitPromise=True,**k)
        if 'result' not in r: return 'ERR '+json.dumps(r)[:200]
        return r['result'].get('value') if 'exceptionDetails' not in r else 'EXC '+str(r['exceptionDetails'].get('exception',{}).get('description') or r['exceptionDetails'].get('text'))[:200]
def find(sub,wait=10,typ=('page','other','webview')):
    end=time.time()+wait
    while time.time()<end:
        for t in targets():
            if sub in t['url'] and '/.meow' not in t['url'] and t['type'] in typ: return t
        time.sleep(.03)
    raise Exception('no '+sub+' in '+str([(t['type'],t['url'][:70]) for t in targets()]))
def tab(sub,wait=10): return S(find(sub,wait))
def flags(): return ['--no-sandbox'] if not WIN else []
def env(**k): return dict(os.environ,MEOW_DATA=D,LANGUAGE='en',MEOW_TRY_ACCOUNTS='1',**k)
def start(url,**k):
    global PROC
    PROC=subprocess.Popen([EXE,*flags(),'--lang=en',f'--remote-debugging-port={P}','--remote-allow-origins=*','--ignore-certificate-errors','--host-resolver-rules=MAP *.test 127.0.0.1','--load-extension='+os.path.join(W,'ext'),url],env=env(**k),stdout=open(LOG,'a'),stderr=subprocess.STDOUT)
    find('meow://ui',30); s=tab(url.split('/',3)[3],20); wait(lambda: s.js("location.href!='about:blank'&&document.readyState")=='complete'); return s
def wait(f,s=10,every=.03):
    end=time.time()+s
    while time.time()<end:
        r=f()
        if r: return r
        time.sleep(every)
def kill():
    PROC.kill(); PROC.wait()
def alive(): return PROC.poll() is None
def go(url,sub=None):
    subprocess.run([EXE,*flags(),url],env=env(),stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,timeout=20); s=tab(sub or url.split('/',3)[3]); wait(lambda: s.js("location.href!='about:blank'&&document.readyState")=='complete'); return s
def close(ids):
    for i in ids:
        try: urllib.request.urlopen(f'http://127.0.0.1:{P}/json/close/{i}',timeout=5).read()
        except OSError: pass
    return wait(lambda: not({t['id'] for t in targets()}&set(ids)),8)
def quit_():
    try:
        u=tab('meow://ui',3); u.js('window.meow.send(JSON.stringify({type:"closeWindow"}))')
    except Exception as e: say('ui',str(e)[:100])
    try: return PROC.wait(20)
    except subprocess.TimeoutExpired: PROC.kill(); return 'hangs'
def log(): return '\n'.join(re.sub(r'\x1b\[[0-9;]*m','',l.rstrip())[:200] for l in list(open(LOG,errors='replace'))+(list(open(os.path.join(D,'meow.log'),errors='replace')) if os.path.exists(os.path.join(D,'meow.log')) else []) if any(k in l for k in ('TRY ','FATAL','panick','CHECK','ERROR','WARN')) and 'dbus' not in l)[-2500:]
def ram():
    import collections
    if WIN:
        import psutil; ps=[psutil.Process(PROC.pid)]; ps+=ps[0].children(recursive=True); return round(sum(p.memory_full_info().uss for p in ps)/2**20,1),len(ps)
    kids=collections.defaultdict(list)
    for d in os.listdir('/proc'):
        if d.isdigit():
            try: kids[int(open(f'/proc/{d}/stat').read().rsplit(')',1)[1].split()[1])].append(int(d))
            except OSError: pass
    q=[PROC.pid]; n=t=0
    while q:
        p=q.pop(); q+=kids[p]; n+=1
        try: t+=sum(int(l.split()[1]) for l in open(f'/proc/{p}/smaps_rollup') if l.startswith(('Private_Clean','Private_Dirty')))
        except OSError: pass
    return round(t/1024,1),n
def protection():
    import base64,glob,sqlite3
    for f in glob.glob(D+'/profiles/Local State'):
        o=json.load(open(f,encoding='utf8')).get('os_crypt',{}); say('os_crypt',{k:base64.b64decode(v)[:5].decode('latin1') if isinstance(v,str) else v for k,v in o.items()})
    for f in glob.glob(D+'/profiles/profile-*/**/Cookies',recursive=True):
        try: c=shutil.copy(f,W+'/ck'); say('cookies',list({bytes(r[0][:3]).decode('latin1') for r in sqlite3.connect(c).execute('select encrypted_value from cookies')}))
        except Exception as e: say('cookies',str(e))
def incog():
    i=[t['url'] for t in targets() if t['type']=='service_worker' and 'chrome-extension' in t['url']][0].split('/')[2]
    s=go('chrome://extensions','chrome://extensions'); s.js("new Promise(y=>chrome.developerPrivate.updateProfileConfiguration({inDeveloperMode:true},y))")
    s.js(f"new Promise(y=>chrome.developerPrivate.updateExtensionConfiguration({{extensionId:'{i}',incognitoAccess:true}},()=>y(1)))"); time.sleep(1); return i
MAKE="chrome.windows.create({incognito:true,type:'popup',focused:false,url:'about:blank#anchor'}).then(()=>'made',e=>'ERR '+e)"
class Side:
    """The second storage. Reads and writes a website through its never shown window."""
    def __init__(s):
        b=wait(lambda: next((t for t in targets() if t['url'].startswith('chrome://bookmarks')),None),.1); s.b=S(b) if b else go('chrome://bookmarks','chrome://bookmarks')
        t=time.time(); n=log().count('second storage true'); s.b.js(MAKE); a=find('about:blank#anchor'); wait(lambda: log().count('second storage true')>n); s.ms=round((time.time()-t)*1000); s.a=S(a); s.a.cmd('Network.enable'); s.a.cmd('Network.setBypassServiceWorker',bypass=True); s.a.cmd('Page.enable'); s.a.cmd('Fetch.enable',patterns=[dict(urlPattern='*')])
    def at(s,o,what):
        s.a.cmd('Page.navigate',url=o+'/.meow'); wait(lambda: s.a.js('location.origin+document.readyState')==o+'complete'); return s.a.js(what)
    def cookies(s,site): return [c for c in s.a.cmd('Network.getAllCookies')['cookies'] if ('.'+c['domain'].lstrip('.')).endswith('.'+site) or site in json.dumps(c.get('partitionKey',''))]
    def rest(s,r): s.a.cmd('Page.navigate',url='about:blank'); return r
    def save(s,site,origins): return s.rest(dict(cookies=s.cookies(site),origins={o:json.loads(s.at(o,open(HERE+'/dump.js').read())) for o in origins}))
    def clear(s,site,origins,keys):
        s.a.cmd('Page.navigate',url='about:blank')
        for o in origins: s.a.cmd('Storage.clearDataForOrigin',origin=o,storageTypes='all')
        for k in keys: s.a.cmd('Storage.clearDataForStorageKey',storageKey=k,storageTypes='all')
        for c in s.cookies(site): s.a.cmd('Network.deleteCookies',name=c['name'],domain=c['domain'],path=c['path'],**({'partitionKey':c['partitionKey']} if 'partitionKey' in c else {}))
        s.a.cmd('Network.clearBrowserCache'); left=s.save(site,origins); return not left['cookies'] and all(not x['ls'] and not x['dbs'] for x in left['origins'].values())
    def put(s,data):
        s.a.cmd('Network.setCookies',cookies=[{k:v for k,v in {**{k:c[k] for k in ('name','value','path','httpOnly','secure','sameSite','partitionKey','priority','sourceScheme','sourcePort') if k in c},**({'domain':c['domain']} if c['domain'][0]=='.' else {'url':'https://'+c['domain']+c['path']}),**({'expires':c['expires']} if c['expires']>0 else {})}.items()} for c in data['cookies']])
        return s.rest([s.at(o,'('+open(HERE+'/put.js').read().strip()+')('+json.dumps(x)+')') for o,x in data['origins'].items()])
def tagged(o):
    r=set()
    def f(x):
        if isinstance(x,dict): [f(v) for k,v in x.items() if k not in('richOk','key')]
        elif isinstance(x,list): [f(v) for v in x]
        elif isinstance(x,str): r.add(re.split(r'[-]',x)[0].rstrip('k') if x[0]=='u' else x)
    f(o); return r
def main(f):
    if not WIN: subprocess.Popen(['openbox'],stderr=subprocess.DEVNULL)
    try: f()
    except Exception:
        import traceback; check('ran through',False,traceback.format_exc()[-1200:])
    finally:
        if PROC and alive(): PROC.kill()
        elif PROC: say('process ended',PROC.poll())
        print('LOG\n'+log()); print(NAME,'failed:',[n for n,ok in results if not ok] or 'nothing','of',len(results)); shutil.rmtree(W,ignore_errors=True); os._exit(any(not ok for _,ok in results))
