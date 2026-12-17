"""Native glove seed/wear changes on the same paused POV and world frame."""
import pathlib,sys,time,re
here=pathlib.Path(__file__).resolve().parent;sys.path.insert(0,str(here))
exec((here/'held_weapon_check.py').read_text().split('try:\n    names=')[0])
try:
    assert ':Greg' in run('players');run(greg);run('menu hide');ask('hideconsole');ask('demoui 0')
    run('knife default');run('finish default');run('glove hydra / Case Hardened')
    ask('demo_timescale .5');seek(*knife)
    for world in (True,False):
        if not world:
            ask('mirv_input end');ask('spec_player Greg');ask('spec_mode 5');ask('demo_resume',.6);ask('demo_pause',.4)
        frames=[]
        for seed,wear in [(0,.06),(661,.06),(661,.9),(0,.06)]:
            run(f'glove_paint {seed} {wear}');ask('echo settle_gloves',1)
            # Detached pairs are retained by the draw bridge, not the pawn's
            # native compositor. The image comparisons below prove application.
            state=run('glove_state');assert f'seed={seed} ' in state and 'req=0' in state,state
            frames.append(grab())
        area=np.s_[150:660,100:1190]
        difference=lambda a,b:int((np.abs(a[area].astype(np.int16)-b[area]).max(axis=2)>20).sum())
        counts=[difference(frames[0],frames[1]),difference(frames[1],frames[2]),difference(frames[0],frames[3])]
        print('world' if world else 'POV','glove seed / wear / repeat',counts,flush=True)
        save('glove-parameters-'+('world' if world else 'pov'),[frames])
        assert counts[0]>300 and counts[1]>300 and counts[2]<20,counts
finally:
    run('glove default');ask('mirv_input end');ask('mirv_cmd clear');ask('demo_timescale 1');ask('demo_resume',.1);ask('demo_pause');s.close()
