"""sett-<acct|none>-<nord|plain>-<de|en>: settings through the real menu while chrome://extensions is open"""
import sys; from helper import *; from watch import *
_,ACCT,NORD,LANG=(NAME.split('-')+['none','plain','en'])[:4]
IDS={'NordPass':'eiaeiblijfjekdanodkjadfinkhbfgcd','NordVPN':'fjoaledfpmneenckfbpdfhkmimnjocfa'}
f_=os.path.join(D,'profiles','profile-1','Meow'); os.makedirs(f_); json.dump({'appearance':{'mode':'dark','language':LANG}},open(f_+'/settings.json','w'))
if WIN:
    import ctypes,ctypes.wintypes as wt,winreg; u32=ctypes.windll.user32; u32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    if NORD=='nord':
        for i in IDS.values():
            k=winreg.CreateKey(winreg.HKEY_CURRENT_USER,r'Software\Google\Chrome\Extensions\\'[:-1]+i); winreg.SetValueEx(k,'update_url',0,winreg.REG_SZ,'https://clients2.google.com/service/update2/crx')
def f():
    a=start(U+'/#a'); a.js("login('u1')"); u=UI(); w=Watch(); go(U+'/#b')
    if NORD=='nord':
        ok=wait(lambda: len((u.state() or {}).get('externalExtensions',[]))>=2,60,.5); say('external',[(e['name'],e['enabled'],e['isQuestion']) for e in u.state()['externalExtensions']])
        if ok: u.send(type='setExtensionEnabled',id=IDS['NordPass'],enabled=True); time.sleep(6); say('external',[(e['name'],e['enabled'],e['isQuestion']) for e in u.state()['externalExtensions']],[t['url'] for t in (u.state())['tabs']])
    def urls(): s=u.state(); return [('*' if t['id']==s['activeTab'] else '')+t['url'].replace(U,'')[:60]+('(z)' if t['asleep'] else '') for t in s['tabs']]
    def ids(x): return [t['id'] for t in u.state()['tabs'] if t['url'].startswith(x)]
    def main():
        r=[]
        def e(h,_):
            p=wt.DWORD(); u32.GetWindowThreadProcessId(h,ctypes.byref(p)); q=wt.RECT(); u32.GetWindowRect(h,ctypes.byref(q))
            if u32.IsWindowVisible(h) and not u32.GetWindow(h,4) and q.right-q.left>300:
                c=ctypes.create_unicode_buffer(80); u32.GetClassNameW(h,c,80)
                if c.value.startswith('Chrome_WidgetWin'): r.append(h)
            return True
        u32.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool,wt.HWND,wt.LPARAM)(e),0); return r[-1]
    def press(p,sel,n=None):
        b=p.js("(e=>{const r=e.getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2,screenX,screenY]})(%s)"%sel)
        if WIN: u32.SetCursorPos(int(b[0]+b[2]),int(b[1]+b[3])); time.sleep(.05); u32.mouse_event(2,0,0,0,0); time.sleep(.04); u32.mouse_event(4,0,0,0,0)
        else:
            for t in ('mousePressed','mouseReleased'): p.cmd('Input.dispatchMouseEvent',type=t,x=b[0],y=b[1],button='left',clickCount=1)
    def menu():
        def ok():
            for t in targets():
                if 'meow://ui/main-menu' in t['url']:
                    try:
                        s=S(t)
                        if s.js("document.querySelectorAll('.meow-main-entry').length")>4: return s
                    except Exception: pass
        return wait(ok,6,.1) or shot('no-menu')
    def choose(n):
        press(u.p,"document.getElementById('main-menu')"); time.sleep(.7); m=menu(); e="[...document.querySelectorAll('.meow-main-entry')].at(%d)"%n; t=m.js(e+'.textContent')
        try: press(m,e)
        except Exception as x: say('press',str(x)[:80])
        return t
    EXT=-5
    def step(n,entry=-1,cmd=None,secs=2.5):
        w.take(); b=urls(); t=u.send(**cmd) if cmd else choose(entry); seen=set(); end=time.time()+secs
        while time.time()<end: seen|={t['url'][:60] for t in targets()}; time.sleep(.02)
        e=[x[1:] for x in w.take() if x[0]=='shown' and 'not visible' not in x and 'inside' not in x]; now=urls(); good=any(x.startswith('*meow://settings') for x in now)
        if entry==-1: check(n,good and not any('chrome://ext' in x for x in set(now)-{y.replace('*','') for y in b}-set(b)-{'*'+y for y in b}),dict(entry=t,before=b,after=now),e)
        else: say(n,dict(entry=t,before=b,after=now),e)
        shot(n.replace(' ','-'))
    def closes(x):
        for i in ids(x): u.send(type='closeTab',id=i)
        time.sleep(.6)
    def first(): u.send(type='activateTab',id=u.tabs()['#a']['id']); time.sleep(.6)
    S_=dict(type='openSettings',place='anywhere')
    if ACCT=='acct': first(); u.acc('add',tab=u.tabs()['#a']['id'],name='Work',first='Home'); check('account',u.settled('#a','Work')); time.sleep(1)
    def vis():
        r=[]
        for t in targets():
            if t['type']=='page' and t['url'].startswith(('chrome://ext','meow://settings','https://site')):
                try: r.append((t['url'][:40],S(t).js('document.visibilityState')))
                except Exception: r.append((t['url'][:40],'?'))
        return [x[0] for x in r if x[1]=='visible']
    def go_(n,e,want):
        w.take(); choose(e); time.sleep(1.5); v=vis(); check(n,v==[want],v,urls(),[x[1:] for x in w.take() if x[0]=='shown' and 'Untitled' in str(x)]); shot(n.replace(' ','-'))
    E,Z='chrome://extensions/','meow://settings/'
    first(); go_('settings 1',-1,Z); go_('extensions 1',EXT,E); go_('settings 2',-1,Z); go_('extensions 2',EXT,E); go_('settings 3',-1,Z); go_('settings 4',-1,Z); go_('extensions 3',EXT,E); go_('extensions 4',EXT,E); go_('settings 5',-1,Z)
    u.send(type='activateTab',id=u.tabs()['#b']['id']); time.sleep(.6); go_('extensions 5',EXT,E); go_('settings 6',-1,Z)
    check('ends',quit_()==0)
main(f)
