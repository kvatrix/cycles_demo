"""Compare the actual held world meshes, per-family finish and reset with a fixed camera."""
import pathlib,queue,socket,struct,threading,time,uuid
from quiet import process
from frame import np,png,shot
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port);assert row;exec((here/'vconsole.inc').read_text());assert ready.wait(8)
def run(c):return next(t for t in ask('mirv_cycles_demo '+c,.12) if t.startswith('cycles_demo:'))
def freeze(t):
    ask('mirv_cmd clear');ask(f'mirv_cmd addAtTick {t} demo_pause');ask('mirv_cmd enabled 1')
    ask('demo_resume',.45);assert f'tick={t} ' in run('status')
def snap():return shot(row['hwnd'])
try:
    assert 'Greg' in run('players');ask('demo_pause');ask('hideconsole');run('menu hide')
    ask('demo_timescale .5');ask('mirv_cmd clear');ask('demo_gototick 2610 0 1',.65);ask('demo_pause')
    ask('spec_autodirector 0');ask('spec_player Greg');ask('spec_mode 4');ask('spec_show_xray 0')
    ask('mirv_input camera');ask('mirv_input position 1705 -560 -251');ask('mirv_input angles 9 -159 0')
    ask('mirv_input fov 65');assert 'target' in run('target steam:76561198033569231')
    run('glove default');run('knife default');run('finish default')
    ask('mirv_cmd clear');ask('mirv_cmd addAtTick 2670 demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',2.8)
    assert 'tick=2670 ' in run('status')
    a=snap()
    run('knife Karambit');run('finish 13');run('glove "sporty / Vice"');freeze(2678);b=snap()
    run('glove "sporty / Hedge Maze"');c=snap()
    run('glove "slick / Crimson Weave"');freeze(2685);d=snap()
    run('knife default');run('finish default');run('glove default');freeze(2692);z=snap()
    path=here/f'world-equipment-{time.time_ns()}.png';png(path,np.vstack([a,b,c,d,z])[::2,::2]);print(path,flush=True)
    def colors(im):
        r,g,b=im[210:560,200:1100].astype(np.int16).transpose(2,0,1)
        return [int(m.sum()) for m in [(r>g+32)&(b>g+12),(g>r+16)&(g>b+32)]]
    values=list(map(colors,[a,b,c,d,z]));print('magenta, green:',values)
    assert values[1][0]>max(values[0][0],values[4][0])+80
    assert values[2][1]>max(values[1][1],values[3][1])+80
finally:
    run('glove default');run('finish default');run('knife default');ask('mirv_input end')
    ask('mirv_cmd clear');ask('demo_pause');ask('demo_timescale 1');s.close()
