"""Opt-in local playback check. Writes a new comparison PNG beside this script."""
import os,pathlib,re,queue,socket,struct,subprocess,sys,threading,time,uuid,xml.etree.ElementTree as ET
here=pathlib.Path(__file__).resolve().parent
dist=here.parent/'dist'
hlae=pathlib.Path.home()/'Desktop/HLAE_A/HLAE.exe'
cs2=ET.parse(pathlib.Path(os.environ['APPDATA'])/'HLAE/hlaeconfig.xml').findtext('.//CustomLoader/ProgramPath')
from quiet import open_test,place,process
port=47483
p,window_rect,display=open_test(dist,hlae,cs2,port)
exec((here/'vconsole.inc').read_text())
def unload():
    for _ in range(20):
        lines=ask('mirv_cycles_demo unload',.1)
        if any(l.rstrip('\\n')=='cycles_demo: unloaded' for l in lines):return
        if not any(l.startswith('cycles_demo: draining callbacks') for l in lines):break
    raise RuntimeError(f'Plugin unload failed: {lines}')
try:
    assert ready.wait(75)
    # The protocol may announce itself before the engine accepts console commands.
    marker='CYCLES_READY_'+uuid.uuid4().hex[:12];deadline=time.monotonic()+45
    while time.monotonic()<deadline:
        cmd('echo '+marker)
        try:
            while q.get(timeout=.5)!=marker:
                if time.monotonic()>=deadline:raise TimeoutError('CS2 did not accept console input')
            break
        except queue.Empty:pass
    else:raise TimeoutError('CS2 did not accept console input')
    row=process(dist,port);hwnd=row['hwnd'];place(hwnd,window_rect)
    print('test session',row['pid'],display,window_rect,flush=True)
    unload()
    print([l for l in ask(f'mirv_loadlibrary "{dist / "cycles_demo.dll"}"') if 'LoadLibrary' in l],flush=True)
    print([l for l in ask('mirv_cycles_demo status') if l.startswith('cycles_demo:')],flush=True)
    cmd('playdemo lust2_nuke_1')
    end=time.monotonic()+75
    while True:
        lines=ask('mirv_cycles_demo status',.4)
        if any('demo=1' in l for l in lines):break
        if time.monotonic()>end:raise RuntimeError(f'No native playback callback: {lines}')
    print(lines,flush=True)
    from frame import shot,png,np
    def tick():
        response=ask('mirv_cycles_demo status')
        return int(next(re.search(r'\btick=(\d+)',l).group(1) for l in response if 'demo=1 tick=' in l))
    ask('fps_max 90');ask('hideconsole');ask('mirv_cycles_demo menu hide')
    ask('demo_gototick 983 0 1',1.25)
    for command in ('demo_pause','demo_timescale 0'):
        if tick()==tick():break
        print('pause:',ask(command,.5),flush=True)
    if tick()!=tick():raise RuntimeError('Demo clock is running; comparison aborted')
    stamps=[]
    def capture():
        stamp=tick();image=shot(hwnd);stamps.append((stamp,tick()))
        return image
    before=capture();ask('mirv_cycles_demo finish 12',.65);after=capture()
    skin_status=ask('mirv_cycles_demo_material_status');print('skin',skin_status,flush=True)
    print(ask('mirv_cycles_demo world matte',.65),flush=True)
    matte=capture();world_status=ask('mirv_cycles_demo_material_status');print('world',world_status,flush=True)
    print(ask('mirv_cycles_demo status'),flush=True)
    ask('mirv_cycles_demo world cool');ask('mirv_cycles_demo menu show');menu=capture()
    ask('mirv_cycles_demo menu hide');ask('mirv_cycles_demo world default');ask('mirv_cycles_demo finish default')
    restored=capture();h,w,_=before.shape
    def delta(x,y):return int((np.max(np.abs(x.astype(float)-y.astype(float)),axis=2)>20).sum())
    same=len({t for pair in stamps for t in pair})==1
    print('capture ticks',stamps,'same tick:',same,flush=True)
    # Exclude demo controls, clock and sky. Compare the restored model with
    # the baseline to measure incidental render noise on the same tick.
    def gun(x):return x[h*54//100:h*84//100,w*55//100:w*76//100]
    finish_delta=delta(gun(before),gun(after))
    noise=delta(gun(before),gun(restored))
    world_delta=delta(matte[h//6:h*4//5],after[h//6:h*4//5])
    if same:print('changed pixels, gun:',finish_delta,'restored:',noise,'world:',world_delta,flush=True)
    png(here/f'playback-{time.time_ns()}.png',np.vstack((np.hstack((before,after)),np.hstack((matte,menu))))[::2,::2])
    ask('mirv_cycles_demo animation "glock / mazafaka_strike"',.65)
    motion=capture();print('animation',ask('mirv_cycles_demo status'), 'gun delta',delta(gun(restored),gun(motion)),flush=True)
    ask('mirv_cycles_demo animation default',.4);original=capture()
    png(here/f'animation-{time.time_ns()}.png',np.hstack((restored,motion,original))[::2,::2])
    roster=ask('mirv_cycles_demo players')
    print('players',roster,flush=True)
    ids=[int(m) for l in roster if l.startswith('cycles_demo:') for m in re.findall(r'\b(\d+):',l)]
    for slot in ids:
        ask(f'mirv_cycles_demo target {slot}',.05);ask('mirv_cycles_demo finish 12',.15)
        limited=capture();ask('mirv_cycles_demo finish default',.15)
        d=delta(gun(original),gun(limited))
        if d>100 and stamps[-1]==stamps[0]:
            print('player slot',slot,'gun pixels',d,'whole frame',delta(original,limited),'global',delta(before,after),flush=True)
            png(here/f'player-{time.time_ns()}.png',np.hstack((original,limited))[::2,::2]);break
    ask('mirv_cycles_demo target 0')
    # Repeat on the next stock observer target. Select both spawn pistols,
    # since team and loadout belong to the recording.
    for i in range(9):
        ask('spec_prev',.6)
        next_before=capture()
        ask('mirv_cycles_demo finish 12');ask('mirv_cycles_demo finish 21',.6)
        next_after=capture()
        ask('mirv_cycles_demo finish default');next_restore=capture()
        view_diff=delta(before,next_before);gun_diff=delta(gun(next_before),gun(next_after));rest_diff=delta(gun(next_before),gun(next_restore))
        print('POV',i+1,'view',view_diff,'gun',gun_diff,'restore',rest_diff,'ticks',stamps[-3:],flush=True)
        if view_diff>100000 and gun_diff>max(100,5*rest_diff) and all(a==b==stamps[0][0] for a,b in stamps[-3:]):break
    else:raise RuntimeError('No second compatible POV verified.')
    png(here/f'observer-{time.time_ns()}.png',np.hstack((next_before,next_after))[::2,::2])
    ask('demo_gototick 550 0 1',1.25);rewound=tick();print('rewound to',rewound,flush=True)
    def replacements(lines):
        return int(next(re.search(r'replacements=(\d+)',l).group(1) for l in lines if 'replacements=' in l))
    if not same or not (0<rewound<stamps[0][0]) or finish_delta<=max(100,5*noise) or world_delta<2000 or any('materials/error.vmat' in l for l in skin_status+world_status) or not (0<replacements(skin_status)<replacements(world_status)):
        raise RuntimeError('Material A/B did not pass; see resource names, counters and tick stamps above.')
finally:
    try:
        if ready.is_set():
            cmd('demo_pause');unload()
    finally:s.close()
