"""Verify posed-copy rendering, demo-time motion and restoration on one death."""
import argparse,pathlib,queue,socket,struct,threading,time,uuid,re
from quiet import process
from frame import shot,png,np
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port)
if not row:raise RuntimeError('Test session required')
options=argparse.ArgumentParser()
options.add_argument('--fixture',choices=['mirage','dust2'],default='mirage')
fixture=options.parse_args().fixture
demo,steam,seek,stop,position,angles={
    'mirage':('6mir003837203752389968079_0063776920','76561198739660621',1790,1876,'-682 -2045 -94','22 115 0'),
    'dust2':('4dust003837201905554030708_1959557709','76561198147721830',2680,2750,'665 377 88','33 -105 0'),
}[fixture]
exec((here/'vconsole.inc').read_text())
def unload():
    for _ in range(20):
        if any(l.startswith('cycles_demo: unloaded') for l in ask('mirv_cycles_demo unload',.05)):return
    raise RuntimeError('Unload timed out')
def tick():
    return int(re.search(r'demo=1 tick=(\d+)',' '.join(ask('mirv_cycles_demo status',.005)))[1])
def run(c,span=.25):
    return ' '.join(ask('mirv_cycles_demo '+c,span))
def state(expected):
    text=run('ragdoll_state')
    copies=int(re.search(r'copies=(\d+)',text)[1]);posed=int(re.search(r'posed=(\d+)',text)[1])
    assert copies>=expected if expected else copies==0,text
    if expected:assert posed==copies and 'pose=86 ' in text,text
    print(text,flush=True)
    return text
def play_to(at,speed=.5):
    ask('mirv_cmd clear');ask(f'mirv_cmd addAtTick {at} demo_pause');ask('mirv_cmd enabled 1')
    current=tick();assert current<at
    ask(f'demo_timescale {speed}');ask('demo_resume',(at-current)/64/speed+.6)
    deadline=time.monotonic()+5
    current=tick()
    while current<at and time.monotonic()<deadline:current=tick()
    # ExecuteClientCmd can deliver the scheduled pause one demo tick later.
    assert at<=current<=at+1,(at,current)
def rewind():
    ask('mirv_cmd clear');ask('demo_pause');ask(f'demo_gototick {seek} 0 1',.8);ask('demo_pause')
    ask('mirv_input camera');ask('mirv_input position '+position);ask('mirv_input angles '+angles);ask('mirv_input fov 85')
def save(label,frames):
    path=here/f'corpse-{label}-{time.time_ns()}.png'
    png(path,np.hstack(frames)[::2,::2]);print(path,flush=True)
try:
    assert ready.wait(8);unload();ask(f'mirv_loadlibrary "{dist / "cycles_demo.dll"}"')
    ask('disconnect',1);ask('playdemo '+demo,2);end=time.monotonic()+45
    target=''
    while time.monotonic()<end:
        roster=' '.join(ask('mirv_cycles_demo players'))
        if ':Greg' in roster or not re.search(r'\d+:',roster):continue
        result=ask(f'mirv_cycles_demo target "steam:{steam}"')
        target=next((s for s in result if s.startswith('cycles_demo: target ')),'')
        if target:break
    else:raise RuntimeError(f'Recorded victim not found: {roster[:180]}')
    ask('mirv_cycles_demo menu hide');ask('hideconsole');ask('demoui 0');ask('fps_max 90');ask('spec_show_xray 0')
    print(target,flush=True)
    assert 'cycles_demo: Phoenix' in ask('mirv_cycles_demo agent Phoenix')
    victim=int(target.split()[-1]);other=next(int(n) for n in re.findall(r'\b(\d+):',roster) if int(n)!=victim)
    run(f'target {other}');run('ragdoll legacy')
    for selected in (0,victim):
        run(f'target {selected}');assert 'ragdoll=1' in run('models')
    rewind();state(0)
    frames=[];origins=[]
    points=[stop-20,stop-12,stop,stop+24,stop+56,stop+88]
    for at in points:
        play_to(at,.25);text=state(1);frames.append(shot(row['hwnd']))
        origins.append(tuple(map(float,re.search(r'origin=\[([^]]+)',text)[1].split(','))))
        if at==points[0]:
            def clip_pose(selection,name):
                assert f'ragdoll_clip={selection}' in run(f'ragdoll_clip {selection}')
                info=state(1)
                assert f'clip="{name}"' in info,info
                if selection!='off':
                    assert re.search(r'phase="(Blend in|Clip)"',info),info
                return re.findall(r'head=\[[^]]+\] headq=\[[^]]+\]',info),shot(row['hwnd'])
            a,first=clip_pose(9,'stand_death_face')
            b,second=clip_pose(2,'stand_death_tumbleforward')
            again,_=clip_pose(9,'stand_death_face')
            assert a and a==again and a!=b,(a,b,again)
            assert (np.abs(first.astype(np.int16)-second).max(axis=2)>25).sum()>150
            clip_pose('off','Physics')
    save('fall',frames)
    assert origins[0]!=origins[2] and origins[2]!=origins[-1],origins
    held=state(1);run('status',.8)
    assert re.search(r'origin=\[[^]]+',held)[0]==re.search(r'origin=\[[^]]+',state(1))[0]
    def paused_pose(seed):
        assert f'ragdoll_seed={seed}' in run(f'ragdoll_seed {seed}')
        text=state(1)
        assert set(re.findall(r'\bseed=(\d+)',text))=={str(seed)},text
        poses=re.findall(r'origin=\[[^]]+\] head=\[[^]]+\] headq=\[[^]]+\]',text)
        assert poses,text
        return poses
    initial=paused_pose(0)
    assert paused_pose(1)!=initial
    assert paused_pose(0)==initial
    custom=shot(row['hwnd']);run('ragdoll default');state(0);stock=shot(row['hwnd'])
    area=np.s_[200:600,500:1050]
    changed=int((np.abs(custom[area].astype(np.int16)-stock[area]).max(axis=2)>25).sum())
    assert changed>300,changed
    save('toggle',[custom,stock])
    run('ragdoll legacy');state(1) # The original take is still cached across the toggle.
    repeats=[]
    for speed in (.25,1.):
        rewind();state(0);play_to(stop,speed);state(1);repeats.append(shot(row['hwnd']))
    save('rewind',repeats)
    # A tick lasts 0.78 real seconds at .02x. Require several distinct poses
    # inside that one tick instead of merely observing movement at tick edges.
    rewind();play_to(stop-20,1.)
    ask('mirv_cmd clear');ask('demo_timescale .02');cmd('demo_resume')
    fractional=[]
    for _ in range(32):
        text=run('ragdoll_state',.005)
        at=tick();origin=tuple(map(float,re.search(r'origin=\[([^]]+)',text)[1].split(',')))
        fractional.append((at,origin))
    ask('demo_pause');bins={}
    for at,origin in fractional:bins.setdefault(at,set()).add(origin)
    intra=max(map(len,bins.values()));assert intra>=5,(intra,fractional)
    held=run('ragdoll_state');run('status',.5)
    assert re.search(r'origin=\[[^]]+',held)[0]==re.search(r'origin=\[[^]]+',run('ragdoll_state'))[0]
    print('PASS: .02x distinct poses within one demo tick:',intra,flush=True)
    rewind();state(0);play_to(stop,.5);state(1);before=shot(row['hwnd'])
    run('ragdoll stock');run('agent default');state(0);reset=shot(row['hwnd'])
    run(f'target {victim}');run('agent Phoenix');run('ragdoll legacy')
    rewind();play_to(stop,.5);state(1);active=shot(row['hwnd']);unload()
    ask('echo corpse_unloaded_frame',.4);unloaded=shot(row['hwnd'])
    assert int((np.abs(active[area].astype(np.int16)-unloaded[area]).max(axis=2)>25).sum())>300
    ask(f'mirv_loadlibrary "{dist / "cycles_demo.dll"}"');run('menu hide');state(0)
    reloaded=shot(row['hwnd']);save('restore',[before,reset,active,unloaded,reloaded])
    print('PASS: colour primitives, falling/held pose, global toggle, two replay speeds, reset, unload/reload; PID',row['pid'],'toggle pixels',changed,flush=True)
finally:
    try:ask('mirv_input end');ask('mirv_cmd clear');ask('demo_timescale 1');unload()
    finally:s.close()
