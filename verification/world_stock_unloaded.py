"""The recording must show just its own blade after editor unload and a seek."""
import pathlib,queue,socket,struct,threading,time,uuid
from quiet import process
from frame import np,png,shot
from blade_reference import match
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port);assert row;exec((here/'vconsole.inc').read_text());assert ready.wait(8)
def run(c):return ' '.join(ask('mirv_cycles_demo '+c))
def seek():
    ask('mirv_cmd clear');ask('demo_pause');ask('demo_gototick 2600 0 1',.9);ask('demo_pause');ask('spec_autodirector 0')
    ask('spec_player Greg');ask('spec_mode 4');ask('mirv_input camera');ask('mirv_input position 1705 -560 -251')
    ask('mirv_input angles 9 -159 0');ask('mirv_input fov 65');ask('mirv_cmd addAtTick 2670 demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',2.8)
try:
    assert ':Greg' in run('players');run('menu hide');ask('hideconsole');ask('demo_timescale .5');run('target steam:76561198033569231')
    run('knife Karambit');run('finish 13');run('finish 16');run('glove sporty / Vice');run('glove_paint 661 0.2')
    seek();active=shot(row['hwnd']);print('active knife, gloves and holstered rifle',flush=True)
    for _ in range(10):
        if 'unloaded' in run('unload'):break
    else:raise AssertionError('editor still loaded')
    immediate=shot(row['hwnd']);seek();rewound=shot(row['hwnd'])
    f=here/f'world-knife-unloaded-{time.time_ns()}.png';png(f,np.hstack((active,immediate,rewound))[::2,::2]);print(f,flush=True)
    # Restoring the wearer model resets CS2's paused animation graph. Its
    # geometry comparison is meaningful after the recording supplies a pose.
    print('fresh recorded pose:',match(rewound,False),flush=True)
    def glove(im):
        r,g,b=im[215:340,825:1005].astype(np.int16).transpose(2,0,1)
        return int(((r>g+32)&(b>g+10)).sum())
    counts=list(map(glove,(active,immediate,rewound)));print('glove active / unload / seek',counts,flush=True)
    assert counts[0]>500 and max(counts[1:])<60,counts
finally:
    ask('demo_pause');ask('mirv_input end');ask('demo_timescale 1');ask('mirv_cmd clear')
    if 'unloaded' in run('unload'):ask(f'mirv_loadlibrary "{dist/"cycles_demo.dll"}"')
    s.close()
