"""Drives a program from outside: real mouse and keyboard, DevTools and screenshots."""
import ctypes, ctypes.wintypes as wt, json, os, subprocess, time, urllib.request
import psutil, websocket
from PIL import ImageGrab
u32 = ctypes.windll.user32
u32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
PORT = 9333
SHOTS = os.environ.get('SHOTS', 'shots'); os.makedirs(SHOTS, exist_ok=True)
DATA = os.path.join(os.environ['LOCALAPPDATA'], 'Meow')
T0 = time.time()
results = []
def say(*a): print(f'[{time.time()-T0:6.1f}]', *a, flush=True)
def check(name, ok, info=''):
    results.append((name, bool(ok))); say('PASS' if ok else 'FAIL', name, info)
def step(name):
    """Runs a part, so that a failure does not hide the parts after it."""
    def run(f):
        try: f()
        except Exception as e: check(name, False, f'{type(e).__name__}: {e}'[:400]); shot('error-' + name.replace(' ', '-'))
    return run
def finish():
    bad = [n for n, ok in results if not ok]; say('failed:', bad or 'nothing'); raise SystemExit(bool(bad))
def wait(f, seconds=20, every=.1):
    end = time.time() + seconds
    while time.time() < end:
        try:
            r = f()
            if r: return r
        except OSError: pass
        time.sleep(every)
    return None
def shot(name): ImageGrab.grab(all_screens=False).save(f'{SHOTS}/{name}.png')

def procs(name='meow.exe'): return [p for p in psutil.process_iter(['name']) if p.info['name'] == name]
def windows(name='meow.exe', visible=True):
    pids = {p.pid for p in procs(name)}; found = []
    def each(h, _):
        pid = wt.DWORD(); u32.GetWindowThreadProcessId(h, ctypes.byref(pid))
        if pid.value in pids and (u32.IsWindowVisible(h) or not visible):
            r = wt.RECT(); u32.GetWindowRect(h, ctypes.byref(r)); t = ctypes.create_unicode_buffer(200); u32.GetWindowTextW(h, t, 200)
            c = ctypes.create_unicode_buffer(99); u32.GetClassNameW(h, c, 99)
            found.append(dict(h=h, x=r.left, y=r.top, w=r.right-r.left, hh=r.bottom-r.top, title=t.value, cls=c.value, owner=u32.GetWindow(h, 4)))
        return True
    u32.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)(each), 0)
    return found
def main_window():
    w = [w for w in windows() if w['cls'].startswith('Chrome_WidgetWin') and not w['owner'] and w['w'] > 300]
    return max(w, key=lambda w: w['w']*w['hh']) if w else None
def click(x, y):
    u32.SetCursorPos(int(x), int(y)); time.sleep(.15)
    u32.mouse_event(2, 0, 0, 0, 0); time.sleep(.05); u32.mouse_event(4, 0, 0, 0, 0); time.sleep(.3)
VK = dict(plus=0xBB, zero=0x30, ctrl=17, shift=16, alt=18, enter=13, tab=9, esc=27, space=32, left=37, right=39)
def key(*names):
    codes = [VK.get(n) or ord(n.upper()) for n in names]
    for c in codes: u32.keybd_event(c, 0, 0, 0)
    for c in reversed(codes): u32.keybd_event(c, 0, 2, 0)
    time.sleep(.3)
def type_text(text):
    for ch in text:
        v = u32.VkKeyScanW(ord(ch)); shift = v >> 8 & 1
        if shift: u32.keybd_event(16, 0, 0, 0)
        u32.keybd_event(v & 255, 0, 0, 0); u32.keybd_event(v & 255, 0, 2, 0)
        if shift: u32.keybd_event(16, 0, 2, 0)
        time.sleep(.02)

def targets(): return json.load(urllib.request.urlopen(f'http://127.0.0.1:{PORT}/json/list', timeout=3))
def find(part, seconds=20):
    t = wait(lambda: next((t for t in targets() if part in t['url']), None), seconds)
    if not t: raise Exception(f'no page with {part}: ' + str([x['url'][:80] for x in targets()]))
    return Page(t)
class Page:
    def __init__(s, t): s.t = t; s.w = websocket.create_connection(t['webSocketDebuggerUrl'], suppress_origin=True, timeout=15); s.n = 0
    def cmd(s, m, **p):
        s.n += 1; s.w.send(json.dumps({'id': s.n, 'method': m, 'params': p}))
        while True:
            r = json.loads(s.w.recv())
            if r.get('id') == s.n:
                if 'error' in r: raise Exception(r['error'])
                return r['result']
    def js(s, e):
        r = s.cmd('Runtime.evaluate', expression=e, awaitPromise=True, returnByValue=True, userGesture=True)
        if 'exceptionDetails' in r: raise Exception('js: ' + json.dumps(r['exceptionDetails'])[:300])
        return r['result'].get('value')
    def press(s, pattern, tag='button,a,[role=button]'):
        """Clicks what is labelled like this inside the page. Returns the label."""
        b = s.js("(()=>{let b=[...document.querySelectorAll(%s)].filter(b=>/%s/i.test((b.innerText||'')+' '+(b.ariaLabel||''))&&b.offsetWidth).pop();if(!b)return null;b.scrollIntoView({block:'center',behavior:'instant'});let q=b.getBoundingClientRect();return [q.x+q.width/2,q.y+q.height/2,b.innerText||b.ariaLabel]})()" % (json.dumps(tag), pattern))
        if b:
            for ty in ('mousePressed', 'mouseReleased'): s.cmd('Input.dispatchMouseEvent', type=ty, x=b[0], y=b[1], button='left', clickCount=1)
        return b and b[2]
def ui(): return find('meow://ui/index')
def ui_click(selector):
    """A real click on a part of the interface."""
    b = ui().js(f"(()=>{{let e=document.querySelector({json.dumps(selector)});if(!e)return null;let q=e.getBoundingClientRect();return [q.x+q.width/2,q.y+q.height/2]}})()")
    if not b: raise Exception('not in the interface: ' + selector)
    p = wt.POINT(0, 0); u32.ClientToScreen(main_window()['h'], ctypes.byref(p)); click(p.x + b[0], p.y + b[1])
def go(address):
    """Types an address into a new tab like a user."""
    key('ctrl', 't'); time.sleep(.6); type_text(address); key('enter')
def pages(): return [t for t in targets() if t['type'] == 'page' and not t['url'].startswith('meow://')]
def start(exe, *args):
    p = subprocess.Popen([exe, f'--remote-debugging-port={PORT}', '--remote-allow-origins=*', *args])
    if not wait(main_window, 40): raise Exception('no window')
    if not wait(targets, 20): raise Exception('no DevTools')
    time.sleep(1); return p
def close(p=None):
    u32.PostMessageW(main_window()['h'], 0x10, 0, 0)
    gone = wait(lambda: not procs(), 20)
    return bool(gone) and (p is None or p.wait(5) == 0)
def log(): return open(os.path.join(DATA, 'meow.log'), encoding='utf-8').read()

def page_window():
    w = [w for w in windows() if w['owner'] and w['cls'].startswith('Chrome_WidgetWin') and w['w'] > 300]
    return max(w, key=lambda w: w['w']*w['hh'])
def real_press(q, pattern, tag='button,a,[role=button]'):
    """Clicks a part of the visible page with the real mouse."""
    b = wait(lambda: q.js("(()=>{let b=[...document.querySelectorAll(%s)].filter(b=>/%s/i.test((b.innerText||'')+' '+(b.ariaLabel||''))&&b.offsetWidth).pop();if(!b)return null;b.scrollIntoView({block:'center',behavior:'instant'});let q=b.getBoundingClientRect();return [q.x+q.width/2,q.y+q.height/2,b.innerText||b.ariaLabel]})()" % (json.dumps(tag), pattern)), 10)
    if b: w = page_window(); click(w['x'] + b[0], w['y'] + b[1])
    return b and b[2]
