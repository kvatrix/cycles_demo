"""On one paused POV or world view, distinguish seed, wear, repeat, and reset."""
import argparse,pathlib,queue,re,socket,struct,threading,time,uuid
from frame import shot,png,np
from quiet import process
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
parser=argparse.ArgumentParser();parser.add_argument('--world',action='store_true');opts=parser.parse_args()
row=process(dist,port);assert row
exec((here/'vconsole.inc').read_text());assert ready.wait(8)
def run(c):return next(l for l in ask('mirv_cycles_demo '+c,.15) if l.startswith('cycles_demo:'))
def seek():
    if opts.world:
        ask('mirv_cmd clear');ask('demo_pause');ask('demo_gototick 2606 0 1',.85);ask('demo_pause')
        ask('spec_mode 4');ask('spec_player Greg');ask('mirv_input camera')
        ask('mirv_input position 1705 -560 -251');ask('mirv_input angles 9 -159 0');ask('mirv_input fov 65')
        ask('mirv_cmd addAtTick 2670 demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',2.7)
        assert 'tick=2670 ' in run('status')
        ask('mirv_input position 1705 -560 -251');ask('mirv_input angles 9 -159 0');ask('mirv_input fov 65')
        return
    ask('mirv_input end')
    ask('mirv_cmd clear');ask('demo_pause');ask('demo_gototick 2520 0 1',.85);ask('demo_pause')
    ask('spec_mode 5');ask('spec_player Greg');ask('mirv_cmd addAtTick 2600 demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',3.1)
    assert 'tick=2600 ' in run('status') and 'target=1' in run('held_state')
def frame():return shot(row['hwnd'])
def paint(seed,wear):
    assert 'Case Hardened' in run(f'paint {kit} {seed} {wear}');deadline=time.monotonic()+12
    while time.monotonic()<deadline:
        state=run(f'paint_state {kit}')
        if 'state=0' in state:break
        if 'state=2' in state:raise RuntimeError(state)
    else:raise RuntimeError('Native composite did not complete: '+state+' '+run('held_state'))
    # Native resource completion and first rendered use are separate stages.
    ask('echo paint_frame',.65);return frame()
def diff(a,b):
    roi=np.s_[270:450,375:502] if opts.world else np.s_[374:606,475:885]
    v=np.abs(a[roi].astype(np.int16)-b[roi]);return int((v.max(axis=2)>20).sum())
try:
    deadline=time.monotonic()+45
    while 'Greg' not in run('players'):
        if time.monotonic()>deadline:raise RuntimeError('Nuke did not load')
    ask('hideconsole');ask('demo_timescale .5');ask('spec_autodirector 0');run('menu hide');run('target steam:76561198033569231')
    run('knife Karambit');run('finish default');seek();stock=frame()
    kit=int(re.search(r'paint_id=(\d+)',run('paint_id KARAMBIT / aq_oiled'))[1])
    a=paint(0,.05);b=paint(661,.05);w=paint(661,.9);again=paint(661,.05)
    # A previously unused parameter must also reach the native renderer.
    fresh=paint(417,.37);run('finish default');ask('echo reset',.4);reset=frame()
    roi=np.s_[235:475,320:640] if opts.world else np.s_[336:616,430:950]
    label='world-' if opts.world else ''
    f=here/f'paint-{label}seed-wear-{time.time_ns()}.png';png(f,np.vstack([np.hstack([im[roi] for im in seq]) for seq in ((stock,a,b),(w,again,fresh),(reset,stock,reset))]));print(f)
    counts=[diff(a,b),diff(b,w),diff(a,stock),diff(b,fresh),diff(b,again),diff(stock,reset)];print('native seed / wear / stock / new parameters / repeated / reset:',counts,flush=True)
    assert min(counts[:4])>max(90,4*max(counts[4:])),counts
finally:
    run('finish default');run('knife default');ask('demo_pause');ask('mirv_input end');ask('mirv_cmd clear');ask('demo_timescale 1');s.close()
