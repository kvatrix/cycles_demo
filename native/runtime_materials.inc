// Resource references are owned by the native bridge; selection stays in Rust.
#include "material_paths.inc"
std::shared_mutex materialsGate;
CMaterial2** materials[_countof(material_paths)]{};
// Native resource ownership only; Rust decides whether an item is painted.
std::vector<std::pair<unsigned,CMaterial2**>> econBindings;
struct GloveBinding{unsigned handle;CMaterial2** pair[2];};
std::vector<GloveBinding> gloveBindings;
unsigned materialRevision=0;
bool retryMaterials=false;
unsigned char gloveReady[BLADE_BASE-MATERIAL_BASE]{};
extern "C" bool CyclesDemoBladeNeededV1(size_t);
extern "C" size_t CyclesDemoBladeMaterialV1(unsigned,size_t);
extern "C" unsigned CyclesDemoEconDrawV1(unsigned,unsigned,const char*);
std::atomic<unsigned> sceneCalls{0},styleCalls{0},materialMatches{0};
void lease(CMaterial2** p,int d){if(p)InterlockedExchangeAdd(reinterpret_cast<volatile LONG*>(reinterpret_cast<char*>(p)+0x20),d);}
extern "C" bool demo_glove_binding(unsigned h,void* left,void* right){
    auto a=static_cast<CMaterial2**>(left),b=static_cast<CMaterial2**>(right);
    if(bool(a)!=bool(b))return false;
    if(a&&b&&(!*a||!*b||!(*a)->GetName()||!(*b)->GetName()||!strstr((*a)->GetName(),"compmat_")||!strstr((*b)->GetName(),"compmat_")))return false;
    std::unique_lock l(materialsGate);
    auto it=std::find_if(gloveBindings.begin(),gloveBindings.end(),[h](auto& v){return v.handle==h;});
    if(it!=gloveBindings.end()){
        if(it->pair[0]==a&&it->pair[1]==b)return true;
        lease(a,1);lease(b,1);lease(it->pair[0],-1);lease(it->pair[1],-1);
        if(a&&b){it->pair[0]=a;it->pair[1]=b;}else gloveBindings.erase(it);
    }else if(a&&b){lease(a,1);lease(b,1);gloveBindings.push_back({h,{a,b}});}
    return true;
}
extern "C" void demo_econ_binding(unsigned h,void* value){
    auto p=static_cast<CMaterial2**>(value);
    if(p){auto name=*p?(*p)->GetName():nullptr;if(!name||!strstr(name,"compmat_"))p=nullptr;}
    std::unique_lock l(materialsGate);
    auto it=std::find_if(econBindings.begin(),econBindings.end(),[h](auto& v){return v.first==h;});
    if(it!=econBindings.end()){
        if(it->second==p)return;
        lease(p,1);lease(it->second,-1);
        if(p)it->second=p;else econBindings.erase(it);
    }else if(p){lease(p,1);econBindings.emplace_back(h,p);}
}
void materials_reset(){
    std::unique_lock l(materialsGate);
    for(auto& p:materials){lease(p,-1);p=nullptr;}
    for(auto& v:econBindings)lease(v.second,-1);econBindings.clear();
    for(auto& v:gloveBindings)for(auto p:v.pair)lease(p,-1);gloveBindings.clear();
    materialRevision=0;retryMaterials=false;memset(gloveReady,0,sizeof gloveReady);
}
void materials_refresh(bool stepped){
    static unsigned char finishes[MATERIAL_BASE]{};
    auto revision=CyclesDemoStyleRevisionV2(materialRevision,finishes,sizeof finishes);
    if(revision==materialRevision&&!retryMaterials){
        if(revision)CyclesDemoGloveCommitV1(gloveReady,sizeof gloveReady,stepped);
        return;
    }
    CMaterial2** loaded[_countof(material_paths)]{};
    bool pending=false;
    for(unsigned i=0;i<_countof(material_paths);++i){
        bool wanted=i<MATERIAL_BASE?finishes[i]!=0:i<BLADE_BASE?CyclesDemoGloveDrawNeededV1(i-MATERIAL_BASE):CyclesDemoBladeNeededV1(i-BLADE_BASE);
        if(revision&&wanted&&g_pCResourceSystem){
            loaded[i]=materials[i]?materials[i]:g_pCResourceSystem->PreCache(material_paths[i]);
            if(i>=MATERIAL_BASE){
                auto name=loaded[i]&&*loaded[i]?(*loaded[i])->GetName():nullptr;
                if(!name||_stricmp(name,material_paths[i])){loaded[i]=nullptr;pending=true;}
            }
            if(loaded[i]!=materials[i])lease(loaded[i],1);
        }
    }
    std::unique_lock l(materialsGate);
    for(unsigned i=0;i<_countof(material_paths);++i){
        if(materials[i]!=loaded[i]){lease(materials[i],-1);materials[i]=loaded[i];}
        if(i>=MATERIAL_BASE&&i<BLADE_BASE)gloveReady[i-MATERIAL_BASE]=loaded[i]!=nullptr;
    }
    materialRevision=revision;retryMaterials=pending;
    if(revision)CyclesDemoGloveCommitV1(gloveReady,sizeof gloveReady,stepped);
}
CMaterial2* ready_material(size_t id){
    CMaterial2** b=nullptr;const char* path=nullptr;
    if(id&&id<=_countof(materials)){b=materials[id-1];path=material_paths[id-1];}
    auto m=b?*b:nullptr;auto name=m?m->GetName():nullptr;return name&&path&&!_stricmp(name,path)?m:nullptr;
}
bool material_edit(SceneData& data){
    ++sceneCalls;
    {std::shared_lock l(materialsGate);if(!materialRevision)return false;}
    auto name=data.material->GetName();if(!name)return false;
    if(!_stricmp(name,"materials/effects/clear_model.vmat")){
        const auto h=data.object?field<unsigned>(data.object,0xc0):0;
        auto id=CyclesDemoBladeMaterialV1(h,BLADE_BASE);
        std::shared_lock l(materialsGate);
        auto mat=ready_material(id);if(!mat)return false;
        auto native=std::find_if(econBindings.begin(),econBindings.end(),[h](auto& v){return v.first==h;});
        if(native!=econBindings.end()&&*native->second)mat=*native->second;
        data.material=mat;++materialMatches;return true;
    }
    unsigned owner=0,root=0,handle=0;
    bool player=strstr(name,"weapons/")||strstr(name,"characters/")||strstr(name,"agents/")||strstr(name,"compmat_");
    if(data.object){
        handle=field<unsigned>(data.object,0xc0);
        auto e=demo_models::checked(handle);
        if(e){root=e->GetRootHandle().ToInt();owner=CyclesDemoOwnerV1(handle,root);}
    }
    auto style=CyclesDemoMaterialV2(name,player,owner);
    const auto painted=CyclesDemoEconDrawV1(handle,root,name);
    if(style)++styleCalls;
    if(style&(1ull<<32))data.color=(data.color&0xff000000)|(style&0xffffff);
    auto id=unsigned(style>>40);
    std::shared_lock l(materialsGate);
    if(painted){
        auto it=std::find_if(econBindings.begin(),econBindings.end(),[painted](auto& v){return v.first==painted;});
        if(it!=econBindings.end()&&*it->second){data.material=*it->second;++materialMatches;return true;}
    }
    if(id&&strstr(name,"/arms/glove_")){
        auto it=std::find_if(gloveBindings.begin(),gloveBindings.end(),[root](auto& v){return v.handle==root;});
        if(it==gloveBindings.end())it=std::find_if(gloveBindings.begin(),gloveBindings.end(),[owner](auto& v){return owner&&CyclesDemoOwnerV1(v.handle,v.handle)==int(owner);});
        if(it!=gloveBindings.end()){
            const int hand=strstr(name,"_right")?1:0;auto mat=it->pair[hand]?*it->pair[hand]:nullptr;
            if(mat){data.material=mat;++materialMatches;return true;}
        }
    }
    if(auto mat=ready_material(id)){data.material=mat;++materialMatches;}
    return style!=0;
}
