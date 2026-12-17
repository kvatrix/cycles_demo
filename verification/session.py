"""Load, unload or rebuild the demo editor in the owned quiet CS2 session."""
import argparse,os,pathlib,queue,re,socket,struct,subprocess,sys,threading,time,uuid,xml.etree.ElementTree as ET
from quiet import open_test,place,process
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483
parser=argparse.ArgumentParser()
parser.add_argument('--start',action='store_true');parser.add_argument('--unload',action='store_true')
parser.add_argument('--build',action='store_true');parser.add_argument('--demo')
opts=parser.parse_args()
os.environ['CYCLES_TEST_STANDALONE']='1'
os.environ['CYCLES_TEST_DIRECT']='1'
if opts.demo and not re.fullmatch(r'[A-Za-z0-9_.-]+',opts.demo):parser.error('Expected a demo basename')
hlae=pathlib.Path.home()/'Desktop/HLAE_A/HLAE.exe'
cs2=ET.parse(pathlib.Path(os.environ['APPDATA'])/'HLAE/hlaeconfig.xml').findtext('.//CustomLoader/ProgramPath')
cold=process(dist,port) is None
p,bounds,display=open_test(dist,hlae,cs2,port)
exec((here/'vconsole.inc').read_text())
try:
    if not ready.wait(30):raise RuntimeError('VConsole unavailable')
    deadline=time.monotonic()+45
    while time.monotonic()<deadline:
        marker='DEMO_READY_'+uuid.uuid4().hex[:10];cmd('echo '+marker)
        end=time.monotonic()+.6
        try:
            while time.monotonic()<end:
                if q.get(timeout=max(.01,end-time.monotonic()))==marker:break
            else:continue
            break
        except queue.Empty:continue
    else:raise RuntimeError('Engine not ready')
    row=process(dist,port);place(row['hwnd'],bounds)
    reuse_direct=cold and not opts.unload and not opts.build
    if not reuse_direct:
        for _ in range(30):
            if any(l.startswith('cycles_demo: unloaded') for l in ask('mirv_cycles_demo unload',.1)):break
        else:raise RuntimeError('Cannot release editor')
    if not opts.unload:
        if opts.build:subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(here.parent/'Build.ps1'),'-EditorOnly'],check=True)
        if not reuse_direct and 'LoadLibraryA OK.' not in ask(f'mirv_loadlibrary "{dist / "cycles_demo.dll"}"'):raise RuntimeError('LoadLibrary failed')
        deadline=time.monotonic()+20
        while True:
            try:
                if any(l.startswith('cycles_demo:') for l in ask('mirv_cycles_demo status',.12)):break
            except RuntimeError as e:
                if 'did not accept' not in str(e):raise
            if time.monotonic()>deadline:raise RuntimeError('Editor window not ready')
            time.sleep(.2)
        if opts.demo:
            if any('demo=1 ' in l for l in ask('mirv_cycles_demo status')):ask('disconnect',.75)
            # Let the command reach the engine before closing the VConsole socket.
            ask('playdemo '+opts.demo,.75)
    status='cycles_demo: not loaded' if opts.unload else next(l for l in ask('mirv_cycles_demo status') if l.startswith('cycles_demo:'))
    if opts.unload!=(status=='cycles_demo: not loaded'):raise RuntimeError(status)
    print(f"CS2 PID {row['pid']} | {display} | {status}")
finally:s.close()
