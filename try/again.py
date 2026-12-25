from helper import *
import lab
def f():
    a=start(U+'/#a'); a.js("login('u1')"); dev(); u=UI(); A=u.tabs()['#a']['id']; u.send(type='activateTab',id=A); u.acc('add',tab=A,name='Work',first='Home'); u.settled('#a','Work'); a=page('#a'); a.js("login('u2')"); u.acc('add',tab=A,name='Club'); u.settled('#a','Club'); page('#a').js("login('u3')"); u.acc('use',tab=A,account=2); u.settled('#a','Work'); page('#a')
    time.sleep(6)
    for i in range(int(os.environ.get('N','8'))):
        lab.kill(); time.sleep(.5+i%3*.4); n=os.path.getsize(LOG); a=start(U+f'/#m{i}'); u=UI(); t0=time.time(); u.settled('#a','Work'); u.send(type='activateTab',id=u.tabs()['#a']['id']); ok=u.settled('#a','Work',10); p=page('#a') if ok else None; w=p.js('who()') if p else None
        good=bool(w and w['http'].get('sid')=='u2' and w['ls'].get('token')=='u2'); check(f'kill {i}',good,round((time.time()-t0)*1000))
        if not good:
            say('targets',[(t['type'],t['url'][:80]) for t in targets()]); shot(f'stuck{i}'); m=os.path.join(D,'meow.log'); say('last',re.sub(r'\x1b\[[0-9;]*m','',open(LOG,errors='replace').read()[n:]+(open(m,errors='replace').read() if os.path.exists(m) else ''))[-7000:])
main(f)
