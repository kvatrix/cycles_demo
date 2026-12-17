#pragma once
// Include after <windows.h> and <cstdint>. Game-thread only.
namespace demo_bursts {
struct Event {
    uint64_t sequence; // Stable within one seek; 1=flashbang_detonate, 2=hegrenade_detonate.
    uint32_t kind;
    int32_t tick;
    float position[3];
};
struct Sample {
    uint32_t handle,kind; // 0=inferno, 1=projectile, 2=held flame attachment.
    int32_t begin;
    uint32_t count;
    float lifetime;
    uint32_t ending;
    float positions[64][3];
    uint8_t burning[64];
};
struct Light {
    uint64_t id;
    uint32_t effect;
    float position[3],energy[3],normal[3];
};
static_assert(sizeof(Event)==32 && sizeof(Sample)==856 && sizeof(Light)==48);
extern "C" uint32_t CyclesDemoBurstsWantedV1();
extern "C" void CyclesDemoBurstsClearV1();
extern "C" void CyclesDemoBurstsReadyV1(uint32_t);
extern "C" void CyclesDemoBurstsFrameV1(int32_t,uint64_t,uint32_t,const Event*,uint32_t,
                                       const Sample*,uint32_t,Light*);

// Host provides its existing particle service and the current demo's observations.
// Change epoch only after the previous scene's handles have been invalidated.
struct Api {
    uint64_t epoch;
    void* manager;
    bool (*load)(const char*);
    bool (*create)(void*,const char*,uint32_t*);
    bool (*control)(void*,uint32_t,uint32_t,const float*);
    bool (*destroy)(void*,uint32_t);
    uint32_t (*events)(Event*,uint32_t);
    uint32_t (*samples)(Sample*,uint32_t);
};
constexpr const char* names[]={
    "particles/cycles_demo/bursts/flash_light.vpcf",
    "particles/cycles_demo/bursts/molly_light.vpcf",
    "particles/cycles_demo/bursts/molly_area.vpcf"
};
struct Slot {
    uint64_t id=0;
    uint32_t handle=~0u;
    bool blocked=false;
};
static Slot slots[32];
static Api api{};
static uint32_t loaded=0,attempted=0,failed=0;
static Event events[64];
static Sample samples[64];

static bool remove(Slot& s){
    if(s.blocked)return false;
    if(s.handle==~0u){s={};return true;}
    const float dark[3]={0,8,0};
    __try {api.control(api.manager,s.handle,1,dark);}
    __except(EXCEPTION_EXECUTE_HANDLER){}
    // Never retry an ambiguous release, even if a callback faulted after freeing.
    s.blocked=true;
    __try {
        if(!api.destroy(api.manager,s.handle))return false;
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
    s={};
    return true;
}
static bool clear(){
    CyclesDemoBurstsClearV1();
    bool ok=true;
    for(auto& slot:slots)ok&=remove(slot);
    if(ok){api={};loaded=attempted=failed=0;}
    return ok;
}
static bool apply(Slot& s,const Light& light){
    if(s.blocked)return false;
    if(s.id!=light.id&&!remove(s))return false;
    if(!light.id)return true;
    __try {
        if(!s.id){
            s.id=light.id;
            if(!api.create(api.manager,names[light.effect],&s.handle)||s.handle==~0u)return false;
        }
        return api.control(api.manager,s.handle,0,light.position)
            && api.control(api.manager,s.handle,1,light.energy)
            && (light.effect!=2||api.control(api.manager,s.handle,2,light.normal));
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
static uint32_t frame(bool playing,int32_t tick,uint64_t seek,const Api& next){
    if(next.epoch!=api.epoch || (next.manager && next.manager!=api.manager)){
        for(auto& slot:slots)slot={};
        api={};loaded=attempted=failed=0;
        CyclesDemoBurstsClearV1();
    }
    const auto wanted=CyclesDemoBurstsWantedV1();
    if(!playing||tick<0||!wanted||!next.manager||!next.load||!next.create||!next.control||!next.destroy){
        clear();return 0;
    }
    api=next;
    uint32_t ready=0,n=0,m=0;
    __try {
        const auto need=(wanted&3)|((wanted&4)?6u:0u);
        attempted&=need;loaded&=need;failed&=need;
        for(unsigned i=0;i<3;++i){
            const auto bit=1u<<i;
            if((need&bit)&&!(attempted&bit)){
                attempted|=bit;
                if(api.load(names[i]))loaded|=bit;
            }
        }
        const auto usable=loaded&~failed;
        if(api.events && (usable&wanted&3)){
            n=api.events(events,64);
            if(n<=64)ready|=usable&wanted&3;
        }
        if(api.samples && (wanted&4) && (usable&6)==6){
            m=api.samples(samples,64);
            if(m<=64)ready|=4;
        }
    }__except(EXCEPTION_EXECUTE_HANDLER){clear();return 0;}
    Light lights[32]{};
    CyclesDemoBurstsFrameV1(tick,seek,ready,events,n,samples,m,lights);
    for(unsigned i=0;i<32;++i){
        const auto& light=lights[i];
        if(!apply(slots[i],light)){
            if(light.id)failed|=1u<<light.effect;
            remove(slots[i]);
        }
    }
    if(failed&1)ready&=~1u;
    if(failed&2)ready&=~6u;
    if(failed&4)ready&=~4u;
    CyclesDemoBurstsReadyV1(ready);
    return ready;
}
}
