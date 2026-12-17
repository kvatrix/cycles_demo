"""Opt-in standalone editor validation with an unmodified HLAE DLL."""
import ctypes as C,json,os,pathlib,queue,socket,struct,sys,threading,time,uuid,xml.etree.ElementTree as ET
from ctypes import wintypes as W
os.environ['CYCLES_TEST_DIRECT']='1'
sys.argv.append('--start')
from quiet import open_test,process,place
from frame import shot,png,np
here=pathlib.Path(__file__).resolve().parent
dist=pathlib.Path(os.environ['CYCLES_TEST_DIST']) if os.environ.get('CYCLES_TEST_DIST') else here.parent/'dist';port=47483;p=None
hlae=pathlib.Path.home()/'Desktop/HLAE_A/HLAE.exe'
cs2=ET.parse(pathlib.Path(os.environ['APPDATA'])/'HLAE/hlaeconfig.xml').findtext('.//CustomLoader/ProgramPath')
p,bounds,display=open_test(dist,hlae,cs2,port)
exec((here/'vconsole.inc').read_text())
def image(label,row):
    file=here/f'{label}-{time.time_ns()}.png';im=shot(row['hwnd']);png(file,im);print(file,flush=True);return im
try:
    assert ready.wait(30)
    end=time.monotonic()+70
    while time.monotonic()<end:
        token='STANDALONE_'+uuid.uuid4().hex[:8];cmd('echo '+token)
        try:
            deadline=time.monotonic()+.7
            while time.monotonic()<deadline:
                if q.get(timeout=max(.01,deadline-time.monotonic()))==token:break
            else:continue
            break
        except queue.Empty:continue
    else:raise RuntimeError('Engine did not accept input')
    row=process(dist,port);place(row['hwnd'],bounds);print(row,flush=True)
    # Stock HLAE has no editor command. This must not gate the editor.
    print('original HLAE:',ask('mirv_cycles_demo status'),flush=True)
    before=image('standalone-main-menu',row)
    u=C.windll.user32;u.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]
    def key(vk):
        u.PostMessageW(W.HWND(row['hwnd']),0x100,vk,1);time.sleep(.08)
        u.PostMessageW(W.HWND(row['hwnd']),0x101,vk,(1<<30)|(1<<31)|1)
    key(0x2d);ask('echo menu_hidden',.45);hidden=image('standalone-hidden',row)
    key(0x2d);ask('echo menu_shown',.45);shown=image('standalone-visible',row)
    count=int((np.abs(before[90:580,300:995].astype(np.int16)-hidden[90:580,300:995]).max(axis=2)>25).sum())
    if count<20000:raise RuntimeError(f'Insert did not change standalone menu ({count})')
    ask('playdemo lust2_nuke_1',3);ask('demo_gototick 1400 0 1',1);ask('demo_pause',.4)
    image('standalone-demo',row)
finally:s.close()
