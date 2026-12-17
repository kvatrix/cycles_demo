"""Compare a compatible glove finish on paused recorded players."""
import argparse,pathlib,queue,socket,struct,threading,time,uuid,re,json
from quiet import process
from frame import shot,png,np
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port)
options=argparse.ArgumentParser()
options.add_argument('--finish',default='Hard Knuckle / Olive',choices=[v[0] for v in json.loads((here.parent/'gloves.json').read_bytes())])
preset=options.parse_args().finish
if not row:raise RuntimeError('Test session required')
exec((here/'vconsole.inc').read_text())
def unload():
    for _ in range(20):
        if any(l.startswith('cycles_demo: unloaded') for l in ask('mirv_cycles_demo unload',.05)):return
    raise RuntimeError('Unload timed out')
try:
    assert ready.wait(8);unload();ask(f'mirv_loadlibrary "{dist / "cycles_demo.dll"}"')
    ask('disconnect',1);ask('playdemo lust2_nuke_1',2);end=time.monotonic()+45
    while time.monotonic()<end:
        if '1:Greg' in ' '.join(ask('mirv_cycles_demo players')):break
    else:raise RuntimeError('Nuke fixture unavailable')
    ask('mirv_cycles_demo menu hide');ask('mirv_cmd clear');ask('mirv_cmd addAtTick 1400 demo_pause');ask('mirv_cmd enabled 1')
    ask('demo_gototick 1300 0 1',.6);ask('demo_resume',1.9)
    def tick():
        return int(re.search(r'demo=1 tick=(\d+)',' '.join(ask('mirv_cycles_demo status')))[1])
    locked=tick()
    if tick()!=locked or abs(locked-1400)>1:raise RuntimeError('Failed to lock demo')
    for i in range(10):
        ask('spec_next',.4);a=shot(row['hwnd'])
        ask(f'mirv_cycles_demo glove "{preset}"',.4);b=shot(row['hwnd'])
        status=ask('mirv_cycles_demo status');ask('mirv_cycles_demo glove default',.4);c=shot(row['hwnd'])
        def diff(x,y):return int((np.max(np.abs(x[365:610,600:985].astype(np.int16)-y[365:610,600:985]),axis=2)>15).sum())
        change,noise=diff(a,b),diff(a,c);print(i+1,change,noise,status,flush=True)
        if tick()!=locked:raise RuntimeError('Demo advanced')
        if change>max(100,5*noise):
            roster=' '.join(ask('mirv_cycles_demo players'))
            slots=re.findall(r'\b(\d+):',roster);matches=[];unchanged=[]
            for slot in slots:
                ask(f'mirv_cycles_demo target {slot}',.05)
                ask(f'mirv_cycles_demo glove "{preset}"',.25);selected=shot(row['hwnd'])
                ask('mirv_cycles_demo glove default',.2);restored=shot(row['hwnd'])
                if tick()!=locked or diff(a,restored)>max(20,noise*2):raise RuntimeError('Glove reset or pause failed')
                d=diff(b,selected)
                if d<max(20,change*.12):matches.append(slot)
                elif diff(a,selected)<max(20,change*.12):unchanged.append(slot)
            print('same as global:',matches,'unaffected:',unchanged,flush=True)
            if len(matches)!=1 or len(unchanged)!=len(slots)-1 or not unchanged:raise RuntimeError('Cannot isolate glove owner')
            png(here/f'gloves-player-{time.time_ns()}.png',np.hstack((a,b,c))[::2,::2]);break
    else:raise RuntimeError('No visible glove replacement on these ten POVs.')
finally:
    try:ask('mirv_cmd clear');unload()
    finally:s.close()
