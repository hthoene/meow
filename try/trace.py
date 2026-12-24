"""fuzz.py exe: random use until the page covers the list, tells what happened before"""
import sys, threading, http.server; from win import *; from PIL import Image
exe, scale = sys.argv[1], 100; K = scale / 100
# DPI of the system, without a new login
def set_dpi():
    n, m = ctypes.c_uint32(), ctypes.c_uint32(); u32.GetDisplayConfigBufferSizes(2, ctypes.byref(n), ctypes.byref(m)); p, q = (ctypes.c_byte * (72 * n.value))(), (ctypes.c_byte * (64 * m.value))()
    say('query', u32.QueryDisplayConfig(2, ctypes.byref(n), p, ctypes.byref(m), q, None)); import struct; lo, hi, sid = struct.unpack_from('<IiI', bytes(p), 0)
    g = ctypes.create_string_buffer(struct.pack('<iIIiIiii', -3, 32, lo, hi, sid, 0, 0, 0), 32); say('get', u32.DisplayConfigGetDeviceInfo(g), struct.unpack_from('<iii', g.raw, 20))
    lowest = struct.unpack_from('<i', g.raw, 20)[0]; steps = [100, 125, 150, 175, 200]; s = ctypes.create_string_buffer(struct.pack('<iIIiIi', -4, 24, lo, hi, sid, steps.index(scale) + lowest), 24); say('set', u32.DisplayConfigSetDeviceInfo(s)); time.sleep(3)
if scale != 100:
    try: set_dpi()
    except Exception as e: say('dpi', repr(e))
say('dpi of the system', u32.GetDpiForSystem()); 
hdc = u32.MonitorFromPoint(wt.POINT(1, 1), 1); a, b = ctypes.c_uint(), ctypes.c_uint(); ctypes.windll.shcore.GetDpiForMonitor(ctypes.c_void_p(hdc), 0, ctypes.byref(a), ctypes.byref(b)); say('dpi of the screen', a.value)
FLAGS = [] if a.value == 96 * K else [f'--force-device-scale-factor={K}']; say('flags', FLAGS)
PAGES = {'/ferries': 'Harbor ferries: timetable', '/lights': 'Harbor lights at night', '/walks': 'Ten walks around the old harbor', '/map': 'Map of the harbor'}
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        b = f'<!doctype html><title>{PAGES.get(s.path, "Harbor")}</title><body style="background:#cfe3d4;color:#123;font:20px sans-serif;margin:40px"><h1>{PAGES.get(s.path, "Harbor")}</h1>{"<p>Boats leave every twenty minutes from the north pier.</p>" * 12}'.encode()
        s.send_response(200); s.send_header('Content-Type', 'text/html'); s.send_header('Content-Length', str(len(b))); s.end_headers(); s.wfile.write(b)
    def log_message(*a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1', 8765), H).serve_forever, daemon=True).start(); U = 'http://127.0.0.1:8765'
def order():
    """All windows of Meow from front to back, with hidden ones"""
    main = main_window()['h']; page = page_window()['h'] if [w for w in windows() if w['owner'] and w['w'] > 300] else 0
    return [dict(h=w['h'], what='main' if w['h'] == main else 'owned' if w['owner'] == main else w['cls'][:20], vis=bool(u32.IsWindowVisible(w['h'])), box=(w['x'], w['y'], w['w'], w['hh']), noactivate=bool(u32.GetWindowLongW(w['h'], -20) & 0x08000000), topmost=bool(u32.GetWindowLongW(w['h'], -20) & 8)) for w in windows(visible=False) if w['cls'].startswith('Chrome_WidgetWin') and (w['owner'] == main or w['h'] == main)]
def floats(): return [w for w in order() if w['noactivate'] and w['vis']]
def grab(w): x, y, a, b = w['box']; return ImageGrab.grab((x, y, x + a, y + b)).convert('RGB')
def covers(w):
    """The part of its pixels that belongs to it: asks the system what is at each point"""
    x, y, a, b = w['box']; u32.WindowFromPoint.restype = ctypes.c_void_p; u32.WindowFromPoint.argtypes = [wt.POINT]; u32.GetAncestor.restype = ctypes.c_void_p; u32.GetAncestor.argtypes = [ctypes.c_void_p, ctypes.c_uint]
    pts = [(x + a * i // 20, y + b * j // 20) for i in range(1, 20) for j in range(1, 20)]; return sum(u32.GetAncestor(u32.WindowFromPoint(wt.POINT(*q)), 2) == w['h'] for q in pts) / len(pts)
def field():
    b = ui().js("(r=>[r.x,r.y,r.width,r.height])(document.getElementById('address-form').getBoundingClientRect())"); p = wt.POINT(0, 0); u32.ClientToScreen(main_window()['h'], ctypes.byref(p)); k = ui().js('devicePixelRatio'); return [round(p.x + b[0]*k), round(p.y + b[1]*k), round(b[2]*k), round(b[3]*k)]
def into_field(): x, y, a, b = field(); click(x + a // 3, y + b // 2)
def none(): return wait(lambda: not floats(), 3)
def one(): return wait(lambda: floats(), 5)
def settings(mode):
    d = os.path.join(os.environ['RUNNER_TEMP'], f'data-{mode}-{time.time():.0f}'); f = d + '/profiles/profile-1/Meow'; os.makedirs(f); open(f + '/settings.json', 'w').write(json.dumps({'appearance': {'mode': mode, 'language': 'en'}, 'search': {'suggests': False}})); os.environ['MEOW_DATA'] = d

def raw_type(t): type_text(t)

import random
def page_click(): g = page_window(); click(g['x'] + g['w'] // 2, g['y'] + g['hh'] - 60)
seed = 1; R = random.Random(seed); END = time.time() + float(os.environ.get('MINUTES', '6')) * 60; past = []; bad = {}; count = 0
def stack(): return ' > '.join(('LIST' if x['noactivate'] else 'main' if x['what'] == 'main' else 'page' if x['box'][2] > 700 else 'other%dx%d' % x['box'][2:]) + ('' if x['vis'] else '-') for x in order()) if main_window() else 'none'
def fg():
    h = u32.GetForegroundWindow(); return next((('main' if x['what'] == 'main' else 'list' if x['noactivate'] else 'page') for x in order() if x['h'] == h), 'foreign')
def corner(sel, last=False):
    b = ui().js("(e=>{let r=e.getBoundingClientRect();return [r.x+r.width/3,r.y+r.height/2]})([...document.querySelectorAll(%s)].at(%d))" % (json.dumps(sel), -1 if last else 0)); k = ui().js('devicePixelRatio'); c = wt.POINT(0, 0); u32.ClientToScreen(main_window()['h'], ctypes.byref(c)); return c.x + b[0]*k, c.y + b[1]*k
def quick(x, y): u32.SetCursorPos(int(x), int(y)); time.sleep(.03); u32.mouse_event(2, 0, 0, 0, 0); time.sleep(.02); u32.mouse_event(4, 0, 0, 0, 0)
def tap(*names):
    c = [VK.get(n) or ord(n.upper()) for n in names]
    for k in c: u32.keybd_event(k, 0, 0, 0)
    for k in reversed(c): u32.keybd_event(k, 0, 2, 0)
other = subprocess.Popen(['notepad']); time.sleep(3)
def note(): return next((w for w in windows('Notepad.exe') + windows('notepad.exe') if w['w'] > 200), None)
def go_away():
    n = note()
    if n: u32.SetWindowPos(n['h'], 0, 1500, 700, 400, 300, 0x14); quick(1700, 950)
A = {
 'click field': lambda: quick(*[int(v) for v in (lambda f: (f[0] + f[2] / 3, f[1] + f[3] / 2))(field())]),
 'ctrl+t': lambda: tap('ctrl', 't'), 'plus': lambda: quick(*corner('#new-tab')), 'ctrl+l': lambda: tap('ctrl', 'l'), 'click page': page_click, 'esc': lambda: tap('esc'),
 'ctrl+tab': lambda: tap('ctrl', 'tab'), 'click tab': lambda: quick(*corner('.meow-tab', R.random() < .5)), 'ctrl+w': lambda: len(targets()) > 4 and tap('ctrl', 'w'), 'website': lambda: (tap('ctrl', 'l'), time.sleep(.2), type_text('127.0.0.1:8765/ferries'), tap('enter')),
 'other program': go_away, 'maximize': lambda: u32.ShowWindow(main_window()['h'], 3), 'restore': lambda: u32.ShowWindow(main_window()['h'], 9), 'menu': lambda: quick(*corner('#main-menu')), 'find': lambda: tap('ctrl', 'f'),
}
W = dict(zip(A, [9, 7, 6, 4, 5, 3, 3, 4, 2, 3, 4, 1, 1, 2, 1]))
def do(name): 
    was = fg() if main_window() else '?'
    try: A[name]()
    except Exception as e: past.append(f'{name}!{type(e).__name__}'); return
    p = R.choice([.02, .08, .2, .3, .6, 1.2]); past.append(f'{name}({was}) {p}'); time.sleep(p)
def look(when):
    global count
    f = [w for w in floats() if not w['topmost'] and w['box'][2] > 300 and w['box'][3] < 600]
    if not f: return None
    count += 1; c = covers(f[0])
    if c < .9:
        time.sleep(.4); f = [w for w in floats() if not w['topmost'] and w['box'][2] > 300]; c2 = covers(f[0]) if f else -1
        if 0 <= c2 < .9:
            n = len(bad.setdefault(past[-3] if len(past) > 2 else '', [])); bad[past[-3] if len(past) > 2 else ''].append(1); say(f'COVERED {c2:.2f} {when} fg={fg()} | {stack()} | ' + ' ; '.join(past[-9:]))
            if n < 1 and len(bad) < 9: shot(f'covered-{len(bad)}')
    return c

import itertools
def snapped(): v = wt.BOOL(); u32.SystemParametersInfoW(0x82, 0, ctypes.byref(v), 0); return v.value
def st(what):
    lists = [w for w in windows(visible=False) if u32.GetWindowLongW(w['h'], -20) & 0x08000000 and w['cls'].startswith('Chrome_WidgetWin')]
    say(f'{what:28}', fg(), '|', stack(), '|', [('arranged', u32.IsWindowArranged(w['h']), 'zoomed', u32.IsZoomed(w['h']), hex(u32.GetWindowLongW(w['h'], -16) & 0xffffffff), hex(u32.GetWindowLongW(w['h'], -20) & 0xffffffff), (w['x'], w['y'], w['w'], w['hh'])) for w in lists])
def flow(names):
    settings('dark'); start(exe); time.sleep(1.5); say('--- ' + ', '.join(names)); st('start')
    for n in names:
        if n == 'type': type_text('s'); time.sleep(.6)
        elif n == 'wait': time.sleep(1)
        else:
            try: A[n]()
            except Exception as e: say(repr(e)[:200])
            time.sleep(.7)
        st(n)
    [x.kill() for x in procs()]; time.sleep(1)
A['win+left'] = lambda: tap2(0x5B, 37); A['win+up'] = lambda: tap2(0x5B, 38)
def tap2(*c):
    for k in c: u32.keybd_event(k, 0, 1 if k != 0x5B else 0, 0); time.sleep(.05)
    for k in reversed(c): u32.keybd_event(k, 0, 3 if k != 0x5B else 2, 0)
    time.sleep(.8); tap('esc')
F = ['click field', 'type', 'esc', 'click page', 'click field', 'type', 'esc', 'esc', 'ctrl+t', 'type', 'plus', 'type', 'other program', 'click field', 'type', 'ctrl+tab', 'ctrl+l', 'type', 'maximize', 'click page', 'click field', 'type', 'restore', 'click page', 'win+left', 'click page', 'click field', 'type']
def fast(seconds=.5):
    """The order of the visible and hidden windows as fast as possible, only changes"""
    main = main_window()['h']; known = {}; out = []; last = None; t0 = time.perf_counter()
    def kind(h):
        if h not in known:
            known[h] = None; c = ctypes.create_unicode_buffer(99); u32.GetClassNameW(h, c, 99); r = wt.RECT(); u32.GetWindowRect(h, ctypes.byref(r))
            if h == main: known[h] = 'main'
            elif c.value.startswith('Chrome_WidgetWin') and u32.GetWindow(h, 4) == main: known[h] = 'LIST' if u32.GetWindowLongW(h, -20) & 0x08000000 else 'page'
        return known[h]
    while time.perf_counter() - t0 < seconds:
        o = []
        def each(h, _):
            k = kind(h)
            if k: o.append(k + ('' if u32.IsWindowVisible(h) else '-'))
            return k != 'main'
        u32.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)(each), 0); r = wt.RECT(); L = next((h for h, k in known.items() if k == 'LIST'), 0); u32.GetWindowRect(L, ctypes.byref(r)); now = ('>'.join(o), r.left, r.top, r.bottom - r.top)
        if now != last: out.append((round((time.perf_counter() - t0) * 1000, 1), now)); last = now
    return out
import frida
JS = """
const u = Process.getModuleByName('user32.dll'); const text = u.getExportByName('GetClassNameW'); const cls = new NativeFunction(text, 'int', ['pointer', 'pointer', 'int']);
const name = h => { if (h.isNull()) return '0'; const b = Memory.alloc(200); cls(h, b, 99); return h.toString() + ':' + b.readUtf16String().slice(0, 26); };
let t0 = Date.now(); rpc.exports = { start() { t0 = Date.now(); return 1; } };
const hook = (n, show) => { try { Interceptor.attach(u.getExportByName(n), { onEnter(a) { const from = Thread.backtrace(this.context, Backtracer.FUZZY).slice(0, 7).map(p => { const m = Process.findModuleByAddress(p); return m ? m.name + '+' + p.sub(m.base) : '' + p; }); send([Date.now() - t0, Process.getCurrentThreadId(), n, show(a), from.join(' ')]); } }); } catch (e) { send(['hook', n, '' + e]); } };
hook('SetWindowPos', a => [name(a[0]), 'after ' + name(a[1]), a[2].toInt32(), a[3].toInt32(), a[4].toInt32(), a[5].toInt32(), 'flags ' + a[6]].join(' '));
hook('ShowWindow', a => name(a[0]) + ' cmd ' + a[1].toInt32());
for (const n of ['SetForegroundWindow', 'BringWindowToTop', 'SetActiveWindow', 'SetFocus']) hook(n, a => name(a[0]));
hook('SetParent', a => name(a[0]) + ' to ' + name(a[1])); hook('SetWindowLongPtrW', a => name(a[0]) + ' ' + a[1].toInt32() + ' ' + a[2]); hook('DeferWindowPos', a => name(a[1]) + ' after ' + name(a[2])); hook('MoveWindow', a => name(a[0]));
"""
settings('dark'); p = start(exe); time.sleep(3); into_field(); type_text('s'); time.sleep(.6); tap('esc'); time.sleep(.3); tap('esc'); page_click(); time.sleep(.4); into_field()
u32.GetWindowThreadProcessId.restype = ctypes.c_ulong; pid = wt.DWORD(); u32.GetWindowThreadProcessId(main_window()['h'], ctypes.byref(pid)); got = []
s = frida.attach(pid.value); sc = s.create_script(JS); sc.on('message', lambda m, d: got.append(m.get('payload', m))); sc.load(); time.sleep(1); got.clear(); st('before'); say([(hex(w['h']), w['cls'], w['owner']) for w in windows(visible=False)])
for n in range(2):
    got.clear(); sc.exports_sync.start(); u32.keybd_event(65, 0, 0, 0); u32.keybd_event(65, 0, 2, 0); say('FAST', fast(.6)); st('after')
    for g in list(got): say('CALL', g)
    tap('esc'); time.sleep(.4); tap('esc'); page_click(); time.sleep(.4); into_field(); st('page was active')
[x.kill() for x in procs()]
