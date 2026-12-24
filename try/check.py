import sys, threading, http.server; from win import *
exe = sys.argv[1]; PROBE = open(os.path.join(os.path.dirname(__file__), 'probe.js'), encoding='utf-8').read(); LOG = []
class Server(http.server.BaseHTTPRequestHandler):
    def do_GET(s): b = b'<!doctype html><title>Old harbour live camera</title><body style="background:#111;color:#eee;font:20px sans-serif"><h1>Old harbour live camera</h1>'; s.send_response(200); s.send_header('Content-Type', 'text/html'); s.send_header('Content-Length', str(len(b))); s.end_headers(); s.wfile.write(b)
    def log_message(*a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1', 8765), Server).serve_forever, daemon=True).start()
H = wt.HWND; SITE = 'http://harbour.example:8765/camera'
def scaling(percent):
    """Changes the scaling of the main screen like the settings of Windows do."""
    n, m = ctypes.c_uint32(), ctypes.c_uint32(); u32.GetDisplayConfigBufferSizes(2, ctypes.byref(n), ctypes.byref(m))
    paths = ctypes.create_string_buffer(72 * n.value); modes = ctypes.create_string_buffer(64 * m.value)
    r = u32.QueryDisplayConfig(2, ctypes.byref(n), paths, ctypes.byref(m), modes, None); source = paths.raw[:12]
    ask = ctypes.create_string_buffer((-3).to_bytes(4, 'little', signed=True) + (32).to_bytes(4, 'little') + source + bytes(12), 32); g = u32.DisplayConfigGetDeviceInfo(ask)
    low, now, high = (int.from_bytes(ask.raw[i:i+4], 'little', signed=True) for i in (20, 24, 28)); all_ = [100, 125, 150, 175, 200, 225, 250]
    step_ = all_.index(percent) + low
    s = u32.DisplayConfigSetDeviceInfo(ctypes.create_string_buffer((-4).to_bytes(4, 'little', signed=True) + (24).to_bytes(4, 'little') + source + step_.to_bytes(4, 'little', signed=True), 24))
    time.sleep(2); say('scaling', percent, 'results', r, g, s, 'range', low, now, high)

def bar(): return find('meow://ui/index.html')
def send(c): bar().js('window.meow.send(%s)' % json.dumps(json.dumps(c)))
def page_focus(): x, y = origin(); click(x + 500, y + 500)
def look(mode, side='top', marks=False): send(dict(type='setAppearance', appearance=dict(mode=mode, language='en', layout=dict(tabs=side, bookmarkBar=marks)))); time.sleep(.9)
def place(x, y, a, b): u32.SetWindowPos(H(main_window()['h']), None, x, y, a, b, 0x14); time.sleep(1)
def origin(): p = wt.POINT(0, 0); u32.ClientToScreen(H(main_window()['h']), ctypes.byref(p)); return p.x, p.y
def picture(name):
    u32.SetCursorPos(1900, 1000); time.sleep(.4); x, y = origin(); a = wt.RECT(); u32.GetClientRect(H(main_window()['h']), ctypes.byref(a))
    ImageGrab.grab((x, y, x + a.right, y + a.bottom)).save(f'{SHOTS}/{name}.png')
def measure(state, percent):
    s = percent / 100; u32.SetCursorPos(1900, 1000); time.sleep(.3); x, y = origin(); name = f'm-{state}-{percent}'; pages_ = [(bar(), (x / s, y / s))]
    if state == 'typed':
        try: p = find('suggestions.html', 2); pages_.append((p, tuple(p.js('[screenX, screenY]'))))
        except Exception as e: say('no suggestions', e)
    for p, at in pages_:
        found = p.js(PROBE); time.sleep(.3); LOG.append(dict(state=state, scale=s, file=name + '.png', offset=at, found=found)); say(name, 'dpr', p.js('devicePixelRatio'), 'at', at, len(found))
    shot(name)
    for p, _ in pages_: p.js('window.undoProbe()')
def states(percent):
    k = percent / 100; key('ctrl', 'plus'); key('ctrl', 'plus'); time.sleep(.8); page_focus()
    for mode, tag in (('dark', 'dark'), ('pitchBlack', 'pitch-black')): look(mode); picture(f'insecure-{tag}-{percent}')
    look('pitchBlack', marks=True); measure('insecure', percent); look('dark'); key('ctrl', 'zero')
    go('https://example.com/'); time.sleep(3); page_focus()
    for mode, tag in (('dark', 'dark'), ('pitchBlack', 'pitch-black')): look(mode); picture(f'secure-{tag}-{percent}')
    measure('secure', percent); look('dark'); key('ctrl', 't'); time.sleep(1.2)
    for mode, tag in (('dark', 'dark'), ('pitchBlack', 'pitch-black')): look(mode); picture(f'placeholder-{tag}-{percent}')
    measure('empty', percent)
    for mode, tag in (('dark', 'dark'), ('pitchBlack', 'pitch-black')): look(mode); ui_click('#address'); key('ctrl', 'a'); type_text('old harbour'); time.sleep(1); picture(f'typing-{tag}-{percent}')
    measure('typed', percent); key('esc'); key('esc'); look('pitchBlack', 'left'); picture(f'side-pitch-black-{percent}'); measure('side', percent); look('dark')
u32.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)(lambda h, _: (u32.IsWindowVisible(h) and u32.GetWindowTextLengthW(h) and u32.ShowWindow(wt.HWND(h), 6), True)[1]), 0)
u32.SystemParametersInfoW(20, 0, '', 3)
for percent in (100, 150):
    @step(str(percent))
    def f():
        scaling(percent); subprocess.Popen([exe, f'--remote-debugging-port={PORT}', '--remote-allow-origins=*', '--host-resolver-rules=MAP *.example 127.0.0.1', SITE])
        if not wait(main_window, 40) or not wait(targets, 20): raise Exception('no window')
        time.sleep(2); place(100, 60, int(1100 * percent / 100), 850); states(percent)
    json.dump(LOG, open(f'{SHOTS}/log.json', 'w')); close(); time.sleep(1)
finish()
