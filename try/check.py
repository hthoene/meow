import sys, threading, http.server; from win import *
exe = sys.argv[1]
class Server(http.server.BaseHTTPRequestHandler):
    def do_GET(s): b = b'<!doctype html><title>Sample page</title><h1>Sample page</h1>'; s.send_response(200); s.send_header('Content-Type', 'text/html'); s.send_header('Content-Length', str(len(b))); s.end_headers(); s.wfile.write(b)
    def log_message(*a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1', 8765), Server).serve_forever, daemon=True).start()
H = wt.HWND; dwm = ctypes.windll.dwmapi
def start_meow():
    subprocess.Popen([exe, f'--remote-debugging-port={PORT}', '--remote-allow-origins=*', 'http://127.0.0.1:8765/'])
    if not wait(main_window, 40) or not wait(targets, 20): raise Exception('no window')
    time.sleep(1.5)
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
def facts(name):
    w = main_window(); h = H(w['h']); line = ctypes.c_uint32(99); r = dwm.DwmGetWindowAttribute(h, 37, ctypes.byref(line), 4); c = wt.POINT(0, 0); u32.ClientToScreen(h, ctypes.byref(c)); a = wt.RECT(); u32.GetClientRect(h, ctypes.byref(a))
    page = ui(); css = page.js("[document.documentElement.style.getPropertyValue('--hidden-edge'),devicePixelRatio,innerWidth,innerHeight].join()"); p = page_window()
    say(name, 'window', (w['x'], w['y'], w['w'], w['hh']), 'client', (c.x, c.y, a.right, a.bottom), 'line', r, line.value, 'dpi', u32.GetDpiForWindow(h), 'interface', css, 'page', (p['x'], p['y'], p['w'], p['hh']))
    shot(name); return css.split(',')[0]
def look(mode, side): ui().js('window.meow.send(%s)' % json.dumps(json.dumps(dict(type='setAppearance', appearance=dict(mode=mode, language='en', layout=dict(tabs=side)))))); time.sleep(.9)
def show(command): u32.ShowWindow(H(main_window()['h']), command); time.sleep(1.2)
def place(x, y, a, b): u32.SetWindowPos(H(main_window()['h']), None, x, y, a, b, 0x14); time.sleep(1)
def hit(x, y):
    u32.WindowFromPoint.restype = wt.HWND; h = u32.WindowFromPoint(wt.POINT(x, y)); return u32.SendMessageW(H(h), 0x84, 0, wt.LPARAM((y << 16) | (x & 0xffff)))
def series(percent):
    for side in ('top', 'left', 'right'):
        for mode, tag in (('dark', 'dark'), ('pitchBlack', 'pitch-black')):
            if side == 'right' and mode != 'dark': continue
            look(mode, side); check('the line is known', facts(f'{side}-normal-{tag}-{percent}') != '0')
            show(3); check('maximized too', facts(f'{side}-maximized-{tag}-{percent}') != '0'); show(9)
    look('dark', 'top')
def edge_clicks(percent):
    w = main_window(); x, y = w['x'], w['y']; right = x + w['w'] - 1
    say('what lies at the top of a normal window (12 = resize, 2 = move, 1 = content, 14 = corner)', [(d, hit(x + 600, y + d), hit(right - 70, y + d), hit(right - 10, y + d)) for d in range(8)])
    show(3); say('and of a maximized one', [(d, hit(1000, d), hit(1900, d)) for d in range(4)])
    tabs = lambda: len(pages()); n = tabs(); key('ctrl', 't'); time.sleep(1)
    click(1919 - int(60 * percent / 100), 0); time.sleep(1.2); check('the button for restoring works in the first row', not u32.IsZoomed(H(main_window()['h'])))
    show(3); click(1919, 0); check('the corner closes the window', wait(lambda: not procs(), 15))
u32.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)(lambda h, _: (u32.IsWindowVisible(h) and u32.GetWindowTextLengthW(h) and u32.ShowWindow(wt.HWND(h), 6), True)[1]), 0)
u32.SystemParametersInfoW(20, 0, '', 3)
@step('100')
def f(): scaling(100); start_meow(); place(200, 120, 1100, 700); series(100)
@step('live change')
def f(): scaling(150); place(200, 120, 1500, 850); check('scaled', u32.GetDpiForWindow(H(main_window()['h'])) == 144); series(150)
@step('clicks 150')
def f(): edge_clicks(150)
@step('clicks 100')
def f(): scaling(100); start_meow(); edge_clicks(100)
finish()
