"""Re-evaluate recorded HUD attachments, verify geometry and finish on an unchanged POV."""
import pathlib,sys,socket,struct,queue,re,threading,time,uuid
from frame import shot,png,np
from quiet import process
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port);assert row;exec((here/'vconsole.inc').read_text());assert ready.wait(8)
def run(t):
    out=ask('mirv_cycles_demo '+t,.12)
    print([x for x in out if ('gloves/' in x or 'glove_' in x) and not x.startswith('cycles_demo:')][:5],flush=True) if any('error' in x.lower() and 'glove' in x for x in out) else None
    return next(l for l in out if l.startswith('cycles_demo:'))
def rewind():
    ask('demo_pause');ask('demo_timescale .5');ask('mirv_cmd clear')
    ask('demo_gototick 1320 0 1',.7);ask('demo_pause');ask('spec_player Greg');ask('spec_mode 5')
    ask('mirv_cmd addAtTick 1436 demo_pause');ask('mirv_cmd enabled 1');logs=ask('demo_resume',4.5)
    print([l for l in logs if 'glove' in l.lower() or 'error' in l.lower()][:10],flush=True)
    assert 'tick=1436 ' in run('status')
def materials():
    run('hand_probe begin');n=int(run('hand_probe 999').split('count=')[1]);m=[run(f'hand_probe {i}') for i in range(n)];run('hand_probe end');return m
def diff(a,b):
    x,y=[f[350:625,580:1000].astype(np.int16) for f in [a,b]]
    return int((np.abs(x-y).max(axis=2)>20).sum())
try:
    deadline=time.monotonic()+45
    while time.monotonic()<deadline:
        if ':Greg' in run('players'):break
    else:raise RuntimeError('Start the Nuke fixture before the hand comparison')
    run('menu hide');ask('hideconsole');assert 'target ' in run('target steam:76561198033569231');imgs=[];names=[]
    for g in ['default','sporty / Vice','sporty / Hedge Maze','slick / Crimson Weave','default']:
        print(run('glove "'+g+'"'),flush=True);rewind();imgs.append(shot(row['hwnd']));names.append(materials());print(run('models'),names[-1],flush=True)
    path=here/f'glove-geometry-{time.time_ns()}.png';png(path,np.hstack(imgs)[::2,::2]);print(path,flush=True)
    changes=[diff(imgs[a],imgs[b]) for a,b in [(0,1),(1,2),(2,3),(0,4)]];print('model, finish, family, reset',changes,flush=True)
    assert any('glove_sporty' in s for s in names[1]) and any('glove_slick' in s for s in names[3])
    # The recorded knife can land in two idle phases at the same tick. Verify
    # each finish's colour on the hand and the engine's actual glove materials.
    def colors(im):
        r,g,b=im[370:620,610:1000].astype(np.int16).transpose(2,0,1)
        return [int(m.sum()) for m in [(r>g+40)&(b>g+12),(g>r+12)&(g>b+35),(r>g+25)&(g<b+14)&(r>b+30)]]
    values=list(map(colors,imgs));print('Vice / Hedge Maze / Crimson pixels:',values,flush=True)
    assert names[0]==names[4] and any('glove_hardknuckle' in s for s in names[0])
    for j in range(3):
        assert values[j+1][j]>max(values[0][j],values[4][j])+500
    # Nuke only has Greg's recorded POV at this tick. Use two known live
    # Steam accounts in a GOTV recording and prove both switches actually ran.
    ask('disconnect',1);ask('playdemo 6mir003837203752389968079_0063776920',2)
    owner,other=76561198656164777,76561198932036869
    deadline=time.monotonic()+45
    while time.monotonic()<deadline:
        if 'target ' in run('target steam:'+str(owner)):break
    else:raise RuntimeError('Mirage fixture did not open')
    ask('spec_mode 5');ask('spec_autodirector 0');run('glove "sporty / Vice"')
    ask('mirv_cmd clear');ask('demo_pause');ask('demo_timescale .5')
    ask('demo_gototick 1530 0 1',.65);ask('demo_pause')
    ask('mirv_cmd addAtTick 1600 demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',3.2)
    def pov(account):
        # This build exposes spec_player (name/slot); changing spec_mode
        # after selecting a player can switch the camera back to the director.
        ask('spec_player '+{owner:'xdxdxdx',other:'priastantos'}[account],.55)
        assert 'tick=1600 ' in run('status')
        return shot(row['hwnd'])
    owner_a=pov(owner);other_a=pov(other)
    run('glove "sporty / Hedge Maze"');other_b=shot(row['hwnd']);owner_b=pov(owner)
    cams=np.count_nonzero(np.abs(owner_a[105:330].astype(np.int16)-other_a[105:330]).max(axis=2)>30)
    shift=diff(other_a,other_b)
    path=here/f'glove-two-povs-{time.time_ns()}.png';png(path,np.hstack([owner_a,other_a,other_b,owner_b])[::2,::2]);print(path,flush=True)
    def paint(im):
        r,g,b=im[360:610,310:1080].astype(np.int16).transpose(2,0,1)
        return int(((r>g+40)&(b>g+15)).sum()),int(((g>r+15)&(g>b+35)).sum())
    ca,cb=paint(owner_a),paint(owner_b)
    print('Distinct POV background pixels / unchanged hands / assigned before-after:',cams,shift,ca,cb,flush=True)
    assert cams>25000 and shift<120 and ca[0]>cb[0]+300 and cb[1]>ca[1]+300
finally:
    try:run('hand_probe end');run('glove default');ask('demo_timescale 1');ask('mirv_cmd clear')
    finally:s.close()
