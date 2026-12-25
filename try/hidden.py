from helper import *
from watch import *
def f():
    a=start(U+'/#a'); a.js("login('u1')"); u=UI(); A=u.tabs()['#a']['id']; go(U+'/#b'); u.settled('#b','x',.1); u.send(type='activateTab',id=A); time.sleep(1); w=Watch(); bar=listed()
    u.acc('add',tab=A,name='Work',first='Home'); check('added',u.settled('#a','Work')); time.sleep(1.5); one=w.take(); u.acc('add',tab=A,name='Club'); check('added',u.settled('#a','Club')); time.sleep(1.5); two=w.take(); say('with the hidden window',one); say('without',two); k=lambda e: sorted(x[1] if WIN else '' for x in e if x[0]=='shown' and 'inside' not in x and 'not visible' not in x)
    check('no other window appears',len(k(one))<=len(k(two)),k(one),k(two)); check('task bar stays',listed()==bar if WIN else True,bar,listed()); shot('hidden'); check('ends',quit_()==0)
main(f)
