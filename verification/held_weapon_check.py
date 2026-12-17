"""Same-camera comparisons of held equipment on Greg in lust2_nuke_1."""
import json,pathlib,queue,re,socket,struct,threading,time,uuid
from quiet import process
from frame import np,png,shot
from blade_reference import match

here=pathlib.Path(__file__).resolve().parent;dist=here.parent/'dist';port=47483;p=None
row=process(dist,port);assert row
exec((here/'vconsole.inc').read_text());assert ready.wait(8)
catalog=json.loads((dist.parent/'catalog.json').read_text())
def run(c):
    return next(t for t in ask('mirv_cycles_demo '+c,.16) if t.startswith('cycles_demo:'))
def finish(weapon,label):
    i=next(i for i,r in enumerate(catalog,1) if r['weapon']==weapon and r['label']==label)
    assert label in run('finish '+str(i))
    held=run('held_state');model=catalog[i-1]['model']
    if model in held or ('/knife/' in model and '/knife/' in held):
        deadline=time.monotonic()+12
        while True:
            status=run('paint_state '+str(i))
            if 'state=0' in status:break
            if time.monotonic()>deadline:raise RuntimeError(status+' '+run('held_state'))
    ask('echo native_frame',.35)
def seek(t,cam,angles):
    ask('mirv_cmd clear');ask('demo_pause');ask(f'demo_gototick {t-64} 0 1',.8)
    ask('demo_pause');ask('spec_autodirector 0');ask('spec_player Greg');ask('spec_mode 4')
    ask('mirv_input camera');ask('mirv_input position '+cam);ask('mirv_input angles '+angles);ask('mirv_input fov 65')
    ask(f'mirv_cmd addAtTick {t} demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',2.7)
    assert f'tick={t} ' in run('status')
    # A rewind can restore demo FOV on its first settled view. Anchor the
    # paused comparison as well as the moving camera which approaches it.
    ask('mirv_input position '+cam);ask('mirv_input angles '+angles);ask('mirv_input fov 65')
def grab():return shot(row['hwnd'])
def diff(a,b):
    d=np.abs(a[135:570,180:1080].astype(np.int16)-b[135:570,180:1080])
    return int((d.max(axis=2)>25).sum())
def save(name,rows):
    path=here/f'held-{name}-{time.time_ns()}.png'
    png(path,np.vstack([np.hstack(r) for r in rows])[::2,::2]);print(path,flush=True)
greg='target steam:76561198033569231';knife=(2670,'1705 -560 -251','9 -159 0')
pistol=(5500,'1665 -1007 -356','6 157 0')
try:
    names=re.findall(r'(\d+):([^,]+)',run('players'));other=next(i for i,n in names if n.strip()!='Greg')
    ask('hideconsole');run('menu hide');ask('demo_timescale .5');ask('spec_show_xray 0')
    run(greg);run('knife default');run('finish default');run('glove default')
    seek(*knife);k0=grab();run('knife Karambit');finish('KARAMBIT','Fade')
    seek(*knife);k1=grab()
    seek(*pistol);g0=grab()
    run('target '+other);finish('DEAGLE','Blaze');go=grab();run('finish default')
    run(greg);finish('DEAGLE','Blaze');gb=grab()
    finish('DEAGLE','Blue Ply');gl=grab()
    run('finish default');gz=grab()
    save('deagle',[(g0,go,gb),(gz,gl,gz)])
    finish('KARAMBIT','Fade')
    seek(*knife);k2=grab()
    def pov():
        ask('mirv_input end');ask('spec_mode 5');ask('spec_player Greg')
        assert 'tick=2670 ' in run('status');paused=grab()
        # A switch out of roaming also starts CS2's viewmodel deployment.
        # Record the cut and the settled HUD at the same ticks for both cases.
        ask('mirv_cmd clear');ask('mirv_cmd addAtTick 2702 demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',1.5)
        assert 'tick=2702 ' in run('status');print(run('held_state'),flush=True)
        return paused,grab()
    cut,inside=pov()
    ask('spec_mode 4');ask('mirv_input camera');ask('mirv_input position '+knife[1])
    ask('mirv_input angles '+knife[2]);ask('mirv_input fov 65');back=grab()
    run('knife default');run('finish default');seek(*knife);kz=grab();stock_cut,original_pov=pov()
    save('knife',[(k0,k1),(kz,k2)])
    save('camera-cut',[(k2,cut,inside),(back,stock_cut,original_pov)])
    values=dict(other=diff(g0,go),hd=diff(g0,gb),legacy=diff(g0,gl),switch=diff(gb,gl),reset=diff(g0,gz))
    print('Deagle, pixels >25:',values,flush=True)
    print('Blade silhouette, stock / Fade distances:',[match(im,f) for im,f in ((k0,0),(k1,1),(k2,1),(kz,0))],flush=True)
    assert min(values['hd'],values['legacy'],values['switch'])>max(150,4*max(values['other'],values['reset'])),values
    def blade(im):
        r,g,b=im[270:450,375:502].astype(np.int16).transpose(2,0,1)
        return int(((r>g+32)&(b>g+10)).sum())
    counts=list(map(blade,(k0,k1,k2,kz,back)));print('Karambit blade: stock / Fade / rewound / reset / camera cut',counts,flush=True)
    assert min(counts[1],counts[2],counts[4])>max(counts[0],counts[3])+100
    def pov_fade(im):
        r,g,b=im[320:640,350:1120].astype(np.int16).transpose(2,0,1)
        return int(((r>g+32)&(b>g+10)).sum())
    measures=list(map(pov_fade,(inside,original_pov)));print('POV cut, Fade / stock:',measures,flush=True)
    assert measures[0]>measures[1]+150
finally:
    run(greg);run('finish default');run('knife default');run('target 0')
    ask('mirv_input end');ask('mirv_cmd clear');ask('demo_pause');ask('demo_timescale 1');s.close()
