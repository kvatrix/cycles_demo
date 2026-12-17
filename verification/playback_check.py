"""Continuous rendered-frame checks: world knife, weapon paint and both POV hands."""
import pathlib,sys,time,re
here=pathlib.Path(__file__).resolve().parent
sys.path.insert(0,str(here))
# Reuse the existing native readiness and camera fixture helpers.
exec((here/'held_weapon_check.py').read_text().split('try:\n    names=')[0])
def colors(im,area,kind):
    r,g,b=im[area].astype(np.int16).transpose(2,0,1)
    return int(((r>g+32)&(b>g+10) if kind==0 else (r>g+25)&(g>b+15)).sum())
def stream(label,measure,seconds=2.0):
    normal='--normal' in sys.argv
    if normal:seconds=.5;label+='-1x'
    ask('mirv_cmd clear');ask('demo_timescale '+('1' if normal else '.1'));cmd('demo_resume')
    values=[];frames=[];end=time.monotonic()+seconds
    while time.monotonic()<end:
        im=grab();values.append(measure(im));frames.append(im)
    ask('demo_pause')
    a=np.array(values);print(label,'frames',len(a),'min/median/max',a.min(axis=0),np.median(a,axis=0),a.max(axis=0),flush=True)
    save('playback-'+label,[[frames[0],frames[int(np.argmin(a.min(axis=1)))],frames[-1]]])
    return a
try:
    assert ':Greg' in run('players')
    ask('hideconsole');ask('demoui 0');run('menu hide');run(greg)
    run('glove default');run('knife Karambit');finish('KARAMBIT','Fade')
    ask('demo_timescale .5');seek(*knife)
    a=stream('knife',lambda im:[colors(im,np.s_[260:465,325:540],0)])
    assert a.min()>150,('knife dropout',a.min())
    ask('demo_timescale .5');seek(*pistol);finish('DEAGLE','Blaze')
    a=stream('deagle',lambda im:[colors(im,np.s_[135:570,180:1080],1)])
    assert a.min()>200,('paint dropout',a.min())
    ask('mirv_input end');ask('demo_timescale .5');ask('demo_gototick 2600 0 1',.8);ask('demo_pause')
    ask('spec_player Greg');ask('spec_mode 5');run('knife default');run('finish default');run('glove sporty / Vice')
    ask('demo_resume',.5);ask('demo_pause',.3)
    # Wide, independent half-frame hand regions permit idle/locomotion movement.
    a=stream('pov-gloves',lambda im:[colors(im,np.s_[350:660,150:640],0),colors(im,np.s_[350:660,640:1200],0)],3.)
    assert (a.min(axis=0)>100).all(),('hand dropout',a.min(axis=0))
finally:
    run('glove default');run('knife default');run('finish default')
    ask('mirv_input end');ask('mirv_cmd clear');ask('demo_timescale 1');ask('demo_pause');s.close()
