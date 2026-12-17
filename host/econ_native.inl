// Skins.cpp native ABI: schema fields, allocator, SEH and compositor calls.
// Rust owns assignments, transaction order and restoration snapshots.
extern "C" void demo_econ_binding(unsigned handle,void* binding);
extern "C" bool demo_glove_binding(unsigned handle,void* left,void* right);
namespace demo_econ {
struct Vector{uint64_t size;uintptr_t ptr;int alloc,grow;};
struct Snapshot{unsigned fields[8];Vector list;int mats,requests,peerMats,peerRequests;unsigned char data[64][72];};
struct Plan{unsigned fields[8];Vector restore;unsigned count,action;uintptr_t free;unsigned char data[64][72];};
static_assert(sizeof(Snapshot)==4680 && offsetof(Plan,data)==72);
extern "C" void CyclesDemoEconBeginV1(bool);
extern "C" void CyclesDemoEconPlanV1(unsigned,uintptr_t,size_t,const char*,const Snapshot*,Plan*);
extern "C" void CyclesDemoGlovePlanV1(unsigned,uintptr_t,size_t,const Snapshot*,Plan*);
extern "C" void CyclesDemoGloveDetachedV1(unsigned,uintptr_t);
extern "C" void CyclesDemoEconCommitV1(unsigned,uintptr_t,const Plan*,uintptr_t,bool);
extern "C" size_t CyclesDemoEconOwnedV1(DemoModelKey*,size_t,bool);
extern "C" void CyclesDemoEconForgetV1(unsigned,uintptr_t);
extern "C" unsigned CyclesDemoEconViewV1(unsigned,uintptr_t,unsigned,size_t,const char*,const char*,int,int);
extern "C" size_t CyclesDemoEconViewsV1(DemoModelKey*,size_t,bool);
extern "C" bool CyclesDemoEconPaintedV1(unsigned,uintptr_t);
extern "C" bool CyclesDemoEconIdleV1();
extern "C" void CyclesDemoEconViewCommitV1(unsigned,uintptr_t,unsigned,bool);
extern "C" bool CyclesDemoEconPeerV1(unsigned,DemoModelKey*);
extern "C" bool CyclesDemoEconModelV1(unsigned,uintptr_t,char*,size_t,uint64_t*);
static ptrdiff_t paint=-1,seed=-1,wear=-1,list=-1,sceneFlags=-1;
static ptrdiff_t compOwner=-1,compMats=-1,compReqs=-1;
static void(*invalidate)(void*)=nullptr;
static void(*release)(void*,bool)=nullptr;
static void(*build)(void*,void*,bool,bool,void*)=nullptr;
static void*(*alloc)(size_t)=nullptr;static void(*freeMem)(void*)=nullptr;
static void(*requestOriginal)(void*,void*)=nullptr;
static std::atomic<DWORD> requestThread{0};
static void* requestOwner=nullptr;static void* requestModel=nullptr;static uint64_t requestMask=0;
static bool requestGlove=false;
extern "C" bool CyclesDemoGloveRecipeV1(const char*,char*,size_t);
static void request(void* owner,void* options){
    Call call;
    // This is the compositor's request, not the entity's model or skeleton.
    // A world blade keeps its recorded rig but paints the selected knife asset.
    if(requestThread.load(std::memory_order_acquire)==GetCurrentThreadId()&&owner==requestOwner&&options&&!*reinterpret_cast<void**>(options)){
        *reinterpret_cast<void**>(options)=requestModel;
        reinterpret_cast<uint64_t*>(options)[1]=requestMask;
    }
    char recipe[260]{};const char** recipeField=nullptr;const char* saved=nullptr;
    if(requestThread.load(std::memory_order_acquire)==GetCurrentThreadId()&&owner==requestOwner&&requestGlove&&options){
        recipeField=reinterpret_cast<const char**>(static_cast<char*>(options)+0x18);saved=*recipeField;
        if(CyclesDemoGloveRecipeV1(saved,recipe,sizeof(recipe)))*recipeField=recipe;else recipeField=nullptr;
    }
    __try{requestOriginal(owner,options);}
    __finally{if(recipeField)*recipeField=saved;}
}
static bool target(CEntityInstance* e,void*& model,uint64_t& mask){
    char name[260]{};
    if(!CyclesDemoEconModelV1(e->GetHandle().ToInt(),reinterpret_cast<uintptr_t>(e),name,sizeof(name),&mask))return false;
    auto binding=g_pCResourceSystem?g_pCResourceSystem->PreCache(name):nullptr;
    if(!binding||!*binding)return false;
    model=binding;return true;
}
static void build_material(CEntityInstance* e,void* p,void* model,uint64_t mask,bool high){
    requestOwner=reinterpret_cast<char*>(e)+compOwner;requestModel=model;requestMask=mask;
    requestGlove=e->IsPlayerPawn();
    requestThread.store(model?GetCurrentThreadId():0,std::memory_order_release);
    __try{build(e,p,high,false,nullptr);}
    __finally{requestThread.store(0,std::memory_order_release);}
}
static bool bound=false;
static bool bind(){
    using namespace demo_models;
    if(!bound){
        bound=true;auto client=GetModuleHandleW(L"client.dll"),tier=GetModuleHandleW(L"tier0.dll");
        alloc=reinterpret_cast<decltype(alloc)>(GetProcAddress(tier,"MemAlloc_AllocFunc"));
        freeMem=reinterpret_cast<decltype(freeMem)>(GetProcAddress(tier,"MemAlloc_FreeFunc"));
        getOffset(&paint,"client.dll","C_EconEntity","m_nFallbackPaintKit");
        getOffset(&seed,"client.dll","C_EconEntity","m_nFallbackSeed");
        getOffset(&wear,"client.dll","C_EconEntity","m_flFallbackWear");
        ptrdiff_t a=-1,b=-1;
        getOffset(&a,"client.dll","C_EconItemView","m_AttributeList");getOffset(&b,"client.dll","CAttributeList","m_Attributes");
        if(a>=0&&b>=0)list=a+b;
        getOffset(&sceneFlags,"client.dll","C_BaseEntity","m_nSceneObjectOverrideFlags");
        invalidate=reinterpret_cast<decltype(invalidate)>(getAddress(client,"48 89 5C 24 ? 48 89 74 24 ? 57 48 83 EC ? 48 8D B9 ? ? ? ? 48 8B F1 48 8B 1F 48 85 DB 0F 84"));
        build=reinterpret_cast<decltype(build)>(getAddress(client,"48 85 C9 0F 84 ? ? ? ? 55 56 57 41 56 41 57 48 8D AC 24 60 FD FF FF 48 81 EC A0 03 00 00"));
        // Same values appear twice in the client; require a unique longer match.
        auto r=getAddress(client,"83 BB ? ? ? ? 00 7F ? 83 BB ? ? ? ? 00 7E ? 48 8D 8B ? ? ? ? B2 01 E8 ? ? ? ? 40 0F B6");
        if(r){compMats=read<int>(reinterpret_cast<void*>(r),2);compReqs=read<int>(reinterpret_cast<void*>(r),11);
            compOwner=read<int>(reinterpret_cast<void*>(r),21);release=reinterpret_cast<decltype(release)>(r+32+read<int>(reinterpret_cast<void*>(r),28));}
        auto target=reinterpret_cast<void*>(getAddress(client,"48 89 5C 24 18 56 48 83 EC 20 48 83 3A 00 48 8B DA 48 8B F1"));
        if(target&&MH_CreateHook(target,request,reinterpret_cast<void**>(&requestOriginal))==MH_OK){
            if(MH_EnableHook(target)!=MH_OK){MH_RemoveHook(target);requestOriginal=nullptr;}
        }
    }
    return paint>=0&&seed>=0&&wear>=0&&list>=0&&sceneFlags>=0&&compOwner>0&&compMats>0&&compReqs>0&&
        alloc&&freeMem&&invalidate&&release&&build&&requestOriginal&&attributes>=0&&item>=0&&idHigh>=0&&initialized>=0&&disallow>=0&&restoreMaterial>=0&&definition>=0;
}
static bool live_item(void* p){
    __try{
        auto vt=*reinterpret_cast<uintptr_t*>(p);auto col=*reinterpret_cast<uintptr_t*>(vt-8);
        auto mod=reinterpret_cast<uintptr_t>(GetModuleHandleW(L"client.dll"));
        auto name=reinterpret_cast<const char*>(mod+*reinterpret_cast<unsigned*>(col+12)+16);
        // The live class differs for some HUD views. Match the source bridge:
        // reject the abstract destructor vtable rather than requiring one name.
        return name[0]=='.'&&name[1]=='?'&&!strstr(name,"IEconItemInterface");
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
static bool sample(CEntityInstance* e,Snapshot& s){
    using namespace demo_models;
    __try{
        s.mats=read<int>(e,compMats);s.requests=read<int>(e,compReqs);
        const bool glove=e->IsPlayerPawn();
        auto p=reinterpret_cast<char*>(e)+(glove?gloveItem:attributes+item);if(!live_item(p))return false;
        if(!glove){s.fields[0]=read<unsigned>(e,paint);s.fields[1]=read<unsigned>(e,seed);s.fields[2]=read<unsigned>(e,wear);}
        s.fields[3]=read<unsigned>(p,idHigh);s.fields[4]=read<bool>(p,initialized);
        s.fields[5]=read<bool>(p,disallow);s.fields[6]=read<bool>(p,restoreMaterial);s.fields[7]=read<unsigned short>(p,definition);
        s.list=read<Vector>(p,list);s.mats=read<int>(e,compMats);s.requests=read<int>(e,compReqs);
        if(s.list.size>64||(s.list.size&&!s.list.ptr))return false;
        if(s.list.size)memcpy(s.data,reinterpret_cast<void*>(s.list.ptr),s.list.size*72);
        if(glove)for(size_t i=0;i<s.list.size;++i){
            auto id=read<unsigned short>(s.data[i],48);auto value=read<float>(s.data[i],52);
            if(id==6||id==7)s.fields[id-6]=unsigned(value);
            else if(id==8)s.fields[2]=read<unsigned>(s.data[i],52);
        }
        return true;
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
static bool write(CEntityInstance* e,const Plan& q,uintptr_t& owned){
    using namespace demo_models;
    __try{
        const bool glove=e->IsPlayerPawn();
        auto p=reinterpret_cast<char*>(e)+(glove?gloveItem:attributes+item);
        void* model=nullptr;uint64_t mask=0;
        if(q.action!=2&&!target(e,model,mask))return false;
        Vector next=q.restore;
        if(q.action==1){
            auto mem=alloc(q.count*72);if(!mem)return false;memcpy(mem,q.data,q.count*72);
            next={q.count,reinterpret_cast<uintptr_t>(mem),int(q.count),0};owned=next.ptr;
        }
        *reinterpret_cast<Vector*>(p+list)=next;
        if(!glove){
            *reinterpret_cast<unsigned*>(reinterpret_cast<char*>(e)+paint)=q.fields[0];
            *reinterpret_cast<unsigned*>(reinterpret_cast<char*>(e)+seed)=q.fields[1];
            *reinterpret_cast<unsigned*>(reinterpret_cast<char*>(e)+wear)=q.fields[2];
        }else *reinterpret_cast<unsigned short*>(p+definition)=static_cast<unsigned short>(q.fields[7]);
        *reinterpret_cast<unsigned*>(p+idHigh)=q.fields[3];*reinterpret_cast<bool*>(p+initialized)=q.fields[4]!=0;
        *reinterpret_cast<bool*>(p+disallow)=q.fields[5]!=0;*reinterpret_cast<bool*>(p+restoreMaterial)=q.fields[6]!=0;
        if(q.action==4){owned=next.ptr;return true;}
        // Definition/subclass belong to the existing knife bridge.
        if(q.free)freeMem(reinterpret_cast<void*>(q.free));
        invalidate(p);
        if(q.action==2)*reinterpret_cast<unsigned char*>(reinterpret_cast<char*>(e)+sceneFlags)&=~1u;
        // Playback already ran native network updates. Repeating those updates
        // can discard a newly queued request; rebuild its material directly.
        if(read<int>(e,compMats)>0||read<int>(e,compReqs)>0)release(reinterpret_cast<char*>(e)+compOwner,true);
        build_material(e,p,model,mask,glove);
        return true;
    }__except(EXCEPTION_EXECUTE_HANDLER){return false;}
}
static void publish(CEntityInstance* e,CEntityInstance* weapon,unsigned h){
    __try{
        if(weapon->IsPlayerPawn()){
            if(!CyclesDemoEconPaintedV1(h,reinterpret_cast<uintptr_t>(weapon))){demo_glove_binding(h,nullptr,nullptr);return;}
            if(demo_models::read<int>(e,compMats)>=2&&demo_models::read<int>(e,compReqs)==0){
                auto data=demo_models::read<void**>(e,compMats+8);
                if(data&&demo_glove_binding(h,data[0],data[1])){
                    // The pair is retained by the draw bridge. The pawn is an
                    // agent, not the glove model used by the compositor request:
                    // never leave its glove-slot overrides on the agent scene.
                    *reinterpret_cast<unsigned char*>(reinterpret_cast<char*>(e)+sceneFlags)&=~1u;
                    release(reinterpret_cast<char*>(e)+compOwner,true);
                    CyclesDemoGloveDetachedV1(h,reinterpret_cast<uintptr_t>(weapon));
                }
            }
            return;
        }
        void* binding=nullptr;
        if(!CyclesDemoEconPaintedV1(h,reinterpret_cast<uintptr_t>(weapon))){demo_econ_binding(h,nullptr);return;}
        if(demo_models::read<int>(e,compMats)>0){
            auto data=demo_models::read<void**>(e,compMats+8);if(data)binding=data[0];
        }
        if(binding)demo_econ_binding(h,binding);
    }__except(EXCEPTION_EXECUTE_HANDLER){demo_econ_binding(h,nullptr);}
}
static void update(CEntityInstance* e,unsigned h,size_t slot,const char* model,CEntityInstance* peer=nullptr){
    if(!bind()||!demo_models::cosmetic_writable(e))return;
    Snapshot s{};if(!sample(e,s))return;
    __try{if(demo_models::stable(peer)){s.peerMats=demo_models::read<int>(peer,compMats);s.peerRequests=demo_models::read<int>(peer,compReqs);}}
    __except(EXCEPTION_EXECUTE_HANDLER){return;}
    Plan q{};
    if(e->IsPlayerPawn())CyclesDemoGlovePlanV1(h,reinterpret_cast<uintptr_t>(e),slot,&s,&q);
    else CyclesDemoEconPlanV1(h,reinterpret_cast<uintptr_t>(e),slot,model,&s,&q);
    if(q.action){uintptr_t owned=0;
        const bool ok=write(e,q,owned);CyclesDemoEconCommitV1(h,reinterpret_cast<uintptr_t>(e),&q,owned,ok);}
    publish(e,e,h);
}
static void view(CEntityInstance* e,unsigned h,uintptr_t ptr,CEntityInstance* weapon,size_t slot){
    using namespace demo_models;
    unsigned action=0;
    __try{
        const bool exists=stable(e),valid=exists&&stable(weapon);
        action=CyclesDemoEconViewV1(h,ptr,valid?weapon->GetHandle().ToInt():0,valid?slot:0,
            valid?path(weapon):nullptr,exists?path(e):nullptr,exists?read<int>(e,compMats):0,exists?read<int>(e,compReqs):0);
        if(!action){if(valid)publish(e,weapon,weapon->GetHandle().ToInt());return;}
        if(!exists){CyclesDemoEconViewCommitV1(h,ptr,action,true);return;}
        auto p=valid?reinterpret_cast<char*>(weapon)+attributes+item:nullptr;
        if(action==1&&(!p||!live_item(p))){CyclesDemoEconViewCommitV1(h,ptr,action,false);return;}
        void* model=nullptr;uint64_t mask=0;
        if(action==1&&!target(weapon,model,mask)){CyclesDemoEconViewCommitV1(h,ptr,action,false);return;}
        if(action==2)*reinterpret_cast<unsigned char*>(reinterpret_cast<char*>(e)+sceneFlags)&=~1u;
        if(read<int>(e,compMats)>0||read<int>(e,compReqs)>0)release(reinterpret_cast<char*>(e)+compOwner,true);
        if(p&&live_item(p))build_material(e,p,model,mask,true);
        CyclesDemoEconViewCommitV1(h,ptr,action,true);
        if(valid)publish(e,weapon,weapon->GetHandle().ToInt());
    }__except(EXCEPTION_EXECUTE_HANDLER){if(action)CyclesDemoEconViewCommitV1(h,ptr,action,false);}
}
static void restore(bool all){
    DemoModelKey keys[1024];auto n=CyclesDemoEconOwnedV1(keys,_countof(keys),all);
    for(size_t i=0;i<n;++i){auto k=keys[i];auto e=demo_models::checked(k.handle);
        if(e&&reinterpret_cast<uintptr_t>(e)==k.ptr&&demo_models::stable(e)){
            if(!demo_models::cosmetic_writable(e)){
                if(all){demo_glove_binding(k.handle,nullptr,nullptr);CyclesDemoEconForgetV1(k.handle,k.ptr);}
                continue;
            }
            DemoModelKey peer{};CEntityInstance* view=nullptr;
            if(CyclesDemoEconPeerV1(k.handle,&peer)){view=demo_models::checked(peer.handle);if(reinterpret_cast<uintptr_t>(view)!=peer.ptr)view=nullptr;}
            update(e,k.handle,0,nullptr,view);
        }
        else {demo_econ_binding(k.handle,nullptr);demo_glove_binding(k.handle,nullptr,nullptr);CyclesDemoEconForgetV1(k.handle,k.ptr);}
    }
    n=CyclesDemoEconViewsV1(keys,_countof(keys),all);
    for(size_t i=0;i<n;++i){auto k=keys[i];auto e=demo_models::checked(k.handle);
        if(e&&reinterpret_cast<uintptr_t>(e)==k.ptr&&demo_models::stable(e))
            view(e,k.handle,k.ptr,demo_models::checked(demo_models::read<unsigned>(e,demo_models::ownerHandle)),0);
        else view(nullptr,k.handle,k.ptr,nullptr,0);
    }
}
extern "C" void demo_glove_snapshot(unsigned h,char* out,size_t cap){
    using namespace demo_models;
    __try{
        auto e=checked(h);Snapshot s{};
        if(!e||!bind()||!sample(e,s)){strncpy_s(out,cap,"unavailable",_TRUNCATE);return;}
        auto data=read<CMaterial2***>(e,compMats+8);
        const char* names[4]={"","","",""};float value;memcpy(&value,&s.fields[2],4);
        for(int i=0;data&&i<s.mats&&i<4;++i)if(data[i]&&*data[i])names[i]=(*data[i])->GetName();
        snprintf(out,cap,"def=%u kit=%u seed=%u wear=%.4f mats=%d req=%d model=%s materials=%s|%s|%s|%s",s.fields[7],s.fields[0],s.fields[1],value,s.mats,s.requests,path(e),names[0],names[1],names[2],names[3]);
    }__except(EXCEPTION_EXECUTE_HANDLER){strncpy_s(out,cap,"unavailable",_TRUNCATE);}
}
}
