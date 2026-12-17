"""Explicit, single-frame face comparison; no background recording."""
import pathlib,sys,math,re,ctypes as C
here=pathlib.Path(__file__).resolve().parent
exec((here/'held_weapon_check.py').read_text().split('try:\n    names=')[0])
try:
    agent=sys.argv[sys.argv.index('--agent')+1] if '--agent' in sys.argv else 'Phoenix'
    run('target steam:76561198739660621');run('menu hide');print(run('agent '+agent));run('ragdoll legacy')
    ask('mirv_cmd clear');ask('demo_timescale .5');ask('demo_gototick 1790 0 1',1);ask('demo_pause')
    ask('mirv_cmd addAtTick 1859 demo_pause');ask('mirv_cmd enabled 1');ask('demo_resume',3)
    text=run('ragdoll_state');print(text)
    if '--native' in sys.argv:
        ptr=int(re.search('bones=([0-9A-Fa-f]+)',text)[1],16)
        k=C.windll.kernel32;k.OpenProcess.restype=C.c_void_p
        k.ReadProcessMemory.argtypes=[C.c_void_p,C.c_void_p,C.c_void_p,C.c_size_t,C.c_void_p]
        k.CloseHandle.argtypes=[C.c_void_p]
        proc=k.OpenProcess(0x10,False,row['pid']);buf=C.create_string_buffer(86*32)
        assert k.ReadProcessMemory(proc,ptr,buf,len(buf),None);k.CloseHandle(proc)
        bones=np.frombuffer(buf.raw,np.float32).reshape(86,8)
        head=bones[7,:3];quat=bones[7,4:]
    else:
        head=np.array([float(x) for x in re.search(r'head=\[([^]]+)\]',text)[1].split(',')])
        quat=np.array([float(x) for x in re.search(r'headq=\[([^]]+)\]',text)[1].split(',')])
    vec=np.array([0.,1.,0.]);fwd=vec+2*np.cross(quat[:3],np.cross(quat[:3],vec)+quat[3]*vec)
    pos=head+fwd*30;delta=head-pos
    pitch=-math.degrees(math.atan2(delta[2],math.hypot(delta[0],delta[1])))
    yaw=math.degrees(math.atan2(delta[1],delta[0]))
    ask('spec_mode 4');ask('mirv_input camera');ask('mirv_input position '+' '.join(map(str,pos)))
    ask(f'mirv_input angles {pitch} {yaw} 0');ask('mirv_input fov 40')
    png(here/('corpse-face-'+sys.argv[1]+'.png'),grab())
finally:s.close()
