"""Compare the rendered map at one recorded turn, including the result's roll sign."""
import pathlib,queue,socket,struct,threading,time,uuid
from quiet import process
from frame import np,png,shot
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port);assert row;exec((here/'vconsole.inc').read_text());assert ready.wait(8)
def run(c):return next(t for t in ask('mirv_cycles_demo '+c,.12) if t.startswith('cycles_demo:'))
def angle(a,b):
    # Seek noise in the player and HUD is unrelated to the horizon; use map edges.
    a,b=[im.astype(np.float32).mean(axis=2) for im in (a,b)]
    h,w=a.shape;y,x=np.mgrid[130:h//2+30:2,220:w-180:2]
    good=np.hypot(a[y,x+1]-a[y,x-1],a[y+1,x]-a[y-1,x])>14
    x,y=x[good],y[good];assert len(x)>200
    scores=[];dx=x-(w-1)/2;dy=y-(h-1)/2
    for deg in np.arange(-3.25,3.26,.05):
        c,s=np.cos(np.deg2rad(deg)),np.sin(np.deg2rad(deg))
        xx=np.rint((w-1)/2+c*dx-s*dy).astype(int);yy=np.rint((h-1)/2+s*dx+c*dy).astype(int)
        scores.append((np.abs(b[yy,xx]-a[y,x]).clip(0,42).mean(),deg))
    return round(float(min(scores)[1]),2)
try:
    assert 'Greg' in run('players');run('menu hide');ask('hideconsole');ask('mirv_input end')
    ask('spec_autodirector 0');ask('fps_max 90');ask('demo_timescale .5')
    imgs=[]
    for _ in range(2):
        run('sway on');ask('mirv_cmd clear');ask('demo_pause');ask('demo_gototick 1360 0 1',.7)
        ask(f'mirv_script_load "{here / "sway_probe.js"}"')
        ask('demo_pause');ask('spec_mode 5');ask('spec_player Greg')
        ask('mirv_cmd addAtTick 1427 demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',3.3)
        assert 'tick=1427 ' in run('status')
        on=shot(row['hwnd']);time.sleep(.2);held=shot(row['hwnd'])
        print([l for l in ask("mirv_script_exec JSON.stringify(globalThis.cyclesSwaySamples[1427])") if l.startswith('[')],flush=True)
        run('sway off');assert 'tick=1427 ' in run('status')
        imgs.extend((shot(row['hwnd']),on,held))
    a,b,h,c,d,i=imgs
    path=here/f'camera-sway-{time.time_ns()}.png';png(path,np.vstack([np.hstack([a,b]),np.hstack([c,d])])[::2,::2])
    deg=[angle(a,b),angle(c,d),angle(b,h),angle(d,i)]
    print(row['pid'],path,deg,flush=True)
    assert min(abs(v) for v in deg[:2])>.75 and abs(deg[0]-deg[1])<.45 and max(map(abs,deg[2:]))<.35
finally:
    ask("mirv_script_exec void(mirv.events.cViewRenderSetupView.off('cycles_demo.sway_check',100))")
    ask("mirv_script_exec delete globalThis.cyclesSwaySamples")
    run('sway off');ask('mirv_cmd clear');ask('demo_timescale 1');ask('demo_pause');s.close()
