from lab import *
SHOP=U.replace('site.test','shop.test'); IDP=U.replace('site.test','idp.test')
def f():
    a=start(U+'/#main'); a.js("login('u1')"); s=Side()
    x=go(U+'/start#acct=side','idp.test'); say('sent to',x.js('location.href')); x.js(f"location.href='/authlogin?u=u2&back={U}/cb'"); time.sleep(1); check('signed in through the other website',x.js('who()')['http'].get('sid')=='u2',x.js('location.href'))
    y=go(SHOP+'/start#acct=side','shop.test'); time.sleep(.5); check('second website is signed in with the same identity at once',y.js('who()')['http'].get('sid')=='u2',y.js('location.href'))
    y.js("login('u7')"); x.js("login('u2')"); check('two websites with an account each',tagged(x.js('who()'))=={'u2'} and tagged(y.js('who()'))=={'u7'},x.js('who()'),y.js('who()'))
    x2=x.id; close([x2]); d=s.save('site.test',[U]); check('taken out',s.clear('site.test',[U],[f'https://widget.test:{SITE}/^0https://site.test'])); check('other website keeps its account',tagged(y.js('who()'))=={'u7'},y.js('who()'))
    idp=s.cookies('idp.test'); say('identity left behind',[c['name']+'='+c['value'] for c in idp]); z=go(U+'/start#acct=side','site.test'); time.sleep(.5); say('new account signs in at once as',z.js('who()')['http'].get('sid'))
    close([z.id]); s.clear('site.test',[U],[]); comp=s.save('idp.test',[IDP]); check('identity taken out',s.clear('idp.test',[IDP],[])); z=go(U+'/start#acct=side','idp.test'); check('new account is asked',z.js('document.title')=='IdP',z.js('location.href')); close([z.id])
    s.put(comp); s.put(d); z=go(U+'/start#acct=side','site.test'); time.sleep(.5); check('identity back with its account',z.js('who()')['http'].get('sid')=='u2')
    emb="new Promise(y=>{const f=document.createElement('iframe');f.src='"+IDP+"/widget';f.onload=()=>{addEventListener('message',e=>{if(e.source===f.contentWindow)y(e.data)});f.contentWindow.postMessage({t:'who'},'*')};document.body.append(f)})"
    m=go(IDP+f'/authlogin?u=u1&back={U}/cb#first','#first'); time.sleep(.6); say('embedded identity: first storage',m.js(emb)); say('embedded identity: second storage',z.js(emb))
    p=z.js(f"(()=>{{const w=open('{IDP}/auth?back={U}/cb','p','width=400,height=300');return !!w}})()",userGesture=True); time.sleep(1.5); say('popup',p,[t['url'][:60] for t in targets() if t['type']=='page']); check('alive',alive())
main(f)
