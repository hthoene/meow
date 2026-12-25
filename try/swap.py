from lab import *
import random
SITE_='site.test'; O=[U,U.replace('//site','//sub.site')]; KEYS=[f'https://widget.test:{SITE}/^0https://site.test']
CUT='nocut' not in NAME
def leave(side):
    """All pages of the website go first."""
    ids=[t['id'] for t in targets() if 'acct=side' in t['url'] and 'site.test' in t['url']]
    assert close(ids),'tabs stay'
    if CUT: n=log().count('TRY cut'); go(U+'/#acct-cut'); wait(lambda: log().count('TRY cut')>n); close([t['id'] for t in targets() if 'acct-cut' in t['url']])
def f():
    a=start(U+'/#main'); a.js("login('u1')"); s=Side(); saved={}; times=[]
    for u in ('u2','u3'):
        t=go(U+'/#acct=side'); t.js(f"login('{u}')"); q=go(O[1]+'/#acct=side'); q.js(f"localStorage.sub='{u}'"); time.sleep(.3); say(u,t.js('who()')); leave(s); saved[u]=s.save(SITE_,O); check('nothing left of '+u,s.clear(SITE_,O,KEYS))
    say('size',len(json.dumps(saved['u2'])),'lost',[x['lost'] for x in saved['u2']['origins'].values()]); now=None; e=go(U+'/empty#acct=side'); w=e.js('who()'); check('new account finds nothing',not tagged(w),w); close([e.id])
    for i in range(6):
        u=('u2','u3')[i%2]; t0=time.time(); r=s.put(saved[u]); t1=time.time(); t=go(U+'/#acct=side'); t2=go(O[1]+'/#acct=side'); w=t.js('who()'); w2=t2.js('who()'); g=tagged(w)|tagged(w2)
        check(f'{i} only {u}',g=={u} and r==['ok','ok'],w if g!={u} else '',w2 if g!={u} else '',r if r!=['ok','ok'] else ''); 
        if i==0: check('signed in as before',w['http'].get('sid')==u and w['ls'].get('token')==u and w['idb']==u and w['richOk'] and w['widget']['http'].get('chips')==u and w2['ls'].get('sub')==u,w); check('subdomain cookie',w2['http'].get('dom')==u and 'sid' not in w2['http'],w2['http']); say('key',w['key'],'cache',w['cache'],'sw',w['sw'],'widget',w['widget'])
        t.js(f"busy('{u}')"); t2.js(f"busy('{u}')"); time.sleep(random.random()*.4); t3=time.time(); leave(s); t4=time.time(); saved[u]=s.save(SITE_,O); t5=time.time(); ok=s.clear(SITE_,O,KEYS); t6=time.time(); times.append([round((y-x)*1000) for x,y in((t3,t4),(t4,t5),(t5,t6),(t0,t1))])
        check(f'{i} saved whole and empty',ok and tagged(saved[u]['cookies'])>={u} and not {x for x in re.findall(r'\bu[0-9]\b',json.dumps(saved[u]))}-{u})
    time.sleep(2.2); say('requests that outlive their page',len(LATE),sorted(set(LATE))); late=s.cookies(SITE_); check('nothing arrives later',not late,late); check('first account untouched',tagged(a.js('who()'))=={'u1'}); say('ms close, save, clear, put',times); check('alive',alive())
main(f)
