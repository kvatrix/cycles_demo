"""Offline authoring: python -B assets_tools/socket_pack.py REFERENCE_ROOT GAME_CSGO
Read-only model inputs. Emit only compressed socket and model-name patches.
"""
import ctypes as C
import json, pathlib, struct, subprocess, sys, zlib

root = pathlib.Path(__file__).resolve().parents[1]
reference, game = map(pathlib.Path, sys.argv[1:])
sys.path.insert(0, str(reference/'anim_port/tools'))
import kv3, nmclip
from cs2_gamedata import read_kv3

source = reference/'rust/cycles-core/assets/agent_sockets'
manifest = json.loads((source/'socket_manifest.json').read_bytes())
blocks = (source/'socket_blocks.bin').read_bytes()
assets = root/'dist/assets'
out = root/'src/assets/agent_sockets'
out.mkdir(parents=True, exist_ok=True)
planner = root/'target/socket_plan.exe'
subprocess.run(['rustc','--edition=2021',root/'assets_tools/socket_plan.rs','-o',planner],check=True)
cab = C.WinDLL('cabinet')
def compress(data):
    handle, size = C.c_void_p(), C.c_size_t()
    if not cab.CreateCompressor(5,None,C.byref(handle)): raise C.WinError()
    try:
        cab.Compress(handle,data,len(data),None,0,C.byref(size))
        dst = C.create_string_buffer(size.value)
        if not cab.Compress(handle,data,len(data),dst,len(dst),C.byref(size)): raise C.WinError()
        return dst.raw[:size.value]
    finally:
        cab.CloseCompressor(handle)

def stock(m):
    with (game/f"pak01_{m['arc']:03}.vpk").open('rb') as f:
        f.seek(m['off'])
        b = f.read(m['size'])
    assert zlib.crc32(b)==m['crc']
    return nmclip.read_resource(b)[1]

def names(attachments):
    return ' '.join(x['key'] for x in attachments)

profiles = {}
for m in manifest.values():
    if m['profile'] not in profiles:
        i = next(v for v in m['variants'] if v)[0][0]
        profiles[m['profile']] = names(read_kv3(stock(m)[i][1])['m_attachments'])
lines = [profiles[i]+'|'+profiles[j] for i in range(7) for j in range(7)]
plans = subprocess.check_output([planner],input='\n'.join(lines)+'\n',text=True).splitlines()
blob, rows = bytearray(), []
for name,m in manifest.items():
    file = name.split('/')[-1]
    base = stock(m)
    paths = ['models/cycles_demo/sockets/', 'models/cycles_demo/handsets/sockets/',
             'models/cycles_demo/handsets/legacy/sockets/']
    models, crcs = [base], [m['crc']]
    for folder in ['handsets','handsets/legacy']:
        p = assets/'models/cycles_demo'/folder/(file+'_c')
        if not p.exists():
            assert folder.endswith('legacy')
            crcs.append(0)
            continue
        b = p.read_bytes()
        models.append(nmclip.read_resource(b)[1])
        crcs.append(zlib.crc32(b))
    packed = bytearray()
    def add(kind,data):
        packed.extend(struct.pack('<BBHI',profile,kind,i,len(data)))
        packed.extend(data)
    for profile, edits in enumerate(m['variants']):
        for i,offset,size,length in edits:
            data = zlib.decompress(blocks[offset:offset+size])
            assert len(data)==length
            if base[i][0]==b'MDAT':
                assert all(model[i]==base[i] for model in models)
                original = read_kv3(base[i][1])
                sockets = original['m_attachments']
                assert names(sockets)==profiles[m['profile']], (name,i)
                expected = []
                for slot in plans[profile*7+m['profile']].split():
                    key,index = slot.split(':')
                    target = sockets[int(index)]
                    expected.append(dict(target,key=key,value=dict(target['value'],m_name=key)))
                assert read_kv3(data)==dict(original,m_attachments=expected), (name,profile,i)
                add(3,data)
            else:
                for kind,model in enumerate(models):
                    assert model[i][0]==b'DATA'
                    alias = f'{paths[kind]}v1/{profile}/{file}'
                    tree,head = kv3.parse(model[i][1])
                    tree.get('m_name').v = alias
                    updated = kv3.write(tree,head)[0]
                    assert read_kv3(updated)==dict(read_kv3(model[i][1]),m_name=alias)
                    add(kind,updated)
    encoded = compress(bytes(packed))
    rows.append(f'Model{{name:"{name}",profile:{m["profile"]},arc:{m["arc"]},offset:{m["off"]},size:{m["size"]},crc:{crcs},start:{len(blob)},packed:{len(encoded)},length:{len(packed)}}},')
    blob.extend(encoded)
(out/'catalog.inc').write_text('&[\n'+'\n'.join(rows)+'\n]\n',encoding='ascii')
(out/'patches.bin').write_bytes(blob)
print(len(rows),'verified agents;',len(blob),'bytes')
