// Include after runtime_materials.inc. Only the sky descriptor may create a Scope.
namespace demo_sky {
static bool colour(void* layer){
    if(!layer)return false;
    __try{
        const char* text=static_cast<const char*>(layer)+0x4b8;
        char name[128]{};
        for(unsigned i=0;i<sizeof(name);++i){
            if(!text[i]){
                if(!i)return false;
                for(auto skip:{"depth","shadow","csm","prepass","velocity","motion","occlusion","cubemap","reflect","viewmodel"})
                    if(strstr(name,skip))return false;
                return true;
            }
            if(text[i]<32||text[i]>126)return false;
            name[i]=char(tolower(text[i]));
        }
    }__except(EXCEPTION_EXECUTE_HANDLER){}
    return false;
}
extern "C" unsigned CyclesDemoSkyFrameV1(bool,int,bool);
extern "C" const char* CyclesDemoSkyResourceV1(unsigned);
extern "C" bool CyclesDemoSkyApplyV1(unsigned,float*,float*);

static std::recursive_mutex gate;
static CMaterial2** binding=nullptr;
static unsigned current=~0u;

static void release_binding(){
    auto old=binding;
    binding=nullptr;
    __try{if(old)lease(old,-1);}__except(EXCEPTION_EXECUTE_HANDLER){}
}
static CMaterial2** acquire(const char* path){
    __try{
        auto h=g_pCResourceSystem?g_pCResourceSystem->PreCache(path):nullptr;
        auto name=h&&*h?(*h)->GetName():nullptr;
        if(!name||_stricmp(name,path))return nullptr;
        lease(h,1);
        return h;
    }__except(EXCEPTION_EXECUTE_HANDLER){return nullptr;}
}
static void refresh(bool demo,int tick,bool seek){
    std::lock_guard lock(gate);
    auto next=CyclesDemoSkyFrameV1(demo&&!stopping,tick,seek);
    if(current!=next){
        release_binding();
        current=next;
    }
    if(!binding&&current!=~0u&&current!=0){
        if(auto path=CyclesDemoSkyResourceV1(current))binding=acquire(path);
    }
}
static void reset(){refresh(false,-1,true);}

struct Saved {
    void** material;
    void* original;
    float* matrix;
    float* color;
    float basis[12],rgb[3];
    bool written;

    void restore(){
        if(!written)return;
        written=false;
        __try{*material=original;}__except(EXCEPTION_EXECUTE_HANDLER){}
        __try{memcpy(matrix,basis,sizeof basis);}__except(EXCEPTION_EXECUTE_HANDLER){}
        __try{memcpy(color,rgb,sizeof rgb);}__except(EXCEPTION_EXECUTE_HANDLER){}
    }
    void apply(const void* meshes,int count){
        __try{
            // SourceMVM's sky descriptor consumes the last mesh in the batch.
            auto obj=static_cast<unsigned char*>(static_cast<const SceneData*>(meshes)[count-1].object);
            if(!obj|| (binding&&!*binding))return;
            material=reinterpret_cast<void**>(obj+0xd0);
            original=*material;
            matrix=reinterpret_cast<float*>(obj+0x30);
            color=reinterpret_cast<float*>(obj+0xe8);
            memcpy(basis,matrix,sizeof basis);
            memcpy(rgb,color,sizeof rgb);
            float edited[12],tint[3];
            memcpy(edited,basis,sizeof basis);
            memcpy(tint,rgb,sizeof rgb);
            if(!CyclesDemoSkyApplyV1(current,edited,tint))return;
            written=true;
            if(binding)*material=binding;
            memcpy(matrix,edited,sizeof edited);
            memcpy(color,tint,sizeof tint);
        }__except(EXCEPTION_EXECUTE_HANDLER){restore();}
    }
};

class Scope {
    std::unique_lock<std::recursive_mutex> lock{gate};
    Saved saved{};
public:
    Scope(const void* meshes,int count){
        if(!stopping&&current!=~0u&&(!current||binding)&&meshes&&count>0&&count<=4096)
            saved.apply(meshes,count);
        if(!saved.written)lock.unlock();
    }
    void restore(){
        saved.restore();
        if(lock.owns_lock())lock.unlock();
    }
    ~Scope(){restore();}
};
}
