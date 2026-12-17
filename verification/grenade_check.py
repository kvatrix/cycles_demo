"""Replay the recorded smoke/flash throws; compare native and COD12 hand poses."""
import pathlib,sys,time,re
here=pathlib.Path(__file__).resolve().parent;sys.path.insert(0,str(here))
exec((here/'held_weapon_check.py').read_text().split('try:\n    names=')[0])
middle='--middle' in sys.argv
# --he/--middle/--flash/--under use 5mir003837203256321245519_2117936635.
case=next((x for x in ('middle','he','flash','under') if '--'+x in sys.argv),'smoke-flash')
fixtures={
    'middle':(17570,187456102,(17660,17668,17676,17679,17682,17685)),
    'he':(7120,704072330,(7215,7219,7221,7223,7225,7227)),
    'flash':(12540,971771141,(12637,12640,12643,12645,12647,12649)),
    'under':(22720,694603700,(22821,22824,22827,22830,22833,22836)),
    'smoke-flash':(4270,694603700,(4377,4386,4398,4529,4540,4552)),
}
start,account,ticks=fixtures[case]
def at(t):
    ask('mirv_cmd clear');ask(f'mirv_cmd addAtTick {t} demo_pause');ask('mirv_cmd enabled 1')
    current=int(re.search(r'tick=(\d+)',run('status'))[1])
    ask('demo_resume',max(.15,(t-current)/32+.3))
    actual=int(re.search(r'tick=(\d+)',run('status'))[1])
    assert t<=actual<=t+1,(t,actual)
def replay(commands):
    for c in commands:print(run(c),flush=True)
    ask('mirv_cmd clear');ask(f'demo_gototick {start} 0 1',.8);ask('demo_pause')
    selected=run('target steam:'+str(76561197960265728+account))
    slot=int(re.search(r'target (\d+)',selected)[1])
    name=dict((int(i),n.strip()) for i,n in re.findall(r'(\d+):([^,]+)',run('players')))[slot]
    ask('mirv_input end');ask('spec_autodirector 0');ask('spec_player "'+name.replace('"','')+'"');ask('spec_mode 5')
    frames=[]
    for tick in ticks:
        at(tick);frames.append(grab())
        state=run('grenades state');print(tick,state,run('status'),flush=True)
        if middle:assert 'held_middle=true' in state,state
    return frames
try:
    deadline=time.monotonic()+20
    while 'demo=1 ' not in (status:=run('status')):
        if time.monotonic()>deadline:raise RuntimeError('Demo did not load: '+status)
        ask('echo waiting_for_demo',.5)
    run('menu hide');ask('hideconsole');ask('cl_drawhud 0');ask('demoui 0');ask('demo_timescale .5')
    run('target steam:'+str(76561197960265728+account));run('ragdoll default')
    run('animation all / CS2 2025');run('animation deagle / reload / mazafaka_strike')
    modes=[
        ('stock',['grenades off']),
        ('frag',['grenades pull / COD','grenades over / Frag','grenades middle / Frag','grenades under / Frag','grenades on']),
        ('flash',['grenades over / Flash','grenades middle / Flash','grenades under / Flash']),
        ('stock-pull',['grenades pull / CS2']),
        ('restored',['grenades off']),
    ]
    if middle:
        # Only the middle override is custom: native over/under must inherit it
        # while strength=0.5, including the release frames.
        modes[1]=('frag',['grenades pull / COD','grenades over / CS2','grenades middle / Frag','grenades under / CS2','grenades on'])
        modes[2]=('flash',['grenades middle / Flash'])
    captures=[];stamp=time.time_ns()
    for label,commands in modes:
        frames=replay(commands);captures.append(frames)
        path=here/f'grenade-{case}-{label}-{stamp}.png'
        png(path,np.vstack([np.hstack([f[::2,::2] for f in frames[i:i+3]]) for i in range(0,len(frames),3)]));print(path,flush=True)
        status=run('status')
        assert ('bindings=213 ' if label in ('stock','restored') else 'bindings=219 ' if label=='stock-pull' else 'bindings=231 ') in status,status
    area=np.s_[320:715,250:1180]
    delta=lambda a,b:int((np.abs(a[area].astype(np.int16)-b[area]).max(axis=2)>35).sum())
    changes=[[delta(a,b) for a,b in zip(captures[0],frames)] for frames in captures[1:]]
    print('stock vs Frag / Flash / stock-pull / restored:',changes,flush=True)
    assert max(changes[0])>1000 and max(changes[1])>1000,changes
    if case=='smoke-flash':assert all(max(changes[j][3:])>1000 for j in (0,1)),changes
finally:
    run('grenades default');run('animation default');run('menu hide')
    ask('mirv_cmd clear');ask('demo_pause');ask('demo_timescale 1');s.close()
