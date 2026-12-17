"""Compile world-only mesh variants. The recorded entity keeps its skeleton, graph, physics and sockets."""
import json,pathlib,struct,subprocess,sys
root=pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0,str(pathlib.Path(sys.argv[1])/'anim_port/tools'))
from cs2_gamedata import VPK,read_kv3
import kv3,nmclip
def array(n):return n.v if n.t==kv3.T_ARRAY else n.v[1]
def refs(b):
    start,n=struct.unpack_from('<II',b);ans={}
    for i in range(n):
        q=start+i*16;rid,rel=struct.unpack_from('<Qq',b,q);s=q+8+rel;ans[rid]=b[s:b.index(b'\0',s)]
    return ans
def export_refs(m):
    b=bytearray(struct.pack('<III',12,len(m),0)+bytes(len(m)*16))
    for i,(rid,s) in enumerate(m.items()):
        q=12+i*16;struct.pack_into('<Qq',b,q,rid,len(b)-q-8);b.extend(s+b'\0')
    return bytes(b)
v=VPK(sys.argv[2],['vmdl_c']);ls={}
for p in sorted(v.entries):
    if not p.startswith('weapons/models/knife/'):continue
    h,blocks=nmclip.read_resource(v.read(p));b=dict(blocks);data=read_kv3(b[b'DATA']);ctrl=read_kv3(b[b'CTRL'])
    assert len(blocks)==len(b) and len(ctrl['embedded_meshes'])==1
    ls[p.split('/')[3]]=(p[:-2],h,blocks,b,data)
rows=[]
with subprocess.Popen([sys.argv[3]],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as plan:
    for src,(recorded,h,blocks,base,original) in ls.items():
        for dst,(selected,_,db,donor,geo) in ls.items():
            if src==dst or '_default_' in dst:continue
            plan.stdin.write(json.dumps([original['m_modelSkeleton']['m_boneName'],geo['m_modelSkeleton']['m_boneName'],geo['m_remappingTable']])+'\n');plan.stdin.flush()
            mapped=json.loads(plan.stdout.readline())
            if mapped is None:continue
            assert [k for k,b in blocks]==[k for k,b in db]
            rel=f'models/cycles_demo/world_knives/{src}/{dst}.vmdl'
            data,dh=kv3.parse(base[b'DATA']);ctrl,ch=kv3.parse(base[b'CTRL']);mesh,mh=kv3.parse(donor[b'MDAT'])
            data.get('m_name').v=rel
            remap=array(data.get('m_remappingTable'));kind=remap[0];remap[:]=[kv3.N(kind.t,x,kind.extra) for x in mapped]
            dc,_=kv3.parse(donor[b'CTRL']);ctrl.set('embedded_meshes',dc.get('embedded_meshes'))
            sm,_=kv3.parse(base[b'MDAT'])
            for k in ('m_attachments','m_hitboxsets'):mesh.set(k,sm.get(k))
            rr=refs(base[b'RERL'])
            for rid,s in refs(donor[b'RERL']).items():assert rr.setdefault(rid,s)==s
            new={b'MVTX':donor[b'MVTX'],b'MIDX':donor[b'MIDX'],b'MDAT':kv3.write(mesh,mh)[0],b'DATA':kv3.write(data,dh)[0],b'CTRL':kv3.write(ctrl,ch)[0],b'RERL':export_refs(rr)}
            out=root/'dist/assets'/(rel+'_c');out.parent.mkdir(exist_ok=True,parents=True)
            blob=nmclip.write_resource(h,[(k,new.get(k,b)) for k,b in blocks])
            built=dict(nmclip.read_resource(blob)[1]);assert read_kv3(built[b'DATA'])==dict(original,m_name=rel,m_remappingTable=mapped)
            assert all(built[k]==base[k] for k in (b'ASEQ',b'AGRP',b'ANIM',b'PHYS'))
            out.write_bytes(blob);rows.append([recorded,selected,rel])
    plan.stdin.close()
(root/'world_knives.json').write_text(json.dumps(rows,indent=1)+'\n')
print(len(rows),'compatible recorded/selected world meshes')
