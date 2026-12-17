"""Offline codec bridge: stock VPK -> typed KV3 -> validated render-only variants.

Usage: python -B glove_meshes.py <Cycles reference> <pak01_dir.vpk> <mesh-plan.exe>
Optional agent basename(s) limit an authoring run. No game files are written.
"""
import copy,json,pathlib,struct,subprocess,sys
root=pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0,str(pathlib.Path(sys.argv[1])/'anim_port/tools'))
from cs2_gamedata import VPK,read_kv3
import kv3,nmclip
def items(node):return node.v if node.t==kv3.T_ARRAY else node.v[1]
vpk=VPK(sys.argv[2],['vmdl_c']);dest=root/'dist/assets/models/cycles_demo/handsets'
families=['bloodhound','brokenfang','handwrap','hardknuckle','hydra','motorcycle','slick','specialist','sporty']
def load(p):
    h,blocks=nmclip.read_resource(vpk.read(p));by=dict(blocks)
    d=read_kv3(by[b'DATA']);c=read_kv3(by[b'CTRL'])
    brief=dict(bones=d['m_modelSkeleton']['m_boneName'],parents=d['m_modelSkeleton']['m_nParent'],starts=d['m_remappingTableStarts'],
               remap=d['m_remappingTable'],meshes=[m['m_Name'] for m in c['embedded_meshes']],masks=d['m_refMeshGroupMasks'],groups=d['m_meshGroups'])
    assert [m['m_nMeshIndex'] for m in c['embedded_meshes']]==list(range(len(brief['meshes'])))
    return h,blocks,brief
def references(b):
    start,n=struct.unpack_from('<II',b)
    for i in range(n):
        o=start+16*i;rid,rel=struct.unpack_from('<Qq',b,o);p=o+8+rel
        yield rid,b[p:b.index(b'\0',p)]
def rerl(refs):
    data=bytearray(struct.pack('<III',12,len(refs),0)+bytes(16*len(refs)))
    for i,(rid,path) in enumerate(refs.items()):
        p=12+16*i;struct.pack_into('<Qq',data,p,rid,len(data)-p-8);data+=path+b'\0'
    return bytes(data)
def ints(tree,key,values):
    arr=items(tree.get(key));proto=arr[0]
    arr[:]=[kv3.N(proto.t,x,proto.extra) for x in values]
donors={f:load(f'agents/models/shared/arms/glove_{f}/glove_{f}.vmdl_c') for f in families}
physics={s:dict(nmclip.read_resource((root/'dist/assets'/(r+'_c')).read_bytes())[1])[b'PHYS'] for s,r in json.loads((root/'physics.json').read_bytes())}
planner=subprocess.Popen([sys.argv[3]],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,encoding='utf8')
group_starts={}
try:
    for path in sorted(vpk.entries):
        seg=path.split('/')
        if len(seg)!=4 or seg[:2]!=['agents','models'] or not seg[2].startswith(('ctm_','tm_')):continue
        name=seg[-1][:-7]
        if sys.argv[4:] and name not in sys.argv[4:]:continue
        head,base,agent=load(path);orig=dict(base)
        baseline=read_kv3(orig[b'DATA'])
        planner.stdin.write(json.dumps([agent,[d[2] for d in donors.values()]])+'\n');planner.stdin.flush()
        spec=json.loads(planner.stdout.readline());refs=dict(references(orig[b'RERL']))
        group_starts[name+'.vmdl']=[len(agent['groups']),sum(1<<i for i,g in enumerate(agent['groups']) if not g.startswith('first_or_third_person_'))]
        blocks=base.copy();data,dh=kv3.parse(orig[b'DATA']);ctrl,ch=kv3.parse(orig[b'CTRL'])
        for f,j,i in spec['meshes']:
            donor=donors[families[f]][1];gc,_=kv3.parse(dict(donor)[b'CTRL'])
            meshes=items(ctrl.get('embedded_meshes'));m=copy.deepcopy(items(gc.get('embedded_meshes'))[j])
            m.set('m_Name',kv3.N(kv3.T_STRING,f'cycles_{f}_{j}'));m.set('m_nMeshIndex',kv3.N(kv3.T_INT32,len(meshes)))
            for key in ('m_nDataBlock','m_nMorphBlock','m_nVBIBBlock','m_nToolsVBBlock'):
                k=m.get(key).v
                if k>=0:m.set(key,kv3.N(kv3.T_INT32,len(blocks)));blocks.append(donor[k])
            for key in ('m_vertexBuffers','m_indexBuffers','m_toolsBuffers'):
                for desc in items(m.get(key)):
                    k=desc.get('m_nBlockIndex').v
                    if k>=0:desc.set('m_nBlockIndex',kv3.N(kv3.T_INT32,len(blocks)));blocks.append(donor[k])
            meshes.append(m)
            for rid,p in references(dict(donor)[b'RERL']):assert refs.setdefault(rid,p)==p
        fields={'m_remappingTable':spec['remap'],'m_remappingTableStarts':spec['starts'],'m_meshGroups':spec['groups'],'m_refMeshGroupMasks':spec['masks'],
                'm_refLODGroupMasks':baseline['m_refLODGroupMasks']+[baseline['m_refLODGroupMasks'][i] for f,j,i in spec['meshes']]}
        for key,vals in fields.items():ints(data,key,vals)
        updated={b'DATA':kv3.write(data,dh)[0],b'CTRL':kv3.write(ctrl,ch)[0],b'RERL':rerl(refs)}
        blob=nmclip.write_resource(head,[(k,updated.get(k,b)) for k,b in blocks])
        _,check=nmclip.read_resource(blob);by=dict(check);out=read_kv3(by[b'DATA'])
        assert out==dict(baseline,**fields) and dict(references(by[b'RERL']))==refs and by.get(b'PHYS')==orig.get(b'PHYS')
        dest.mkdir(parents=True,exist_ok=True);file=dest/f'{name}.vmdl_c';file.write_bytes(blob)
        if path[:-2] in physics:
            phys=physics[path[:-2]]
            combined=nmclip.write_resource(head,[(k,phys if k==b'PHYS' else b) for k,b in check])
            assert dict(nmclip.read_resource(combined)[1])[b'PHYS']==phys
            legacy=dest/'legacy'/file.name;legacy.parent.mkdir(exist_ok=True);legacy.write_bytes(combined)
        print(name,len(families),flush=True)
    if not sys.argv[4:]:
        (root/'handsets.json').write_text(json.dumps(group_starts,sort_keys=True,indent=2)+'\n')
finally:
    planner.stdin.close();planner.wait()
