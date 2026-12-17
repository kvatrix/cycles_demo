"""Build the public HLAE render adapter against a matching, built HLAE checkout.
Read the checkout (including its dependency/link manifest); write only inside this project.
Run in an x64 VS tools shell.
"""
import json, os, pathlib, re, shutil, subprocess, sys
P=pathlib.Path(__file__).resolve().parents[1]
H=pathlib.Path(sys.argv[1]).resolve()
src=H/'AfxHookSource2'
build=H/'build/x64-release/AfxHookSource2'
out=P/'target/hlae'
dist=P/'dist'
native=pathlib.Path(os.environ.get('CYCLES_DEMO_ADAPTER_OUTPUT',str(dist/'x64')))
out.mkdir(exist_ok=True,parents=True)
native.mkdir(exist_ok=True,parents=True)
def change(txt,a,b):
    if txt.count(a)!=1: raise RuntimeError("Unsupported HLAE checkout: "+a[:80])
    return txt.replace(a,b)
def write(name,text):
    (out/name).write_text(text,encoding='utf-8',newline='\n')
dispatch=(src/'cine_stage_dispatch.h').read_text().replace('L"cine_stage.dll"','L"cycles_demo.dll"')
dispatch=change(dispatch,'namespace cine_host {',(P/'host/lifecycle.inl').read_text()+'\nnamespace cine_host {')
dispatch=change(dispatch,'GetModuleHandleExW(0,L"cycles_demo.dll",&h);','h=enter();')
dispatch=change(dispatch,'~module(){if(h)FreeLibrary(h);}','~module(){if(h)leave();}\n    module(const module&)=delete;')
write('cine_stage_dispatch.h','#define cine_host cycles_demo_host\n'+dispatch)
mat=(src/'cine_material_draw.inl').read_text()
mat='#define CINE_ADAPTER_TEST\n'+mat
mat=change(mat,'namespace cine_material {',(P/'host/clip_host.inl').read_text()+'\nnamespace cine_material {')
mat=change(mat,'void CineStageResetWorld(){','void CineStageResetWorld(){\n    cycles_clip::restore();')
mat=change(mat,'void CineStageRefreshWorld(){','void CineStageRefreshWorld(){\n    cycles_clip::update();')
mat=change(mat,'materials/dev/pbr_reflectivity_40b.vmat','materials/dev/csgo_grey.vmat')
catalog=json.loads((P/'catalog.json').read_text(encoding='utf8'))
base=5+len(catalog)
extras=[dst for _,rows in json.loads((P/'gloves.json').read_bytes()) for _,dst in rows]
n=base+len(extras)
mat=mat.replace('presets[5]',f'presets[{n}]').replace('loaded[5]',f'loaded[{n}]').replace('i<5',f'i<{n}').replace('i<=5',f'i<={n}')
mat=change(mat,'debug_wireframe.vmat"}','debug_wireframe.vmat",'+','.join(json.dumps(path) for path in [c['custom'] for c in catalog]+extras)+'}')
mat=change(mat,'(mask&(1u<<i))',f'(i<{base}?(mask&(1u<<i)):(extra&&extra(i-{base})))')
mat=change(mat,'    CMaterial2** loaded[','    auto extra=m.find<bool(*)(unsigned)>("CyclesDemoGloveDrawNeededV1");\n    CMaterial2** loaded[')
mat=change(mat,'if(SceneLayerContextIsDepthPass(ctx)||SceneLayerContextIsPlayers(ctx)||SceneLayerContextIsViewModel(ctx)||SceneLayerContextIsFirstPersonLegs(ctx)){',
'''const bool player=SceneLayerContextIsPlayers(ctx)||SceneLayerContextIsViewModel(ctx)||SceneLayerContextIsFirstPersonLegs(ctx);
    if(SceneLayerContextIsDepthPass(ctx)||SceneLayerContextIsShadowPass(ctx)){''')
mat=change(mat,'uint64_t style=0;', 'std::string key(player?"p:":"w:");key+=name;uint64_t style=0;')
mat=mat.replace('styles.find(name)','styles.find(key)').replace('styles.emplace(name,style)','styles.emplace(key,style)')
mat=change(mat,'uint64_t(*)(const char*)>("CineStageMaterialV1")','uint64_t(*)(const char*,int)>("CyclesDemoMaterialV1")')
mat=change(mat,'style=f(name);','style=f(name,player);')
mat=change(mat,'std::string key(player?', '''int slot=0;
    if((strstr(name,"weapon")||strstr(name,"glove"))&&g_pEntityList&&*g_pEntityList){
        auto h=GetSceneDataEntityHandle(original);
        if(h.IsValid()){
            auto e=static_cast<CEntityInstance*>(g_GetEntityFromIndex(*g_pEntityList,h.GetEntryIndex()));
            if(e&&e->GetHandle().ToInt()==h.ToInt()){
                cine_host::module mod;
                if(auto who=mod.find<int(*)(unsigned,unsigned)>("CyclesDemoOwnerV1"))slot=who(h.ToInt(),e->GetRootHandle().ToInt());
            }
        }
    }
    std::string key(player?''')
mat=change(mat,'key+=name;', 'key+=std::to_string(slot);key+=":";key+=name;')
mat=mat.replace('uint64_t(*)(const char*,int)>("CyclesDemoMaterialV1")','uint64_t(*)(const char*,int,int)>("CyclesDemoMaterialV2")').replace('style=f(name,player);','style=f(name,player,slot);')
mat=change(mat,'static const char* paths[]=',r'''// Match the resource-binding lifetime used by this HLAE checkout's sky
// renderer. Acquire on the host thread, before the next resource sweep.
struct Lease {
    CMaterial2** handle=nullptr;
    void reset(CMaterial2** fresh=nullptr){
        if(fresh==handle)return;
        if(fresh)InterlockedIncrement(reinterpret_cast<volatile LONG*>(reinterpret_cast<char*>(fresh)+0x20));
        auto previous=handle;handle=fresh;
        if(previous)InterlockedDecrement(reinterpret_cast<volatile LONG*>(reinterpret_cast<char*>(previous)+0x20));
    }
};
static Lease leases[sizeof(presets)/sizeof(*presets)]={};
static const char* paths[]=''')
mat=change(mat,'for(auto& p:presets)p=nullptr;', 'for(auto& p:presets)p=nullptr;for(auto& l:leases)l.reset();')
mat=change(mat,f'for(unsigned i=0;i<{n};++i)presets[i]=loaded[i];',
    f'for(unsigned i=0;i<{n};++i){{leases[i].reset(loaded[i]);presets[i]=leases[i].handle;}}')
mat=change(mat,'if(mat){copy.material=mat;++substituted;}','if(mat){const char* resolved=mat->GetName(); auto id=unsigned((style>>40)&255); if(id&&resolved&&!_stricmp(resolved,paths[id-1])){copy.material=mat;++substituted;}}')
mat=mat.replace('mirv_cinestage_material_status','mirv_cycles_demo_material_status')
mat=change(mat,'    advancedfx::Message("Cine Stage material revision=', '''    for(unsigned i=0;i<sizeof(cine_material::paths)/sizeof(*cine_material::paths);++i){
        auto h=cine_material::presets[i];if(h && *h)advancedfx::Message("slot %u: %s -> %s\\n",i,cine_material::paths[i],(*h)->GetName());
    }
    advancedfx::Message("Cycles demo material revision='''.replace(' -> %s\n',' -> %s\\n'))
write('cine_material_draw.inl',mat)
main=(src/'main.cpp').read_text(encoding='utf-8-sig')
main=change(main,'CON_COMMAND(mirv_loadlibrary,',(P/'host/players.inl').read_text()+'\nCON_COMMAND(mirv_loadlibrary,')
main=change(main,'if (0 != LoadLibraryW(wCmd1.c_str()))',r'''auto slash=wCmd1.find_last_of(L"\\/");
            bool editor=0==_wcsicmp(wCmd1.c_str()+(slash==wCmd1.npos?0:slash+1),L"cycles_demo.dll");
            if (editor?cine_host::load(wCmd1.c_str()):0!=LoadLibraryW(wCmd1.c_str()))''')
main=change(main,'extern void CineStageRefreshWorld();CineStageRefreshWorld();',r'''
          static bool unloadFromMenu=false;
          {
          cine_host::module module;
          if(auto take=module.find<bool(*)()>("CyclesDemoTakeUnloadV1"))unloadFromMenu|=take();
          if(!unloadFromMenu)
          if(auto frame=module.find<void(*)(int,int)>("CyclesDemoFrameV1")){
            auto d=g_pEngineToClient->GetDemoFile();
            bool playing=d&&d->IsPlayingDemo();
             frame(playing,playing?d->GetDemoTick():-1);
            static bool mounted=false;
            if(playing&&!mounted&&g_pFileSystem){
              wchar_t path[32768];DWORD size=GetModuleFileNameW(module.h,path,32768);
              if(size&&size<32768){std::wstring root(path,size);auto sep=root.find_last_of(L"\\/");
                if(sep!=root.npos){root.resize(sep);root+=L"\\assets";std::string utf;
                  if(WideStringToUTF8String(root.c_str(),utf)){g_pFileSystem->AddSearchPath(utf.c_str(),"GAME");mounted=true;}
                }
               }
             }
             if(playing)demo_roster(module);
          }
          }
          if(unloadFromMenu){extern bool CyclesDemoUnload(bool);if(CyclesDemoUnload(false))unloadFromMenu=false;}
          extern void CineStageRefreshWorld();CineStageRefreshWorld();''')
write('main.cpp',main)
schema=(src/'SchemaSystem.cpp').read_text(encoding='utf-8-sig')
write('SchemaSystem.cpp',change(schema,'g_SchemaSystemOffsets.clear();','// Keep the live fields available for the demo model ABI.'))
scene=(src/'SceneSystem.cpp').read_text(encoding='utf-8-sig')
scene=change(scene,'void HookSceneSystem(HMODULE sceneSystemDll) {',(P/'host/sun.inl').read_text()+'\nvoid HookSceneSystem(HMODULE sceneSystemDll) {\n\tdemo_sun::install(sceneSystemDll);')
write('SceneSystem.cpp',scene)
render=(src/'RenderSystemDX11Hooks.cpp').read_text(encoding='utf-8-sig')
render=render.replace('CON_COMMAND(mirv_cinestage,','CON_COMMAND(mirv_cycles_demo,')
render=render.replace('advancedfx::Message("Cine Stage: %s','advancedfx::Message("cycles_demo: %s')
render=change(render,'CON_COMMAND(mirv_cycles_demo,', '''bool CyclesDemoUnload(bool verbose) {
         using namespace cine_host;
         AcquireSRWLockExclusive(&lifeLock);draining=true;HMODULE h=owned;
         if(calls){ReleaseSRWLockExclusive(&lifeLock);if(verbose)advancedfx::Message("cycles_demo: draining callbacks\\n");return false;}
         owned=nullptr;detached=true;ReleaseSRWLockExclusive(&lifeLock);
         if(h){
             extern void CyclesDemoRestoreModels(HMODULE);CyclesDemoRestoreModels(h);
             if(auto stop=reinterpret_cast<void(*)()>(GetProcAddress(h,"CyclesDemoShutdownV1")))stop();
            extern void CineStageResetWorld();CineStageResetWorld();FreeLibrary(h);
        }
        AcquireSRWLockExclusive(&lifeLock);draining=false;ReleaseSRWLockExclusive(&lifeLock);
         if(verbose)advancedfx::Message("cycles_demo: unloaded\\n");
         return true;
}
CON_COMMAND(mirv_cycles_demo,''')
render=change(render,'    cine_host::module stage;', '''    if(args->ArgC()>1&&!_stricmp(args->ArgV(1),"unload")){CyclesDemoUnload(true);return;}
    cine_host::module stage;''')
write('RenderSystemDX11Hooks.cpp',render)
tlog=build/'AfxHookSource2.dir/Release/AfxHookSource2.tlog'
rows=(tlog/'CL.command.1.tlog').read_text(encoding='utf-16').splitlines()
for name in ['main','SceneSystem','RenderSystemDX11Hooks','SchemaSystem']:
    i=next(i for i,v in enumerate(rows) if v.startswith('^') and any(x.casefold()==str(src/(name+'.cpp')).casefold() for x in v[1:].split('|')))
    flags=rows[i+1].split('/TP ')[0]
    flags=re.sub(r'/F[od]"[^"]*"', '',flags,flags=re.I)
    flags=flags.replace('/Zi','/Z7')
    cmd=f'{flags} /utf-8 /I"{src}" /Fo"{out/name}.obj" /TP "{out/name}.cpp"'
    write(name+'.rsp',cmd)
    subprocess.run(['cl','@'+str(out/(name+'.rsp'))],cwd=out,check=True)
link='\n'.join((tlog/'link.command.1.tlog').read_text(encoding='utf-16').splitlines()[1:])
for key,ext in [('OUT','dll'),('PDB','pdb'),('IMPLIB','lib')]:
    root=native if ext=='dll' else out
    link=re.sub('/'+key+r':"[^"]+"',lambda _:f'/{key}:"{root}/AfxHookSource2.{ext}"',link,flags=re.I)
for name in ['main','SceneSystem','RenderSystemDX11Hooks','SchemaSystem']:
    link=re.sub(r'AFXHOOKSOURCE2\.DIR\\RELEASE\\'+name+r'\.OBJ\b',lambda _:f'"{out/name}.obj"',link,flags=re.I)
write('link.rsp',link)
subprocess.run(['link','@'+str(out/'link.rsp')],cwd=build,check=True)
