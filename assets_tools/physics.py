"""Build local agent variants with Cycles' legacy body parameters. No game files written."""
from pathlib import Path
import sys, json, struct
root=Path(__file__).resolve().parents[1]
base=Path(sys.argv[1]).resolve()
sys.path.insert(0,str(base/'anim_port/tools'))
from cs2_gamedata import VPK,read_kv3
import kv3
vpk=VPK(sys.argv[2],['vmdl_c'])
profile=json.loads((base/'anim_port/csgo-legacy-ragdolls.json').read_bytes())['profiles']['26de70d85062']
solids={x['name'].lower():x for x in profile['solids']}
def rows(n):return n.v if n.t==kv3.T_ARRAY else n.v[1]
def block(blob,label):
    off,n=struct.unpack_from('<II',blob,8)
    q=next(8+off+12*i for i in range(n) if blob[8+off+12*i:12+off+12*i]==label)
    p,k=struct.unpack_from('<II',blob,q+4)
    return q,blob[q+4+p:q+4+p+k]
catalog=[]
selected={model for _,model in json.loads((root/'models.json').read_bytes())['agents']}
for stock in sorted(vpk.entries):
    parts=stock.split('/')
    if len(parts)!=4 or not stock.startswith('agents/models/'):continue
    prefix,_,family,file=parts
    path=stock[:-2]
    if path in selected or (file==family+'.vmdl_c' and family.startswith(('ctm_','tm_'))):
        blob=vpk.read(path+'_c')
        try:q,data=block(blob,b'PHYS')
        except StopIteration:continue
        tree,header=kv3.parse(data);names=[n.v.lower() for n in rows(tree.get('m_boneNames'))]
        parts=rows(tree.get('m_parts'))
        expected=set(solids) if 'spine_0' in names else set(solids)-{'spine_0'}
        if len(names)!=len(parts) or len(names)!=len(expected) or set(names)!=expected:continue
        for name,part in zip(names,parts):
            s=solids[name]
            for field,legacy in [('m_flMass','mass'),('m_flLinearDamping','damping'),('m_flAngularDamping','rotdamping'),('m_flInertiaScale','inertia')]:
                num=float(s[legacy])
                # Source 2 has one torso body where the legacy rig has two.
                if field=='m_flMass' and name=='spine_2' and 'spine_0' not in names:num+=float(solids['spine_0']['mass'])
                part.set(field,kv3.N(kv3.T_FLOAT,num))
        packed,_=kv3.write(tree,header)
        out=bytearray(blob);out.extend(b'\0'*(-len(out)%16));pos=len(out);out+=packed
        struct.pack_into('<II',out,q+4,pos-(q+4),len(packed));struct.pack_into('<I',out,0,len(out))
        assert block(blob,b'DATA')[1]==block(out,b'DATA')[1]
        check=read_kv3(block(out,b'PHYS')[1]);assert check['m_joints']==read_kv3(data)['m_joints']
        assert abs(sum(p['m_flMass'] for p in check['m_parts'])-sum(float(s['mass']) for s in solids.values()))<.01
        rel=f'models/cycles_demo/physics/{prefix}/{file[:-2]}'
        dest=root/'dist/assets'/(rel+'_c');dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(out)
        catalog.append([path,rel]);print(path,len(parts),'bodies')
(root/'physics.json').write_text(json.dumps(catalog,indent=1)+'\n',encoding='utf8')
