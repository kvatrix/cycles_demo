"""The rifle on Greg's back keeps native paint while his active item is a knife."""
import pathlib,sys,time,re
here=pathlib.Path(__file__).resolve().parent;sys.path.insert(0,str(here))
exec((here/'held_weapon_check.py').read_text().split('try:\n    names=')[0])
try:
    run(greg);run('menu hide');run('glove default');run('knife default');run('finish default')
    ask('hideconsole');ask('demo_timescale .5');seek(*knife)
    ask('mirv_input position 1550 -620 -251');ask('mirv_input angles 9 21 0')
    stock=grab();finish('M4A1_SILENCER','Cyrex');ask('echo holstered_ready',.7)
    state=run('inventory_state');print(state,flush=True)
    rifle=next(v for v in state.split(']') if 'model=weapons/models/m4a1_silencer/' in v)
    assert 'active=0 ' in rifle and re.search(r'kit=[1-9]\d* mats=[1-9]\d* req=0',rifle),rifle
    painted=grab();run('finish default');ask('echo restored',.5);reset=grab()
    values=[diff(stock,painted),diff(stock,reset)]
    save('holstered-native',[[stock,painted,reset]])
    print('holstered paint / reset',values,flush=True);assert values[0]>500 and values[1]<30,values
    finish('M4A1_SILENCER','Cyrex');ask('mirv_cmd clear');ask('demo_timescale .1');cmd('demo_resume')
    for _ in range(12):
        state=run('inventory_state');rifle=next(v for v in state.split(']') if 'model=weapons/models/m4a1_silencer/' in v)
        assert 'active=0 ' in rifle and re.search(r'kit=[1-9]\d* mats=[1-9]\d* req=0',rifle),rifle
    print('PASS: holstered rifle retains its ready composite during playback',flush=True)
finally:
    run('finish default');ask('mirv_input end');ask('mirv_cmd clear');ask('demo_timescale 1');ask('demo_pause');s.close()
