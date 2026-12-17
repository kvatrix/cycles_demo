"""A/B one recorded POV after the animation graph has reevaluated on playback."""
import argparse,pathlib,queue,socket,struct,threading,time,uuid,re
from quiet import process
from frame import shot,png,np
here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port)
options=argparse.ArgumentParser()
options.add_argument('--bank',choices=['mazafaka_strike','CS2 2025'],default='mazafaka_strike')
options.add_argument('--hierarchy',action='store_true')
options.add_argument('--action',choices=['reload','draw','attack','inspect'],default='reload')
opts=options.parse_args();bank_name=opts.bank
# The recorder can change the TV target over early seeks. This later equip
# (3900) and shot (3984) are by the same player as inspect and reload.
frame_tick={'reload':4225,'draw':3916,'attack':3990,'inspect':4120}[opts.action]
if not row:raise RuntimeError('Start a quiet test session first')
exec((here/'vconsole.inc').read_text())
def status():
    return next(l for l in ask('mirv_cycles_demo status') if l.startswith('cycles_demo:'))
def unload():
    for _ in range(30):
        if any(l.startswith('cycles_demo: unloaded') for l in ask('mirv_cycles_demo unload',.05)):return
    raise RuntimeError('Unload timed out')
try:
    assert ready.wait(10)
    unload();ask(f'mirv_loadlibrary "{dist / "cycles_demo.dll"}"')
    ask('disconnect',1);ask('playdemo 123b2',2)
    end=time.monotonic()+45
    while time.monotonic()<end:
        roster=' '.join(ask('mirv_cycles_demo players'))
        if 'demo=1' in status() and ':Greg' not in roster and re.search(r'\d+:',roster):break
    else:raise RuntimeError('Deagle demo did not start')
    ask('mirv_cycles_demo menu hide');ask('hideconsole');ask('demo_timescale .5');ask('spec_autodirector 0')
    assert any('target ' in s for s in ask('mirv_cycles_demo target steam:76561199195964623'))
    frames=[];ticks=[]
    ask('mirv_cmd clear');ask(f'mirv_cmd addAtTick {frame_tick} demo_pause');ask('mirv_cmd enabled 1')
    for bank in ('default',f'deagle / {bank_name}','default'):
        if opts.hierarchy:
            # Keep the global bank live; only this Deagle action toggles.
            for cmdline in ('all / CS2 2025','deagle / Original','ak47 / mazafaka_strike',
                f'deagle / {opts.action} / {bank_name if bank!="default" else "inherit"}'):
                print(ask(f'mirv_cycles_demo animation "{cmdline}"'),flush=True)
        else:print(ask(f'mirv_cycles_demo animation "{bank}"'),flush=True)
        ask('demo_pause');ask(f'demo_gototick {frame_tick-129} 0 1',.6);ask('demo_pause')
        ask('spec_mode 5');ask('spec_player_by_accountid 1235698895')
        if f'tick={frame_tick} ' not in status():ask('demo_resume',4.8)
        a=status();image=shot(row['hwnd']);b=status()
        held=' '.join(ask('mirv_cycles_demo held_state'));print(held,flush=True)
        assert ('target=1' in held or 'samePawn=1' in held) and 'deagle' in held.lower(),held
        print(row['pid'],a,b,flush=True)
        ticks.extend(int(re.search(r'tick=(\d+)',s)[1]) for s in (a,b))
        frames.append(image)
    base,motion,restored=frames
    def delta(a,b):
        # Crop tightly to the foreground weapon and hands, excluding HUD.
        mask=np.max(np.abs(a.astype(np.int16)-b),axis=2)>20;return int(mask[360:612,650:985].sum())
    change,noise=delta(base,motion),delta(base,restored)
    print('ticks',ticks,'animation pixels',change,'restoration noise',noise,flush=True)
    img=here/f'clips-{opts.action}-{time.time_ns()}.png';png(img,np.hstack(frames)[::2,::2]);print(img)
    # A few pixels of spectator bob can change many edges without changing the
    # silhouette. Compare area-averaged foreground colour as well as raw pixels.
    def coarse(im):return im[208:608,656:1152].reshape(25,16,31,16,3).mean((1,3))
    b,m,z=map(coarse,frames)
    signal=min(np.abs(b-m).mean(),np.abs(z-m).mean());jitter=np.abs(z-b).mean()
    print('coarse colour separation / repeated stock:',round(signal,2),round(jitter,2))
    separation=change>noise*4 or signal>max(4,jitter*4)
    if opts.action=='reload':
        # A detached magazine crosses the bare right wall with Legacy. Compare
        # that region to both Originals; weapon bob in the middle is irrelevant.
        def wall(a,b):return int((np.abs(a[442:544,1090:1250].astype(np.int16)-b[442:544,1090:1250]).max(axis=2)>35).sum())
        n=wall(base,restored);m=min(wall(base,motion),wall(restored,motion))
        print('detached magazine / repeated wall',m,n);separation|=m>max(900,5*n)
    if set(ticks)!={frame_tick} or not (change>150 and separation):raise RuntimeError('Clip change not established at the same tick')
finally:
    try:ask('mirv_cmd clear');ask('demo_timescale 1');unload()
    finally:s.close()
