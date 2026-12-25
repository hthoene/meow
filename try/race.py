from helper import *
import lab, random
# changes the account while a page arrives; nothing was started, so no question may appear
def f():
    random.seed(4)
    a=start(U+'/#a'); a.js("login('u1')"); dev(); u=UI(); A=u.tabs()['#a']['id']; u.send(type='activateTab',id=A); u.acc('add',tab=A,name='Work',first='Home'); u.settled('#a','Work'); u.acc('add',tab=A,name='Club'); u.settled('#a','Club')
    names={2:'Work',3:'Club'}; now=3; slow=asked=0; worst=0; kind=NAME.split('-')[-1]
    for i in range(int(os.environ.get('N','30'))):
        if kind=='frames': page('#a').js("(()=>{let n=0;const t=setInterval(()=>{const f=document.createElement('iframe');f.src='/#f'+n;document.body.append(f);if(n>2)document.querySelector('iframe').remove();if(++n>60)clearInterval(t)},8)})();1")
        else: u.send(type='reload',id=A)
        time.sleep(random.uniform(0,.12)); now=5-now; t0=time.time(); u.acc('use',tab=A,account=now)
        def done():
            t=[x for x in (u.state() or {}).get('tabs',[]) if x['id']==A][0]; return ('asked',t['question']['id']) if t.get('question') else ('ok',0) if t['account'] and t['account']['name']==names[now] and not t['account']['paused'] and not t['loading'] else None
        r=wait(done,12,.02); ms=(time.time()-t0)*1000; worst=max(worst,ms)
        if not r or r[0]=='asked':
            asked+=1
            if r: u.send(type='showQuestion',id=r[1],place=dict(x=0,y=0,width=200,height=100),focus=False); time.sleep(.8); u.send(type='answerQuestion',id=r[1],answer=dict(type='accept')); u.settled('#a',names[now])
    check(f'{kind}: no question',asked==0,dict(asked=asked,worst=round(worst)))
    # what was really started still counts
    p=page('#a'); p.js("document.body.insertAdjacentHTML('beforeend','<textarea id=x></textarea>');x.focus();1"); p.cmd('Input.insertText',text='draft'); time.sleep(.2); u.acc('use',tab=A,account=5-now); check('still asks about a draft',wait(lambda: [x for x in u.state()['tabs'] if x['id']==A][0].get('question'),6,.1))
main(f)
