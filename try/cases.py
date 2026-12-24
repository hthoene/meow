"""cases.py exe: in which cases the list is covered, without and with the fix"""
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
def seen(name, why):
    """Types a letter where the keyboard is and tells how much of the list is in front"""
    type_text('h'); w = wait(floats, 4, .02); time.sleep(.35); w = floats(); o = order(); part = covers(w[0]) if w else -1
    stack = ' > '.join(('LIST' if x['noactivate'] else 'main' if x['what'] == 'main' else 'page' if x['box'][2] > 700 else 'other') + ('' if x['vis'] else '(hidden)') for x in o)
    check(f'{name}: {why}', part == 1, f'covers {part:.2f}  {stack}'); 
    if part != 1: shot(f'{name}-{why.replace(" ", "-").replace(",", "")}')
def leave(): key('esc'); none(); key('esc')
def page_click(): g = page_window(); click(g['x'] + g['w'] // 2, g['y'] + g['hh'] - 60)
def cases(old):
    settings('dark'); os.environ.pop('MEOW_TRY_OLD', None); n = 'old' if old else 'new'
    if old: os.environ['MEOW_TRY_OLD'] = '1'
    p = start(exe, *FLAGS); time.sleep(1.5)
    def case(why, prepare):
        @step(f'{n} {why}')
        def _(): prepare(); seen(n, why); leave(); time.sleep(.2)
    def ctrl_t(pause): key('ctrl', 't'); time.sleep(pause)
    def tab(i): key('ctrl', i); time.sleep(.7); into_field()
    def maximize(): u32.ShowWindow(main_window()['h'], 3); time.sleep(1); into_field()
    def restore(): u32.ShowWindow(main_window()['h'], 9); time.sleep(1); into_field()
    def minimize(): m = main_window()['h']; u32.ShowWindow(m, 6); time.sleep(1); u32.ShowWindow(m, 9); time.sleep(1); into_field()
    def moved(): m = main_window(); u32.SetWindowPos(m['h'], 0, m['x'] + 30, m['y'] + 20, 0, 0, 0x15); time.sleep(.5); into_field()
    def program(): q = subprocess.Popen(['notepad']); time.sleep(3); [x.kill() for x in procs('notepad.exe') + procs('Notepad.exe')]; time.sleep(1); u32.SetForegroundWindow(main_window()['h']); time.sleep(.5); into_field()
    case('right after the start', lambda: into_field())
    case('again without leaving the field', lambda: None)
    case('after a click on the page', lambda: (page_click(), time.sleep(.5), into_field()))
    case('new tab, typed at once', lambda: ctrl_t(.15))
    case('new tab, typed after 1 s', lambda: ctrl_t(1))
    case('website loaded', lambda: (type_text('127.0.0.1:8765/ferries'), key('enter'), time.sleep(1.5), into_field()))
    case('website, after a click on it', lambda: (page_click(), time.sleep(.5), into_field()))
    case('after a switch to another tab', lambda: tab('1'))
    case('and back', lambda: tab('3'))
    case('window moved', moved); case('maximized', maximize); case('restored', restore); case('minimized and back', minimize); case('after another program', program)
    case('list freed after 60 s, then new', lambda: (page_click(), time.sleep(62), into_field()))
    case('new tab after that', lambda: ctrl_t(1))
    [x.kill() for x in procs()]; time.sleep(1.5)
plain = main_window
def second(old):
    """A second window takes the place of the first one in front"""
    global main_window
    settings('dark'); os.environ.pop('MEOW_TRY_OLD', None); n = 'old' if old else 'new'
    if old: os.environ['MEOW_TRY_OLD'] = '1'
    start(exe, *FLAGS); time.sleep(1.5); into_field(); type_text('h'); time.sleep(.8); leave(); first = main_window()['h']; key('ctrl', 'n'); time.sleep(2.5)
    mains = [w['h'] for w in windows() if w['cls'].startswith('Chrome_WidgetWin') and not w['owner'] and w['w'] > 300]; say('windows', mains)
    for h, why in [(next((m for m in mains if m != first), first), 'second window'), (first, 'first window again')]:
        main_window = lambda h=h: next(w for w in windows() if w['h'] == h)
        @step(f'{n} {why}')
        def _(): u32.SetForegroundWindow(h); time.sleep(.8); key('ctrl', 'l'); time.sleep(.5); seen(n, why); leave()
    main_window = plain; [x.kill() for x in procs()]; time.sleep(1.5)
part = os.environ.get('PART', 'cases')
for old in (True, False): (cases if part == 'cases' else second)(old)
bad = [r for r in results if not r[1] and r[0].startswith('new')]; say('FAILED WITH THE FIX' if bad else 'all fine with the fix', bad); raise SystemExit(bool(bad))
