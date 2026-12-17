// Native entity ownership and scene palette ABI. Replay state and all pose math live in Rust.
#include "ragdoll_native.inl"
namespace demo_corpse {
struct Bone{float p[3],scale,q[4];};
struct Hit{demo_rag_native::Vector end,normal;int kind;};
static_assert(sizeof(Bone)==32 && sizeof(Hit)==28);
extern "C" size_t CyclesDemoCorpseCountV1(const char*);
extern "C" bool CyclesDemoCorpseBeginV2(int,bool,double);
extern "C" void CyclesDemoCorpseResetV1();
extern "C" unsigned CyclesDemoCorpseSourceV1(size_t);
extern "C" int CyclesDemoCorpseLiveV1(unsigned (*)[65]);
extern "C" void CyclesDemoCorpseCreatedV1(unsigned,unsigned);
extern "C" void CyclesDemoCorpseNativeV1(size_t,unsigned,unsigned,const char*);
extern "C" void CyclesDemoCorpsePreparedV1(unsigned);
extern "C" void CyclesDemoCorpsePawnV1(size_t,unsigned,unsigned,int,bool,const char*,const Bone*,size_t,const float*,const float*,int,uint64_t);
extern "C" int CyclesDemoCorpseDrawV1(unsigned,Bone*,size_t,float*);
extern "C" int CyclesDemoCorpsePoseV2(unsigned,Bone*,size_t,float*,bool,bool*);
extern "C" void CyclesDemoCorpseRestV1(unsigned,const Bone*,size_t);
extern "C" unsigned CyclesDemoCorpseCopyV1(size_t);
extern "C" uint64_t CyclesDemoCorpseFlagsV1(unsigned,uint64_t);
extern "C" bool CyclesDemoCorpseMatricesV1(const Bone*,size_t,float*);
extern "C" void CyclesDemoCorpseSubmittedV1(unsigned,bool);
extern "C" void CyclesDemoCorpseEmittedV1(unsigned,int,int,const char*);
static std::atomic<bool> renderReady{false};
static ptrdiff_t velocity=-1,rag=-1,force=-1,damageBone=-1,anim=-1,playerPawn=-1;
static ptrdiff_t renderComponent=-1;
static void** sceneSystem=nullptr;
static void** globals=nullptr;
static bool bind(){
    static bool tried=false,ready=false;if(tried)return ready;tried=true;
    velocity=offset("C_BaseEntity","m_vecAbsVelocity");
    rag=offset("CBaseAnimGraph","m_pClientsideRagdoll");
    force=offset("C_CSPlayerPawn","m_vRagdollDamageForce");
    damageBone=offset("C_CSPlayerPawn","m_nRagdollDamageBone");
    anim=offset("CBaseAnimGraph","m_bAnimGraphUpdateEnabled");
    playerPawn=offset("CCSPlayerController","m_hPlayerPawn");
    renderComponent=offset("C_BaseEntity","m_pRenderComponent");
    sceneSystem=reinterpret_cast<void**>(getGlobal(GetModuleHandleW(L"client.dll"),"48 8B 0D ?? ?? ?? ?? 48 8B 01 FF 90 58 04 00 00"));
    globals=reinterpret_cast<void**>(getGlobal(GetModuleHandleW(L"client.dll"),"48 89 15 ?? ?? ?? ?? 48 89 42 28 33 C0 49 3B C8 48 0F 45 C1 C3"));
    __try{const bool spawn=demo_rag_native::init(),trace=demo_rag_native::Trace::Init();ready=spawn&&trace&&velocity>=0&&anim>=0&&renderComponent>=0&&sceneSystem&&*sceneSystem;}
    __except(EXCEPTION_EXECUTE_HANDLER){ready=false;}
    return ready;
}
static void created(uintptr_t raw,const void* slot){
    auto e=reinterpret_cast<CEntityInstance*>(raw);
    CyclesDemoCorpseCreatedV1(unsigned(reinterpret_cast<uintptr_t>(slot)),e->GetHandle().ToInt());
}
static void sample(size_t slot,CEntityInstance* e,int tick,uint64_t steam){
    using namespace demo_models;
    __try{
        if(!stable(e)){CyclesDemoCorpsePawnV1(slot,0,0,tick,false,nullptr,nullptr,0,nullptr,nullptr,-1,steam);return;}
        const bool alive=cosmetic_writable(e);auto model=path(e);
        auto node=read<void*>(e,scene);auto count=CyclesDemoCorpseCountV1(model);
        auto bones=count&&node?read<const Bone*>(node,state+0x80):nullptr;
        auto native=rag>=0?read<CEntityInstance*>(e,rag):nullptr;
        if(!native||checked(native->GetHandle().ToInt())!=native)native=e;
        float vel[3]{};memcpy(vel,reinterpret_cast<char*>(e)+velocity,sizeof vel);
        float impulse[3]{};if(force>=0)memcpy(impulse,reinterpret_cast<char*>(e)+force,sizeof impulse);
        CyclesDemoCorpsePawnV1(slot,e->GetHandle().ToInt(),native->GetHandle().ToInt(),tick,alive,model,bones,count,vel,impulse,damageBone>=0?read<int>(e,damageBone):-1,steam);
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
static void update(int tick){
    using namespace demo_models;
    const bool available=bind()&&renderReady.load();
    double time=-1.;
    __try{if(globals&&*globals)time=field<float>(*globals,0x30);}__except(EXCEPTION_EXECUTE_HANDLER){}
    if(!CyclesDemoCorpseBeginV2(tick,available,time))return;
    for(size_t slot=1;slot<=64;++slot){
        CEntityInstance* pawn=nullptr;uint64_t steam=0;
        __try{
            auto c=static_cast<CEntityInstance*>(g_GetEntityFromIndex(*g_pEntityList,int(slot)));
            if(c&&c->IsPlayerController()){
                steam=c->GetSteamId();
                pawn=checked(playerPawn>=0?read<unsigned>(c,playerPawn):c->GetPlayerPawnHandle().ToInt());
            }
            if(!pawn)pawn=checked(CyclesDemoCorpseSourceV1(slot));
        }__except(EXCEPTION_EXECUTE_HANDLER){}
        sample(slot,pawn,tick,steam);
    }
}
static int prepare(void* object,unsigned& handle,bool rendering=true){
    if(!object)return 0;
    __try{
        handle=field<unsigned>(object,0xc0);
        Bone pose[256];float origin[3];bool bridge=false;
        const int n=CyclesDemoCorpsePoseV2(handle,pose,256,origin,rendering,&bridge);
        if(n<=0)return n;
        auto count=field<int>(object,0xd0);auto dst=field<float*>(object,0xd8);
        if(!dst||count<=0||count>n||!CyclesDemoCorpseMatricesV1(pose,count,dst)){
            if(bridge)return 0;
            CyclesDemoCorpseSubmittedV1(handle,false);return -1;
        }
        if(bridge)return 0; // keep the native scene origin and submission identity
        for(int i=0;i<3;++i)*reinterpret_cast<float*>(static_cast<char*>(object)+0x30+i*16+12)=origin[i];
        return 1;
    }__except(EXCEPTION_EXECUTE_HANDLER){CyclesDemoCorpseSubmittedV1(handle,false);return -1;}
}
static void scene_flags(void* object,unsigned h){
    if(!sceneSystem||!*sceneSystem||field<unsigned>(object,0xc0)!=h)return;
    auto before=field<uint64_t>(object,0x80),after=CyclesDemoCorpseFlagsV1(h,before);
    if(before!=after){*reinterpret_cast<uint64_t*>(static_cast<char*>(object)+0x80)=after;vf<void>(*sceneSystem,0x458/8,object);}
}
static void refresh_native(size_t slot){
    __try{
        const unsigned source=CyclesDemoCorpseSourceV1(slot);
        auto pawn=demo_models::checked(source);
        if(!pawn||rag<0)return;
        auto native=demo_models::read<CEntityInstance*>(pawn,rag);
        if(!native||native==pawn)return;
        const unsigned h=native->GetHandle().ToInt();
        if(demo_models::checked(h)==native)CyclesDemoCorpseNativeV1(slot,source,h,demo_models::path(native));
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
static void publish(){
    if(!sceneSystem||!*sceneSystem)return;
    // The engine may change life state during the frame callback itself.
    // Consume only a newly dead pawn, using the pre-callback live pose.
    unsigned live[65]{};
    const int tick=CyclesDemoCorpseLiveV1(&live);
    if(tick>=0)for(size_t slot=1;slot<=64;++slot)if(live[slot]){
        __try{
            auto pawn=demo_models::checked(live[slot]);
            if(demo_models::stable(pawn)&&!demo_models::cosmetic_writable(pawn))
                sample(slot,pawn,tick,0);
        }__except(EXCEPTION_EXECUTE_HANDLER){}
    }
    // Demo-created props retain the scene's hidden bit. Publish only a complete
    // owned palette, then notify the spatial index through the native flag ABI.
    for(size_t slot=1;slot<=64;++slot){
        const auto h=CyclesDemoCorpseCopyV1(slot);if(!h)continue;
        refresh_native(slot);
        __try{
            auto e=demo_models::checked(h);auto component=field<void*>(e,renderComponent);
            auto node=field<void*>(e,demo_models::scene);
            auto bones=field<const Bone*>(node,demo_models::state+0x80);
            CyclesDemoCorpseRestV1(h,bones,CyclesDemoCorpseCountV1(demo_models::path(e)));
            auto count=field<int>(component,0x38);auto entries=field<void**>(component,0x40);
            if(!entries||count<1||count>64)continue;
            for(int i=0;i<count;++i){
                auto object=field<void*>(entries[i],0x20);if(field<unsigned>(object,0xc0)!=h)continue;
                unsigned owner=0;if(prepare(object,owner,false)<=0)continue;
                 scene_flags(object,h);
                 CyclesDemoCorpsePreparedV1(h);
            }
        }__except(EXCEPTION_EXECUTE_HANDLER){}
    }
}
}
extern "C" bool demo_corpse_alive(unsigned h){
    __try{return demo_models::checked(h)!=nullptr;}__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
extern "C" unsigned demo_corpse_spawn(unsigned slot,const char* model,const float* p){
    using namespace demo_corpse;
    __try{
        auto e=static_cast<CEntityInstance*>(demo_rag_native::SpawnPropRaw(model,p,"cycles_demo_corpse",true,"prop_dynamic",&created,reinterpret_cast<void*>(uintptr_t(slot))));
        if(!e)return 0;*reinterpret_cast<bool*>(reinterpret_cast<char*>(e)+anim)=false;return e->GetHandle().ToInt();
    }__except(EXCEPTION_EXECUTE_HANDLER){return 0;}
}
extern "C" bool demo_corpse_move(unsigned,unsigned h,const float* p,const demo_corpse::Bone* pose,size_t count){
    __try{
        auto e=demo_models::checked(h);auto node=field<void*>(e,demo_models::scene);if(!node)return false;
        demo_rag_native::fSetOrigin(node,p);
        auto model=demo_models::path(e);
        if(!model||demo_corpse::CyclesDemoCorpseCountV1(model)!=count)return false;
        return true;
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
extern "C" void demo_corpse_remove(unsigned,unsigned h){
    __try{if(auto e=demo_models::checked(h)){
        // UTIL_Remove is deferred. Hide the retired scene objects before hooks
        // can be removed during unload, including on a paused demo.
        auto component=field<void*>(e,demo_corpse::renderComponent);
        auto count=field<int>(component,0x38);auto entries=field<void**>(component,0x40);
        if(entries&&count>0&&count<=64)for(int i=0;i<count;++i)demo_corpse::scene_flags(field<void*>(entries[i],0x20),h);
        demo_rag_native::fRemove(e);
    }}
    __except(EXCEPTION_EXECUTE_HANDLER){}
}
extern "C" bool demo_corpse_sweep(void* ctx,const demo_rag_native::Vector* a,const demo_rag_native::Vector* b,float r,demo_corpse::Hit* out){
    using namespace demo_rag_native;
    __try{
        auto e=demo_models::checked(unsigned(reinterpret_cast<uintptr_t>(ctx)));Trace::Result hit;
        if(!Trace::Hull(*a,*b,{-r,-r,-r},{r,r,r},reinterpret_cast<uintptr_t>(e),Trace::MASK_PLAYER_SOLID,hit,false,1))return false;
        *out={hit.end,hit.normal,hit.startSolid?2:hit.hit?1:0};return true;
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
extern "C" void demo_corpse_status(char* out,size_t cap){
    using namespace demo_rag_native;using namespace demo_corpse;
    snprintf(out,cap,"spawn=%d/14 trace=%s offsets=%lld/%lld/%lld/%lld/%lld/%lld missing=%s%s%s%s%s%s%s%s%s%s%s%s%s%s",g_found,Trace::Status(),
        (long long)velocity,(long long)rag,(long long)force,(long long)damageBone,(long long)anim,(long long)playerPawn,
        fSpawnGroup?"":"group ",fSpawnCtx?"":"context ",fKvCtor?"":"kv ",fKvFind?"":"find ",fKvSetStr?"":"str ",fKvSetVec?"":"vec ",
        fFindClass?"":"class ",fCreate?"":"create ",fSpawn?"":"spawn ",fActivate?"":"activate ",fRemove?"":"remove ",fSetOrigin?"":"origin ",g_mgrSlot?"":"manager ",g_memAlloc?"":"alloc ");
}
extern "C" void demo_corpse_inspect(unsigned h,char* out,size_t cap){
    using namespace demo_models;
    __try{
        auto e=checked(h);auto node=field<void*>(e,scene);auto model=e?path(e):nullptr;
        snprintf(out,cap,"live=%u model=%s bones=%p mask=%llx flags=%x",unsigned(e!=nullptr),model?model:"null",field<void*>(node,state+0x80),
            (unsigned long long)field<uint64_t>(node,state+meshMask),field<unsigned>(field<void*>(e,identity),identityFlags));
        auto component=field<void*>(e,demo_corpse::renderComponent);
        auto entries=field<void**>(component,0x40);auto count=field<int>(component,0x38);
        if(entries&&count>0&&count<=64){auto obj=field<void*>(entries[0],0x20);size_t n=strlen(out);
            snprintf(out+n,cap-n," scene=%p palette=%p/%d",obj,field<void*>(obj,0xd8),field<int>(obj,0xd0));}
    }__except(EXCEPTION_EXECUTE_HANDLER){strncpy_s(out,cap,"unavailable",_TRUNCATE);}
}
