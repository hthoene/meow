"""view.py exe scale: documents of JSON and XML with the real mouse and keyboard"""
import sys, threading, http.server; from win import *
exe, scale = sys.argv[1], int(sys.argv[2]); K = scale / 100; FLAGS = [] if scale == 100 else [f'--force-device-scale-factor={K}']
N = json.load(open(os.path.join(os.path.dirname(__file__), 'data.json'), encoding='utf-8'))
DOCS = {'/timetable.json': ('application/json', N['json']), '/timetable.xml': ('application/xml', N['xml']), '/draft.json': ('application/json', N['invalid']), '/blocked.json': ('text/plain', N['json'])}
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        kind, b = DOCS.get(s.path, ('text/html', '<!doctype html><title>Harbor</title><p>Harbor')); b = b.encode(); s.send_response(200); s.send_header('Content-Type', kind); s.send_header('Content-Length', str(len(b)))
        if 'blocked' in s.path: s.send_header('Content-Security-Policy', "default-src 'none'; sandbox")
        s.end_headers(); s.wfile.write(b)
    def log_message(*a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1', 8765), H).serve_forever, daemon=True).start(); U = 'http://127.0.0.1:8765'
d = os.path.join(os.environ['RUNNER_TEMP'], 'data'); f = d + '/profiles/profile-1/Meow'; os.makedirs(f); open(f + '/settings.json', 'w').write(json.dumps({'appearance': {'mode': 'dark', 'language': 'en', 'layout': {'tabs': 'top'}}, 'search': {'suggestions': False}})); os.environ['MEOW_DATA'] = d
def visit(address, part): key('ctrl', 'l'); type_text(address); key('enter'); time.sleep(1.8); return find(part)
BOX = "(()=>{const b=s=>{const q=document.querySelector(s)?.getBoundingClientRect();return q&&[q.x,q.y,q.right,q.bottom].map(v=>Math.round(v*devicePixelRatio*10)/10)};return [devicePixelRatio,b('.meow-json-xml-tools'),b('.meow-json-xml-tool'),b('.meow-json-xml-row'),b('.meow-json-xml-row-number'),b('.meow-json-xml-code'),document.documentElement.clientWidth*devicePixelRatio,document.querySelectorAll('.meow-json-xml-row').length]})()"
FONT = "(()=>{const s=getComputedStyle(document.querySelector('.meow-json-xml-code'));return [s.fontFamily.slice(0,60),s.fontSize,s.lineHeight,[...document.fonts].filter(f=>f.status==='loaded').map(f=>f.family)]})()"
p = start(exe, *FLAGS, U + '/'); time.sleep(2)
for path in DOCS:
    @step(path)
    def _():
        q = visit(U + path, path); u32.SetCursorPos(900, 1000); time.sleep(.3); box = q.js(BOX); check('shown', box[-1] > 5, box); say(q.js(FONT)); shot(path[1:].replace('.', '-') + f'-{scale}')
@step('search')
def _():
    q = visit(U + '/timetable.json', 'timetable.json'); key('ctrl', 'f'); time.sleep(.8); type_text('vienna'); time.sleep(.6); say(find('find-bar').js('document.body.innerText')); shot(f'search-{scale}'); key('esc'); time.sleep(.5)
    check('selected', q.js('getSelection().toString()') == 'Vienna'); key('ctrl', 'a'); key('ctrl', 'c'); time.sleep(.4)
    copied = subprocess.run(['powershell', '-c', '[Console]::OutputEncoding=[Text.Encoding]::UTF8;Get-Clipboard -Raw'], capture_output=True).stdout.decode().replace('\r\n', '\n').rstrip('\n'); check('copied', copied == N['json'].rstrip('\n'), (len(copied), len(N['json'])))
@step('local files')
def _():
    for n, b in {'a.json': N['json'], 'b.xml': N['xml'], 'c.rss': N['xml']}.items():
        open(os.path.join(d, n), 'w', encoding='utf-8', newline='').write(b); q = visit('file:///' + os.path.join(d, n).replace('\\', '/'), n); check(n, q.js(BOX)[-1] > 5, q.js('document.contentType'))
check('closes', close(p)); finish()
