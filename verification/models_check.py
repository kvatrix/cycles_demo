"""Compare Greg's recorded knife and agent before/after a seek in test CS2."""
import pathlib,queue,re,socket,struct,threading,time,uuid
from quiet import process
from frame import shot,png,np
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port)
if not row:raise RuntimeError('Start the quiet test session first')
exec((here/'vconsole.inc').read_text())
def run(command,span=.24):
    result=ask(command,span)
    return next((s for s in result if s.startswith('cycles_demo:')),'')
def state():return run('mirv_cycles_demo status')
def pause_at(mode,tick=1400):
    ask('mirv_cmd clear');ask(f'mirv_cmd addAtTick {tick} demo_pause');ask('mirv_cmd enabled 1')
    ask(f'demo_gototick {tick-30} 0 1',.8);ask('spec_player Greg',.25);ask(f'spec_mode {mode}')
    ask('demo_resume',2.55)
    a=state();b=state()
    if f'tick={tick} ' not in a or f'tick={tick} ' not in b:raise RuntimeError('No stable capture tick: '+a)
def delta(a,b,region):
    y0,y1,x0,x1=region
    return int((np.max(np.abs(a[y0:y1,x0:x1].astype(np.int16)-b[y0:y1,x0:x1]),axis=2)>20).sum())
try:
    assert ready.wait(10)
    if 'not loaded' in state():
        if 'LoadLibraryA OK.' not in ask(f'mirv_loadlibrary "{dist / "cycles_demo.dll"}"'):raise RuntimeError('LoadLibrary failed')
    if not re.search(r'\b\d+:Greg\b',run('mirv_cycles_demo players')):
        ask('disconnect',1);ask('playdemo lust2_nuke_1',2.5)
    end=time.monotonic()+35
    while time.monotonic()<end:
        m=re.search(r'\b(\d+):Greg\b',run('mirv_cycles_demo players'))
        if m:break
    else:raise RuntimeError('Greg is missing')
    slot=int(m[1]);ask('hideconsole');ask('fps_max 90');ask('demo_timescale 0.25');ask('spec_show_xray 0');ask('mirv_cycles_demo menu hide')
    print('test',row['pid'],slot,run('mirv_cycles_demo models'),flush=True)
    failures=[]
    for kind,value,mode,region in [('knife','Karambit',5,(315,640,620,1060)),('agent','Enforcer',4,(280,645,650,805))]:
        run(f'mirv_cycles_demo target {slot}');run(f'mirv_cycles_demo {kind} default')
        pause_at(mode);a=shot(row['hwnd'])
        print(run(f'mirv_cycles_demo {kind} "{value}"',.6));pause_at(mode);b=shot(row['hwnd'])
        pause_at(mode);c=shot(row['hwnd'])
        summary=run('mirv_cycles_demo models');print(summary,flush=True)
        if f'target={slot} ' not in summary or value not in summary:failures.append(kind+' assignment')
        run(f'mirv_cycles_demo {kind} default',.6);pause_at(mode);d=shot(row['hwnd'])
        changes=(delta(a,b,region),delta(a,c,region),delta(a,d,region),delta(b,c,region))
        print(kind,changes,flush=True)
        png(here/f'{kind}-seek-{time.time_ns()}.png',np.vstack((np.hstack((a,b)),np.hstack((c,d))))[::2,::2])
        if kind=='knife':
            # The long stock blade crosses the empty floor left of the Karambit.
            # Test its silhouette rather than measuring first-person bob.
            stock=[int((img[390:494,670:784].max(axis=2)<64).sum()) for img in (a,b,c,d)]
            print('stock blade silhouette',stock,flush=True)
            if min(stock[0],stock[3])<=max(stock[1],stock[2])+450:failures.append(kind+' comparison')
        elif min(changes[:2])<=max(120,3*max(changes[2:])):failures.append(kind+' comparison')
    run('mirv_cycles_demo knife Karambit')
    run('mirv_cycles_demo finish default')
    # The native Karambit draw can leave the knife off-screen at 1400.
    # Compare the finish at the attack tick, where the blade is visible.
    pause_at(5,1436);a=shot(row['hwnd'])
    assert 'Fade' in run('mirv_cycles_demo finish 13',.4)
    b=shot(row['hwnd']);pause_at(5,1436);c=shot(row['hwnd'])
    run('mirv_cycles_demo finish default',.4);d=shot(row['hwnd'])
    region=(348,550,360,950)
    changes=(delta(a,b,region),delta(a,c,region),delta(c,d,region))
    print('skin',changes,flush=True)
    png(here/f'skin-seek-{time.time_ns()}.png',np.vstack((np.hstack((a,b)),np.hstack((c,d))))[::2,::2])
    run('mirv_cycles_demo knife default')
    pink=[]
    for img in (a,b,c,d):
        red,green,blue=img[348:550,360:950].transpose(2,0,1).astype(np.int16)
        pink.append(int(((red>green+20)&(blue>green+8)).sum()))
    print('Fade blade colour',pink,flush=True)
    if min(pink[1],pink[2])<=max(pink[0],pink[3])+300:failures.append('skin comparison')
    if failures:raise RuntimeError(', '.join(failures))
finally:
    try:ask('mirv_cmd clear');ask('demo_pause');ask('demo_timescale 1')
    finally:s.close()
