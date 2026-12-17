"""Exercise the editor in the isolated, silent demo session only."""
import pathlib,queue,socket,struct,threading,time,uuid,os,sys,ctypes
from quiet import process
from frame import shot,png
here=pathlib.Path(__file__).resolve().parent
dist=here.parent/'dist'
port=47483
p=None
os.environ['CYCLES_TEST_STANDALONE']='1'
row=process(dist,port)
assert row and '-nosound' in row['cmd']
exec((here/'vconsole.inc').read_text())
assert ready.wait(8)
def run(text,span=.18):
    lines=ask(text,span)
    if lines:print(text,(' '.join(lines))[:420],flush=True)
    return lines
def click(x,y):
    for msg,button in [(512,0),(513,1),(514,0)]:
        for _ in range(12):
            ctypes.windll.user32.SendMessageW(row['hwnd'],512,1 if msg==514 else 0,x+(y<<16))
            time.sleep(.005)
        ctypes.windll.user32.SendMessageW(row['hwnd'],512,1 if msg==514 else 0,x+(y<<16))
        ctypes.windll.user32.SendMessageW(row['hwnd'],msg,button,x+(y<<16))
    time.sleep(.3)
    run('mirv_cycles_demo lights')
try:
    assert any('demo=1' in x for x in run('mirv_cycles_demo status'))
    for arg in sys.argv[1:]:
        if arg=='setup':
            for c in ['demo_pause','demo_gototick 1790 0 1','demo_pause','hideconsole','demoui 0','fps_max 90','mirv_input camera','mirv_input position -682 -2045 -94','mirv_input angles 22 115 0','mirv_input fov 85','mirv_cycles_demo menu show','mirv_cycles_demo page lights']:
                run(c,.9 if 'gototick' in c else .2)
        elif arg=='export':
            file=here/f'shake-{time.time_ns()}.cam'
            run('mirv_cycles_demo menu hide')
            run('mirv_cycles_demo shake on',.45)
            run(f'mirv_camio export start "{file}"')
            try:run('demo_resume',1.25)
            finally:
                run('demo_pause')
                run('mirv_camio export end')
                run('mirv_cycles_demo shake off')
            lines=file.read_text().splitlines()
            frames=[list(map(float,line.split())) for line in lines[4:] if line.strip()]
            assert len(frames)>8 and len(set(f[0] for f in frames))>2
            held=[(a,b) for a,b in zip(frames,frames[1:]) if a[0]==b[0]]
            assert held and all(a==b for a,b in held),'shake accumulated while paused'
            assert len(set(f[4] for f in frames))>2
            print(file,len(frames),'frames,',len(held),'stable paused pairs')
        elif arg=='shot':
            file=here/f'lighting-{time.time_ns()}.png'
            png(file,shot(row['hwnd']));print(file)
        elif arg.startswith('click:'):click(*map(int,arg[6:].split(',')))
        else:run(arg)
    run('mirv_cycles_demo lights')
finally:s.close()
