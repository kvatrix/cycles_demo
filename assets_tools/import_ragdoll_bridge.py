"""Vendor only the local render-prop ABI and collision-query ABI from the supplied Cycles checkout."""
import pathlib,re,sys
root=pathlib.Path(__file__).resolve().parents[1]
src=pathlib.Path(sys.argv[1])/'Internal Base/src'
ghost=(src/'feature/visuals/Ghosts.cpp').read_text(encoding='utf-8-sig')
trace=(src/'sdk/game/Trace.cpp').read_text(encoding='utf-8-sig')
pat=(src/'sdk/memory/Patterns.h').read_text(encoding='utf-8-sig')
def between(text,a,b):return text[text.index(a):text.index(b,text.index(a))]
def expand(s):
    def sig(m):
        v=re.search(r'\b'+m[1]+r'\s*=\s*"([^"]+)"',pat)
        assert v,m[1]
        return '"'+v[1].replace('? ','?? ').rstrip('?')+('??' if v[1].endswith('?') else '')+'"'
    return re.sub(r'Patterns::(\w+)',sig,s)
g=between(ghost,'    struct KvKey','    SkinRuntime::Text')+between(ghost,'    uint32_t TokenHash','    void* EntSys()')+'''
    void* EntSys(){return g_pEntityList?*g_pEntityList:nullptr;}
'''+between(ghost,'    void* Alloc(', '    void* SpawnProp(')
a=expand(between(ghost,'    fSpawnGroup = reinterpret_cast','    UpdateStatus();'))
g+='    bool init(){auto scan=[](const char* s){return getAddress(GetModuleHandleW(L"client.dll"),s);};\n'+a+'return g_found==FN_COUNT;}\n'
g=g.replace('const char* classname = "prop_dynamic"', 'const char* classname')
t=between(trace,'    // bool TraceShape','    return true;\n}') if False else trace[trace.index('namespace\n{'):]
t=t.replace('Memory::PatternScan("client.dll",','getAddress(GetModuleHandleW(L"client.dll"),')
h=(src/'sdk/game/Trace.h').read_text(encoding='utf-8-sig').split('namespace Trace',1)[1]
prefix='''// Rendering-only native ABI imported by assets_tools/import_ragdoll_bridge.py.
namespace demo_rag_native {
struct Vector{float x,y,z;Vector operator+(Vector a)const{return{x+a.x,y+a.y,z+a.z};}Vector operator-(Vector a)const{return{x-a.x,y-a.y,z-a.z};}Vector operator*(float a)const{return{x*a,y*a,z*a};}};
'''
g=g.replace('    int g_step = 0;', '').replace('char* model, const float* origin, const char* targetName, bool shadows,','char* model, const float* origin, const char* targetName, bool shadows,')
g=re.sub(r'^\s*g_step = \d+;', '',g,flags=re.M)
(root/'host/ragdoll_native.inl').write_text(prefix+g+'\nnamespace Trace'+h+'\n'+expand(t)+'\n}\n',encoding='utf-8')
