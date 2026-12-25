from lab import *
import random
SITE_='site.test'; O=[U]; KEYS=[f'https://widget.test:{SITE}/^0https://site.test']; F=os.path.join(W,'saved'); os.makedirs(F)
def write(u,d):
    p=f'{F}/{u}'; h=open(p+'.tmp','w'); h.write(json.dumps(d)); h.flush(); os.fsync(h.fileno()); h.close(); os.replace(p+'.tmp',p)
def read(u): return json.load(open(f'{F}/{u}'))
def f():
    start(U+'/#main'); s=Side()
    for u in ('u2','u3'):
        t=go(U+'/#acct=side'); t.js(f"login('{u}')"); close([t.id]); write(u,s.save(SITE_,O)); s.clear(SITE_,O,KEYS)
    s.put(read('u2')); stages=[]
    for i in range(5):
        now,to=('u2','u3') if i%2==0 else ('u3','u2'); t=go(U+'/#acct=side'); t.js(f"busy('{now}')"); at=[0]
        def swap():
            try:
                close([t.id]); at[0]=1; d=s.save(SITE_,O); at[0]=2; write(now,d); at[0]=3; s.clear(SITE_,O,KEYS); at[0]=4; s.put(read(to)); at[0]=5; go(U+'/#acct=side'); at[0]=6
            except Exception: pass
        th=threading.Thread(target=swap); th.start(); want=[1,2,3,4,5][i]; wait(lambda: at[0]>=want,8,.001); time.sleep(random.random()*.03); kill(); stages.append(at[0]); th.join(25)
        if not WIN: subprocess.run(['pkill','-9','-f',D])
        time.sleep(.6); start(U+f'/#main{i}'); s=Side(); e=go(U+'/e#acct=side'); check(f'{i} nothing readable left after the kill at {stages[-1]}',not tagged(e.js('who()'))); close([e.id])
        for u in (now,to):
            r=s.put(read(u)); t=go(U+'/#acct=side'); w=t.js('who()'); check(f'{i} {u} signed in and alone',tagged(w)=={u} and w['http'].get('sid')==u and w['ls'].get('token')==u and w['richOk'],w if tagged(w)!={u} else '',r); close([t.id]); s.clear(SITE_,O,KEYS)
        s.put(read(to))
    say('stages',stages)
main(f)
