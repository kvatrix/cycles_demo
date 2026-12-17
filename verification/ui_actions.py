"""Exercise the real ImGui controls without moving the desktop pointer."""
import ctypes as C,pathlib,queue,socket,struct,threading,time,uuid
from ctypes import wintypes as W
from quiet import process
from frame import shot,png,np
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port);assert row and row['hwnd']
hwnd=row['hwnd'];keyboard=C.windll.user32.PostMessageW
keyboard.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM];keyboard.restype=W.BOOL
exec((here/'vconsole.inc').read_text())
def run(cmd,span=.25):return ask('mirv_cycles_demo '+cmd,span)
def post(msg,w=0,l=0):
    if not keyboard(hwnd,msg,w,l):raise C.WinError()
def move(x,y):post(0x200,0,(y<<16)|x)
def click(x,y):
    move(x,y);time.sleep(.12);post(0x201,1,(y<<16)|x);time.sleep(.07);post(0x202,0,(y<<16)|x);time.sleep(.25)
def tap(key):
    post(0x100,key,1);time.sleep(.07);post(0x101,key,(1<<30)|(1<<31)|1);time.sleep(.25)
def save(label,im):
    path=here/f'{label}-{time.time_ns()}.png';png(path,im);print(path,flush=True)
def delta(a,b,box):
    return int((np.abs(a[box].astype(np.int16)-b[box]).max(axis=2)>25).sum())
try:
    assert ready.wait(8)
    assert any('demo=1 ' in r for r in run('status'))
    ask('hideconsole');ask('demo_pause');run('page settings');run('menu show')
    original=shot(hwnd);assert original.shape[:2]==(720,1280)
    click(838,122);tap(0x77);rebound=shot(hwnd) # F8
    save('menu-key-rebound',rebound);tap(0x77);hidden=shot(hwnd);tap(0x77);shown=shot(hwnd)
    panel=np.s_[95:234,435:1000]
    if delta(rebound,hidden,panel)<10000 or delta(rebound,shown,panel)>1500:raise RuntimeError('F8 did not close and reopen the rebound menu')
    click(881,178);run('page skins')
    click(840,132);menu=shot(hwnd)
    for _ in range(12):move(806,206);time.sleep(.055)
    hover=shot(hwnd);save('agent-hover',hover)
    if delta(menu,hover,np.s_[160:510,740:1280])<2500:raise RuntimeError('Agent tooltip not visible')
    tap(0x1b);run('page settings')
    click(730,235)
    result=run('status',.7);print(row['pid'],result,flush=True)
    if 'cycles_demo: not loaded' not in result:raise RuntimeError('Unload button left the editor loaded')
finally:s.close()
