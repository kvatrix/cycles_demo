// Include after the entity helpers in runtime.cpp. Stage 12 only.
namespace demo_surface {
struct Values { unsigned frost,trace; float coverage,drying; };
static_assert(sizeof(Values)==16);
using Apply=unsigned(*)(uintptr_t,unsigned,const Values*);
extern "C" bool CyclesDemoSurfaceProfileV1(unsigned,unsigned,unsigned,unsigned,unsigned*);
extern "C" bool CyclesDemoSurfaceFrameV1(bool,uintptr_t,unsigned,const Values*,Apply);

struct Binding {
    void* manager;
    void* lookup;
    void* (__fastcall *find)(void*,int);
    uintptr_t pawnTable;
    bool rain;
    float strength,ripple,direction;
};
static Binding api{};

static const IMAGE_NT_HEADERS64* headers(HMODULE module){
    auto dos=reinterpret_cast<const IMAGE_DOS_HEADER*>(module);
    if(!dos||dos->e_magic!=IMAGE_DOS_SIGNATURE||dos->e_lfanew<=0||dos->e_lfanew>4096)return nullptr;
    auto nt=reinterpret_cast<const IMAGE_NT_HEADERS64*>(uintptr_t(module)+dos->e_lfanew);
    return nt->Signature==IMAGE_NT_SIGNATURE&&nt->OptionalHeader.Magic==IMAGE_NT_OPTIONAL_HDR64_MAGIC?nt:nullptr;
}

static void* bind(){
    auto client=GetModuleHandleW(L"client.dll"),renderer=GetModuleHandleW(L"worldrenderer.dll");
    auto c=headers(client),r=headers(renderer);
    unsigned profile[3]{};
    if(!c||!r||!CyclesDemoSurfaceProfileV1(c->FileHeader.TimeDateStamp,c->OptionalHeader.SizeOfImage,
        r->FileHeader.TimeDateStamp,r->OptionalHeader.SizeOfImage,profile))return nullptr;
    auto manager=iface(L"worldrenderer.dll","WorldRendererMgr001");
    if(!manager)return nullptr;
    auto table=*reinterpret_cast<const uintptr_t* const*>(manager);
    auto base=uintptr_t(renderer);
    if(!table||table[57]!=base+0x282D0||table[58]!=base+0x284A0)return nullptr;
    api.manager=manager;
    api.rain=table[55]==base+0x280B0&&table[56]==base+0x28280
        &&table[59]==base+0x27E80&&table[60]==base+0x27F80;
    api.find=reinterpret_cast<decltype(api.find)>(uintptr_t(client)+profile[0]);
    api.lookup=field<void*>(client,profile[1]);
    api.pawnTable=uintptr_t(client)+profile[2];
    return api.lookup?api.find(api.lookup,0):nullptr;
}

static void refresh(void* world){
    if(!entityList||!g_GetEntityFromIndex||!scope)return;
    auto off=offset("CCSPlayerController","m_hPlayerPawn");
    if(off<0)return;
    for(int i=1;i<=64;++i){
        __try {
            auto controller=static_cast<CEntityInstance*>(g_GetEntityFromIndex(entityList,i));
            if(!controller||!controller->IsPlayerController())continue;
            auto handle=field<unsigned>(controller,off);
            if(!handle||handle==0xffffffff)continue;
            auto pawn=g_GetEntityFromIndex(entityList,handle&0x7fff);
            if(field<uintptr_t>(pawn,0)!=api.pawnTable)continue;
            auto id=field<void*>(pawn,0x10);
            if(!id||field<unsigned>(id,0x10)!=handle||api.find(api.lookup,field<int>(id,0x38))!=world)continue;
            // Invalidate only the cached exposure mode; the renderer computes wetness.
            *reinterpret_cast<int*>(static_cast<char*>(pawn)+0x171C)=0;
        } __except(EXCEPTION_EXECUTE_HANDLER){}
    }
}

static unsigned apply(uintptr_t id,unsigned mask,const Values* next){
    auto world=reinterpret_cast<void*>(id);
    unsigned done=0;
    __try {
        if(mask&1){
            vf<void>(api.manager,57,world,next->frost!=0);
            done|=1;
        }
        if(mask&12){
            vf<void>(api.manager,59,world,api.strength,api.ripple,api.direction,next->coverage,next->drying);
            done|=mask&12;
        }
        if(mask&2){
            vf<void>(api.manager,55,world,next->trace!=0);
            done|=2;
            refresh(world);
        }
    } __except(EXCEPTION_EXECUTE_HANDLER){}
    return done;
}

static bool update(bool playing){
    static bool idle=true;
    Values live{};
    void* world=nullptr;
    unsigned available=0;
    __try {
        if(playing||!idle)world=bind();
        if(world){
            live.frost=vf<bool>(api.manager,58,world);
            available=1;
            if(api.rain&&vf<bool>(api.manager,60,world,&api.strength,&api.ripple,&api.direction,
                &live.coverage,&live.drying)){
                live.trace=vf<bool>(api.manager,56,world);
                available|=2;
            }
        }
    } __except(EXCEPTION_EXECUTE_HANDLER){world=nullptr;available=0;}
    idle=CyclesDemoSurfaceFrameV1(playing,uintptr_t(world),available,&live,apply);
    return idle;
}
}
