// Same directional-light draw ABI as Cycles SceneMods. Only the duration of
// the engine call is modified, so disabling and unloading leave no light state.
namespace demo_sun {
using Draw=void(__fastcall*)(void*,uint8_t*,uint8_t**,void*,void*,void*);
using Opts=unsigned(*)(const float*,float*,float*);
static Draw original=nullptr;
static SRWLOCK gate=SRWLOCK_INIT;
struct Patch {float* color=nullptr;float* dir=nullptr;float oldColor[3]{},oldDir[3]{};unsigned mask=0;};
static void apply(Patch& p,Opts f,uint8_t* light,uint8_t** ref){
    __try {
        p.color=reinterpret_cast<float*>(light+0xe4);
        auto obj=ref&&*ref?*reinterpret_cast<uint8_t**>(*ref+0x28):nullptr;
        p.dir=obj?reinterpret_cast<float*>(obj+0x184):nullptr;
        if(p.dir)memcpy(p.oldDir,p.dir,sizeof(p.oldDir));
        float color[3]{},dir[3]{};
        const auto mask=f(p.oldDir,color,dir);
        if(mask&1){memcpy(p.oldColor,p.color,sizeof(p.oldColor));p.mask|=1;memcpy(p.color,color,sizeof(color));}
        if((mask&2)&&p.dir){p.mask|=2;memcpy(p.dir,dir,sizeof(dir));}
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
static void restore(const Patch& p){
    __try{
        if(p.mask&2)memcpy(p.dir,p.oldDir,sizeof(p.oldDir));
        if(p.mask&1)memcpy(p.color,p.oldColor,sizeof(p.oldColor));
    }__except(EXCEPTION_EXECUTE_HANDLER){}
}
static void __fastcall draw(void* a,uint8_t* light,uint8_t** ref,void* b,void* c,void* d){
    cine_host::module editor;
    auto f=editor.find<Opts>("CyclesDemoSunV1");
    if(!f||!light||!TryAcquireSRWLockExclusive(&gate)){original(a,light,ref,b,c,d);return;}
    Patch patch;apply(patch,f,light,ref);
    original(a,light,ref,b,c,d);
    restore(patch);
    ReleaseSRWLockExclusive(&gate);
}
static void install(HMODULE module){
    original=reinterpret_cast<Draw>(getAddress(module,"48 89 54 24 ?? 55 57 41 56 48 83 EC 50 48 8B 05"));
    if(!original)return;
    if(DetourTransactionBegin()!=NO_ERROR)return;
    DetourUpdateThread(GetCurrentThread());
    if(DetourAttach(reinterpret_cast<PVOID*>(&original),draw)!=NO_ERROR){DetourTransactionAbort();return;}
    DetourTransactionCommit();
}
}
