"""Replay an equip from earlier in the round and compare glove family/finish on one POV."""
import argparse,pathlib,queue,re,socket,struct,sys,threading,time,uuid
from quiet import process
from frame import shot,png,np
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port);assert row;exec((here/'vconsole.inc').read_text());assert ready.wait(10)
options=argparse.ArgumentParser();group=options.add_mutually_exclusive_group();group.add_argument('--gloves-only',action='store_true');group.add_argument('--knife-only',action='store_true');opts=options.parse_args()
def run(t,span=.20):
    return next((l for l in ask('mirv_cycles_demo '+t,span) if l.startswith('cycles_demo:')),'')
def capture(label,imgs):
    f=here/f'{label}-{time.time_ns()}.png';png(f,np.vstack([np.hstack(imgs[i:i+4]) for i in range(0,len(imgs),4)])[::2,::2]);print(f,flush=True)
def freeze(t,rewind=False):
    ask('demo_pause');ask('demo_timescale .5');ask('mirv_cmd clear')
    if rewind:
        ask(f'demo_gototick {t-65} 0 1',.65);ask('demo_pause')
    start=int(re.search(r'tick=(\d+)',run('status'))[1])
    assert start<t,(start,t)
    ask(f'mirv_cmd addAtTick {t} demo_pause');ask('mirv_cmd enabled 1')
    ask('demo_resume',(t-start)/32+.8)
    state=run('status');assert f'tick={t} ' in state,state
try:
    ask('demo_pause');ask('hideconsole');ask('fps_max 90');run('menu hide');ask('demo_timescale 1')
    assert 'Greg' in run('players');assert 'target ' in run('target steam:76561198033569231');ask('spec_player Greg');ask('spec_mode 5')
    # item_equip in the recording: Deagle 1102, knife 1111, Deagle 1148,
    # knife 1156. Assign between the first two, then play through both draws.
    imgs=[]
    for repeat in range(0 if opts.gloves_only else 3):
        if repeat!=1:run('knife default');run('finish default')
        freeze(1105,True);ask('spec_player Greg');ask('spec_mode 5')
        imgs.append(shot(row['hwnd']))
        if repeat!=1:print(run('knife Karambit'),run('finish 13'),flush=True)
        assert 'knife=Karambit ' in run('models')
        freeze(1129);print(run('held_state'),flush=True);imgs.append(shot(row['hwnd']));freeze(1177);imgs.append(shot(row['hwnd']));freeze(1436)
        print(row['pid'],run('models'),flush=True);imgs.append(shot(row['hwnd']))
    if imgs:
        capture('knife-natural-equip',imgs)
        for offset in range(0,len(imgs),4):
            colors=[]
            for im in imgs[offset:offset+4]:
                r,g,b=im[130:625,320:1110].astype(np.int16).transpose(2,0,1)
                colors.append(int(((r>g+32)&(b>g+10)).sum()))
            print('Fade: Deagle / draw / second draw / attack',colors,flush=True)
            assert min(colors[1:])>colors[0]+150
    run('knife default');run('finish default')
    if opts.knife_only:sys.exit(0)
    freeze(1432,True);baseline=shot(row['hwnd']);arms=[baseline]
    print(run('glove "sporty / Vice"',.4),flush=True)
    pending=shot(row['hwnd'])
    freeze(1436);arms.append(shot(row['hwnd']))
    print(run('glove "sporty / Hedge Maze"',.4),flush=True);arms.append(shot(row['hwnd']))
    run('glove default');freeze(1439);arms.append(shot(row['hwnd']))
    capture('glove-family-pov',arms)
    def diff(x,y):
        return int((np.max(np.abs(x[340:640,430:1050].astype(np.int16)-y[340:640,430:1050]),axis=2)>20).sum())
    d=[diff(baseline,pending),diff(arms[1],arms[2])];print('Paused geometry pending, same-family finish applied:',d,flush=True)
    if d[0]>120 or d[1]<350:raise RuntimeError('Paused glove presentation failed')
finally:
    try:run('glove default');run('knife default');run('finish default');ask('demo_timescale 1');ask('mirv_cmd clear');ask('demo_pause')
    except (ConnectionError,OSError,RuntimeError):pass
    finally:s.close()
