"""menu.py exe old|new kinds|fuzz dark|pitchBlack: is every menu above the page, with a tab that moved to another window"""
import sys, threading, http.server, random; from win import *
exe, state, part, mode = sys.argv[1:5]; tag = f'{state}-{part}-{mode}'
if state == 'old': os.environ['MEOW_TRY_OLD'] = '1'
u32.WindowFromPoint.restype = ctypes.c_void_p; u32.WindowFromPoint.argtypes = [wt.POINT]; u32.GetAncestor.restype = ctypes.c_void_p; u32.GetAncestor.argtypes = [ctypes.c_void_p, ctypes.c_uint]
TEXT = '<p>Boats leave every twenty minutes from the north pier.</p>' * 14
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        b = f'<!doctype html><title>Harbor {s.path[1:]}</title><body style="background:#cfe3d4;color:#123;font:20px sans-serif;margin:40px"><h1>Harbor {s.path[1:]}</h1>{TEXT}'
        if s.path == '/where': b += '<script>setTimeout(()=>navigator.geolocation.getCurrentPosition(()=>0),1500)</script>'
        b = b.encode(); s.send_response(200); s.send_header('Content-Type', 'text/html'); s.end_headers()
        try:
            if s.path == '/slow':
                s.wfile.write(b); s.wfile.flush()
                for i in range(20): time.sleep(.2); s.wfile.write(b'<p>More boats</p>'); s.wfile.flush()
            else: s.wfile.write(b)
        except OSError: pass
    def log_message(*a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(('0.0.0.0', 8765), H).serve_forever, daemon=True).start(); U = 'http://127.0.0.1:8765'
d = os.path.join(os.environ['RUNNER_TEMP'], f'data-{time.time():.0f}'); f = d + '/profiles/profile-1/Meow'; os.makedirs(f); open(f + '/settings.json', 'w').write(json.dumps({'appearance': {'mode': mode, 'language': 'en'}, 'search': {'suggests': False}})); os.environ['MEOW_DATA'] = d
def mains(): return [w for w in windows() if w['cls'].startswith('Chrome_WidgetWin') and not w['owner'] and w['w'] > 300]
def root(h):
    while u32.GetWindow(h, 4): h = u32.GetWindow(h, 4)
    return h
def mine(m): return [w for w in windows() if w['cls'].startswith('Chrome_WidgetWin') and w['h'] != m and root(w['h']) == m]
def popups(m): return [w for w in mine(m) if w['w'] < 560 and w['hh'] > 30 and not u32.GetWindowLongW(w['h'], -20) & 0x08000000]
def page_of(m): return max(mine(m), key=lambda w: w['w'] * w['hh'])
def origin(m): p = wt.POINT(0, 0); u32.ClientToScreen(m, ctypes.byref(p)); return p.x, p.y
def ui_of(m):
    x, y = origin(m); q = [Page(t) for t in targets() if 'meow://ui/index' in t['url']]
    return min(q, key=lambda p: sum(abs(a - b) for a, b in zip(p.js('[screenX,screenY]'), (x, y))))
def covers(w):
    x, y, a, b = w['x'], w['y'], w['w'], w['hh']; pts = [(x + a * i // 12, y + b * j // 12) for i in range(1, 12) for j in range(1, 12)]
    return sum(u32.GetAncestor(u32.WindowFromPoint(wt.POINT(*q)), 2) == w['h'] for q in pts) / len(pts)
def spot(m, sel, n=0, where=.35):
    b = ui_of(m).js("(e=>{let r=e.getBoundingClientRect();return [r.x+r.width*%s,r.y+r.height/2]})([...document.querySelectorAll(%s)].at(%d))" % (where, json.dumps(sel), n)); x, y = origin(m); return int(x + b[0]), int(y + b[1])
def press(x, y, right=False):
    u32.SetCursorPos(x, y); time.sleep(.05); u32.mouse_event(8 if right else 2, 0, 0, 0, 0); time.sleep(.03); u32.mouse_event(16 if right else 4, 0, 0, 0, 0)
def names(m): return ' > '.join(('MENU' if w['w'] < 560 and w['hh'] > 30 else 'page') if w['h'] != m and root(w['h']) == m else 'window' if w['h'] == m else 'other window' if not w['owner'] else 'other page' for w in windows() if w['cls'].startswith('Chrome_WidgetWin') and w['w'] > 60)
KINDS = {'tab menu': lambda m: press(*spot(m, '.meow-tab', -1), True), 'background tab menu': lambda m: press(*spot(m, '.meow-tab', 0), True), 'back menu': lambda m: press(*spot(m, '#back', 0, .5), True),
         'main menu': lambda m: press(*spot(m, '#main-menu', 0, .5)), 'website card': lambda m: press(*spot(m, '#website', 0, .5)), 'bookmark card': lambda m: press(*spot(m, '#bookmarks', 0, .5)), 'profile menu': lambda m: press(*spot(m, '#profile', 0, .5))}
tally = {}
def look(m, kind, name, quiet=False):
    """Opens it, looks whether all of it is on top, also a second later"""
    KINDS[kind](m); w = wait(lambda: popups(m), 4, .03); t = tally.setdefault((name, kind), [0, 0])
    if not w: say('  no', kind, name, names(m)); return None
    time.sleep(.35); w = popups(m)
    if not w: say('  gone', kind, name); return None
    a = covers(w[0]); time.sleep(.5); w2 = popups(m); b = covers(w2[0]) if w2 else -1; ok = a == 1 and b == 1; t[0] += 1; t[1] += not ok
    if not ok or not quiet: say('  ', 'above ' if ok else 'BEHIND', kind, name, f'{a:.2f} {b:.2f}', 'focus', u32.GetForegroundWindow() == w[0]['h'], names(m))
    return w[0]
def gone(m): return bool(wait(lambda: not popups(m), 3, .05))
def aside(m): g = page_of(m); press(g['x'] + 30, g['y'] + g['hh'] - 40)
def snap(m, name): r = wt.RECT(); u32.GetWindowRect(m, ctypes.byref(r)); time.sleep(.3); ImageGrab.grab((r.left, r.top, r.right, r.bottom)).save(f'{SHOTS}/{tag}-{name}.png')
def begin():
    """Window A with two tabs, window B with the tab that was dragged out of A and is visible there"""
    start(exe, 'http://127.0.0.1:8765/ferries', 'http://127.0.0.2:8765/lights', 'http://127.0.0.3:8765/walks'); time.sleep(1.5); a = main_window()['h']; u32.SetWindowPos(a, 0, 30, 30, 1080, 760, 0x14); time.sleep(.6); return a
def drag_out(a):
    x, y = spot(a, '.meow-tab', 0); u32.SetCursorPos(x, y); time.sleep(.2); u32.mouse_event(2, 0, 0, 0, 0)
    for i in range(1, 31): u32.SetCursorPos(int(x + 300 * i / 30), int(y + 450 * i / 30)); time.sleep(.02)
    time.sleep(.5); u32.mouse_event(4, 0, 0, 0, 0); wait(lambda: len(mains()) == 2, 8) or shot('no-window'); time.sleep(1); b = next(w['h'] for w in mains() if w['h'] != a); u32.SetWindowPos(b, 0, 1150, 250, 740, 700, 0x14); time.sleep(.5); return b
def round_(m, name):
    for kind in KINDS:
        w = look(m, kind, name)
        if w and kind in ('tab menu', 'main menu') and name != 'nothing moved': snap(m, (name + '-' + kind).replace(' ', '-'))
        aside(m); check(f'{name}: {kind} closes with a click beside it', gone(m), names(m)); time.sleep(.2)
if part == 'focus':
    INPUT = '<input id=f autofocus>'
    class F(H):
        def do_GET(s):
            b = ('<!doctype html><title>Pier</title><body style="background:#cfe3d4">' + INPUT + TEXT).encode(); s.send_response(200); s.send_header('Content-Type', 'text/html'); s.end_headers(); s.wfile.write(b)
    threading.Thread(target=http.server.ThreadingHTTPServer(('0.0.0.0', 8766), F).serve_forever, daemon=True).start()
    start(exe, 'http://127.0.0.9:8766/pier'); time.sleep(1); a = main_window()['h']; u32.SetWindowPos(a, 0, 30, 30, 1080, 760, 0x14); time.sleep(.5); p = ui_of(a); q = find('/pier'); ASK = "setTimeout(()=>navigator.geolocation.getCurrentPosition(()=>window.got='yes',()=>window.got='no'),%d);1"
    seen = []; run_ = [True]
    def watch():
        last = None
        while run_[0]:
            now = u32.GetForegroundWindow()
            if now != last: seen.append(now); last = now
            time.sleep(.002)
    threading.Thread(target=watch, daemon=True).start()
    def visit(n):
        global q; q.cmd('Page.navigate', url=f'http://127.0.1.{n}:8766/pier'); time.sleep(.8); q = find(f'127.0.1.{n}:8766/pier')
    def typed(text='boats in the harbor today'):
        for c in text: type_text(c); time.sleep(.05)
        return text
    def address(): x, y = spot(a, '#address-form', 0, .6); press(x, y); time.sleep(.3); key('ctrl', 'a')
    def card(): w = popups(a); return w and w[0]
    for n in range(1, 4):
        @step(f'address {n}')
        def _():
            visit(n); address(); q.js(ASK % 500); seen.clear(); t = typed(); got = p.js("document.getElementById('address').value")
            check(f'address {n}: card above the page', card() and covers(card()) == 1); check(f'address {n}: nothing took the focus', set(seen) <= {a}, seen); check(f'address {n}: no letter lost', got == t, got); key('esc'); key('esc')
    @step('page field')
    def _():
        visit(4); g = page_of(a); b = q.js("(r=>[r.x+20,r.y+8])(document.getElementById('f').getBoundingClientRect())"); press(int(g['x'] + b[0]), int(g['y'] + b[1])); time.sleep(.3); q.js(ASK % 500); seen.clear(); t = typed(); got = q.js("document.getElementById('f').value")
        check('page field: card', card() and covers(card()) == 1); check('page field: nothing took the focus', set(seen) <= {g['h']}, (seen, g['h'])); check('page field: no letter lost', got == t, got)
        c = find('question'); b = c.js("(r=>[r.x+r.width/2,r.y+r.height/2])(document.getElementById('allow').getBoundingClientRect())"); w = card(); snap(a, 'card'); press(int(w['x'] + b[0]), int(w['y'] + b[1])); check('a click on Allow in the quiet card works', wait(lambda: not card(), 4)); time.sleep(2); key('esc'); time.sleep(1)
    @step('find bar')
    def _():
        visit(5); aside(a); time.sleep(.4); key('ctrl', 'f'); time.sleep(1); shot('find-bar'); say([t['url'] for t in targets()], u32.GetForegroundWindow() == page_of(a)['h']); q.js(ASK % 500); seen.clear(); t = typed(); got = find('find-bar').js("document.querySelector('input').value"); check('find bar: card', bool(card())); check('find bar: no letter lost', got == t, (got, len(seen))); visit(6); aside(a); key('ctrl', 'f'); time.sleep(.8)
        q.js("setTimeout(()=>{alert('Ferry is late');window.done=1},600);1"); t = typed('boats in the harbor'); got = find('find-bar').js("document.querySelector('input').value"); check('find bar: alert card', bool(card())); check('find bar with alert: no letter lost', got.endswith(t), got)
        x, y = spot(a, '#question', 0, .5); press(x, y); time.sleep(.8); w = card(); check('sign gives the card the focus', w and u32.GetForegroundWindow() == w['h'], w); key('enter'); check('Enter answers it after that', wait(lambda: not card(), 4)); time.sleep(.3)
    @step('messages')
    def _():
        for k in ('enter', 'esc'):
            visit(7 if k == 'enter' else 8); aside(a); q.js("setTimeout(()=>{window.r=String(confirm('Leave the pier?'))},300);1"); w = wait(card, 5); time.sleep(1); check(f'message has the focus ({k})', w and u32.GetForegroundWindow() == card()['h']); key(k); check(f'{k} closes the message', wait(lambda: not card(), 4)); r = wait(lambda: q.js('window.r'), 4); check(f'{k} answers', r == ('true' if k == 'enter' else 'false'), r)
    @step('question by the sign')
    def _():
        visit(9); aside(a); q.js(ASK % 200); wait(card, 5); time.sleep(.8); check('page keeps the focus', u32.GetForegroundWindow() == page_of(a)['h']); x, y = spot(a, '#question', 0, .5); press(x, y); time.sleep(.9); w = card(); c = find('question'); check('sign gives the question the focus', w and u32.GetForegroundWindow() == w['h'] and c.js('document.hasFocus()'), w); key('tab'); check('Tab reaches the card', c.js('document.activeElement.tagName') in ('INPUT', 'BUTTON'), c.js('document.activeElement.outerHTML.slice(0,90)')); key('esc'); check('Escape closes it', wait(lambda: not card(), 4)); check('the sign stays', not p.js("document.getElementById('question').hidden"))
    @step('menus')
    def _():
        press(*spot(a, '#main-menu', 0, .5)); w = wait(card, 4); time.sleep(.5); check('menu has the focus', w and u32.GetForegroundWindow() == card()['h']); c = find('main-menu'); before = c.js('document.activeElement.outerHTML.slice(0,80)'); u32.keybd_event(40,0,0,0); u32.keybd_event(40,0,2,0); time.sleep(.3); check('arrows move in the menu', c.js('document.hasFocus()') and before != c.js('document.activeElement.outerHTML.slice(0,80)')); key('esc'); check('Escape closes the menu', wait(lambda: not card(), 4))
    run_[0] = False
elif part == 'typing':
    a = begin(); b = drag_out(a)
    for n in range(4):
        @step(f'typing {n}')
        def _():
            x, y = spot(a, '#address-form'); press(x, y); time.sleep(.3); type_text(f'127.0.0.{n + 4}:8765/where'); key('enter'); time.sleep(.4); press(x, y); time.sleep(.2); text = ''
            for c in 'boats in the harbor today and tomorrow': type_text(c); text += c; time.sleep(.09)
            w = popups(a); front = u32.GetForegroundWindow(); got = ui_of(a).js("document.getElementById('address').value"); c = w and covers(w[0])
            check(f'card {n} appeared while typing, above the page', c == 1, (c, names(a))); check(f'card {n} did not take the focus', front == a, (front, a, w and w[0]['h'])); check(f'card {n}: no letter lost', got == text, (got, text)); key('esc'); key('esc'); time.sleep(.5)
elif part == 'kinds':
    a = begin()
    @step('nothing moved')
    def _(): round_(a, 'nothing moved')
    @step('moved')
    def _():
        global b; b = drag_out(a); say('B is there', names(a)); round_(a, 'tab moved out'); round_(b, 'window with the moved tab')
    @step('second click')
    def _():
        for kind in ('main menu', 'website card'):
            KINDS[kind](a); wait(lambda: popups(a), 4); time.sleep(.6); KINDS[kind](a); time.sleep(.8); check(f'second click closes: {kind}', not popups(a), names(a))
    @step('loading page')
    def _():
        x, y = spot(a, '#address-form'); press(x, y); time.sleep(.3); type_text('127.0.0.1:8765/slow'); key('enter'); time.sleep(.4); look(a, 'tab menu', 'page is loading'); aside(a); gone(a); time.sleep(3)
    @step('question')
    def _():
        x, y = spot(a, '#address-form'); press(x, y); time.sleep(.3); type_text('127.0.0.1:8765/where'); key('enter'); time.sleep(.6); aside(a); w = wait(lambda: popups(a), 8, .03); time.sleep(.8); w = popups(a)
        check('question card above the page', w and covers(w[0]) == 1, (w and covers(w[0]), names(a))); check('question card without the focus', w and u32.GetForegroundWindow() == page_of(a)['h'], (dict(card=w and w[0]['h'], page=page_of(a)['h'], window=a, front=u32.GetForegroundWindow()), find('question').js('document.hasFocus()'))); snap(a, 'question')
        aside(a); time.sleep(.5); w = popups(a); check('question card stays above after a click on the page', w and covers(w[0]) == 1, names(a))
else:
    a = begin(); b = drag_out(a); R = random.Random(7); end = time.time() + 100
    def tab(m, n): press(*spot(m, '.meow-tab', n))
    steps = {'switch tabs in A': lambda: (tab(a, 0), time.sleep(.2), tab(a, 1)), 'click the page of A': lambda: aside(a), 'click the page of B': lambda: aside(b), 'new tab in B and back': lambda: (press(*spot(b, '#new-tab', 0, .5)), time.sleep(.6), tab(b, 0), time.sleep(.2), press(*spot(b, '.meow-tab-close', -1, .5))), 'nothing': lambda: 0}
    while time.time() < end:
        s = R.choice(list(steps)); m = R.choice((a, a, b)); kind = R.choice(['tab menu', 'tab menu', 'main menu', 'website card'])
        try: steps[s](); time.sleep(R.choice((.05, .3, .8))); look(m, kind, 'A' if m == a else 'B', quiet=True); aside(m); gone(m) or check('closes', False, (s, kind, names(m)))
        except Exception as e: say('  skipped', s, kind, type(e).__name__, str(e)[:120])
[x.kill() for x in procs()]
n = sum(t[0] for t in tally.values()); k = sum(t[1] for t in tally.values())
for q, t in tally.items(): say('TALLY', tag, *q, f'behind {t[1]} of {t[0]}')
say('SUM', tag, f'behind {k} of {n}'); bad = [r for r in results if not r[1]]; say('failed:', [r[0] for r in bad] or 'nothing')
raise SystemExit(state == 'new' and (bool(bad) or k > 0))
