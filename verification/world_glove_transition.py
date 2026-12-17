"""Check both world-space hands independently during live switches on Nuke."""
import pathlib,queue,socket,struct,threading,time,uuid
from frame import np,png,shot
from quiet import process
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port);assert row
exec((here/'vconsole.inc').read_text());assert ready.wait(8)
def run(c):return next(t for t in ask('mirv_cycles_demo '+c,.1) if t.startswith('cycles_demo:'))
def sample(im):
    hands=[im[290:402,330:435],im[215:340,825:1005]]
    def measure(a):
        r,g,b=a.astype(np.int16).transpose(2,0,1)
        return [np.count_nonzero(m) for m in ((r>g+32)&(b>g+10),(g>r+18)&(g>b+30),(r>g+30)&(r>b+30)&(g<b+14))]
    return np.array([measure(h) for h in hands])
names=['default','sporty / Vice','sporty / Hedge Maze','slick / Crimson Weave']
try:
    assert 'Greg' in run('players');run('target steam:76561198033569231');run('menu hide');ask('hideconsole')
    run('glove default');run('knife default');run('finish default')
    ask('mirv_cmd clear');ask('demo_pause');ask('demo_gototick 2620 0 1',.8);ask('demo_pause')
    ask('spec_autodirector 0');ask('spec_player Greg');ask('spec_mode 4');ask('spec_show_xray 0')
    ask('mirv_input camera');ask('mirv_input position 1705 -560 -251');ask('mirv_input angles 9 -159 0');ask('mirv_input fov 65')
    ask('mirv_cmd addAtTick 2670 demo_pause');ask('mirv_cmd enabled 1');ask('demo_timescale .5');ask('demo_resume',2.4)
    assert 'tick=2670 ' in run('status')
    ask('mirv_cmd clear');ask('demo_timescale .1');cmd('demo_resume')
    results=[];sheet=[];failed=[]
    for prev,k in zip([0,1,2,3,1],[1,2,3,1,0]):
        pre=sample(shot(row['hwnd']));cmd('mirv_cycles_demo glove "'+names[k]+'"')
        vals=[];thumbs=[];deadline=time.monotonic()+.95
        while time.monotonic()<deadline:
            im=shot(row['hwnd']);vals.append(sample(im));thumbs.append(im[210:405:2,320:1010:2].copy())
        a=np.stack(vals);channel=(k or prev)-1;ref=np.median(a[-4:,:,channel],axis=0) if k else pre[:,channel]
        v=a[:,:,channel]/np.maximum(1,ref)
        mixed=(v.max(axis=1)>.75)&(v.min(axis=1)<.14)
        acquired=(v>.5).all(axis=1) if k else (v<.14).all(axis=1)
        dropout=np.flatnonzero(acquired)
        bad=min(ref)<60 or mixed.any() or not len(dropout) or not acquired[dropout[0]:].all()
        if bad:failed.append(names[k])
        j=int(np.argmax(v.max(axis=1)-v.min(axis=1)))
        sheet.append(np.hstack([thumbs[0],thumbs[j],thumbs[-1]]))
        results.append((names[k],len(v),ref.tolist(),int(mixed.sum()),not bad))
    f=here/f'world-glove-transitions-{time.time_ns()}.png';png(f,np.vstack(sheet));print(f,results,flush=True)
    assert not failed,failed
finally:
    run('glove default');ask('mirv_input end');ask('mirv_cmd clear');ask('demo_timescale 1');ask('demo_pause');s.close()
