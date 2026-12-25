from helper import *
import lab
M=NAME.split('-')[1]; B=f'https://mail.example.test:{SITE}/mail'
def click(p,sel,all_=''):
    r=p.js(f"(()=>{{const e={sel};if(!e)return null;const r=e.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]}})()")
    if not r: say('missing',sel); return
    for ty in ('mousePressed','mouseReleased'): p.cmd('Input.dispatchMouseEvent',type=ty,x=r[0],y=r[1],button='left',clickCount=1); time.sleep(.15)
def move():
    if not WIN: subprocess.run(['xdotool','mousemove','1390','895'],stderr=subprocess.DEVNULL)
def card(name='account-card'): return tab(f'meow://ui/{name}.html',8)
def f():
    a=start(B+'#inbox'); u=UI(); u.p.js("window.meow.send(JSON.stringify({type:'setAppearance',appearance:{mode:'%s',language:'en'}}));1"%M); time.sleep(.6); move()
    names=u.p.js("[...document.querySelectorAll('button')].map(b=>b.id).filter(Boolean)"); say('buttons',names)
    click(u.p,"document.getElementById('website')||document.getElementById('site')||document.querySelector('#address-form button')"); time.sleep(.8); shot('1-website-card'); 
    c=card('website-card'); say(c.js("[...document.querySelectorAll('button')].map(b=>[b.textContent.trim().slice(0,40),b.id])")); click(c,"[...document.querySelectorAll('button')].find(b=>/account/i.test(b.textContent))"); time.sleep(.6); shot('2-add-first-account')
    say([t['url'][:50] for t in targets()]); T_=u.tabs(); A=list(T_.values())[0]['id']; u.send(type='closeMenu'); time.sleep(.3)
    u.acc('add',tab=A,name='Work',first='Personal'); wait(lambda: u.tabs() and [t for t in u.tabs().values() if t['account'] and t['account']['name']=='Work' and not t['account']['paused'] and not t['loading']],10,.1); time.sleep(.6); shot('3-second-account')
    p=[S(t) for t in targets() if t['url'].endswith('#inbox') and t['type']=='page'][0]; p.js(f"window.open('{B}#library');1",userGesture=True); time.sleep(2.5); C=[t['id'] for k,t in u.tabs().items() if k.endswith('#library')][0]
    u.acc('add',tab=C,name='Club'); time.sleep(1.2); go(B+'#calendar'); time.sleep(.6); u.send(type='activateTab',id=C); time.sleep(.6); move(); shot('4-three-accounts')
    click(u.p,"document.getElementById('account')"); time.sleep(.8); shot('5-account-menu'); c=card(); say(c.js("document.body.innerText")); click(c,"document.querySelectorAll('.meow-account-edit')[1]"); time.sleep(.5); shot('6-edit-account'); 
    click(c,"[...document.querySelectorAll('button')].find(b=>/remove/i.test(b.textContent))"); time.sleep(.5); shot('7-remove-account'); u.send(type='closeMenu'); time.sleep(.3)
    H=[t['id'] for k,t in u.tabs().items() if k.endswith('#calendar')][0]; u.send(type='closeTab',id=H); time.sleep(.5); u.send(type='closeTab',id=C); time.sleep(1); move(); time.sleep(.5); shot('8-paused'); say(u.p.js("document.getElementById('paused')?.innerText")); say('elements',u.p.js("[...document.querySelectorAll('#paused *')].map(e=>{const r=e.getBoundingClientRect();return [e.tagName,e.id,r.x,r.y,r.width,r.height]})"))
    click(u.p,"document.getElementById('paused-switch')"); check('the button brings the account back',wait(lambda: [t for t in u.tabs().values() if t['account'] and t['account']['name']=='Work' and not t['account']['paused'] and not t['loading']],8,.1)); time.sleep(.6); shot('9-back')
main(f)
