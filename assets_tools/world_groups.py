"""Encode compatible world blades as optional mesh groups on the recorded rig.
Only the editor's private search root is written. Group zero is the complete
original model, including its HUD attachments, skeleton, clips and physics.
"""
import copy,json,pathlib,struct,sys
root=pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0,str(pathlib.Path(sys.argv[1])/'anim_port/tools'))
from cs2_gamedata import VPK,read_kv3
import kv3,nmclip
def seq(node):return node.v if node.t==kv3.T_ARRAY else node.v[1]
def rerl(b):
    off,n=struct.unpack_from('<II',b)
    for j in range(n):
        p=off+16*j;k,d=struct.unpack_from('<Qq',b,p);s=p+8+d
        yield k,b[s:b.index(b'\0',s)]
def refs(m):
    b=bytearray(struct.pack('<III',12,len(m),0)+bytes(16*len(m)))
    for j,(k,name) in enumerate(m.items()):
        p=12+16*j;struct.pack_into('<Qq',b,p,k,len(b)-p-8);b+=name+b'\0'
    return bytes(b)
v=VPK(sys.argv[2],['vmdl_c'])
pairs=json.loads((root/'world_knives.json').read_bytes());catalog=[]
for stock in sorted(set(s for s,_,_ in pairs)):
    header,blocks=nmclip.read_resource(v.read(stock+'_c'));base=dict(blocks)
    data,dh=kv3.parse(base[b'DATA']);ctrl,ch=kv3.parse(base[b'CTRL'])
    meshes=seq(ctrl.get('embedded_meshes'));assert len(meshes)==1 and not seq(data.get('m_meshGroups'))
    groups=['cycles_blade_@0_#&original'];masks=[1];remap=list(read_kv3(base[b'DATA'])['m_remappingTable']);starts=[0];lod=[255];paths=dict(rerl(base[b'RERL']))
    for _,dst,rel in (r for r in pairs if r[0]==stock):
        variant=nmclip.read_resource((root/'dist/assets'/(rel+'_c')).read_bytes())[1]
        by=dict(variant);d=read_kv3(by[b'DATA']);c,_=kv3.parse(by[b'CTRL'])
        mesh=copy.deepcopy(seq(c.get('embedded_meshes'))[0]);i=len(meshes)
        groups.append(f'cycles_blade_@{i}_#&{dst.split("/")[-2]}');masks.append(1<<i);lod.append(255)
        starts.append(len(remap));remap+=d['m_remappingTable'];mesh.set('m_nMeshIndex',kv3.N(kv3.T_INT32,i));mesh.get('m_Name').v=f'blade_{i}'
        def shift(obj,key):
            k=obj.get(key).v
            if k>=0:
                obj.set(key,kv3.N(kv3.T_INT32,len(blocks)));tag,blob=variant[k]
                if tag==b'MDAT':
                    md,head=kv3.parse(blob)
                    for ob in seq(md.get('m_sceneObjects')):
                        for dc in seq(ob.get('m_drawCalls')):dc.get('m_material').v='materials/effects/clear_model.vmat'
                    blob=kv3.write(md,head)[0]
                blocks.append((tag,blob))
        for key in ('m_nDataBlock','m_nMorphBlock','m_nVBIBBlock','m_nToolsVBBlock'):shift(mesh,key)
        for key in ('m_vertexBuffers','m_indexBuffers','m_toolsBuffers'):
            for desc in seq(mesh.get(key)):shift(desc,'m_nBlockIndex')
        for k,path in rerl(by[b'RERL']):assert paths.setdefault(k,path)==path
        meshes.append(mesh);catalog.append([stock,dst,i])
    for k,vals in [('m_meshGroups',groups),('m_refMeshGroupMasks',masks),('m_refLODGroupMasks',lod),('m_remappingTable',remap),('m_remappingTableStarts',starts)]:
        typ=kv3.T_STRING if k=='m_meshGroups' else kv3.T_UINT64 if k=='m_refMeshGroupMasks' else kv3.T_INT32
        data.set(k,kv3.N(kv3.T_ARRAY,[kv3.N(typ,v) for v in vals]))
    data.set('m_nDefaultMeshGroupMask',kv3.N(kv3.T_UINT64,1))
    # Source 2 resource ID (MurmurHash64B, seed EDABCDEF). Added meshes have
    # no visible surface without the editor, even on an all-bits-set entity.
    # The stock panorama knife pedestal uses this alpha-tested model material.
    paths[0x5551501773871b49]=b'materials/effects/clear_model.vmat'
    edits={b'DATA':kv3.write(data,dh)[0],b'CTRL':kv3.write(ctrl,ch)[0],b'RERL':refs(paths)}
    blob=nmclip.write_resource(header,[(k,edits.get(k,b)) for k,b in blocks])
    check=dict(nmclip.read_resource(blob)[1])
    assert read_kv3(check[b'DATA'])['m_refMeshGroupMasks']==masks and all(check[k]==base[k] for k in (b'ASEQ',b'ANIM',b'PHYS',b'AGRP'))
    decoded=read_kv3(check[b'CTRL'])['embedded_meshes']
    assert [m['m_nMeshIndex'] for m in decoded]==list(range(len(groups)))
    for m in decoded[1:]:
        assert all(desc['m_nBlockIndex']>10 for key in ('m_vertexBuffers','m_indexBuffers') for desc in m[key])
    out=root/'dist/assets/editor/world_groups'/(stock+'_c');out.parent.mkdir(parents=True,exist_ok=True);out.write_bytes(blob)
(root/'world_groups.json').write_text(json.dumps(catalog,indent=1)+'\n')
print(len(catalog),'compatible world body groups')
