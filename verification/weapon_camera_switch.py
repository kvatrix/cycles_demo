"""Repeat the same POV -> roaming -> POV timeline stock/assigned/stock."""
import pathlib,queue,socket,struct,threading,time,uuid
from quiet import process
from frame import np,png,shot
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port);assert row;exec((here/'vconsole.inc').read_text());assert ready.wait(8)
def run(c):return next(t for t in ask('mirv_cycles_demo '+c,.15) if t.startswith('cycles_demo:'))
def step(t,span):
    ask('mirv_cmd clear');ask(f'mirv_cmd addAtTick {t} demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',span)
    status=run('status');assert f'tick={t} ' in status,(t,status)
def shotstate():
    print(run('held_state'),flush=True);return shot(row['hwnd'])
def eye():
    ask('mirv_input end');ask('spec_mode 5');ask('spec_player Greg')
try:
    deadline=time.monotonic()+45
    while ':Greg' not in run('players'):
        if time.monotonic()>deadline:raise RuntimeError('Nuke fixture did not open')
    run('menu hide');ask('hideconsole');ask('demo_pause');ask('spec_autodirector 0');ask('demo_timescale .5')
    assert 'target ' in run('target steam:76561198033569231')
    imgs=[]
    for assigned in [False,True,False]:
        eye();run('knife default');run('finish default');ask('mirv_cmd clear');ask('demo_gototick 2520 0 1',.85);ask('demo_pause');eye()
        if assigned:run('knife Karambit');run('finish 13')
        step(2600,3.1);first=shotstate()
        ask('spec_mode 4');ask('mirv_input camera');ask('mirv_input position 1705 -560 -251')
        ask('mirv_input angles 9 -159 0');ask('mirv_input fov 65');step(2670,2.8);world=shotstate()
        eye();cut=shotstate();step(2702,1.6);last=shotstate()
        imgs.append((first,world,cut,last))
    f=here/f'weapon-camera-switch-{time.time_ns()}.png';png(f,np.vstack([np.hstack(i) for i in imgs])[::2,::2]);print(f,flush=True)
    def fade(im):
        r,g,b=im[200:640,320:1150].astype(np.int16).transpose(2,0,1)
        return int(((r>g+32)&(b>g+10)).sum())
    colors=[[fade(i) for i in r] for r in imgs];print(colors,flush=True)
    for j in (0,1,3):assert colors[1][j]>max(colors[0][j],colors[2][j])+120,(j,colors)
finally:
    run('knife default');run('finish default');ask('mirv_input end');ask('mirv_cmd clear');ask('demo_pause');ask('demo_timescale 1');s.close()
