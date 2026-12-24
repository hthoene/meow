"""bar.py exe scale side: right clicks beside the tabs with the real mouse"""
import sys, threading, http.server; from win import *
exe, scale, side = sys.argv[1], int(sys.argv[2]), sys.argv[3]; K = scale / 100
FLAGS = [] if scale == 100 else [f'--force-device-scale-factor={K}']
PAGES = {'/ferries': 'Harbor ferries', '/lights': 'Harbor lights', '/walks': 'Ten walks', '/map': 'Map of the harbor'}
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        t = PAGES.get(s.path, 'Harbor'); b = f'<!doctype html><title>{t}</title><body style="background:#cfe3d4;color:#123;font:20px sans-serif;margin:40px"><h1>{t}</h1><input id=i>{"<p>Boats leave every twenty minutes from the north pier.</p>" * 40}<script>window.born=Math.random()</script>'.encode()
        s.send_response(200); s.send_header('Content-Type', 'text/html'); s.send_header('Content-Length', str(len(b))); s.end_headers(); s.wfile.write(b)
    def log_message(*a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1', 8765), H).serve_forever, daemon=True).start(); U = 'http://127.0.0.1:8765'
d = os.path.join(os.environ['RUNNER_TEMP'], f'data-{side}'); f = d + '/profiles/profile-1/Meow'; os.makedirs(f); open(f + '/settings.json', 'w').write(json.dumps({'appearance': {'mode': 'dark', 'language': 'en', 'layout': {'tabs': side}}, 'search': {'suggests': False}})); os.environ['MEOW_DATA'] = d
TITLES = "[...document.querySelectorAll('.meow-tab:not(.meow-group-head)')].map(t=>t.querySelector('.meow-tab-title').textContent+(t.querySelector('[aria-selected=true]')?'*':''))"
def uis(): return [Page(t) for t in targets() if t['url'] == 'meow://ui/index.html']
def bars(): return sorted(u.js(TITLES) for u in uis())
def ui_with(text): return next(u for u in uis() if any(text in t for t in u.js(TITLES)))
def spot(u, sel, part): b = u.js(f"(()=>{{const q=document.querySelector({json.dumps(sel)}).getBoundingClientRect();return [(screenX+q.x+q.width*{part[0]})*{K},(screenY+q.y+q.height*{part[1]})*{K}]}})()"); return [round(v) for v in b]
EMPTY = ('#window-controls', (-.8, .4)) if side == 'top' else ('#tab-row', (.5, .8))
def empty(text): return spot(ui_with(text), *EMPTY)
def move(p): u32.SetCursorPos(int(p[0]), int(p[1])); time.sleep(.12)
def right(p, times=1):
    move(p)
    for _ in range(times): u32.mouse_event(8, 0, 0, 0, 0); time.sleep(.04); u32.mouse_event(16, 0, 0, 0, 0); time.sleep(.04)
    time.sleep(.9)
def menu(): return [t for t in targets() if 'tab-menu' in t['url']]
def entries(): return [Page(t).js("[...document.querySelectorAll('button')].map(b=>b.innerText.replace(/\\n/g,'|'))") for t in menu()]
def system_menu(): return [w for w in all_windows() if w[0] == '#32768']
def all_windows():
    found = []
    def each(h, _):
        c = ctypes.create_unicode_buffer(99); u32.GetClassNameW(h, c, 99); r = wt.RECT(); u32.GetWindowRect(h, ctypes.byref(r))
        if u32.IsWindowVisible(h): found.append((c.value, r.left, r.top, r.right - r.left, r.bottom - r.top))
        return True
    u32.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)(each), 0); return found
def choose(text):
    p = Page(menu()[0]); b = p.js(f"(()=>{{const e=[...document.querySelectorAll('button')].find(b=>b.innerText.startsWith({json.dumps(text)}));const q=e.getBoundingClientRect();return [(screenX+q.x+q.width/2)*{K},(screenY+q.y+q.height/2)*{K}]}})()"); click(*b); time.sleep(.8)
def rect(): w = main_window(); return [w['x'], w['y'], w['w'], w['hh']]
def drag(a, b):
    move(a); u32.mouse_event(2, 0, 0, 0, 0); time.sleep(.15)
    for k in range(1, 16): move([a[i] + (b[i] - a[i]) * k / 15 for i in (0, 1)])
    time.sleep(.3); u32.mouse_event(4, 0, 0, 0, 0); time.sleep(1)
def visit(address): key('ctrl', 'l'); type_text(address); key('enter'); time.sleep(1.5)
p = start(exe, *FLAGS, U + '/ferries'); time.sleep(2)

@step('menu beside the tabs')
def _():
    at = empty('ferries'); right(at); check('menu opens', len(menu()) == 1 and entries()[0][:1] == ['New tab'], (at, entries())); check('no menu of the system', not system_menu(), system_menu()); shot(f'menu-{side}-{scale}')
    place = Page(menu()[0]).js("[screenX,screenY]"); check('at the pointer', all(abs(place[i] * K - at[i]) < 30 * K for i in (0, 1)), (place, at))
    right([at[0] - 60, at[1]] if side == 'top' else [at[0], at[1] - 60]); check('again while it is open', len(menu()) == 1 and not system_menu(), entries()); key('esc'); time.sleep(.4); check('closes', not menu())
    right(at, 2); check('double right click', len(menu()) <= 1 and not system_menu(), (len(menu()), system_menu())); key('esc'); time.sleep(.4)
@step('release elsewhere')
def _():
    at = empty('ferries'); move(at); u32.mouse_event(8, 0, 0, 0, 0); time.sleep(.1); move([at[0] - 200, at[1] + 300]); u32.mouse_event(16, 0, 0, 0, 0); time.sleep(.8); check('opens nothing', not menu() and not system_menu(), (entries(), system_menu())); key('esc')
@step('other places')
def _():
    u32.GetSystemMenu.restype = ctypes.c_void_p; say('style', hex(u32.GetWindowLongW(main_window()['h'], -16)), 'menu', u32.GetSystemMenu(main_window()['h'], False))
    key('alt', 'space'); time.sleep(.6); say('Alt+Space', system_menu(), u32.FindWindowW('#32768', None)); key('esc'); time.sleep(.4)
    at = spot(ui_with('ferries'), '.meow-tool-row', (.001, .5)); right([at[0] + 4, at[1]]); check('nothing beside the tools', not menu() and not system_menu(), (at, entries(), system_menu())); key('esc'); time.sleep(.4)
@step('moving the window')
def _():
    a = rect(); at = empty('ferries'); drag(at, [at[0] + 90, at[1] + 70]); b = rect(); check('drag', abs(b[0] - a[0] - 90) < 12 and abs(b[1] - a[1] - 70) < 12, (a, b))
    move(empty('ferries')); 
    for _ in range(2): u32.mouse_event(2, 0, 0, 0, 0); u32.mouse_event(4, 0, 0, 0, 0); time.sleep(.06)
    time.sleep(1.2); c = rect(); check('double click maximizes', c[2] > b[2] and u32.IsZoomed(main_window()['h']), (b, c))
    right(empty('ferries')); check('menu in the maximized window', len(menu()) == 1 and not system_menu(), entries()); shot(f'maximized-{side}-{scale}'); key('esc'); time.sleep(.4); move(empty('ferries'))
    for _ in range(2): u32.mouse_event(2, 0, 0, 0, 0); u32.mouse_event(4, 0, 0, 0, 0); time.sleep(.06)
    time.sleep(1.2); check('and back', rect() == b, (b, rect()))
    at = empty('ferries'); drag(at, [0, 400]); time.sleep(1); s = rect(); key('esc'); check('snaps at the edge', abs(s[2] - u32.GetSystemMetrics(0) / 2) < 30, s); shot(f'snapped-{side}-{scale}')
@step('merging')
def _():
    key('ctrl', 'n'); time.sleep(2); visit(U + '/walks'); key('ctrl', 't'); time.sleep(.6); visit(U + '/map'); q = find('/map'); q.js("i.value='two tickets';scrollTo(0,300);0"); born = q.js('born'); say(bars())
    key('ctrl', 'n'); time.sleep(2); visit(U + '/lights'); say(bars()); right(empty('lights')); say(entries()); shot(f'several-{side}-{scale}'); choose('Get tabs'); say(entries()); shot(f'choice-{side}-{scale}'); choose('All windows'); time.sleep(1.5)
    shot(f'merged-{side}-{scale}'); check('one window', len(uis()) == 1, bars()); check('visible tab stays', bars()[0][0] == 'Harbor lights*', bars()); q = find('/map'); check('page stays', q.js('[born,i.value,scrollY]') == [born, 'two tickets', 300], q.js('[born,i.value,scrollY]'))
    right(empty('lights')); check('no entry any more', not any('Get tabs' in e for e in entries()[0]) and len(menu()) == 1, entries()); key('esc'); time.sleep(.3)
    u = ui_with('map'); click(*spot(u, ".meow-tab:last-child [role=tab]", (.5, .5))); time.sleep(.8); check('moved tab appears', len(uis()) == 1, bars()); shot(f'shown-{side}-{scale}')
check('closes cleanly', close(p)); finish()
