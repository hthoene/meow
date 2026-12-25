from helper import *
def f():
    B='chrome://bookmarks/'; start_=subprocess.Popen; global PROC
    import lab
    lab.PROC=subprocess.Popen([EXE,*flags(),f'--remote-debugging-port={P}','--remote-allow-origins=*','https://site.test/x'],env=env(),stdout=open(LOG,'a'),stderr=subprocess.STDOUT)
    keys=__import__('watch')
    find('meow://ui',30); time.sleep(1.5); u=UI()
    def vis():
        r=[]
        for t in targets():
            if t['type']=='page' and not t['url'].startswith('meow://ui'):
                try: r.append((t['url'][:40],S(t).js('document.visibilityState')))
                except Exception as e: r.append((t['url'][:40],'?'))
        s=u.state(); return r,[('*' if x['id']==s['activeTab'] else '')+x['url'][:40] for x in s['tabs']]
    say('start',*vis())
    for i in range(2):
        u.send(type='chooseMainMenuEntry',entry='extensions'); time.sleep(1.2); say('ext',*vis()); shot(f'round{i}-extensions'); u.send(type='openSettings'); time.sleep(1.2); say('settings',*vis()); shot(f'round{i}-settings')
    def press():
        if WIN:
            import ctypes; k=ctypes.windll.user32.keybd_event
            for c in (17,16,79): k(c,0,0,0)
            for c in (79,16,17): k(c,0,2,0)
        else: subprocess.run(['xdotool','key','ctrl+shift+o'])
    def seen(n,want):
        time.sleep(1.2); v,t=vis(); front=[x[0] for x in v if x[1]=='visible']; check(n,front==[want] and '*'+want in t and len([x for x in v if x[0]==want])==1,v,t); shot(n)
    for i in range(3):
        press(); seen(f'bookmarks {i}',B); u.send(type='openSettings'); seen(f'settings {i}','meow://settings/')
        if i==1: u.send(type='chooseMainMenuEntry',entry='extensions'); seen('extensions','chrome://extensions/')
    check('ends',True)
main(f)
