#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <dxgi.h>
#include <string>
#include <vector>
#include <atomic>
#include <mutex>
#include <shared_mutex>
#include <algorithm>
#include <cmath>
#include "minhook/MinHook.h"
#include "SceneLights.h"
extern "C" void demo_lens_sun(const float*);
extern "C" void cycles_runtime_main(HMODULE);
extern "C" size_t CyclesDemoScanV1(const void*,size_t,const char*);
extern "C" size_t CyclesDemoScanRipV1(const void*,size_t,const char*);
extern "C" void CyclesDemoFrameV1(int,int);
extern "C" void CineStagePresentV1(void*);
extern "C" void demo_after_world(ID3D11DeviceContext*);
extern "C" int CineStageMessageV1(HWND,UINT,WPARAM,LPARAM);
extern "C" void CyclesDemoShutdownV1();
extern "C" int CineStageControlV1(const char*,const char*,char*,unsigned);
extern "C" int CyclesDemoLineV1(const char*,char*,unsigned);
extern "C" unsigned CyclesDemoStyleRevisionV2(unsigned,unsigned char*,size_t);
extern "C" uint64_t CyclesDemoMaterialV2(const char*,int,int);
extern "C" bool CyclesDemoGloveDrawNeededV1(unsigned);
extern "C" void CyclesDemoGloveCommitV1(const unsigned char*,size_t,bool);
extern "C" int CyclesDemoOwnerV1(unsigned,unsigned);
extern "C" unsigned CyclesDemoSunV1(const float*,float*,float*);
extern "C" bool CyclesDemoWantsSwayV1();
extern "C" void CyclesDemoCorpseAoBindV1(size_t,unsigned);
extern "C" bool CyclesDemoCorpseAoHiddenV1(size_t);
extern "C" bool CyclesDemoGloveHiddenV1(unsigned);
extern "C" void demo_show(int);
namespace {
HMODULE self=nullptr;
std::atomic<bool> stopping{false},restorePending{false},restored{false};
std::atomic<unsigned> calls{0};
struct Call{Call(){++calls;}~Call(){--calls;}};
std::mutex installLock;
template<class R,class... A>R vf(void* p,int n,A... a){return reinterpret_cast<R(__fastcall*)(void*,A...)>((*reinterpret_cast<void***>(p))[n])(p,a...);}
void* iface(const wchar_t* file,const char* name){
    auto m=GetModuleHandleW(file);auto f=m?reinterpret_cast<void*(*)(const char*,int*)>(GetProcAddress(m,"CreateInterface")):nullptr;
    return f?f(name,nullptr):nullptr;
}
}
static size_t getAddress(HMODULE module,const char* pattern){
    if(!module)return 0;
    auto dos=reinterpret_cast<IMAGE_DOS_HEADER*>(module);
    auto nt=reinterpret_cast<IMAGE_NT_HEADERS*>(reinterpret_cast<char*>(module)+dos->e_lfanew);
    auto section=IMAGE_FIRST_SECTION(nt);
    for(unsigned i=0;i<nt->FileHeader.NumberOfSections;++i)
        if(section[i].Characteristics&IMAGE_SCN_MEM_EXECUTE)
            if(auto p=CyclesDemoScanV1(reinterpret_cast<char*>(module)+section[i].VirtualAddress,section[i].Misc.VirtualSize,pattern))return p;
    // Original HLAE may already detour a shared engine function. Resolve its
    // original RVA from the same loaded image on disk, then chain the current entry.
    wchar_t path[32768];if(!GetModuleFileNameW(module,path,_countof(path)))return 0;
    auto file=CreateFileW(path,GENERIC_READ,FILE_SHARE_READ|FILE_SHARE_WRITE|FILE_SHARE_DELETE,nullptr,OPEN_EXISTING,FILE_ATTRIBUTE_NORMAL,nullptr);
    if(file==INVALID_HANDLE_VALUE)return 0;
    auto map=CreateFileMappingW(file,nullptr,PAGE_READONLY,0,0,nullptr);
    auto bytes=map?static_cast<const char*>(MapViewOfFile(map,FILE_MAP_READ,0,0,0)):nullptr;
    size_t result=0;
    if(bytes)for(unsigned i=0;i<nt->FileHeader.NumberOfSections;++i)
        if(section[i].Characteristics&IMAGE_SCN_MEM_EXECUTE){
            auto start=bytes+section[i].PointerToRawData;
            if(auto p=CyclesDemoScanV1(start,section[i].SizeOfRawData,pattern)){
                result=reinterpret_cast<size_t>(module)+section[i].VirtualAddress+(p-reinterpret_cast<size_t>(start));break;
            }
        }
    if(bytes)UnmapViewOfFile(bytes);if(map)CloseHandle(map);CloseHandle(file);
    return result;
}
static size_t getGlobal(HMODULE module,const char* pattern){
    if(!module)return 0;
    auto nt=reinterpret_cast<IMAGE_NT_HEADERS*>(reinterpret_cast<char*>(module)+reinterpret_cast<IMAGE_DOS_HEADER*>(module)->e_lfanew);
    auto section=IMAGE_FIRST_SECTION(nt);
    for(unsigned i=0;i<nt->FileHeader.NumberOfSections;++i)if(section[i].Characteristics&IMAGE_SCN_MEM_EXECUTE)
        if(auto p=CyclesDemoScanRipV1(reinterpret_cast<char*>(module)+section[i].VirtualAddress,section[i].Misc.VirtualSize,pattern))return p;
    return 0;
}
static void* scope=nullptr;
bool getOffset(ptrdiff_t* out,std::string /*module*/,std::string klass,std::string field){
    if(!scope)return false;
    void* info=nullptr;vf<void>(scope,2,&info,klass.c_str());
    if(!info)return false;
    auto b=reinterpret_cast<char*>(info);
    auto count=*reinterpret_cast<unsigned short*>(b+0x24);
    auto fields=*reinterpret_cast<char**>(b+0x30);
    for(unsigned i=0;fields&&i<count&&i<2048;++i){
        auto row=fields+i*0x20;auto name=*reinterpret_cast<const char**>(row);
        if(name&&field==name){*out=*reinterpret_cast<int*>(row+0x10);return true;}
    }
    return false;
}
static ptrdiff_t offset(const char* klass,const char* field){ptrdiff_t n=-1;getOffset(&n,"client.dll",klass,field);return n;}
template<class T>T field(const void* p,ptrdiff_t n){return n>=0&&p?*reinterpret_cast<const T*>(reinterpret_cast<const char*>(p)+n):T{};}
namespace SOURCESDK::CS2 {
class CBaseHandle{
    unsigned raw=0xffffffff;
public:
    CBaseHandle()=default;CBaseHandle(unsigned v):raw(v){}
    bool IsValid()const{return raw!=0xffffffff;}
    unsigned ToInt()const{return raw;}
    int GetEntryIndex()const{return raw&0x7fff;}
};
}
class CEntityInstance;
static void* entityList=nullptr;static void** g_pEntityList=&entityList;
static void* (__fastcall *g_GetEntityFromIndex)(void*,int)=nullptr;
class CEntityInstance{
public:
    bool IsPlayerController(){return vf<bool>(this,159);}
    bool IsPlayerPawn(){return vf<bool>(this,158);}
    bool IsLocalPlayerController(){static auto n=offset("CBasePlayerController","m_bIsLocalPlayerController");return field<bool>(this,n);}
    SOURCESDK::CS2::CBaseHandle GetPlayerPawnHandle(){static auto n=offset("CBasePlayerController","m_hPawn");return field<unsigned>(this,n);}
    uint8_t GetObserverMode(){
        static auto svc=offset("C_BasePlayerPawn","m_pObserverServices"),mode=offset("CPlayer_ObserverServices","m_iObserverMode");
        return field<uint8_t>(field<void*>(this,svc),mode);
    }
    SOURCESDK::CS2::CBaseHandle GetObserverTarget(){
        static auto svc=offset("C_BasePlayerPawn","m_pObserverServices"),target=offset("CPlayer_ObserverServices","m_hObserverTarget");
        return field<unsigned>(field<void*>(this,svc),target);
    }
    SOURCESDK::CS2::CBaseHandle GetHandle(){static auto n=offset("CEntityInstance","m_pEntity");return field<unsigned>(field<void*>(this,n),0x10);}
    SOURCESDK::CS2::CBaseHandle GetActiveWeaponHandle(){
        static auto n=offset("C_BasePlayerPawn","m_pWeaponServices"),h=offset("CPlayer_WeaponServices","m_hActiveWeapon");
        return field<unsigned>(field<void*>(this,n),h);
    }
    const char* GetPlayerName(){static auto n=offset("CBasePlayerController","m_iszPlayerName");return n>=0?reinterpret_cast<char*>(this)+n:nullptr;}
    uint64_t GetSteamId(){static auto n=offset("CBasePlayerController","m_steamID");return field<uint64_t>(this,n);}
    unsigned GetHealth(){static auto n=offset("C_BaseEntity","m_iHealth");return field<unsigned>(this,n);}
    SOURCESDK::CS2::CBaseHandle GetRootHandle(){
        static auto n=offset("C_BaseEntity","m_pGameSceneNode"),parent=offset("CGameSceneNode","m_pParent"),owner=offset("CGameSceneNode","m_pOwner");
        auto e=this;
        for(int i=0;i<32;++i){auto p=field<void*>(field<void*>(e,n),parent);auto next=field<CEntityInstance*>(p,owner);if(!next)return e->GetHandle();e=next;}
        return GetHandle();
    }
};
CEntityInstance* (__fastcall *g_ClientDll_GetSplitScreenPlayer)(int)=nullptr;
static CEntityInstance* demo_local_controller(){
    if(g_ClientDll_GetSplitScreenPlayer)if(auto c=g_ClientDll_GetSplitScreenPlayer(0))if(c->IsPlayerController())return c;
    if(!entityList||!g_GetEntityFromIndex)return nullptr;
    // The demo's TV controller is in the ordinary roster even when there is
    // no split-screen accessor. Identify the local controller, never its name.
    static int last=0;
    auto local=[](int i)->CEntityInstance*{
        auto c=static_cast<CEntityInstance*>(g_GetEntityFromIndex(entityList,i));
        return c&&c->IsPlayerController()&&c->IsLocalPlayerController()?c:nullptr;
    };
    if(last)if(auto c=local(last))return c;
    for(int i=1;i<=64;++i)if(auto c=local(i)){last=i;return c;}
    last=0;return nullptr;
}
#define CYCLES_DEMO_LOCAL_CONTROLLER() demo_local_controller()
static int GetHighestEntityIndex(){return 64;}
class DemoFile{public:bool IsPlayingDemo(){return vf<bool>(this,11);}int GetDemoTick(){return vf<int>(this,3);}};
class Engine{public:DemoFile* GetDemoFile(){return vf<DemoFile*>(this,69);}};
static Engine* g_pEngineToClient=nullptr;
class CMaterial2{public:virtual const char* GetName()=0;};
class CResourceSystem{
public:
    CMaterial2** PreCache(const char* path,uint32_t type=0){
        using Fix=void(__fastcall*)(void*,const char*,uint64_t);
        static auto fix=reinterpret_cast<Fix>(getAddress(GetModuleHandleW(L"resourcesystem.dll"),"48 89 5C 24 ?? 48 89 6C 24 ?? 56 57 41 56 48 83 EC ?? 8B 41"));
        if(!fix)return nullptr;
        struct Buffer{int length;unsigned flags;char data[256];}buf{0,0xc0000100,{}};
        fix(&buf,path,type);
        return vf<CMaterial2**>(this,41,&buf,"");
    }
};
static CResourceSystem* g_pCResourceSystem=nullptr;
namespace cine_host{
struct module{
    HMODULE h=self;
    template<class T>T find(const char* name){return !stopping&&h?reinterpret_cast<T>(GetProcAddress(h,name)):nullptr;}
};
}
#include "../host/players.inl"
extern "C" bool CyclesDemoGrenadeDefV1(unsigned short);
extern "C" void CyclesDemoGrenadeContextV1(unsigned,bool,float);
void demo_grenade_context(unsigned h){
    using namespace demo_models;
    unsigned weapon=0;bool pin=false;float strength=0;
    __try{
        static auto pulled=offset("C_BaseCSGrenade","m_bPinPulled"),power=offset("C_BaseCSGrenade","m_flThrowStrength");
        auto pawn=checked(h);auto e=pawn?checked(pawn->GetActiveWeaponHandle().ToInt()):nullptr;
        if(stable(e)&&pulled>=0&&power>=0&&attributes>=0&&item>=0&&definition>=0&&
            CyclesDemoGrenadeDefV1(read<unsigned short>(e,attributes+item+definition))){
            weapon=e->GetHandle().ToInt();pin=read<bool>(e,pulled);strength=read<float>(e,power);
        }
    }__except(EXCEPTION_EXECUTE_HANDLER){}
    CyclesDemoGrenadeContextV1(weapon,pin,strength);
}
#include "../host/corpse_host.inl"
#include "../host/clip_host.inl"
#include "surface.inc"
#include "bursts.inc"
namespace {
using Present=HRESULT(__stdcall*)(IDXGISwapChain*,UINT,UINT);
Present originalPresent=nullptr;void* presentTarget=nullptr;
using Frame=void(__fastcall*)(void*,int);
Frame originalFrame=nullptr;void* frameTarget=nullptr;
using Light=void(__fastcall*)(void*,uint8_t*,uint8_t**,void*,void*,void*);
Light originalLight=nullptr;void* lightTarget=nullptr;
using Draw=void(__fastcall*)(void*,void*);
Draw originalDraw=nullptr;void* drawTarget=nullptr;
using Generate=void(__fastcall*)(void*,void*,void*,void*);
Generate originalGenerate=nullptr;void* generateTarget=nullptr;
using AoUpdate=uintptr_t(__fastcall*)(void*,void*,void*,uintptr_t,uintptr_t,uintptr_t,uintptr_t,uintptr_t,uintptr_t);
AoUpdate originalAoUpdate=nullptr;void* aoUpdateTarget=nullptr;
Generate originalAoGenerate=nullptr;void* aoGenerateTarget=nullptr;
static void (__fastcall *flushPrimitives)(void*)=nullptr;
HWND window=nullptr;WNDPROC previousWnd=nullptr;
std::atomic<bool> frameInstalled{false};
bool hook(void* target,void* detour,void** original){
    void* trampoline=nullptr;
    if(!target||MH_CreateHook(target,detour,&trampoline)!=MH_OK)return false;
    *original=trampoline;
    if(MH_EnableHook(target)!=MH_OK){*original=nullptr;MH_RemoveHook(target);return false;}
    return true;
}
#include "post.inc"
#include "particles.inc"
#include "scene_host.inc"
LRESULT CALLBACK wnd(HWND hwnd,UINT msg,WPARAM wp,LPARAM lp){
    Call call;
    if(!stopping&&msg==WM_COPYDATA){
        auto data=reinterpret_cast<const COPYDATASTRUCT*>(lp);
        if(data&&data->dwData==0x43444331&&data->lpData&&data->cbData>0&&data->cbData<=1024){
            char request[1025]{};memcpy(request,data->lpData,data->cbData);request[data->cbData]=0;
            char result[4096]{};
            auto ok=CyclesDemoLineV1(request,result,sizeof(result));
            using Print=void(*)(const char*,...);
            auto print=reinterpret_cast<Print>(GetProcAddress(GetModuleHandleW(L"tier0.dll"),"Msg"));
            if(print&&ok)print("cycles_demo: %s\n",result);
            return ok;
        }
    }
    if(!stopping&&CineStageMessageV1(hwnd,msg,wp,lp))return msg==WM_INPUT?DefWindowProcW(hwnd,msg,wp,lp):0;
    return CallWindowProcW(previousWnd,hwnd,msg,wp,lp);
}
HRESULT __stdcall present(IDXGISwapChain* swap,UINT sync,UINT flags){
    Call call;
    if(!stopping){
        DXGI_SWAP_CHAIN_DESC desc{};
        if(SUCCEEDED(swap->GetDesc(&desc))&&desc.OutputWindow){
            if(!window){window=desc.OutputWindow;previousWnd=reinterpret_cast<WNDPROC>(SetWindowLongPtrW(window,GWLP_WNDPROC,reinterpret_cast<LONG_PTR>(wnd)));}
            if(desc.OutputWindow==window)CineStagePresentV1(swap);
        }
    }
    return originalPresent(swap,sync,flags);
}
struct SceneData{char pad[24];void* object;CMaterial2* material;CMaterial2* material2;char pad1[32];unsigned color;char pad2[28];};
static_assert(sizeof(SceneData)==0x70 && offsetof(SceneData,color)==0x50);
#include "runtime_materials.inc"
#include "sky.inc"
using SkyBatch=void(__fastcall*)(void*,void*,void*,int,void*,void*,void*,void*);
SkyBatch originalSky=nullptr;
void __fastcall sky_batch(void* desc,void* ctx,void* meshes,int count,void* view,void* layer,void* a,void* b){
    Call call;
    demo_sky::Scope sky(demo_sky::colour(layer)?meshes:nullptr,count);
    originalSky(desc,ctx,meshes,count,view,layer,a,b);
}
void __fastcall draw(void* drawing,void* raw){
    Call call;
    auto data=static_cast<SceneData*>(raw);
    if(stopping||!data||!data->material){originalDraw(drawing,raw);return;}
    if(data->object&&CyclesDemoGloveHiddenV1(field<unsigned>(data->object,0xc0)))return;
    unsigned corpseHandle=0;int posed=demo_corpse::prepare(data->object,corpseHandle);
    if(posed<0)return;
    SceneData copy=*data;bool changed=false;
    __try{changed=material_edit(copy);}__except(EXCEPTION_EXECUTE_HANDLER){}
    if(copy.material!=data->material)copy.material2=copy.material;
    if(!changed||!flushPrimitives){
        originalDraw(drawing,raw);
        if(posed>0&&flushPrimitives)flushPrimitives(drawing);
        return;
    }
    originalDraw(drawing,&copy);
    // Scene draw queues packet addresses. Consume the edited stack packet
    // before it goes out of scope, as the original Cycles/HLAE bridge does.
    flushPrimitives(drawing);
}
uintptr_t __fastcall ao_update(void* system,void* proxy,void* owner,uintptr_t a4,uintptr_t a5,uintptr_t a6,uintptr_t a7,uintptr_t a8,uintptr_t a9){
    Call call;unsigned handle=0;
    __try{handle=field<unsigned>(owner,0xc0);}__except(EXCEPTION_EXECUTE_HANDLER){}
    CyclesDemoCorpseAoBindV1(reinterpret_cast<size_t>(proxy),handle);
    if(!stopping){unsigned posed=0;demo_corpse::prepare(owner,posed,false);}
    return originalAoUpdate(system,proxy,owner,a4,a5,a6,a7,a8,a9);
}
void __fastcall ao_generate(void* desc,void* object,void* ctx,void* out){
    Call call;
    if(!CyclesDemoCorpseAoHiddenV1(reinterpret_cast<size_t>(object)))originalAoGenerate(desc,object,ctx,out);
}
void __fastcall generate(void* desc,void* object,void* ctx,void* out){
    Call call;
    if(!stopping&&object&&CyclesDemoGloveHiddenV1(field<unsigned>(object,0xc0)))return;
    unsigned handle=0;const int posed=demo_corpse::prepare(object,handle);if(posed<0)return;
    int before=-1;char layer[128]{};
    __try{
        if(out)before=field<int>(out,0x0c)+field<int>(out,0x10);
        if(posed>0)if(auto p=field<char*>(ctx,0x10))strncpy_s(layer,p+0x4b8,_TRUNCATE);
    }__except(EXCEPTION_EXECUTE_HANDLER){}
    originalGenerate(desc,object,ctx,out);
    if(!stopping&&before>=0)__try{
        const auto first=field<int>(out,0x0c),last=first+field<int>(out,0x10);
        auto a=field<SceneData*>(out,0),b=field<SceneData*>(out,0x18);
        if(last>=before&&last-before<=4096)for(int i=before;i<last;++i){
            auto data=i<first?a+i:b+i-first;
            if(!data||!data->material)continue;
            auto saved=data->material;
            material_edit(*data);
            if(data->material!=saved)data->material2=data->material;
        }
    }__except(EXCEPTION_EXECUTE_HANDLER){}
    if(posed>0)__try{
        if(out)demo_corpse::CyclesDemoCorpseEmittedV1(handle,before,field<int>(out,0x0c)+field<int>(out,0x10),layer);
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
void __fastcall light(void* a,uint8_t* src,uint8_t** ref,void* b,void* c,void* d){
    Call call;
    if(stopping||!src){originalLight(a,src,ref,b,c,d);return;}
    float* color=nullptr;float* dir=nullptr;float before[3]{},stock[3]{};unsigned mask=0;
    __try{
        color=reinterpret_cast<float*>(src+0xe4);
        // Environment direction belongs to the submitted light itself.
        if(src[0x157]==0)dir=reinterpret_cast<float*>(src+0x184);
        else{
            auto obj=ref&&*ref?*reinterpret_cast<uint8_t**>(*ref+0x28):nullptr;
            dir=obj?reinterpret_cast<float*>(obj+0x184):nullptr;
        }
        if(dir)memcpy(stock,dir,12);memcpy(before,color,12);
        float outColor[3]{},outDir[3]{};mask=CyclesDemoSunV1(stock,outColor,outDir);
        // Share the existing submit callback with CineStage. Hold a module
        // reference for the call only, so either editor can close first.
        HMODULE stage=nullptr;
        if(src[0x157]==0&&GetModuleHandleExW(0,L"cine_stage.dll",&stage)){
            using StageSun=unsigned(*)(unsigned,float*);
            auto sun=reinterpret_cast<StageSun>(GetProcAddress(stage,"CineStageSharedSunV1"));
            if(sun){
                float io[6];memcpy(io,before,12);memcpy(io+3,stock,12);
                const unsigned active=sun(0,io);
                if(active&1)memcpy(outColor,io,12);
                if(active&2)memcpy(outDir,io+3,12);
                mask|=active;
            }
            FreeLibrary(stage);
        }
        if(mask&1)memcpy(color,outColor,12);if((mask&2)&&dir)memcpy(dir,outDir,12);
        if(src[0x157]==0&&dir)demo_lens_sun(dir);
    }__except(EXCEPTION_EXECUTE_HANDLER){}
    originalLight(a,src,ref,b,c,d);
    __try{if(mask&1)memcpy(color,before,12);if((mask&2)&&dir)memcpy(dir,stock,12);}__except(EXCEPTION_EXECUTE_HANDLER){}
}
static bool mounted=false;
extern "C" bool CyclesDemoAssetPathV1(const wchar_t*,wchar_t*,size_t);
// Dispatch only on toggle edges, via the same Source2EngineToClient001
// ExecuteClientCmd ABI used by HLAE's mirv.exec. The public view event
// composes roll per rendered view; the DLL never owns a camera callback.
void sway_script(bool on){
    static bool installed=false;
    if(on==installed||!g_pEngineToClient||!GetModuleHandleW(L"AfxHookSource2.dll"))return;
    auto command=[](const char* text){vf<void>(g_pEngineToClient,51,0,text,true,double(NAN),uint64_t(0));};
    if(on){
        wchar_t file[32768];
        if(!CyclesDemoAssetPathV1(L"editor\\camera_sway.js",file,_countof(file)))return;
        if(GetFileAttributesW(file)==INVALID_FILE_ATTRIBUTES)return;
        char path[4096];if(!WideCharToMultiByte(CP_UTF8,0,file,-1,path,sizeof(path),nullptr,nullptr)||strpbrk(path,"\";\r\n"))return;
        for(char* p=path;*p;++p)if(*p=='\\')*p='/';
        char load[4200];snprintf(load,sizeof load,"mirv_script_load \"%s\"",path);
        command("mirv_script_exec globalThis.cyclesDemoSwayOn=true");command(load);
    }else command("mirv_script_exec \"globalThis.cyclesDemoSwayOn=false;void(mirv.events.cViewRenderSetupView.off('cycles_demo.camera_sway'))\"");
    installed=on;
}
void shake_script(bool playing){
    static CameraShake last{};
    static float lastZoom=1;
    CameraShake p{};
    float zoom=1;
    bool on=playing&&demo_shake_params(&p,&zoom);
    if(!g_pEngineToClient||!GetModuleHandleW(L"AfxHookSource2.dll")){
        demo_optical_zoom(false);last={};lastZoom=1;return;
    }
    auto command=[](const char* text){vf<void>(g_pEngineToClient,51,0,text,true,double(NAN),uint64_t(0));};
    if(!on){
        if(last.enabled)command("mirv_script_exec \"globalThis.cyclesShake=null;void(mirv.events.cViewRenderSetupView.off('cycles_demo.shake'))\"");
        if(last.freecam)command("mirv_input cfg offsetMode last");
        demo_optical_zoom(false);lastZoom=1;last={};return;
    }
    if(lastZoom==zoom&&!memcmp(&last,&p,sizeof(p)))return;
    char script[4200]{};
    if(!last.enabled){
        wchar_t file[32768];
        if(!CyclesDemoAssetPathV1(L"editor\\camera_shake.js",file,_countof(file)))return;
        char path[4096];
        if(GetFileAttributesW(file)==INVALID_FILE_ATTRIBUTES||!WideCharToMultiByte(CP_UTF8,0,file,-1,path,sizeof(path),nullptr,nullptr)||strpbrk(path,"\";\r\n"))return;
        for(char* q=path;*q;++q)if(*q=='\\')*q='/';
        snprintf(script,sizeof script,"mirv_script_load \"%s\"",path);
    }
    char params[512];
    snprintf(params,sizeof params,"mirv_script_exec \"void(globalThis.cyclesShake=[%d,%.9g,%.9g,%.9g,%.9g,%.9g,%.9g,%.9g,%.9g,%.9g,%.9g,%.9g])\"",
        p.seed,p.amount,p.speed,p.detail,p.position[0],p.position[1],p.position[2],p.angles[0],p.angles[1],p.angles[2],p.fov,zoom);
    if(last.freecam!=p.freecam)command(p.freecam?"mirv_input cfg offsetMode ownLast":"mirv_input cfg offsetMode last");
    command(params);if(script[0])command(script);
    last=p;lastZoom=zoom;demo_optical_zoom(zoom>1);
}
void mount(){
    if(mounted)return;
    auto fs=iface(L"filesystem_stdio.dll","VFileSystem017");if(!fs)return;
    wchar_t path[32768];
    if(!CyclesDemoAssetPathV1(L"",path,_countof(path)))return;
    const auto attributes=GetFileAttributesW(path);
    if(attributes==INVALID_FILE_ATTRIBUTES||!(attributes&FILE_ATTRIBUTE_DIRECTORY))return;
    char utf[32768];if(!WideCharToMultiByte(CP_UTF8,0,path,-1,utf,sizeof(utf),nullptr,nullptr))return;
    vf<void>(fs,31,static_cast<const char*>(utf),"GAME",1,0,0);
    if(!strcat_s(utf,"\\editor\\world_blades.vpk"))vf<void>(fs,31,static_cast<const char*>(utf),"GAME",0,2,0);
    mounted=true;
}
void __fastcall frame(void* p,int stage){
    Call call;
    if(stage!=12){originalFrame(p,stage);return;}
    if(restorePending.exchange(false)){
        demo_econ::restore(true);
        demo_sky::reset();
        demo_particles::reset();
        if(scene_host::frame(false,false)&&demo_surface::update(false)&&demo_bursts::clear()&&demo_econ::CyclesDemoEconIdleV1()){
                demo_corpse::CyclesDemoCorpseResetV1();sway_script(false);shake_script(false);CyclesDemoRestoreModels(self);cycles_clip::restore();materials_reset();restored=true;
        }else restorePending=true;
    }
    if(stopping){originalFrame(p,stage);return;}
    __try{
        auto d=g_pEngineToClient?g_pEngineToClient->GetDemoFile():nullptr;
        bool playing=d&&d->IsPlayingDemo();int tick=playing?d->GetDemoTick():-1;
        static int last=-1;bool stepped=tick!=last;
        const bool seek=last>=0&&(tick<last||tick-last>32);
        last=tick;CyclesDemoFrameV1(playing,tick);
        demo_surface::update(playing);
        demo_sky::refresh(playing,tick,seek);
        demo_particles::frame(playing,tick,seek);
        scene_host::frame(playing,seek);
        sway_script(CyclesDemoWantsSwayV1());
        shake_script(playing);
        materials_refresh(stepped);
        if(playing){cine_host::module m;demo_roster(m);}
        demo_corpse::update(tick);
        cycles_clip::update();
    }__except(EXCEPTION_EXECUTE_HANDLER){}
    originalFrame(p,stage);
    // Reassert geometry only: SetModel after native animation would invalidate
    // palettes already owned by the frame's animation jobs.
    demo_models::publish();
    demo_corpse::publish();
}
// World post-processing is a fullscreen triangle/quad. Inspect the bound
// pixel shader *after* that draw, while the scene RTV is still current.
// The UI and the editor's deferred contexts never qualify as a scene.
template<int Slot,class... Args>struct SceneDraw{
    using Fn=void (STDMETHODCALLTYPE*)(ID3D11DeviceContext*,UINT,Args...);
    static inline Fn original=nullptr;
    static void STDMETHODCALLTYPE draw(ID3D11DeviceContext* ctx,UINT count,Args... args){
        Call call;
        original(ctx,count,args...);
        if(count>=3&&count<=6&&!stopping)demo_after_world(ctx);
    }
    static void bind(void** table){
        if(!original)hook(table[Slot],draw,reinterpret_cast<void**>(&original));
    }
};
void scene_graphics(IDXGISwapChain* swap){
    ID3D11Device* dev=nullptr;
    if(FAILED(swap->GetDevice(IID_PPV_ARGS(&dev))))return;
    ID3D11DeviceContext* ctx=nullptr;dev->GetImmediateContext(&ctx);dev->Release();
    if(!ctx)return;
    auto table=*reinterpret_cast<void***>(ctx);
    SceneDraw<12,UINT,INT>::bind(table);
    SceneDraw<13,UINT>::bind(table);
    SceneDraw<20,UINT,UINT,INT,UINT>::bind(table);
    SceneDraw<21,UINT,UINT,UINT>::bind(table);
    ctx->Release();
}
bool graphics(){
    if(originalPresent)return true;
    // Use CS2's real swap chain. A probe D3D device would also enter HLAE's
    // device/context hooks and can leave its capture state attached to a dead device.
    static size_t global=0;
    if(!global){
        auto module=GetModuleHandleW(L"rendersystemdx11.dll");if(!module)return false;
        auto at=getAddress(module,"48 89 2D ?? ?? ?? ?? 66 0F 7F 05 ?? ?? ?? ?? FF 15");
        if(!at)return false;
        global=at+7+*reinterpret_cast<int32_t*>(at+3);
    }
    __try{
        auto indirect=*reinterpret_cast<void***>(global);
        auto wrapper=indirect?*indirect:nullptr;
        auto swap=field<IDXGISwapChain*>(wrapper,0x170);if(!swap)return false;
        scene_graphics(swap);
        presentTarget=(*reinterpret_cast<void***>(swap))[8];
        return hook(presentTarget,present,reinterpret_cast<void**>(&originalPresent));
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
}
extern "C" unsigned demo_runtime_install(HMODULE dll){
    std::lock_guard guard(installLock);self=dll;
    if(stopping)return 0;
    static bool initialized=false;if(!initialized){if(MH_Initialize()!=MH_OK)return 0;initialized=true;}
    // Mount before the first map precache, not its first FRAME_RENDER_START.
    // Cached stock knives otherwise have no editor world-blade mesh groups.
    mount();
    unsigned status=graphics()?1:0;
    if(!frameInstalled){
        auto client=iface(L"client.dll","Source2Client002");
        auto schema=iface(L"schemasystem.dll","SchemaSystem_001");
        auto resource=iface(L"engine2.dll","GameResourceServiceClientV001");
        if(!schema||!resource||!client)return status;
        scope=vf<void*>(schema,13,"client.dll",static_cast<void*>(nullptr));
        entityList=field<void*>(resource,0x58);
        g_GetEntityFromIndex=reinterpret_cast<decltype(g_GetEntityFromIndex)>(getAddress(GetModuleHandleW(L"client.dll"),"4C 8D 49 10 81 FA ?? ?? ?? ??"));
        g_ClientDll_GetSplitScreenPlayer=reinterpret_cast<decltype(g_ClientDll_GetSplitScreenPlayer)>(
            getAddress(GetModuleHandleW(L"client.dll"),"48 83 EC ?? 83 F9 ?? 75 ?? 48 8B 0D ?? ?? ?? ?? 48 8D 54 24 ?? 48 8B 01 FF 90 ?? ?? ?? ?? 8B 08 48 63 C1 48 8D 0D ?? ?? ?? ?? 48 8B 04 C1 48 83 C4 ?? C3"));
        g_pEngineToClient=static_cast<Engine*>(iface(L"engine2.dll","Source2EngineToClient001"));
        g_pCResourceSystem=static_cast<CResourceSystem*>(iface(L"resourcesystem.dll","ResourceSystem013"));
        if(!scope||!entityList||!g_GetEntityFromIndex||!g_pEngineToClient||!g_pCResourceSystem)return status;
        frameTarget=(*reinterpret_cast<void***>(client))[36];
        if(!hook(frameTarget,frame,reinterpret_cast<void**>(&originalFrame)))return status;
        frameInstalled=true;
    }
    status|=2;
    auto scene=GetModuleHandleW(L"scenesystem.dll");
    status|=demo_post::install(scene);
    status|=demo_particles::install();
    static bool triedSky=false;
    if(scene&&!triedSky){
        triedSky=true;
        auto batch=getAddress(scene,"45 85 C9 0F 8E ? ? ? ? 4C 8B DC 55 41 56 49 8D AB ? ? ? ? 48 81 EC ? ? ? ? 49 63 C1 4C 8B F2 48 6B C8 70");
        hook(reinterpret_cast<void*>(batch),sky_batch,reinterpret_cast<void**>(&originalSky));
    }
    if(originalSky)status|=64;
    if(!originalGenerate){
        generateTarget=reinterpret_cast<void*>(getAddress(scene,"48 8B C4 48 89 58 20 4C 89 40 18 48 89 50 10 48 89 48 08 55 56 57 41 54 41 55 41 56 41 57 48 8D A8 ? ? ? ? 48 81 EC ? ? ? ? 44 0F 29 40"));
        hook(generateTarget,generate,reinterpret_cast<void**>(&originalGenerate));
    }
    if(!originalAoUpdate){
        aoUpdateTarget=reinterpret_cast<void*>(getAddress(scene,"4C 89 4C 24 20 4C 89 44 24 18 55 57 41 54 41 55 41 56 41 57 48 8D AC 24 98 FC FF FF 48 81 EC 68 04 00 00 F3 41 0F 10 40 74"));
        hook(aoUpdateTarget,ao_update,reinterpret_cast<void**>(&originalAoUpdate));
    }
    if(!originalAoGenerate){
        aoGenerateTarget=reinterpret_cast<void*>(getAddress(scene,"48 89 5C 24 08 48 89 6C 24 18 48 89 74 24 20 57 48 83 EC 20 48 8B F2 49 8B C9 33 D2 49 8B F8 E8"));
        hook(aoGenerateTarget,ao_generate,reinterpret_cast<void**>(&originalAoGenerate));
    }
    if(!originalLight){
        lightTarget=reinterpret_cast<void*>(getAddress(scene,"48 89 54 24 ?? 55 57 41 56 48 83 EC 50 48 8B 05"));
        hook(lightTarget,light,reinterpret_cast<void**>(&originalLight));
    }
    if(originalLight)status|=4;
    if(!originalDraw){
        flushPrimitives=reinterpret_cast<decltype(flushPrimitives)>(getAddress(scene,"4C 8B DC 53 48 81 EC D0 00 00 00 83 79 30 01 48 8B D9 0F 8C ?? ?? ?? ?? 48 8B 49 20 48 8D 15 ?? ?? ?? ??"));
        drawTarget=reinterpret_cast<void*>(getAddress(scene,"48 89 5C 24 20 55 48 83 EC 30 F6 81 ?? ?? 00 00 40"));
        if(flushPrimitives)hook(drawTarget,draw,reinterpret_cast<void**>(&originalDraw));
    }
    if(originalDraw)status|=8;
    demo_corpse::renderReady.store(originalGenerate&&originalDraw&&originalAoUpdate&&originalAoGenerate);
    return status;
}
extern "C" bool demo_runtime_stop(){
    if(!stopping.exchange(true)){restorePending=true;if(!frameInstalled)restored=true;}
    if(!restored)return false;
    MH_DisableHook(MH_ALL_HOOKS);
    if(window&&previousWnd){
        if(reinterpret_cast<WNDPROC>(GetWindowLongPtrW(window,GWLP_WNDPROC))!=wnd)return false;
        SetWindowLongPtrW(window,GWLP_WNDPROC,reinterpret_cast<LONG_PTR>(previousWnd));window=nullptr;
    }
    if(calls)return false;
    CyclesDemoShutdownV1();MH_Uninitialize();return true;
}
// Explicit test snapshot of the selected actor; no recording or retained state.
extern "C" void demo_inventory_snapshot(unsigned actor,char* out,size_t cap){
    using namespace demo_models;
    if(!cap)return;out[0]=0;
    __try{
        auto pawn=checked(actor);auto svc=pawn?read<void*>(pawn,services):nullptr;if(!svc)return;
        auto vec=static_cast<char*>(svc)+inventory;auto n=read<unsigned>(vec,0);auto data=read<const unsigned*>(vec,8);
        for(unsigned i=0;data&&n<=32&&i<n;++i)if(auto e=checked(data[i])){
            demo_econ::Snapshot s{};if(!demo_econ::sample(e,s))continue;
            const auto len=strlen(out);if(len+1>=cap)break;
            snprintf(out+len,cap-len," [%u active=%u model=%s kit=%u mats=%d req=%d]",data[i],unsigned(pawn->GetActiveWeaponHandle().ToInt()==data[i]),path(e),s.fields[0],s.mats,s.requests);
        }
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
extern "C" void demo_held_snapshot(unsigned actor,unsigned held,char* out,size_t cap){
    using namespace demo_models;
    if(!cap)return;
    __try{
        auto pawn=checked(actor),w=checked(held),v=hud(pawn,held);
        auto ctl=CYCLES_DEMO_LOCAL_CONTROLLER();
        auto obs=ctl&&ctl->IsPlayerController()?checked(ctl->GetPlayerPawnHandle().ToInt()):nullptr;
        if(!v&&obs&&pawn!=obs)v=hud(obs,held);
        auto label=[](CEntityInstance* e){const char* s=e?path(e):nullptr;return s?s:"(none)";};
        auto node=w?field<void*>(w,scene):nullptr;
        snprintf(out,cap,"eyeMode=%u samePawn=%u target=%u world=%s pov=%s worldMask=%llx lod=%d",obs?unsigned(obs->GetObserverMode()):0,
            unsigned(obs==pawn),unsigned(obs&&obs->GetObserverTarget().ToInt()==actor),label(w),label(v),
            static_cast<unsigned long long>(meshMask>=0?field<uint64_t>(node,state+meshMask):0),forceLOD>=0?int(field<int8_t>(node,state+forceLOD)):-99);
        size_t n=strlen(out);
        demo_econ::Snapshot a{},b{};bool ra=w&&demo_econ::sample(w,a),rb=v&&demo_econ::sample(v,b);
        if(n<cap)snprintf(out+n,cap-n," econ=%u offsets=%lld/%lld/%lld/%lld/%lld worldItem=%u:%u/%u/%u mats=%d req=%d hudItem=%u:%u/%u/%u mats=%d req=%d",
            unsigned(demo_econ::bind()),(long long)demo_econ::paint,(long long)demo_econ::list,(long long)demo_econ::compOwner,(long long)demo_econ::compMats,(long long)demo_econ::sceneFlags,
            unsigned(ra),a.fields[7],a.fields[0],unsigned(a.list.size),a.mats,a.requests,unsigned(rb),b.fields[7],b.fields[0],unsigned(b.list.size),b.mats,b.requests);
        n=strlen(out);
        if(n<cap)snprintf(out+n,cap-n," itemptr=%p viewptr=%p",w?reinterpret_cast<char*>(w)+attributes+item:nullptr,v?reinterpret_cast<char*>(v)+attributes+item:nullptr);
        if(ra){
            auto p=reinterpret_cast<char*>(w)+attributes+item;auto vt=*reinterpret_cast<void***>(p);
            const int kit=reinterpret_cast<int(*)(void*)>(vt[3])(p),seed=reinterpret_cast<int(*)(void*)>(vt[4])(p);
            const float wear=reinterpret_cast<float(*)(void*,float)>(vt[5])(p,0.f);
            n=strlen(out);if(n<cap)snprintf(out+n,cap-n," nativeValues=%d/%d/%.5f",kit,seed,wear);
        }
    }__except(EXCEPTION_EXECUTE_HANDLER){strncpy_s(out,cap,"attachment unavailable",_TRUNCATE);}
}
static const char* resource_name(CMaterial2** binding){
    __try{return binding&&*binding?(*binding)->GetName():"null";}__except(EXCEPTION_EXECUTE_HANDLER){return "invalid";}
}
extern "C" void demo_runtime_resources(char* out,unsigned cap){
    unsigned used=0;
    std::shared_lock l(materialsGate);
    used+=snprintf(out,cap,"revision=%u draws=%u styles=%u matched=%u",materialRevision,sceneCalls.load(),styleCalls.load(),materialMatches.load());
    for(auto& v:econBindings)if(used+320<cap)used+=snprintf(out+used,cap-used," | native %u:%s",v.first,resource_name(v.second));
    for(unsigned i=0;i<_countof(material_paths)&&used+320<cap;++i)if(materials[i]){
        used+=snprintf(out+used,cap-used," | %u:%s",i,resource_name(materials[i]));
    }
}
extern "C" void demo_runtime_release(HMODULE module){FreeLibraryAndExitThread(module,0);}
static DWORD WINAPI worker(void* module){cycles_runtime_main(static_cast<HMODULE>(module));return 0;}
extern "C" bool demo_runtime_thread(HMODULE module){
    DisableThreadLibraryCalls(module);
    auto t=CreateThread(nullptr,0,worker,module,0,nullptr);if(!t)return false;CloseHandle(t);return true;
}
