from helper import *
import lab
SHOP=f'https://shop.test:{SITE}'
LINK=f"const l=document.createElement('a');l.href='{SHOP}/#shop';l.target='_blank';l.rel='noopener';document.body.append(l);l.click();1"
def f():
    a=start(U+'/#a'); u=UI()
    for acc in (0,1):
        A=u.tabs()['#a']['id']; u.send(type='activateTab',id=A)
        if acc: u.acc('add',tab=A,name='Work',first='Home'); u.settled('#a','Work'); a=page('#a')
        a.js("window.open('/#c');1",userGesture=True); time.sleep(2.5); c=page('#c'); say('c',u.tabs().keys().__repr__()); u.p.js('T=[];1'); c.js(LINK,userGesture=True); time.sleep(3)
        say([(m['type'],str(m)[:160]) for m in u.p.js('T')]); say([(t['type'],t['url'][:60]) for t in targets()],{k:v['id'] for k,v in u.tabs().items()})
        for k,v in u.tabs().items():
            if k!='#a': u.send(type='closeTab',id=v['id'])
        time.sleep(1); say([(t['type'],t['url'][:60]) for t in targets()],{k:v['id'] for k,v in u.tabs().items()})
main(f)
