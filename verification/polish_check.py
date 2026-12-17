"""In-game comparisons for the sun, shadows, and the same knife in two animation graphs."""
import argparse,pathlib,queue,re,socket,struct,threading,time,uuid
from quiet import process
from frame import shot,png,np
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
o=argparse.ArgumentParser();o.add_argument('feature',choices=['sun','knife','ui']);feature=o.parse_args().feature
row=process(dist,port)
if not row:raise RuntimeError('Start the quiet test session first')
exec((here/'vconsole.inc').read_text())
def run(cmd,span=.24):
    return next((r for r in ask('mirv_cycles_demo '+cmd,span) if r.startswith('cycles_demo:')),'')
def tick():
    line=run('status');m=re.search(r'demo=1 tick=(\d+)',line)
    if not m:raise RuntimeError('Demo is not playing: '+line)
    return int(m[1])
def pause_at(t,look=5):
    ask('mirv_cmd clear');ask(f'mirv_cmd addAtTick {t} demo_pause');ask('mirv_cmd enabled 1')
    ask(f'demo_gototick {t-35} 0 1',.75);ask('spec_player Greg',.2);ask(f'spec_mode {look}')
    if tick()<t:ask('demo_resume',3)
    if tick()!=t:raise RuntimeError(f'Expected tick {t}')
def shot_at(t):
    before=tick();image=shot(row['hwnd']);after=tick()
    if before!=t or after!=t:raise RuntimeError(f'Capture expected {t}, got {before}, {after}')
    return image
def image_file(label,frames):
    path=here/f'{label}-{time.time_ns()}.png'
    png(path,np.vstack([np.hstack(frames[i:i+2]) for i in range(0,len(frames),2)])[::2,::2] if len(frames)>1 else frames[0])
    print(path,flush=True)
def delta(a,b,area,threshold=20):
    x=a[area].astype(np.int16);y=b[area].astype(np.int16)
    return int((np.abs(x-y).max(axis=2)>threshold).sum())
try:
    assert ready.wait(10)
    if 'not loaded' in run('status'):
        assert 'LoadLibraryA OK.' in ask(f'mirv_loadlibrary "{dist / "cycles_demo.dll"}"')
    if 'demo=0 ' in run('status'):
        print(ask('playdemo lust2_nuke_1',2.75)[-8:],flush=True)
    end=time.monotonic()+45
    while time.monotonic()<end:
        roster=run('players');greg=re.search(r'\b(\d+):Greg\b',roster)
        if greg:break
    else:raise RuntimeError('Nuke fixture missing: '+roster)
    run('menu hide');ask('hideconsole');ask('fps_max 90');ask('spec_show_xray 0');ask('demo_timescale .25')
    if feature=='sun':
        t=3377;pause_at(t);run('sun default');run('shadows default');a=shot_at(t)
        run('sun warm');b=shot_at(t);run('sun default');c=shot_at(t)
        run('shadows east');d=shot_at(t);run('shadows west');e=shot_at(t);run('shadows default');f=shot_at(t)
        image_file('sun-shadows',[a,b,c,d,e,f])
        world=np.s_[140:550,48:1170]
        sun=delta(a,b,world);shadows=delta(d,e,world);noise=max(delta(a,c,world),delta(c,f,world))
        print('sun',sun,'shadows',shadows,'controls',noise,run('sun_status'),flush=True)
        if min(sun,shadows)<=max(450,noise*4):raise RuntimeError('Sun or shadow did not change above restoration noise')
    elif feature=='knife':
        # Seek once without a replacement so the first comparison starts from
        # the same POV and does not initialize the weapon during demo sign-on.
        pause_at(1400)
        run('knife_graph stock');run('target '+greg[1]);run('knife Karambit');run('finish 13')
        for t in [1436,1441]:
            images=[]
            for graph in ['stock','native','stock','native']:
                print(run('knife_graph '+graph));pause_at(t)
                images.append(shot_at(t));print(run('models'),flush=True)
            image_file(f'knife-attack-{t}',images)
            cursor=[]
            # Same Fade blade in all four shots. Its magenta region isolates
            # the movement from camera bob and the map behind the weapon.
            for image in images:
                r,g,b=image[348:550,360:950].transpose(2,0,1).astype(np.int16)
                _,x=np.where((r-g>32)&(b-g>10))
                cursor.append(round(float(np.median(x))+360) if len(x)>220 else None)
            print('blade centre x',cursor,flush=True)
            if all(x is not None for x in cursor):
                stock=cursor[::2];native=cursor[1::2]
                if min(stock)-max(native)>160 and max(abs(stock[0]-stock[1]),abs(native[0]-native[1]))<80:break
        else:raise RuntimeError('Knife motion difference is not established above replay noise')
    else:
        run('page settings');run('menu show')
        image_file('menu-keys',[shot(row['hwnd'])])
finally:
    try:
        if feature=='sun':run('sun default');run('shadows default')
        if feature=='knife':run('knife_graph native');run('finish default');run('knife default')
        ask('mirv_cmd clear');ask('demo_pause');ask('demo_timescale 1')
    finally:s.close()
