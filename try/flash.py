from lab import *
from watch import *
HOW=NAME.split('-')[1]
def f():
    a=start(U+'/#main',MEOW_TRY_HIDE=HOW); a.js("login('u1')"); a.js("ext('signin')"); incog(); go('chrome://bookmarks','chrome://bookmarks'); time.sleep(1); a.cmd('Page.reload'); time.sleep(1.5); r0=ram()
    w=Watch(); go(U+'/#probe'); time.sleep(.6); control=w.take(); say('control: a new tab of Meow shows',control[:6]); before,bar=focus(),listed()
    s=Side(); time.sleep(1.2); shown=w.take(); say('second storage in ms',s.ms,shown); time.sleep(1.5); say('MB, processes before and after (with one more tab)',r0,ram())
    hidden=not [e for e in shown if e[0]=='shown' and 'inside' not in e] if WIN else not shown
    if HOW=='none': check('watcher sees the window of Chrome',not hidden)
    else:
        check('nothing appears',hidden,shown); check('focus stays',focus()==before,before,focus()); check('task bar stays',listed()==bar,bar,listed())
    if HOW=='none': return
    b=go(U+'/#acct=side'); b.js("login('u2')"); b2=go(U+'/two#acct=side'); b.cmd('Page.reload'); time.sleep(1); x,y,z=a.js('who()'),b.js('who()'),b2.js('who()')
    check('two accounts at once',tagged(x)=={'u1'} and tagged(y)=={'u2'} and tagged(z)=={'u2'},x,y); say(y)
    e=b.js("ext('who')"); say('extension',e); m=a.js("ext('who')")
    check('same extension, signed in, tab functions',isinstance(e,dict) and isinstance(m,dict) and e['token'] and e['token']==m['token'] and e['born']==m['born'] and e['get'] is True and e['send']=='pong' and e['frame'] is True,m)
    r=b.js("ext('renew')"); check('renewed for both',r==m2['token'] if (m2:=a.js("ext('who')")) and isinstance(m2,dict) else False)
    names=[]; b.cmd('Page.reload'); time.sleep(.8); b.w.settimeout(1.5); b.n+=1; b.w.send(json.dumps(dict(id=b.n,method='Runtime.enable')))
    try:
        while True:
            q=json.loads(b.w.recv())
            if q.get('method')=='Runtime.executionContextCreated': names.append(q['params']['context']['name'])
    except Exception: pass
    check('scripts of modules run there','meow:ad-blocking' in names,names)
    if WIN:
        from PIL import ImageGrab; ImageGrab.grab().save(SHOTS+'/tabs.png')
    else: subprocess.run(['import','-window','root',SHOTS+'/tabs.png'])
    check('tabs close',close([b.id,b2.id])); time.sleep(3); b=go(U+'/3#acct=side'); check('storage stays without tabs',tagged(b.js('who()'))=={'u2'})
    s.b.js("chrome.windows.getAll().then(()=>1)"); close([s.a.id]); time.sleep(2); check('its window closed by someone else',alive() and 'is gone' in log())
    s=Side(); c=go(U+'/4#acct=side'); check('tab kept the storage',tagged(c.js('who()'))=={'u2'}); go(U+'/#acct-end','#acct-end'); close([b.id,c.id]); time.sleep(2.5); check('alive after the end',alive())
    for i in range(4):
        s=Side(); c=go(U+f'/r{i}#acct=side'); q=c.js('who()'); check(f'round {i}: new and empty',not tagged(q),q); c.js(f"login('u{i+5}')")
        go(U+f'/{i}#acct-end',f'/{i}#acct-end')
        if i%2: time.sleep(.5)
        close([c.id]); time.sleep(.3 if i<2 else 2)
    check('alive after rounds',alive()); w.take(); s=Side(); go(U+'/last#acct=side'); code=quit_(); protection(); check('ends by itself',code==0,code)
main(f)
