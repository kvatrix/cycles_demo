// Same world FX service as Cycles. Read only the current demo's networked
// effect snapshots; Rust deduplicates bursts and advances their envelopes.
namespace lights {
using namespace demo_bursts;
static void** manager=nullptr;
static void(__fastcall* spawn)(void*,unsigned*,const char*,int,int64_t,int64_t,int64_t,int)=nullptr;
static void(__fastcall* cp)(void*,unsigned,int,const float*,int)=nullptr;
static void(__fastcall* stop)(void*,unsigned,bool,bool)=nullptr;
static std::atomic<bool> ready{false};
static void install(){
    auto c=GetModuleHandleW(L"client.dll");
    manager=reinterpret_cast<void**>(getGlobal(c,"48 8B 0D ? ? ? ? 45 33 C9 45 33 C0 E8 ? ? ? ? F3 0F 10 0D ? ? ? ? 48 8D 4C 24"));
    spawn=reinterpret_cast<decltype(spawn)>(getAddress(c,"4C 8B DC 53 48 81 EC ? ? ? ? F2 0F 10 05 ? ? ? ? 48 8B DA"));
    cp=reinterpret_cast<decltype(cp)>(getAddress(c,"48 89 5C 24 ? 48 89 74 24 ? 57 48 83 EC ? F3 0F 10 1D ? ? ? ? 41 8B F8 8B DA 4C 8D 05"));
    stop=reinterpret_cast<decltype(stop)>(getAddress(c,"83 FA ? 0F 84 ? ? ? ? 41 54"));
    ready=manager&&spawn&&cp&&stop;
}
static bool start(void* m,const char* path,unsigned* h){
    uint64_t out=0;
    spawn(m,reinterpret_cast<unsigned*>(&out),path,2,0,0,0,0);
    if(!unsigned(out)||unsigned(out)==~0u)return false;
    *h=unsigned(out);return true;
}
static bool control(void* m,unsigned h,unsigned i,const float* v){
    cp(m,h,i,v,0);return true;
}
static bool destroy(void* m,unsigned h){
    if(m!=*manager)return true;
    stop(m,h,true,true);vf<void>(m,3,uint64_t(h));return true;
}
struct Fields{
    ptrdiff_t tick=offset("C_BaseCSGrenadeProjectile","m_nExplodeEffectTickBegin");
    ptrdiff_t origin=offset("C_BaseCSGrenadeProjectile","m_vecExplodeEffectOrigin");
    ptrdiff_t pos=offset("C_Inferno","m_firePositions"),burn=offset("C_Inferno","m_bFireIsBurning");
    ptrdiff_t count=offset("C_Inferno","m_fireCount"),life=offset("C_Inferno","m_nFireLifetime");
    ptrdiff_t end=offset("C_Inferno","m_bInPostEffectTime"),begin=offset("C_Inferno","m_nFireEffectTickBegin");
    ptrdiff_t node=offset("C_BaseEntity","m_pGameSceneNode"),xyz=offset("CGameSceneNode","m_vecAbsOrigin");
    bool fire()const{return pos>0&&burn>0&&count>0&&life>0&&end>0&&begin>0;}
};
static unsigned ne=0,ns=0;
static unsigned event_count(Event*,unsigned){return ne;}
static unsigned sample_count(Sample*,unsigned){return ns;}
static void capture(const Fields& f,unsigned mask){
    ne=ns=0;
    __try{
        for(unsigned chunk=0;chunk<64;chunk++){
            auto base=field<char*>(entityList,0x10+chunk*8);
            if(!base)continue;
            for(unsigned i=0;i<512;i++){
                auto id=base+i*0x70;
                auto e=field<char*>(id,0);
                auto label=field<const char*>(id,0x20);
                if(!e||!label)continue;
                auto h=field<unsigned>(id,0x10);
                if((h&0x7fff)!=chunk*512+i)continue;
                if((mask&3)&&ne<64&&f.tick>0&&f.origin>0){
                    unsigned kind=!strcmp(label,"flashbang_projectile")?1:!strcmp(label,"hegrenade_projectile")?2:0;
                    if(kind){
                        int t=field<int>(e,f.tick);
                        if(t>0){
                            auto& ev=events[ne++];ev.sequence=(U(h)<<32)|unsigned(t);ev.tick=t;ev.kind=kind;
                            memcpy(ev.position,e+f.origin,12);
                        }
                    }
                }
                if(!(mask&4)||ns>=64)continue;
                if(!strcmp(label,"inferno")&&f.fire()){
                    unsigned count=field<unsigned>(e,f.count);if(!count||count>64)continue;
                    auto& s=samples[ns++];s={};s.handle=h;s.count=count;
                    s.begin=field<int>(e,f.begin);s.lifetime=field<float>(e,f.life);s.ending=field<uint8_t>(e,f.end);
                    memcpy(s.positions,e+f.pos,12*count);memcpy(s.burning,e+f.burn,count);
                }else if(!strcmp(label,"molotov_projectile")&&f.node>0&&f.xyz>0){
                    auto node=field<char*>(e,f.node);if(!node)continue;
                    auto& s=samples[ns++];s={};s.handle=h;s.kind=1;s.count=1;
                    memcpy(s.positions,node+f.xyz,12);
                }
            }
        }
    }__except(EXCEPTION_EXECUTE_HANDLER){ne=ns=0;}
}
static void frame(bool playing,int tick,bool seek){
    static int last=-1;static unsigned prevMask=0;static U revision=1;
    unsigned mask=CyclesDemoBurstsWantedV1();
    if(!ready||!playing||!mask||!*manager){
        if(prevMask)clear();
        prevMask=0;last=-1;return;
    }
    static const Fields f;
    if(seek){++revision;clear();}
    if(tick!=last||mask!=prevMask||seek)capture(f,mask);
    prevMask=mask;last=tick;
    Api service{1,*manager,load,start,control,destroy,
        f.tick>0&&f.origin>0?event_count:nullptr,f.fire()?sample_count:nullptr};
    demo_bursts::frame(true,tick,revision,service);
}
}
