namespace scene_host {
using namespace SceneLights;
namespace fx=demo_particles::lights;
struct Lamp{unsigned handle=~0u,id=0,kind=0,shadow=0;bool blocked=false;};
static Lamp lamps[Capacity];
static void* owner=nullptr;
static bool wasPlaying=false;
extern "C" bool demo_lens_joints(const char*,int*);
// Copy the current animation palette on the game thread, independently of
// corpse playback. No entity pointers survive this call.
extern "C" unsigned demo_lens_poses(Vec3 (*poses)[19]){
    using namespace demo_models;
    unsigned n=0;
    if(!demo_models::ready()||!g_pEntityList||!g_GetEntityFromIndex)return 0;
    for(int i=1;i<=64;++i){
        __try{
            auto c=static_cast<CEntityInstance*>(g_GetEntityFromIndex(*g_pEntityList,i));
            if(!c||!c->IsPlayerController())continue;
            auto pawn=checked(c->GetPlayerPawnHandle().ToInt());
            if(!cosmetic_writable(pawn))continue;
            auto node=read<void*>(pawn,scene);
            auto bones=node?read<const demo_corpse::Bone*>(node,demo_models::state+0x80):nullptr;
            int ids[19];
            if(!bones||!demo_lens_joints(path(pawn),ids))continue;
            for(int j=0;j<19;++j)memcpy(&poses[n][j],bones[ids[j]].p,sizeof(Vec3));
            ++n;
        }__except(EXCEPTION_EXECUTE_HANDLER){}
    }
    return n;
}
static bool drop(Lamp& s){
    if(s.blocked)return false;
    if(s.handle==~0u)return true;
    s.blocked=true;
    __try{
        const float off[]={0,8,0};
        fx::control(owner,s.handle,1,off);
        if(!fx::destroy(owner,s.handle))return false;
        s={};return true;
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
static unsigned apply(Lamp& s,const Op& op){
    const auto& l=op.light;
    if(s.blocked)return 4;
    if(op.action==2)return drop(s)?0:4;
    if(l.kind>2||!owner)return 3;
    if((s.id!=l.id||s.kind!=l.kind||s.shadow!=l.shadows)&&!drop(s))return 4;
    __try{
        if(s.handle==~0u){
            const char* names[]={"point","spot","area"};char path[96];
            sprintf_s(path,"particles/cycles_demo/lamps/%s_%u.vpcf",names[l.kind],l.shadows);
            if(!demo_particles::load(path))return 3;
            if(!fx::start(owner,path,&s.handle))return 4;
            s.id=l.id;s.kind=l.kind;s.shadow=l.shadows;
        }
        Vec3 values[6]{};
        if(!cycles_lights_native_values(&l,values))return 4;
        const int order[]={0,2,3,4,5,1};
        for(int i:order)fx::control(owner,s.handle,i,&values[i].x);
        return 0;
    }__except(EXCEPTION_EXECUTE_HANDLER){drop(s);return 4;}
}
static int trace(Vec3 a,Vec3 b,Vec3* p,Vec3* n){
    using namespace demo_rag_native;
    __try{
        Trace::Result hit{};
        if(!Trace::Ready()||!Trace::Hull({a.x,a.y,a.z},{b.x,b.y,b.z},{},{},0,1,hit,false)||hit.startSolid)return -1;
        if(!hit.hit)return 0;
        *p={hit.end.x,hit.end.y,hit.end.z};*n={hit.normal.x,hit.normal.y,hit.normal.z};return 1;
    }__except(EXCEPTION_EXECUTE_HANDLER){return -1;}
}
static bool frame(bool playing,bool seek){
    auto mgr=fx::ready?*fx::manager:nullptr;
    if(mgr!=owner){
        for(auto& l:lamps)l={};
        owner=mgr;cycles_lights_rebind();
    }
    if(!playing){
        if(!wasPlaying)return true;
        bool ok=true;for(auto& l:lamps)ok&=drop(l);
        if(ok){cycles_lights_invalidate(cycles_lights_info().epoch+1);wasPlaying=false;}
        return ok;
    }
    wasPlaying=true;
    if(seek){
        bool ok=true;for(auto& l:lamps)ok&=drop(l);
        if(ok)cycles_lights_rebind();
    }
    cycles_lights_available(demo_rag_native::Trace::Ready());
    auto info=cycles_lights_info();
    if(info.count||info.pending||demo_mvm_enabled()){
        View v{};v.width=v.height=2;
        if(demo_lens_view(&v))cycles_lens_trace(&v,trace);
    }
    Op ops[Capacity]{};
    auto count=cycles_lights_ops(ops,Capacity);
    for(unsigned i=0;i<count;++i){
        auto& op=ops[i];auto& l=lamps[op.slot];
        auto status=apply(l,op);
        cycles_lights_ack(&op,status,l.handle!=~0u);
    }
    return true;
}
}
extern "C" bool demo_lens_view(SceneLights::View* v){
#ifdef CYCLES_OFFLINE_UI
    const float view[]={0,-1,0,0,0,0,1,0,0,0,0,1,1,0,0,0};
    memcpy(v->matrix,view,sizeof(view));return true;
#else
    __try{
        static auto client=GetModuleHandleW(L"client.dll");
        if(!client)return false;
        memcpy(v->matrix,reinterpret_cast<char*>(client)+0x25643D0,sizeof(v->matrix));
        auto m=v->matrix;
        for(auto f:v->matrix)if(!std::isfinite(f))return false;
        return std::abs(m[12]*m[12]+m[13]*m[13]+m[14]*m[14]-1.f)<0.02f;
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
#endif
}
