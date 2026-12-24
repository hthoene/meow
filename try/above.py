"""above.py exe scale: real mouse and keyboard, scale in percent"""
import sys, threading, http.server; from win import *; from PIL import Image
exe, scale = sys.argv[1], int(sys.argv[2]); K = scale / 100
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
def list_test(name, text):
    into_field(); check(name + ': no list yet', not floats()); type_text(text[0]); t = time.time(); w = wait(floats, 5, .01); ms = round((time.time() - t) * 1000)
    if not w: check(name + ': list', False, order()); shot(name + '-error'); return
    first = ImageGrab.grab(); time.sleep(.6); w = floats()[0]; first.save(f'{SHOTS}/{name}-first-letter.png'); check(name + ': covers from the first letter', covers(w) == 1, (covers(w), 'after ms', ms, w))
    type_text(text[1:]); time.sleep(.7); w = floats()[0]; shot(name); f = field(); L = find('suggestions.html').js("(r=>[r.width,r.height,document.querySelectorAll('#suggestions>*').length,devicePixelRatio])(document.getElementById('suggestions').getBoundingClientRect())")
    check(name + ': whole list above the page', covers(w) == 1, covers(w)); check(name + ': as high as its content', abs(w['box'][3] - L[1] * L[3]) <= 1.5, (w['box'], L)); check(name + ': same width as the field', abs(w['box'][0] - f[0]) <= 1 and abs(w['box'][2] - f[2]) <= 1, (f, w['box'], 'gap', w['box'][1] - f[1] - f[3]))
    check(name + ': keyboard stays', u32.GetForegroundWindow() == main_window()['h'] and ui().js("document.activeElement.id+document.hasFocus()+document.activeElement.value").startswith('addresstrue' + text), ui().js("document.activeElement.id+document.hasFocus()+document.activeElement.value")); say([(o['what'], o['vis'], o['noactivate'], o['topmost'], o['box']) for o in order()])
def run(mode, old=False):
    settings(mode); tag = f'{scale}-{mode}' + ('-old' if old else ''); os.environ.pop('MEOW_TRY_OLD', None)
    if old: os.environ['MEOW_TRY_OLD'] = '1'
    p = start(exe, *FLAGS); time.sleep(1.5)
    @step(tag + ' empty tab')
    def _(): list_test(tag + '-empty', 'sa')
    if old: key('esc'); close(p); return
    @step(tag + ' escape')
    def _(): key('esc'); check(tag + ': escape hides', none(), order())
    @step(tag + ' website')
    def _():
        for q in PAGES: go(U.replace('http://', '') + q); time.sleep(1.2)
        list_test(tag + '-website', 'harbor'); key('down') if 'down' in VK else None
        w = floats()[0]; m = main_window(); u32.SetWindowPos(m['h'], 0, m['x'] + 60, m['y'] + 40, 0, 0, 0x15); time.sleep(.6); n = floats(); check(tag + ': follows the window', n and (n[0]['box'][0] - w['box'][0], n[0]['box'][1] - w['box'][1]) == (60, 40) and covers(n[0]) == 1, (w['box'], n)); shot(tag + '-moved')
        g = page_window(); click(g['x'] + g['w'] // 2, g['y'] + g['hh'] - 60); check(tag + ': click on the page hides', none(), order())
        into_field(); type_text('ha'); check(tag + ': list again', one() and covers(floats()[0]) == 1); q = subprocess.Popen(['notepad']); time.sleep(3); shot(tag + '-other-program'); check(tag + ': other program hides', none() and u32.GetForegroundWindow() != main_window()['h'], order()); [x.kill() for x in procs('notepad.exe') + procs('Notepad.exe')]
        time.sleep(1); u32.SetForegroundWindow(main_window()['h']); time.sleep(.5); into_field(); type_text('zz'); check(tag + ': list after returning', one() and covers(floats()[0]) == 1); w = floats()[0]; click(w['box'][0] + 40, w['box'][1] + 14); check(tag + ': click in the list opens', none())
    @step(tag + ' drag')
    def _():
        time.sleep(1); b = ui().js("(r=>[r.x+r.width/3,r.y+r.height/2])([...document.querySelectorAll('.meow-tab')].at(-1).getBoundingClientRect())"); k = ui().js('devicePixelRatio'); c = wt.POINT(0, 0); u32.ClientToScreen(main_window()['h'], ctypes.byref(c)); x, y = c.x + b[0]*k, c.y + b[1]*k; g = page_window(); X, Y = g['x'] + g['w'] * .5, g['y'] + g['hh'] * .5
        u32.SetCursorPos(int(x), int(y)); time.sleep(.2); u32.mouse_event(2, 0, 0, 0, 0)
        for i in range(1, 41): u32.SetCursorPos(int(x + (X-x)*i/40), int(y + (Y-y)*i/40)); time.sleep(.02)
        w = one(); time.sleep(.5); w = floats(); shot(tag + '-drag'); check(tag + ': dragged tab above the page', w and covers(w[0]) == 1, w and (covers(w[0]), w)); u32.SetCursorPos(int(x), int(y)); time.sleep(.4); u32.mouse_event(4, 0, 0, 0, 0); time.sleep(.5); check(tag + ': image gone', not floats(), floats())
    check(tag + ': closes', close(p)) 
    [x.kill() for x in procs()]; time.sleep(1)
run('dark', old=True); [x.kill() for x in procs()]; time.sleep(1)
for mode in ('dark', 'pitchBlack'): run(mode)
finish()
