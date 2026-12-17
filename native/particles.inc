// SourceMVM particle definitions are borrowed only in the current demo.
namespace demo_particles {
extern "C" unsigned CyclesDemoParticleChoiceV1(const char*,size_t);
extern "C" unsigned CyclesDemoParticleNextV1();
extern "C" bool CyclesDemoParticlesWantedV1();
extern "C" const char* CyclesDemoParticlePathV1(unsigned);
using U=uint64_t;
using Create=void*(__fastcall*)(U,void*,void*,void*,U,U,U,U,U,U,U,U);
static Create original=nullptr;
static void* definitions=nullptr;
static std::atomic<void*> cached[256]{};
static std::atomic<bool> active{false};
static const char* name(void* h){
    return field<const char*>(field<void*>(h,8),0);
}
static bool valid(void* h,const char* path){
    auto def=field<void*>(h,0);
    auto text=name(h);
    return def&&text&&path&&!strcmp(text,path)&&field<int>(h,0x20)>0&&
        field<uintptr_t>(def,0x308)!=~uintptr_t(0)&&field<uintptr_t>(def,0x310)!=~uintptr_t(0);
}
static void* select(void* h){
    __try{
        auto text=name(h);
        if(!text)return h;
        char path[260];auto n=strnlen_s(text,sizeof path);
        if(!n||n>=sizeof path)return h;
        memcpy(path,text,n);
        unsigned id=CyclesDemoParticleChoiceV1(path,n);
        if(id<_countof(cached)){
            auto chosen=cached[id].load();
            if(chosen&&valid(chosen,CyclesDemoParticlePathV1(id)))return chosen;
        }
    }__except(EXCEPTION_EXECUTE_HANDLER){}
    return h;
}
static void* __fastcall create(U p,void* h,void* a,void* b,U c,U d,U e,U f,U g,U i,U j,U k){
    Call call;
    return original(p,!stopping&&active?select(h):h,a,b,c,d,e,f,g,i,j,k);
}
static bool load(const char* path){
    return g_pCResourceSystem&&path&&g_pCResourceSystem->PreCache(path,0x66637076u);
}
static void prepare(unsigned id){
    __try{
        auto path=CyclesDemoParticlePathV1(id);
        if(!load(path))return;
        void* result[4]{};
        auto out=vf<void**>(definitions,15,result,path,uint8_t(1));
        auto h=out?*out:result[0];
        if(valid(h,path))cached[id]=h;
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
static void reset(){
    if(active.exchange(false))for(auto& h:cached)h=nullptr;
}
static std::atomic<bool> bound{false};
#include "light_service.inc"
static unsigned install(){
    auto mod=GetModuleHandleW(L"particles.dll");
    static bool tried=false;
    if(mod&&!tried){
        tried=true;
        lights::install();
        definitions=iface(L"particles.dll","ParticleSystemMgr003");
        if(!definitions)return 0;
        auto entry=(*static_cast<void***>(definitions))[17];
        constexpr unsigned char expected[]={0x33,0xc9,0x0f,0xb6,0x44,0x24,0x28,0x88,0x44,0x24,0x28,0xe9,0,0,0,0};
        if(!memcmp(entry,expected,sizeof expected)&&getAddress(mod,
            "49 8B 8C 24 08 03 00 00 48 85 C9 74 12 8B 41 20 48 8B F1 85 C0 7E 05 4C 8B 21 EB 03 4D 8B E6 49 8B 84 24 10 03 00 00 48 85 C0 74 17 48 3B C6 74 12 8B 48 20 48 8B F0 85 C9 7E 05 4C 8B 20 EB 03 4D 8B E6"))
            bound=hook(entry,create,reinterpret_cast<void**>(&original));
    }
    return bound?128:0;
}
static void frame(bool playing,int tick,bool seek){
    lights::frame(playing,tick,seek);
    if(!playing||!bound||!CyclesDemoParticlesWantedV1()){reset();return;}
    for(unsigned n=0;n<8;n++){
        auto id=CyclesDemoParticleNextV1();
        if(id>=_countof(cached))break;
        prepare(id);active=true;
    }
}
}
