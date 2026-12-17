"""Capture live finish/family transitions with BOTH hands visible on Nuke.

Keep just a contact sheet on disk; all per-frame measurements stay in memory.
The left-hand ROI ends above the spectator nameplate.
"""
import pathlib, queue, socket, struct, threading, time, uuid
from frame import np, png, shot
from quiet import process

here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port); assert row
exec((here/'vconsole.inc').read_text());assert ready.wait(8)
def run(t):return next(x for x in ask('mirv_cycles_demo '+t,.15) if x.startswith('cycles_demo:'))
vice,hedge,driver='sporty / Vice','sporty / Hedge Maze','slick / Crimson Weave'
def sample(img):
    def per_hand(part):
        r,g,b=part.astype(np.int16).transpose(2,0,1)
        return [int(m.sum()) for m in ((r>g+36)&(b>g+12),(g>r+14)&(g>b+32),(r>g+26)&(r>b+30)&(g<b+14))]
    return [per_hand(img[480:610,395:655]),per_hand(img[475:630,790:1050])]
def batch(names,live):
    rows=[];thumbs=[]
    for name in names:
        cmd('mirv_cycles_demo glove "'+name+'"')
        samples=[];images=[];last=None;end=time.monotonic()+.68
        while time.monotonic()<end:
            im=shot(row['hwnd'])
            a=sample(im);samples.append(a)
            small=im[480:615:2,390:1040:2].copy()
            if last is None or not np.array_equal(last,small):
                images.append((a,small));last=small
        rows.append(np.array(samples))
        # First, worst and settled exposures: retain one-hand dropout, if any.
        channel={vice:0,hedge:1,driver:2}[name]
        worst=min(range(len(images)),key=lambda j:images[j][0][0][channel]/max(1,images[j][0][1][channel]))
        thumbs.append(np.hstack([images[j][1] for j in [0,worst,len(images)//2,-1]]))
    f=here/f'glove-switch-{"playing" if live else "paused"}-{time.time_ns()}.png';png(f,np.vstack(thumbs));print(f,flush=True)
    failed=[]
    for i,(name,v) in enumerate(zip(names,rows)):
        j={vice:0,hedge:1,driver:2}[name];v=v[:,:,j]
        ref=np.median(v[-8:],axis=0)
        # Count returns to stock AFTER both hands have acquired the new finish.
        good=v>np.maximum(75,ref*.45);acquired=np.flatnonzero(good.all(axis=1))
        after=good[acquired[0]:] if len(acquired) else good
        drop=(~after).sum(axis=0)
        # If the new right hand is drawn, the left must not still be black.
        # Vice's pink also registers as red, so require 80% for acquisition.
        mixed=(v[:,1]>.8*ref[1])&(v[:,0]<.14*ref[0])
        print(name,len(v),'end',ref,'right applied / left dark',int(mixed.sum()),'post-acquisition dropouts L/R',drop,flush=True)
        if min(ref)<150 or not len(acquired) or drop.any() or mixed.any():failed.append(i)
    return failed
def stock_edges():
    # Capture the first assignment AND reset; the former creates an actor
    # layout once, whereas subsequent family changes merely select mesh groups.
    sheet=[];mixed=[]
    for name in ('default',vice,'default',vice):
        old=sample(shot(row['hwnd']))
        cmd('mirv_cycles_demo glove "'+name+'"');end=time.monotonic()+.48;values=[];images=[]
        while time.monotonic()<end:
            im=shot(row['hwnd']);values.append(np.array(sample(im))[:,0]);images.append(im[480:615:2,390:1040:2].copy())
        v=np.stack(values)
        ref=np.array(old)[:,0] if name=='default' else np.median(v[-8:],axis=0)
        assert min(ref)>300 and ((v[-1]<100).all() if name=='default' else (v[-1]>.75*ref).all()),(name,ref,v[-1])
        ratio=v/ref;bad=(ratio.max(axis=1)>.8)&(ratio.min(axis=1)<.14)
        mixed.append(int(bad.sum()));k=np.argmax(ratio.max(axis=1)-ratio.min(axis=1))
        sheet.append(np.hstack([images[0],images[k],images[len(v)//2],images[-1]]))
    f=here/f'glove-switch-reset-{time.time_ns()}.png';png(f,np.vstack(sheet));print(f,'one-hand-only on reset / assign:',mixed,flush=True)
    return any(mixed)
try:
    ask('mirv_cmd clear');run('menu hide');ask('hideconsole');assert 'target' in run('target steam:76561198033569231')
    run('knife default');run('finish default');run('glove "'+vice+'"')
    ask('demo_pause');ask('demo_gototick 2620 0 1',.7);ask('demo_pause');ask('spec_player Greg');ask('spec_mode 5')
    ask('demo_timescale .5');ask('mirv_cmd addAtTick 2670 demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',2.6)
    assert 'tick=2670 ' in run('status')
    paused=batch([hedge,vice]*3,False)
    ask('mirv_cmd clear');ask('demo_timescale .35');cmd('demo_resume')
    live=batch([hedge,vice,driver,hedge,vice,driver,vice],True)
    edge=stock_edges()
    assert not(paused or live or edge),(paused,live,edge)
finally:
    run('glove default');ask('demo_timescale 1');ask('mirv_cmd clear');ask('demo_resume',.15);ask('demo_pause');s.close()
