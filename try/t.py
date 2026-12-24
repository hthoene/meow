"""t.py exe part: the text tool of PDFs on Windows (#105). Parts: write, close, protected"""
import sys, threading, http.server, shutil; from win import *; import win
win.VK.update(end=35)
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import pdfgen
exe, part = sys.argv[1], sys.argv[2]; PDF = pdfgen.make(); SECRET = 'Geheimtext'; U = 'http://127.0.0.1:8765'
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        is_pdf = s.path.endswith('.pdf'); b = PDF if is_pdf else b'<!doctype html><title>Harbor</title><h1>Harbor'
        s.send_response(200); s.send_header('Content-Type', 'application/pdf' if is_pdf else 'text/html'); s.send_header('Content-Length', str(len(b))); s.end_headers(); s.wfile.write(b)
    def log_message(*a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1', 8765), H).serve_forever, daemon=True).start()
T = os.environ['RUNNER_TEMP']; D = os.path.join(T, 'data'); os.makedirs(D + '/profiles/profile-1/Meow'); os.environ['MEOW_DATA'] = D
json.dump({'appearance': {'mode': 'dark', 'language': 'en'}, 'search': {'suggests': False}}, open(D + '/profiles/profile-1/Meow/settings.json', 'w'))
class KI(ctypes.Structure): _fields_ = [('vk', wt.WORD), ('scan', wt.WORD), ('flags', wt.DWORD), ('time', wt.DWORD), ('extra', ctypes.c_void_p), ('pad', ctypes.c_byte * 8)]
class IN(ctypes.Structure): _fields_ = [('type', wt.DWORD), ('ki', KI)]
def uni(text):
    for ch in text:
        for f in (4, 6): i = IN(1, KI(0, ord(ch), f, 0, None)); u32.SendInput(1, ctypes.byref(i), ctypes.sizeof(IN))
        time.sleep(.02)
    time.sleep(.3)
def views(): return [t for t in targets() if 'mhjfbmdgcfjbbpaeojofohoefgiehjai' in t['url']]
def view():
    for t in views():
        p = Page(t)
        if p.js('document.visibilityState') == 'visible': return p
    raise Exception('no PDF is visible')
R = "document.querySelector('pdf-viewer').shadowRoot"; B = R + ".querySelector('#toolbar').shadowRoot"
ALL = "(()=>{const p=" + R + ".querySelector('viewer-text-side-panel')||" + R + ".querySelector('viewer-text-bottom-toolbar');const all=r=>[...r.querySelectorAll('*')].flatMap(e=>e.shadowRoot?[e,...all(e.shadowRoot)]:[e]);return all(p.shadowRoot)})()"
NOTES = R + ".querySelector('ink-text-annotations').shadowRoot"; TEXT = NOTES + ".querySelector('ink-text-box')"
def spot(e, a=.5, b=.5):
    q = wait(lambda: view().js(f"(()=>{{const e={e};if(!e)return null;const q=e.getBoundingClientRect();return [q.x+q.width*{a},q.y+q.height*{b},devicePixelRatio]}})()"), 5)
    if not q: raise Exception('missing: ' + e[-80:])
    w = page_window(); return w['x'] + q[0] * q[2], w['y'] + q[1] * q[2]
def tap(e, a=.5, b=.5): click(*spot(e, a, b)); time.sleep(.3)
def in_page(x, y): w = page_window(); click(w['x'] + x, w['y'] + y); time.sleep(.3)
def box(): return view().js("(()=>{const b=" + R + ".querySelector('ink-text-annotations')?.shadowRoot.querySelector('ink-text-box');if(!b)return null;const t=b.shadowRoot.querySelector('#textbox'),q=b.getBoundingClientRect(),c=getComputedStyle(t);return {open:getComputedStyle(b).display!=='none',text:t.value,at:[q.x,q.y,q.width,q.height].map(Math.round),size:c.fontSize,color:c.color}})()")
def state(): return view().js("(()=>{const b=" + B + ";return {undo:!b.querySelector('#undo').disabled,redo:!b.querySelector('#redo').disabled}})()")
def texts(): return view().js(NOTES + ".querySelectorAll('.placeholder').length")
def ready(): r = wait(lambda: views() and view().js("(()=>{const b=" + B + ".querySelector('#text-annotate');return !!b&&!b.disabled})()"), 25); time.sleep(1); check('the tool is there', r); return r
def tool(): tap(B + ".querySelector('#text-annotate')"); time.sleep(.6)
def button(i): tap(B + f".querySelector('#{i}')"); time.sleep(.5)
def cards(): return [p for t in targets() if 'question-card.html' in t['url'] for p in [Page(t)] if p.js("document.visibilityState==='visible'&&!document.querySelector('#dialog').closest('[hidden]')&&!document.querySelector('#dialog').hidden")]
def question(): p = wait(cards, 6); return p and p[0].js("document.querySelector('#dialog').innerText.replace(/\\n+/g,' / ')")
def visible(): return [w for w in windows() if w['owner'] and w['cls'].startswith('Chrome_WidgetWin') and 100 < w['w'] < 700 and w['hh'] < 500]
def answer(text):
    """Like a user: looks at the question first, then clicks with the real mouse"""
    time.sleep(1); p = cards()[0]; q = p.js(f"(()=>{{const q=[...document.querySelectorAll('#dialog button')].find(b=>b.innerText.trim()==={json.dumps(text)}).getBoundingClientRect();return [q.x+q.width/2,q.y+q.height/2,innerWidth,innerHeight]}})()")
    w = next(w for w in visible() if abs(w['w'] - q[2]) < 3 and abs(w['hh'] - q[3]) < 3); click(w['x'] + q[0], w['y'] + q[1]); gone = wait(lambda: not cards(), 5); check('answered ' + text, gone, (w['x'], w['y'], q)); gone or shot('still-asks')
def alive(name): time.sleep(.5); check('alive: ' + name, m.poll() is None, len(procs()))
def save(name):
    path = os.path.join(SHOTS, name + '.pdf'); D_ = B + ".querySelector('#downloads').shadowRoot"; tap(D_ + ".querySelector('#save')"); time.sleep(.6); tap(D_ + ".querySelector('#save-edited')")
    d = wait(lambda: next((w for w in windows() if w['cls'] == '#32770'), None), 10); time.sleep(1); shot('dialog-' + name); check('dialog for saving', d)
    key('ctrl', 'a'); uni(os.path.abspath(path)); key('enter'); check('saved ' + name, wait(lambda: os.path.exists(path) and os.path.getsize(path) > len(PDF), 10), os.path.exists(path) and os.path.getsize(path)); time.sleep(1); return path
def send(c, p): p.js(f'window.meow.send({json.dumps(json.dumps(c))})')
def uis(): return [Page(t) for t in targets() if t['url'] == 'meow://ui/index.html']
def hand(*a): subprocess.run([exe, *a], timeout=30)
def readable():
    found = []
    for root, _, files in [*os.walk(D), *os.walk(os.environ['TEMP'])]:
        for f in files:
            try: b = open(os.path.join(root, f), 'rb').read()
            except OSError: continue
            if SECRET.encode() in b or SECRET.encode('utf-16le') in b: found.append(f)
    return found
m = start(exe, *(['--profile=1', U + '/harbor'] if part == 'protected' else [U + '/harbor'])); first = main_window()['h']; u32.ShowWindow(first, 3); time.sleep(1)
if part != 'protected': go(U + '/form.pdf'); ready(); shot('bar')
if part == 'write':
    @step('fill')
    def _(): f = page_window(); r = view().js("[innerWidth,devicePixelRatio]"); say('page', f, r); shot('empty')
    @step('write')
    def _():
        tool(); in_page(800, 600); check('box opens', box()['open'], box()); uni('Gleis 7: Grüße aus Köln, Straße ß ÄÖÜ €'); check('typed', box()['text'].endswith('Straße ß ÄÖÜ €'), box()); shot('typed')
        view().js(f"(()=>{{const e={ALL}.find(e=>e.id==='sizeSelect');e.value='24';e.dispatchEvent(new Event('change',{{bubbles:true}}))}})()"); tap(f"{ALL}.find(e=>e.localName==='ink-color-selector').shadowRoot.querySelectorAll('input')[19]"); b = box(); check('size and colour', b['size'] == '24px' and b['color'] != 'rgb(0, 0, 0)', b); shot('styled')
    @step('move')
    def _():
        a = box()['at']; x, y = spot(TEXT, .3, 0); y += 3; u32.SetCursorPos(int(x), int(y)); time.sleep(.2); u32.mouse_event(2, 0, 0, 0, 0)
        for i in range(1, 11): u32.SetCursorPos(int(x + 8 * i), int(y + 6 * i)); time.sleep(.03)
        u32.mouse_event(4, 0, 0, 0, 0); time.sleep(.5); b = box()['at']; check('moved', b[0] - a[0] == 80 and b[1] - a[1] == 60, (a, b)); shot('moved')
    @step('undo')
    def _():
        in_page(1200, 880); check('done', not box()['open'] and state()['undo'], state()); button('undo'); check('undone', not state()['undo'] and state()['redo'], state()); shot('undone'); button('redo'); check('back again', state()['undo'], state()); alive('undo')
    @step('form')
    def _():
        # the field for the name, 160..420 x 600..622 from below on a page of 612x792 points, in the middle of the area
        tool(); f = view().js("(()=>{const s=" + R + ".querySelector('#scroller').getBoundingClientRect();return [s.x,s.y,s.width,s.height]})()"); say('area', f); shot('before-form')
        k = 96 / 72; left = f[0] + (f[2] - 16 - 612 * k) / 2; in_page(left + 200 * k, f[1] + 3 + (792 - 611) * k); uni('Jörg Weiß'); shot('form'); alive('form')
    P = []
    @step('save')
    def _(): P.append(save('both')); alive('saved'); check('nothing left to save', not cards())
    @step('open again')
    def _():
        go('file:///' + P[0].replace('\\', '/')); ready(); shot('again'); tool(); check('text can still be changed', texts() == 1, texts()); tap(NOTES + ".querySelector('.placeholder')"); check('same text', 'Straße ß ÄÖÜ €' in box()['text'], box()); key('end'); uni(' neu'); key('esc'); save('second'); alive('second')
if part == 'close':
    def write(t): tool(); in_page(800, 600); uni(t); check('typed ' + t, box()['text'] == t, box())
    @step('while typing')
    def _(): write('Noch nicht fertig'); key('ctrl', 'w'); q = question(); check('asks while typing', q, q); shot('question'); answer('Stay'); check('text is still there', box()['text'] == 'Noch nicht fertig', box())
    @step('finished text')
    def _(): in_page(1200, 880); check('finished', state()['undo'], state()); key('ctrl', 'w'); q = question(); check('asks with finished text', q, q); answer('Leave'); check('closed', wait(lambda: not views(), 5)); alive('closed')
    @step('reload and window')
    def _():
        go(U + '/form.pdf'); ready(); write('Zweiter'); key('ctrl', 'r'); q = question(); check('asks before reloading', q, q); answer('Stay'); u32.PostMessageW(main_window()['h'], 0x10, 0, 0); q = question(); check('asks before the window closes', q, q); shot('window'); answer('Leave'); check('ended well', wait(lambda: m.poll() is not None, 15) and m.poll() == 0, m.poll())
if part == 'protected':
    @step('profile')
    def _():
        send({'type': 'createProfile', 'look': {'name': 'Protected'}, 'password': 'smoke test'}, uis()[0]); check('second window', wait(lambda: len(uis()) > 1, 20)); n = os.listdir(D + '/protected'); say(n); global i; i = next(x for x in n if x.startswith('profile-')).split('-')[1].split('.')[0]; time.sleep(2)
        u32.PostMessageW(first, 0x10, 0, 0); check('only the protected one', wait(lambda: len([t for t in targets() if t['url'] == 'meow://ui/index.html']) == 1, 10)); time.sleep(1); hand(f'--profile={i}', U + '/form.pdf'); u32.ShowWindow(main_window()['h'], 3); ready()
    @step('write and save')
    def _(): tool(); in_page(800, 600); uni(SECRET + ' äöüß'); check('typed', box()['text'] == SECRET + ' äöüß', box()); shot('typed'); in_page(1200, 880); global P; P = save('protected'); alive('saved')
    @step('again')
    def _(): hand(f'--profile={i}', P); time.sleep(3); ready(); tool(); check('text is there', texts() == 1, texts()); shot('again'); alive('again')
    @step('traces')
    def _(): m.kill(); wait(lambda: not procs(), 10); r = readable(); check('nothing readable', not r, r)
try: say('log', [l for l in open(os.path.join(D, 'meow.log'), encoding='utf-8') if 'ERROR' in l or 'panick' in l][:8])
except OSError as e: say('no log', e)
for p in procs(): p.kill()
finish()
