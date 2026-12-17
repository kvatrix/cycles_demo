// Game-thread ABI only. Rust owns selections, identity and model leases.
bool getOffset(ptrdiff_t*,std::string,std::string,std::string);
extern CEntityInstance* (__fastcall *g_ClientDll_GetSplitScreenPlayer)(int);
struct DemoPlayer { uint64_t steam;unsigned pawn,weapon;char name[64]; };
struct DemoModelKey { unsigned handle;uintptr_t ptr; };
static_assert(sizeof(DemoPlayer)==80 && sizeof(DemoModelKey)==16);
using DemoModelFn=bool(*)(unsigned,uintptr_t,unsigned,unsigned,const char*,char*,size_t);
using DemoChangedFn=void(*)();

namespace demo_models {
#ifndef CYCLES_DEMO_LOCAL_CONTROLLER
#define CYCLES_DEMO_LOCAL_CONTROLLER() (g_ClientDll_GetSplitScreenPlayer?g_ClientDll_GetSplitScreenPlayer(0):nullptr)
#endif
using Handle=SOURCESDK::CS2::CBaseHandle;
static void (__fastcall *setModel)(void*,const char*)=nullptr;
static void (__fastcall *setSubclass)(void*)=nullptr;
static ptrdiff_t scene=-1,state=-1,name=-1,arms=-1,child=-1,sibling=-1,owner=-1,ownerHandle=-1;
static ptrdiff_t attributes=-1,item=-1,definition=-1,subclass=-1;
static ptrdiff_t identity=-1,identityFlags=-1,services=-1,inventory=-1;
static ptrdiff_t gloveItem=-1,gloveReapply=-1,lifeState=-1;
extern "C" uint64_t CyclesDemoHandGroupV2(size_t,bool,bool,const char*,uint64_t);
extern "C" void CyclesDemoGlovePartV1(unsigned,size_t);
extern "C" void CyclesDemoGeometryBeginV1();
extern "C" bool CyclesDemoCosmeticWritableV1(bool,int,unsigned char);
extern "C" void CyclesDemoGeometryRecordV1(unsigned,uintptr_t,uint64_t);
struct Geometry{unsigned handle;uintptr_t ptr;uint64_t mask;};
extern "C" size_t CyclesDemoGeometryRowsV1(Geometry*,size_t);
extern "C" uint64_t CyclesDemoGeometryResolveV1(unsigned,uintptr_t,const char*,uint64_t,uint64_t);
extern "C" uint64_t CyclesDemoGunMeshV1(unsigned,uintptr_t,size_t,const char*,uint64_t);
extern "C" uint64_t CyclesDemoWorldBladeV1(unsigned,uintptr_t,size_t,const char*,uint64_t);
static ptrdiff_t meshMask=-1,forceLOD=-1;
static void (__fastcall *setMeshMask)(void*,uint64_t)=nullptr;
static ptrdiff_t wearables=-1,wearableView=-1;
static void (__fastcall *bodyGroup)(void*,const char*,unsigned)=nullptr;
static ptrdiff_t idHigh=-1,initialized=-1,disallow=-1,restoreMaterial=-1,quality=-1;
using KnifeClass=unsigned short(*)(unsigned,uintptr_t,unsigned,unsigned,unsigned short,unsigned,unsigned*);
static auto checked(unsigned raw)->CEntityInstance* {
    if(!raw||!g_pEntityList||!*g_pEntityList||!g_GetEntityFromIndex)return nullptr;
    Handle h(raw);if(!h.IsValid())return nullptr;
    auto e=static_cast<CEntityInstance*>(g_GetEntityFromIndex(*g_pEntityList,h.GetEntryIndex()));
    return e&&e->GetHandle().ToInt()==raw?e:nullptr;
}
template<class T> static T read(const void* p,ptrdiff_t offset) {
    return *reinterpret_cast<const T*>(reinterpret_cast<const char*>(p)+offset);
}
static void bind() {
    static bool tried=false;if(tried)return;
    HMODULE client=GetModuleHandleW(L"client.dll");if(!client)return;
    tried=true;
    setModel=reinterpret_cast<decltype(setModel)>(getAddress(client,"40 53 48 83 EC ?? 48 8B D9 4C 8B C2 48 8B 0D ?? ?? ?? ?? 48 8D 54 24 40"));
    setMeshMask=reinterpret_cast<decltype(setMeshMask)>(getAddress(client,"48 89 5C 24 ?? 48 89 74 24 ?? 57 48 83 EC ?? 48 8D 99 ?? ?? ?? ?? 48 8B 71"));
    setSubclass=reinterpret_cast<decltype(setSubclass)>(getAddress(client,"4C 8B DC 53 48 81 EC ?? ?? ?? ?? 48 8B 41"));
    getOffset(&attributes,"client.dll","C_EconEntity","m_AttributeManager");
    getOffset(&identity,"client.dll","CEntityInstance","m_pEntity");
    getOffset(&identityFlags,"client.dll","CEntityIdentity","m_flags");
    getOffset(&lifeState,"client.dll","C_BaseEntity","m_lifeState");
    getOffset(&services,"client.dll","C_BasePlayerPawn","m_pWeaponServices");
    getOffset(&inventory,"client.dll","CPlayer_WeaponServices","m_hMyWeapons");
    getOffset(&gloveItem,"client.dll","C_CSPlayerPawn","m_EconGloves");
    getOffset(&gloveReapply,"client.dll","C_CSPlayerPawn","m_bNeedToReApplyGloves");
    getOffset(&wearables,"client.dll","C_BaseCombatCharacter","m_hMyWearables");
    getOffset(&wearableView,"client.dll","C_EconEntity","m_hViewmodelAttachment");
    if(auto call=getAddress(client,"E8 ?? ?? ?? ?? EB 0C 48 8B CF"))
        bodyGroup=reinterpret_cast<decltype(bodyGroup)>(call+5+*reinterpret_cast<int*>(call+1));
    getOffset(&item,"client.dll","C_AttributeContainer","m_Item");
    getOffset(&definition,"client.dll","C_EconItemView","m_iItemDefinitionIndex");
    getOffset(&subclass,"client.dll","C_BaseEntity","m_nSubclassID");
    getOffset(&idHigh,"client.dll","C_EconItemView","m_iItemIDHigh");
    getOffset(&initialized,"client.dll","C_EconItemView","m_bInitialized");
    getOffset(&disallow,"client.dll","C_EconItemView","m_bDisallowSOC");
    getOffset(&restoreMaterial,"client.dll","C_EconItemView","m_bRestoreCustomMaterialAfterPrecache");
    getOffset(&quality,"client.dll","C_EconItemView","m_iEntityQuality");
    getOffset(&scene,"client.dll","C_BaseEntity","m_pGameSceneNode");
    getOffset(&state,"client.dll","CSkeletonInstance","m_modelState");
    getOffset(&meshMask,"client.dll","CModelState","m_MeshGroupMask");
    getOffset(&forceLOD,"client.dll","CModelState","m_nForceLOD");
    getOffset(&name,"client.dll","CModelState","m_ModelName");
    getOffset(&arms,"client.dll","C_CSPlayerPawn","m_hHudModelArms");
    getOffset(&child,"client.dll","CGameSceneNode","m_pChild");
    getOffset(&sibling,"client.dll","CGameSceneNode","m_pNextSibling");
    getOffset(&owner,"client.dll","CGameSceneNode","m_pOwner");
    getOffset(&ownerHandle,"client.dll","C_BaseEntity","m_hOwnerEntity");
}
static bool ready(){return setModel&&scene>=0&&state>=0&&name>=0;}
static bool stable(CEntityInstance* e){
    if(!e||identity<0||identityFlags<0)return false;
    __try{auto id=read<void*>(e,identity);return id&&(read<unsigned>(id,identityFlags)&0x27bf)==0;}
    __except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
static bool cosmetic_writable(CEntityInstance* e){
    if(!stable(e))return false;
    __try{
        const bool pawn=e->IsPlayerPawn();
        return CyclesDemoCosmeticWritableV1(pawn,pawn?int(e->GetHealth()):0,
            pawn&&lifeState>0?read<unsigned char>(e,lifeState):0);
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
static const char* path(CEntityInstance* e) {
    auto node=read<void*>(e,scene);
    return node?read<const char*>(node,state+name):nullptr;
}
static CEntityInstance* hud(CEntityInstance* pawn,unsigned weapon) {
    if(!pawn||arms<0||child<0||sibling<0||owner<0||ownerHandle<0)return nullptr;
    auto h=checked(read<unsigned>(pawn,arms));if(!h)return nullptr;
    auto node=read<void*>(h,scene);if(!node)return nullptr;
    for(int i=0;i<64;++i) {
        node=read<void*>(node,i?sibling:child);
        if(!node)break;
        auto e=read<CEntityInstance*>(node,owner);
        if(e&&read<unsigned>(e,ownerHandle)==weapon&&e==checked(e->GetHandle().ToInt()))return e;
    }
    return nullptr;
}
static bool contains(const unsigned* seen,size_t n,unsigned raw) {
    for(size_t i=0;i<n;++i)if(seen[i]==raw)return true;
    return false;
}
static const char* carried_knife(CEntityInstance* pawn,unsigned active){
    __try{
        auto candidate=[](unsigned h)->const char*{
            auto e=checked(h);if(!stable(e))return nullptr;auto p=path(e);
            return p&&(strstr(p,"weapons/models/knife/")==p||strstr(p,"models/cycles_demo/world_knives/")==p)?p:nullptr;
        };
        if(auto p=candidate(active))return p;
        auto svc=services>=0?read<void*>(pawn,services):nullptr;
        if(svc&&inventory>=0){auto vec=static_cast<char*>(svc)+inventory;auto n=read<unsigned>(vec,0);
            auto data=read<const unsigned*>(vec,8);for(unsigned i=0;data&&n<=32&&i<n;++i)if(auto p=candidate(data[i]))return p;}
    }__except(EXCEPTION_EXECUTE_HANDLER){}
    return nullptr;
}
static void hand_group(CEntityInstance* e,const char* p,unsigned slot,unsigned kind,bool separate){
    if(setMeshMask&&meshMask>=0&&(kind==1||kind==5)&&strstr(p,"models/cycles_demo/handsets/")){
        auto node=read<void*>(e,scene);if(!node)return;
        auto mask=read<uint64_t>(node,state+meshMask);auto value=CyclesDemoHandGroupV2(slot,kind==5,separate,p,mask);
        if(value!=mask)setMeshMask(node,value);
        CyclesDemoGeometryRecordV1(e->GetHandle().ToInt(),reinterpret_cast<uintptr_t>(e),value);
    }
}
static void gun_group(CEntityInstance* e,unsigned raw,uintptr_t ptr,unsigned slot){
    __try{
        if(!e){CyclesDemoGunMeshV1(raw,ptr,0,nullptr,0);return;}
        if(!setMeshMask||meshMask<0)return;
        auto node=read<void*>(e,scene);auto p=path(e);if(!node||!p)return;
        auto mask=read<uint64_t>(node,state+meshMask);
        auto desired=CyclesDemoGunMeshV1(raw,ptr,slot,p,mask);
        if(mask!=desired)setMeshMask(node,desired);
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
static bool edit(DemoModelFn plan,DemoChangedFn changed,CEntityInstance* e,unsigned raw,unsigned slot,unsigned kind,bool separate=false){
    char before[260]{},after[260]{};
    __try {
        if(!e){plan(raw,0,slot,kind,nullptr,after,sizeof(after));return false;}
        if(!cosmetic_writable(e))return false;
        auto p=path(e);if(!p)return false;
        auto len=strnlen(p,sizeof(before));
        if(!len||len==sizeof(before))return false;
        memcpy(before,p,len);
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
    __try {
        if(!plan(raw,reinterpret_cast<uintptr_t>(e),slot,kind,before,after,sizeof(after))){hand_group(e,before,slot,kind,separate);return true;}
        if(!g_pCResourceSystem)return false;
        auto r=g_pCResourceSystem->PreCache(after);
        if(!r||!*r)return false;
        setModel(e,after);
        if(bodyGroup&&strstr(before,"models/cycles_demo/handsets/")&&!strstr(after,"models/cycles_demo/handsets/")){
            // SetModel starts from the world group's defaults. The same agent
            // is drawn by a separate arms entity using its first-person groups.
            bodyGroup(e,"first_or_third_person",e->IsPlayerPawn()?0:2);
        }
        hand_group(e,after,slot,kind,separate);
        auto p=path(e);
        if(p&&!strcmp(p,after)&&changed)changed();
        return true;
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
static void blade_group(CEntityInstance* e,unsigned raw,uintptr_t ptr,unsigned slot){
    if(!e){CyclesDemoWorldBladeV1(raw,ptr,0,nullptr,0);return;}
    __try{
        if(!setMeshMask||meshMask<0)return;
        auto node=read<void*>(e,scene);auto model=path(e);if(!node||!model)return;
        const auto mask=read<uint64_t>(node,state+meshMask);
        const auto next=CyclesDemoWorldBladeV1(raw,ptr,slot,model,mask);
        if(mask!=next)setMeshMask(node,next);
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
static void knife_item(CEntityInstance* e,unsigned raw,bool enable){
    if(idHigh<0||initialized<0||disallow<0||restoreMaterial<0||quality<0)return;
    auto dll=GetModuleHandleW(L"cycles_demo.dll");
    auto fn=dll?reinterpret_cast<unsigned(*)(unsigned,uintptr_t,bool,unsigned*)>(GetProcAddress(dll,"CyclesDemoKnifeItemV2")):nullptr;
    if(!fn)return;
    auto p=reinterpret_cast<char*>(e)+attributes+item;
    unsigned values[5]={read<unsigned>(p,idHigh),read<bool>(p,initialized),read<bool>(p,disallow),read<bool>(p,restoreMaterial),read<unsigned>(p,quality)};
    auto mask=fn(raw,reinterpret_cast<uintptr_t>(e),enable,values);
    if(mask&1)*reinterpret_cast<unsigned*>(p+idHigh)=values[0];
    if(mask&2)*reinterpret_cast<bool*>(p+initialized)=values[1]!=0;
    if(mask&4)*reinterpret_cast<bool*>(p+disallow)=values[2]!=0;
    if(mask&8)*reinterpret_cast<bool*>(p+restoreMaterial)=values[3]!=0;
    if(mask&16)*reinterpret_cast<unsigned*>(p+quality)=values[4];
}
static void knife_update(KnifeClass plan,DemoChangedFn classChanged,DemoModelFn model,DemoChangedFn modelChanged,
    CEntityInstance* e,unsigned raw,unsigned slot,bool enable,CEntityInstance* view,bool world=false){
    if(!stable(e))return;
    if(!stable(view))view=nullptr;
    const auto viewHandle=view?view->GetHandle().ToInt():0;
    unsigned short nextDef=0;unsigned nextToken=0;bool knife=false;
    __try{
        if(plan&&e&&setSubclass&&attributes>=0&&item>=0&&definition>=0&&subclass>=0){
            auto address=reinterpret_cast<uintptr_t>(e);
            // Only the recorded weapon owns an econ item, not its HUD model.
            auto current=path(e);
            knife=current&&(strstr(current,"weapons/models/knife/")==current||strstr(current,"models/cycles_demo/world_knives/")==current);
            const bool owned=plan(raw,address,0,3,0,0,nullptr)!=0;
            // CS2 can keep its existing HUD attachment alive in roaming. Do
            // not tear down its active graph just because the camera moved.
            if(owned||(enable&&knife)){
                auto base=reinterpret_cast<char*>(e);
                auto& def=*reinterpret_cast<unsigned short*>(base+attributes+item+definition);
                auto token=read<unsigned>(base,subclass);
                nextDef=plan(raw,address,slot,enable?(world?4:1):0,def,token,&nextToken);
                if(nextDef)def=nextDef;
            }
        }
    }__except(EXCEPTION_EXECUTE_HANDLER){nextDef=0;}
    // The weapon identity is also the source of the persistent HUD attachment.
    // Keep its model; the world-only group changes geometry on the recorded rig.
    edit(model,modelChanged,e,raw,slot,0);
    if(knife||!enable)blade_group(e,raw,reinterpret_cast<uintptr_t>(e),world&&enable?slot:0);
    if(viewHandle&&view!=e&&checked(viewHandle)==view&&stable(view)){
        edit(model,modelChanged,view,viewHandle,slot,enable&&knife?3:0);
        if(checked(viewHandle)==view)blade_group(view,viewHandle,reinterpret_cast<uintptr_t>(view),0);
    }
    if(!nextDef)return;
    __try{
        auto base=reinterpret_cast<char*>(e);
        auto& def=*reinterpret_cast<unsigned short*>(base+attributes+item+definition);
        // Resolve the local animation data with the selected knife's token,
        // then give the recorded token back before processing another packet.
        // The entity's network model and network lifecycle remain demo-owned.
        auto& token=*reinterpret_cast<unsigned*>(base+subclass);
        const unsigned recorded=token;
        __try{token=nextToken;setSubclass(e);}
        __finally{token=recorded;}
        if(def==nextDef&&classChanged)classChanged();
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
using GloveFn=bool(*)(unsigned,uintptr_t,unsigned,unsigned*);
static void glove_part(unsigned h,unsigned* parts,unsigned& n,bool& present){
    if(!h)return;
    auto e=checked(h);if(!e)return;auto p=path(e);
    if(p&&strstr(p,"/shared/arms/glove_")&&!strstr(p,"collision")){
        present=true;if(n<12&&!contains(parts,n,h))parts[n++]=h;
    }
}
static unsigned glove_parts(CEntityInstance* pawn,unsigned (&parts)[12],bool& world,bool& pov){
    unsigned n=0;
    __try{
        if(wearables>=0&&wearableView>=0){
            auto vec=reinterpret_cast<char*>(pawn)+wearables;
            auto len=read<unsigned>(vec,0);auto handles=read<const unsigned*>(vec,8);
            for(unsigned j=0;handles&&len<=16&&j<len;++j)if(auto e=checked(handles[j])){
                glove_part(handles[j],parts,n,world);glove_part(read<unsigned>(e,wearableView),parts,n,pov);
            }
        }
        if(arms<0||child<0||sibling<0||owner<0)return n;
        auto hand=checked(read<unsigned>(pawn,arms));
        void* nodes[96]{};bool firstPerson[96]{};unsigned used=0;
        if(hand){firstPerson[used]=true;nodes[used++]=read<void*>(hand,scene);}
        nodes[used++]=read<void*>(pawn,scene);
        for(unsigned j=0;j<used;++j)if(auto node=nodes[j]){
            auto ent=read<CEntityInstance*>(node,owner);
            if(ent&&ent!=pawn&&ent!=hand&&read<void*>(ent,scene)==node)
                glove_part(ent->GetHandle().ToInt(),parts,n,firstPerson[j]?pov:world);
            auto k=read<void*>(node,child);
            for(unsigned steps=0;k&&steps<48&&used<_countof(nodes);++steps){
                if(std::find(nodes,nodes+used,k)==nodes+used){firstPerson[used]=firstPerson[j];nodes[used++]=k;}
                k=read<void*>(k,sibling);
            }
        }
    }__except(EXCEPTION_EXECUTE_HANDLER){}
    return n;
}
static void glove_update(GloveFn fn,CEntityInstance* pawn,unsigned raw,unsigned slot){
    if(!fn||!cosmetic_writable(pawn)||gloveItem<0||gloveReapply<0||quality<0||definition<0||initialized<0||idHigh<0)return;
    __try{
        if(!path(pawn))return;
        auto p=reinterpret_cast<char*>(pawn)+gloveItem;
        unsigned v[4]={read<unsigned short>(p,definition),read<unsigned>(p,quality),read<bool>(p,initialized),read<unsigned>(p,idHigh)};
        if(!fn(raw,reinterpret_cast<uintptr_t>(pawn),slot,v))return;
        *reinterpret_cast<unsigned short*>(p+definition)=static_cast<unsigned short>(v[0]);
        *reinterpret_cast<unsigned*>(p+quality)=v[1];*reinterpret_cast<bool*>(p+initialized)=v[2]!=0;
        *reinterpret_cast<unsigned*>(p+idHigh)=v[3];
        if(bodyGroup&&slot<65&&v[0])bodyGroup(pawn,"first_or_third_person",1);
        *reinterpret_cast<bool*>(reinterpret_cast<char*>(pawn)+gloveReapply)=true;
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
static void restore_gloves(HMODULE dll,const DemoPlayer* live=nullptr){
    auto keys=reinterpret_cast<size_t(*)(DemoModelKey*,size_t)>(GetProcAddress(dll,"CyclesDemoGloveOwnedV1"));
    auto fn=reinterpret_cast<GloveFn>(GetProcAddress(dll,"CyclesDemoGloveFieldsV1"));
    if(!fn||!keys)return;DemoModelKey list[128];auto n=keys(list,_countof(list));
    for(size_t i=0;i<n;++i){
        auto k=list[i];bool found=false;
        for(unsigned j=1;live&&j<=64;++j)if(live[j].pawn==k.handle){found=true;break;}
        if(found)continue;
        auto e=checked(k.handle);if(e&&reinterpret_cast<uintptr_t>(e)==k.ptr)glove_update(fn,e,k.handle,65);
        else fn(k.handle,k.ptr,65,nullptr);
    }
}
static void restore(HMODULE dll,const unsigned* seen=nullptr,size_t count=0) {
    if(!ready()||!dll)return;
    auto get=reinterpret_cast<size_t(*)(DemoModelKey*,size_t)>(GetProcAddress(dll,"CyclesDemoModelsOwnedV1"));
    auto plan=reinterpret_cast<DemoModelFn>(GetProcAddress(dll,"CyclesDemoModelV1"));
    auto knife=reinterpret_cast<KnifeClass>(GetProcAddress(dll,"CyclesDemoKnifeClassV1"));
    if(!get||!plan)return;
    DemoModelKey rows[512];auto n=get(rows,_countof(rows));
    for(size_t i=0;i<n;++i){
        auto k=rows[i];if(contains(seen,count,k.handle))continue;
        auto e=checked(k.handle);
        // A corpse can outlive its controller. Keep its lease without touching the rig.
        if(e&&reinterpret_cast<uintptr_t>(e)==k.ptr&&!cosmetic_writable(e))continue;
        gun_group(e&&reinterpret_cast<uintptr_t>(e)==k.ptr?e:nullptr,k.handle,k.ptr,0);
        if(e&&reinterpret_cast<uintptr_t>(e)==k.ptr)knife_update(knife,nullptr,plan,nullptr,e,k.handle,0,false,nullptr);
        else{blade_group(nullptr,k.handle,k.ptr,0);char unused[260];plan(k.handle,k.ptr,0,0,nullptr,unused,sizeof(unused));if(knife)knife(k.handle,k.ptr,0,2,0,0,nullptr);}
    }
}
static void publish(){
    if(!setMeshMask||scene<0||state<0||meshMask<0)return;
    Geometry rows[4096];auto n=CyclesDemoGeometryRowsV1(rows,_countof(rows));
    for(size_t i=0;i<n;++i)__try{
        const auto& r=rows[i];auto e=checked(r.handle);
        if(reinterpret_cast<uintptr_t>(e)!=r.ptr||!cosmetic_writable(e))continue;
        auto node=read<void*>(e,scene);
        if(!node)continue;
        const auto current=read<uint64_t>(node,state+meshMask);
        if(current==r.mask)continue;
        const auto next=CyclesDemoGeometryResolveV1(r.handle,r.ptr,path(e),current,r.mask);
        if(current!=next)setMeshMask(node,next);
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
}
#include "econ_native.inl"
void CyclesDemoRestoreModels(HMODULE dll){
    auto demo=g_pEngineToClient?g_pEngineToClient->GetDemoFile():nullptr;
    if(demo&&demo->IsPlayingDemo()){demo_econ::restore(true);demo_models::restore_gloves(dll);demo_models::restore(dll);}
}

static void demo_roster(cine_host::module& m){
    using namespace demo_models;
    CyclesDemoGeometryBeginV1();
    auto send=m.find<void(*)(const DemoPlayer*,unsigned*)>("CyclesDemoRosterV2");
    if(!send||!g_pEntityList||!*g_pEntityList||!g_GetEntityFromIndex)return;
    DemoPlayer rows[65]={};CEntityInstance* pawns[65]={};unsigned slots[65]={};
    int last=(std::min)(64,GetHighestEntityIndex());
    for(int i=1;i<=last;++i){
        auto ctl=static_cast<CEntityInstance*>(g_GetEntityFromIndex(*g_pEntityList,i));
        if(!ctl||!ctl->IsPlayerController())continue;
        const char* name=ctl->GetPlayerName();if(name)strncpy_s(rows[i].name,name,_TRUNCATE);
        rows[i].steam=ctl->GetSteamId();
        auto handle=ctl->GetPlayerPawnHandle();
        auto pawn=checked(handle.ToInt());
        if(!pawn||!pawn->IsPlayerPawn())continue;
        pawns[i]=pawn;rows[i].pawn=handle.ToInt();rows[i].weapon=pawn->GetActiveWeaponHandle().ToInt();
    }
    send(rows,slots);
    bind();
    demo_econ::CyclesDemoEconBeginV1(demo_econ::bind());
    if(auto report=m.find<void(*)(bool)>("CyclesDemoModelReadyV1"))report(ready());
    if(!ready())return;
    auto want=m.find<unsigned(*)(unsigned)>("CyclesDemoModelsWantV1");
    auto plan=m.find<DemoModelFn>("CyclesDemoModelV1");
    auto changed=m.find<DemoChangedFn>("CyclesDemoModelChangedV1");
    auto knife=m.find<KnifeClass>("CyclesDemoKnifeClassV1");
    auto knifeChanged=m.find<DemoChangedFn>("CyclesDemoKnifeChangedV1");
    auto glove=m.find<GloveFn>("CyclesDemoGloveFieldsV1");
    if(!want||!plan)return;
    auto query=m.find<unsigned(*)()>("CyclesDemoTakeKnifeQueryV1");
    auto sample=m.find<void(*)(size_t,const char*)>("CyclesDemoRecordedKnifeV1");
    if(auto q=query?query():0;q&&q<65&&sample){
        const char* found=nullptr;
        for(int i=1;i<=last;++i)if(slots[i]==q&&stable(pawns[i])){found=carried_knife(pawns[i],rows[i].weapon);break;}
        sample(q,found);
    }
    unsigned eyePawn=0;
    if(auto eye=m.find<unsigned(*)(uint8_t,unsigned,unsigned)>("CyclesDemoEyePawnV1")){
        auto local=CYCLES_DEMO_LOCAL_CONTROLLER();
        if(local&&local->IsPlayerController())if(auto observer=checked(local->GetPlayerPawnHandle().ToInt())){
            eyePawn=eye(observer->GetObserverMode(),observer->GetHandle().ToInt(),observer->GetObserverTarget().ToInt());
        }
    }
    unsigned seen[65*48]={};size_t count=0;
    extern void demo_grenade_context(unsigned);
    demo_grenade_context(eyePawn);
    for(int i=1;i<=last;++i)if(auto pawn=pawns[i]){
        if(!slots[i]||!stable(pawn))continue;
        auto w=want(slots[i]);
        const bool alive=cosmetic_writable(pawn);
        bool world=false,pov=false;unsigned parts[12]{};
        const unsigned n=(w&4)&&alive?glove_parts(pawn,parts,world,pov):0;
        if(w&5){seen[count++]=rows[i].pawn;if(alive)edit(plan,changed,pawn,rows[i].pawn,slots[i],1,false);}
        if((w&4)&&alive){
            // Both views use the same embedded pair. Native wearable recreation
            // must not switch the renderer between two competing glove layouts.
            for(unsigned j=0;j<n;++j)if(auto e=checked(parts[j])){
                CyclesDemoGlovePartV1(parts[j],slots[i]);
            }
            demo_econ::update(pawn,rows[i].pawn,slots[i],path(pawn));
            if(arms>=0)if(auto h=checked(read<unsigned>(pawn,arms))){
                auto raw=h->GetHandle().ToInt();seen[count++]=raw;edit(plan,changed,h,raw,slots[i],5,false);
            }
        }else if(alive)glove_update(glove,pawn,rows[i].pawn,65);
        if(w&10){
            // Carried weapons remain visible on the back and keep their leases
            // across equips. The HUD attachment is handled only for the active one.
            __try{
                auto svc=services>=0?read<void*>(pawn,services):nullptr;
                if(svc&&inventory>=0){
                    auto vec=reinterpret_cast<char*>(svc)+inventory;
                    auto n=read<unsigned>(vec,0);auto data=read<const unsigned*>(vec,8);
                    if(n<=32&&data)for(unsigned j=0;j<n;++j){
                        auto h=data[j];if(h==rows[i].weapon)continue;
                        auto e=checked(h);if(!stable(e))continue;
                        auto p=path(e);if(!p)continue;
                        seen[count++]=h;knife_update(knife,knifeChanged,plan,changed,e,h,slots[i],(w&2)!=0,nullptr,rows[i].pawn!=eyePawn);
                        demo_econ::update(e,h,slots[i],path(e));
                        gun_group(e,h,reinterpret_cast<uintptr_t>(e),slots[i]);
                        blade_group(e,h,reinterpret_cast<uintptr_t>(e),(w&2)&&rows[i].pawn!=eyePawn?slots[i]:0);
                    }
                }
            }__except(EXCEPTION_EXECUTE_HANDLER){}
        }
        if(w&10)if(auto weapon=checked(rows[i].weapon)){
            if(!stable(weapon))continue;
            seen[count++]=rows[i].weapon;
            CEntityInstance* view=nullptr;
            __try{
                view=hud(pawn,rows[i].weapon);
                if(!view){
                    auto local=CYCLES_DEMO_LOCAL_CONTROLLER();
                    if(local&&local->IsPlayerController())local=checked(local->GetPlayerPawnHandle().ToInt());
                    if(local&&local!=pawn)view=hud(local,rows[i].weapon);
                }
            }__except(EXCEPTION_EXECUTE_HANDLER){view=nullptr;}
            const unsigned vh=stable(view)?view->GetHandle().ToInt():0;
            if(vh)seen[count++]=vh;
            knife_update(knife,knifeChanged,plan,changed,weapon,rows[i].weapon,slots[i],(w&2)!=0,view,rows[i].pawn!=eyePawn);
            demo_econ::update(weapon,rows[i].weapon,slots[i],path(weapon),view);
            if(vh&&checked(vh)==view&&stable(view))demo_econ::view(view,vh,reinterpret_cast<uintptr_t>(view),weapon,slots[i]);
            // Native data updates may reset mesh masks. Commit draw geometry
            // afterwards, before this frame can expose the wrong body group.
            gun_group(weapon,rows[i].weapon,reinterpret_cast<uintptr_t>(weapon),slots[i]);
            if(vh&&checked(vh)==view&&stable(view))gun_group(view,vh,reinterpret_cast<uintptr_t>(view),slots[i]);
            blade_group(weapon,rows[i].weapon,reinterpret_cast<uintptr_t>(weapon),(w&2)&&rows[i].pawn!=eyePawn?slots[i]:0);
        }
    }
    restore(m.h,seen,count);
    restore_gloves(m.h,rows);
    demo_econ::restore(false);
}
