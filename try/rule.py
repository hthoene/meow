"""rule.py: when Windows brings a window without focus to the front as it appears"""
import ctypes, ctypes.wintypes as wt, subprocess, time, itertools
u = ctypes.windll.user32; k = ctypes.windll.kernel32; u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
for f in ('CreateWindowExW', 'GetForegroundWindow', 'GetWindow', 'GetActiveWindow'): getattr(u, f).restype = ctypes.c_void_p
u.CreateWindowExW.argtypes = [wt.DWORD, wt.LPCWSTR, wt.LPCWSTR, wt.DWORD] + [ctypes.c_int] * 4 + [ctypes.c_void_p] * 4
u.SetWindowPos.argtypes = [ctypes.c_void_p, ctypes.c_void_p] + [ctypes.c_int] * 4 + [ctypes.c_uint]; u.ShowWindow.argtypes = [ctypes.c_void_p, ctypes.c_int]; u.SetForegroundWindow.argtypes = [ctypes.c_void_p]; u.DestroyWindow.argtypes = [ctypes.c_void_p]; u.GetWindow.argtypes = [ctypes.c_void_p, ctypes.c_uint]
print('build', __import__('sys').getwindowsversion()); t = wt.DWORD(); u.SystemParametersInfoW(0x2000, 0, ctypes.byref(t), 0); print('foreground lock timeout', t.value)
def pump(s=.15):
    m = wt.MSG(); e = time.time() + s
    while time.time() < e:
        while u.PeekMessageW(ctypes.byref(m), None, 0, 0, 1): u.TranslateMessage(ctypes.byref(m)); u.DispatchMessageW(ctypes.byref(m))
        time.sleep(.01)
def make():
    O = u.CreateWindowExW(0, 'Static', 'O', 0x02CF0000, 100, 100, 900, 700, None, None, None, None)
    P = u.CreateWindowExW(0, 'Static', 'P', 0x02CF0000, 110, 200, 800, 500, O, None, None, None); u.SetWindowPos(P, u.GetWindow(O, 3) or 0, 0, 0, 0, 0, 0x13)
    u.ShowWindow(O, 1); u.ShowWindow(P, 1); pump(); return O, P
EX, ST, MOVE = 0x08000080, 0x86040000, False
def mk(O): return u.CreateWindowExW(EX, 'Static', 'L', ST, 130, 190, 500, 300, O, None, None, None)
def order(**w):
    found = []
    def each(h, _):
        for n, x in w.items():
            if h == x: found.append(n + ('' if u.IsWindowVisible(ctypes.c_void_p(x)) else '-'))
        return True
    u.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)(each), 0); f = u.GetForegroundWindow(); return '>'.join(found) + ' fg=' + next((n for n, x in w.items() if x == f), 'foreign')
def act(h): u.SetWindowPos(h, 0, 0, 0, 0, 0, 3); u.SetForegroundWindow(h); pump()
def hide(h): u.SetWindowPos(h, 0, 0, 0, 0, 0, 0x80 | 0x10 | 2 | 0x200 | 1 | 4); pump()
HELP = {'O': 'activate owner', 'P': 'activate page', 'S': 'show', 'H': 'hide', 'X': 'other program', 'C': 'create list', 'M': 'minimize and restore'}
def play(seq, cmd):
    O, P = make(); L = 0; out = []; act(P)
    for c in seq:
        if c == 'C': L = mk(O); pump(.05)
        if c == 'O': act(O)
        if c == 'P': act(P)
        if c == 'S': MOVE and u.SetWindowPos(L, 0, 140, 195, 480, 40, 0x14); u.ShowWindow(L, cmd); pump(.1)
        if c == 'H': hide(L)
        if c == 'M': u.ShowWindow(O, 6); pump(.4); u.ShowWindow(O, 9); pump(.4)
        if c == 'X': u.SetForegroundWindow(note); pump(.3)
        out.append(c + ':' + order(L=L, P=P, O=O))
    print('NOACTIVATE' if cmd == 4 else 'NA        ', seq, ' | '.join(out), flush=True)
    for h in (L, P, O): u.DestroyWindow(h)
    pump(.05)
import os
q = subprocess.Popen(['notepad']); time.sleep(3); note = None
def each(h, _):
    global note
    b = ctypes.create_unicode_buffer(99); u.GetClassNameW(ctypes.c_void_p(h), b, 99)
    if b.value == 'Notepad': note = h
    return True
u.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, ctypes.c_void_p, ctypes.c_void_p)(each), 0); print('notepad', note)
for EX, ST, MOVE in itertools.product((0x08000080, 0x08200080, 0x00000080), (0x86040000, 0x86000000), (False, True)):
    print('NA   variant', hex(EX), hex(ST), MOVE)
    for q in ('CPOS', 'COSHPOS'): play(q, 4)
