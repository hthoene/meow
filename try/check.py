import sys, threading, http.server
from win import *
class H(http.server.BaseHTTPRequestHandler):
    def log_message(s, *a): pass
    def do_GET(s):
        b = f'<!doctype html><title>{s.path}</title><h1>{s.path}</h1>'.encode(); s.send_response(200); s.send_header('Content-Type', 'text/html'); s.send_header('Content-Length', str(len(b))); s.end_headers(); s.wfile.write(b)
srv = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start(); A = f'http://127.0.0.1:{srv.server_port}'
env = {**os.environ, 'MEOW_DATA': os.path.join(os.environ['RUNNER_TEMP'], 'data')}
subprocess.Popen([sys.argv[1], f'--remote-debugging-port={PORT}', '--remote-allow-origins=*', A + '/one', A + '/two'], env=env)
U = ui(); wait(lambda: main_window(), 30); time.sleep(4)
STATE = "[document.hasFocus(),document.activeElement.id,document.getElementById('address').value]"
def tap(code, up=True): u32.keybd_event(code, 0, 0, 0); u32.keybd_event(code, 0, 2, 0)
def fast(text, pause):
    for ch in text: tap(u32.VkKeyScanW(ord(ch)) & 255); time.sleep(pause)
w = main_window(); click(w['x'] + w['w'] // 2, w['y'] + w['hh'] // 2)
def go(name, before, delay, text='hello'):
    for k in before: key(*k)
    time.sleep(.5); front = u32.GetForegroundWindow()
    if isinstance(name, tuple): fast('ra', .05); time.sleep(.5); name = name[0]
    u32.keybd_event(17, 0, 0, 0); tap(84); u32.keybd_event(17, 0, 2, 0); time.sleep(delay); fast(text, .03); time.sleep(.8)
    v = U.js(STATE); check(f'{name}, {delay} s', v[0] and v[2] == text, f'{v} from {front:#x} now {u32.GetForegroundWindow():#x}')
page, bar = [('ctrl', '1')], [('ctrl', '1'), ('ctrl', 'l')]
check('the page has the keyboard first', not U.js(STATE)[0])
for d in (.03, .1, .3): go('page', page, d)
for d in (0, .01, .02, .03, .05, .1, .3): go('address bar', bar, d)
for d in (.03, .1, .3): go('address bar of an empty tab', [('ctrl', 't')], d)
go(('address bar with a list',), bar, .1)
for i in range(10): go(f'again {i}', bar, .03)
shot('end')
key('ctrl', 'l'); key('ctrl', '1'); time.sleep(.5); check('the page gets the keyboard', not U.js(STATE)[0], U.js(STATE))
finish()
