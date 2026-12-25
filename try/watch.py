"""Records every top-level window that appears, and who has the focus."""
import os,re,subprocess,threading,time
class Watch:
    def __init__(s):
        s.events=[]
        if os.name=='nt': threading.Thread(target=s.win,daemon=True).start()
        else:
            s.p=subprocess.Popen(['xev','-root','-event','substructure'],stdout=subprocess.PIPE,text=True,bufsize=1); threading.Thread(target=s.x11,daemon=True).start()
        time.sleep(.5)
    def x11(s):
        kind=None
        for l in s.p.stdout:
            if l and not l[0].isspace(): kind=l.split()[0]
            m=re.search(r'window (0x[0-9a-f]+), override',l)
            if m and kind=='MapNotify': s.events.append(('shown',m[1]))
            m=re.search(r'window (0x[0-9a-f]+)',l)
    def win(s):
        import ctypes,ctypes.wintypes as wt
        u=ctypes.windll.user32; T=ctypes.WINFUNCTYPE(None,wt.HANDLE,wt.DWORD,wt.HWND,wt.LONG,wt.LONG,wt.DWORD,wt.DWORD)
        def f(h,e,w,o,c,t,ms):
            if o==0 and w:
                n=ctypes.create_unicode_buffer(80); u.GetClassNameW(w,n,80); x=ctypes.create_unicode_buffer(80); u.GetWindowTextW(w,x,80); r=wt.RECT(); u.GetWindowRect(w,ctypes.byref(r))
                top=u.GetAncestor(w,2)==w
                if e==3: s.events.append(('focus',n.value,x.value))
                elif top or u.IsWindowVisible(w): s.events.append(('shown',n.value,x.value,'top' if top else 'inside','visible' if u.IsWindowVisible(w) else 'not visible',(r.left,r.top,r.right-r.left,r.bottom-r.top)))
        s.f=T(f); u.SetWinEventHook.restype=wt.HANDLE
        for a,b in((3,3),(0x8002,0x8002)): u.SetWinEventHook(a,b,None,s.f,0,0,0)
        m=wt.MSG()
        while u.GetMessageW(ctypes.byref(m),None,0,0)>0: u.DispatchMessageW(ctypes.byref(m))
    def take(s): e,s.events=s.events,[]; return e
def focus():
    if os.name=='nt':
        import ctypes; u=ctypes.windll.user32; w=u.GetForegroundWindow(); t=ctypes.create_unicode_buffer(80); u.GetWindowTextW(w,t,80); return [w,t.value]
    return subprocess.run(['xdotool','getwindowfocus'],capture_output=True,text=True).stdout.strip()
def listed():
    if os.name=='nt':
        import ctypes,ctypes.wintypes as wt; u=ctypes.windll.user32; r=[]
        def f(w,_):
            if u.IsWindowVisible(w) and not u.GetWindow(w,4) and not u.GetWindowLongW(w,-20)&0x80:
                t=ctypes.create_unicode_buffer(80); u.GetWindowTextW(w,t,80); r.append(t.value)
            return True
        u.EnumWindows(ctypes.WINFUNCTYPE(wt.BOOL,wt.HWND,wt.LPARAM)(f),0); return sorted(x for x in r if x)
    return subprocess.run(['xprop','-root','_NET_CLIENT_LIST'],capture_output=True,text=True).stdout.strip()
