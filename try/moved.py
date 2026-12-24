"""moved.py exe scale: a tab that was dragged out into its own window, as with the user"""
import sys, threading, http.server; from win import *; from PIL import Image
exe, scale = sys.argv[1], int(sys.argv[2]); K = scale / 100
# DPI of the system, without a new login
def set_dpi():
    n, m = ctypes.c_uint32(), ctypes.c_uint32(); u32.GetDisplayConfigBufferSizes(2, ctypes.byref(n), ctypes.byref(m)); p, q = (ctypes.c_byte * (72 * n.value))(), (ctypes.c_byte * (64 * m.value))()
    say('query', u32.QueryDisplayConfig(2, ctypes.byref(n), p, ctypes.byref(m), q, None)); import struct; lo, hi, sid = struct.unpack_from('<IiI', bytes(p), 0)
    g = ctypes.create_string_buffer(struct.pack('<iIIiIiii', -3, 32, lo, hi, sid, 0, 0, 0), 32); say('get', u32.DisplayConfigGetDeviceInfo(g), struct.unpack_from('<iii', g.raw, 20))
    lowest = struct.unpack_from('<i', g.raw, 20)[0]; steps = [100, 125, 150, 175, 200, 225, 250]; s = ctypes.create_string_buffer(struct.pack('<iIIiIi', -4, 24, lo, hi, sid, steps.index(scale) + lowest), 24); say('set', u32.DisplayConfigSetDeviceInfo(s)); time.sleep(3)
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
def floats(): return [w for w in order() if w['noactivate'] and w['vis'] and not w['topmost']]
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

def spot():
    b = ui().js("(r=>[r.x+r.width/3,r.y+r.height/2])([...document.querySelectorAll('.meow-tab')].at(-1).getBoundingClientRect())"); k = ui().js('devicePixelRatio'); c = wt.POINT(0, 0); u32.ClientToScreen(main_window()['h'], ctypes.byref(c)); return c.x + b[0]*k, c.y + b[1]*k
def pull(dx, dy, drop=True):
    x, y = spot(); u32.SetCursorPos(int(x), int(y)); time.sleep(.2); u32.mouse_event(2, 0, 0, 0, 0)
    for i in range(1, 41): u32.SetCursorPos(int(x + dx*i/40), int(y + dy*i/40)); time.sleep(.02)
    time.sleep(.6)
    if drop: u32.mouse_event(4, 0, 0, 0, 0)
def mains(): return [w for w in windows() if w['cls'].startswith('Chrome_WidgetWin') and not w['owner'] and w['w'] > 300]
def ui():
    # the page of the largest window
    q = [Page(t) for t in targets() if 'meow://ui/index' in t['url']]; return max(q, key=lambda p: p.js('innerWidth*innerHeight'))
def page_click(): g = page_window(); click(g['x'] + g['w'] // 2, g['y'] + g['hh'] - 60)
def stack(): return ' > '.join(('LIST' if x['noactivate'] else 'main' if x['what'] == 'main' else 'page') + ('' if x['vis'] else '-') for x in order())
def edges(name):
    """The four lines around the list in pixels, from outside to inside"""
    w = floats()[0]; x, y, a, b = w['box']; i = ImageGrab.grab().convert('RGB'); h = lambda p: '%02x%02x%02x' % i.getpixel(p); m, n = x + a * 3 // 4, y + b // 2
    say('EDGES', name, w['box'], 'top', [h((m, y + d)) for d in (-1, 0, 1, 2)], 'bottom', [h((m, y + b - 1 - d)) for d in (-1, 0, 1, 2)], 'left', [h((x + d, y + 3)) for d in (-1, 0, 1, 2)], 'right', [h((x + a - 1 - d, y + 3)) for d in (-1, 0, 1, 2)])
def seen(name, want):
    w = wait(floats, 4, .02); time.sleep(.5); w = floats(); part = covers(w[0]) if w else -1; check(name, part == 1, f'covers {part:.2f}  {stack()}'); shot(name.replace(' ', '-')); w and part == 1 and edges(name)
def run(tag, mode, old):
    settings(mode); os.environ.pop('MEOW_TRY_OLD', None)
    if old: os.environ['MEOW_TRY_OLD'] = '1'
    start(exe, U + '/map', U + '/ferries', *FLAGS); time.sleep(2)
    @step(tag)
    def _():
        first = main_window()['h']; key('ctrl', '2'); time.sleep(.8); pull(200, 500); wait(lambda: len(mains()) == 2, 8); time.sleep(1.2); u32.PostMessageW(first, 0x10, 0, 0); wait(lambda: len(mains()) == 1, 8); time.sleep(1); check(f'{tag}: own window for the dragged tab', len(mains()) == 1 and mains()[0]['h'] != first); say(stack())
        into_field(); time.sleep(.5); type_text('har'); seen(f'{tag} moved tab first', 1); key('esc'); key('esc')
        page_click(); time.sleep(.5); say(stack()); into_field(); type_text('har'); seen(f'{tag} moved tab after a click on the page', 1); key('esc'); key('esc'); page_click(); time.sleep(.4)
        key('ctrl', 't'); time.sleep(1); type_text('s'); seen(f'{tag} new tab beside it', 1); key('esc'); key('esc')
        key('ctrl', '1'); time.sleep(.8); into_field(); type_text('har'); seen(f'{tag} back to the moved tab', 1); key('esc'); key('esc'); page_click(); time.sleep(.4)
        pull(250, 350, drop=False); seen(f'{tag} image of a dragged tab', 1); key('esc'); u32.mouse_event(4, 0, 0, 0, 0)
    @step(tag + ' stale')
    def _():
        time.sleep(.5); key('ctrl', '2'); time.sleep(.8); n = main_window(); pull(300, 500); check(f'{tag}: two windows', wait(lambda: len(mains()) == 2, 8)); time.sleep(1.2)
        other = next(w for w in mains() if w['h'] != n['h']); u32.SetWindowPos(other['h'], 0, 1300, 560, 560, 400, 0x14); time.sleep(.8); into_field(); time.sleep(.4); say(main_window()['h'] == n['h'], stack()); type_text('har'); seen(f'{tag} after a tab left this window', 1); key('esc'); key('esc')
    [x.kill() for x in procs()]; time.sleep(1)
if os.environ.get('RELEASE'): run('0.1.3', 'dark', False)
else:
    run(f'{scale} old', 'dark', True)
    for mode in ('dark', 'pitchBlack'): run(f'{scale} {mode}', mode, False)
bad = [r[0] for r in results if not r[1] and ' old' not in r[0]]; say('failed:', bad or 'nothing'); raise SystemExit(bool(bad))
