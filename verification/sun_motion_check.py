"""Measure moving shadows against a stock control at each tick, with one camera."""
import pathlib,queue,socket,struct,threading,time,uuid
from quiet import process
from frame import np,png,shot
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port);assert row
exec((here/'vconsole.inc').read_text());assert ready.wait(8)
def run(c):return next(t for t in ask('mirv_cycles_demo '+c,.16) if t.startswith('cycles_demo:'))
def snap():return shot(row['hwnd'])
def changed(a,b):
    return int((np.max(np.abs(a-b),axis=2)>18).sum())
def area(im):return im[145:560,75:1170].astype(np.int16)
try:
    assert 'Greg' in run('players');run('menu hide');ask('hideconsole')
    run('sun default');run('shadows default');ask('spec_show_xray 0');ask('demo_timescale 1')
    imgs=[];effects=[];holds=[]
    for t in (2000,2300,2780,2000):
        ask('mirv_cmd clear');ask('demo_timescale .5');ask(f'demo_gototick {t-96} 0 1',.65);ask('demo_pause')
        ask('spec_autodirector 0');ask('spec_player Greg');ask('spec_mode 4');ask('mirv_input camera')
        ask('mirv_input position 1620 -1068 -305');ask('mirv_input angles 22 -87.5 0');ask('mirv_input fov 83')
        ask(f'mirv_cmd addAtTick {t} demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',3.6)
        status=run('status');assert f'tick={t} ' in status,(t,status)
        run('shadows default');a=snap();run('shadows animate');b=snap();c=snap()
        imgs.append(np.hstack([a,b])[::2,::2]);effects.append(area(b)-area(a));holds.append(changed(area(b),area(c)))
    f=here/f'sun-motion-{time.time_ns()}.png';png(f,np.vstack(imgs))
    drift=changed(effects[0],effects[-1]);motion=[changed(a,b) for a,b in zip(effects,effects[1:3])]
    print(f,'motion:',motion,'seek:',drift,'pause:',holds,flush=True)
    assert min(motion)>max(400,4*drift,4*max(holds))
finally:
    run('shadows default');ask('mirv_input end');ask('mirv_cmd clear');ask('demo_pause');ask('demo_timescale 1');s.close()
