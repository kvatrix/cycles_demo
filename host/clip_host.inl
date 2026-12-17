// Same-type, compile-time catalog pairs: viewmodel clips or glove materials.
// The original and replacement resources stay referenced until restoration.
namespace cycles_clip {
using Binding=CMaterial2**;
struct Pair {
    Binding stock,addon;
    CMaterial2 *original,*replacement;
    const char *a,*b;
};
static std::vector<Pair> active;
static int current=-1;
static void retain(Binding p,int d){
    InterlockedExchangeAdd(reinterpret_cast<volatile LONG*>(reinterpret_cast<char*>(p)+0x20),d);
}
static void restore(){
    for(auto it=active.rbegin();it!=active.rend();++it){
        InterlockedCompareExchangePointer(reinterpret_cast<void* volatile*>(it->stock),it->original,it->replacement);
        retain(it->addon,-1);retain(it->stock,-1);
    }
    active.clear();current=-1;
}
static void update(){
    cine_host::module m;
    auto selection=m.find<int(*)()>("CyclesDemoClipSetV1");
    int next=selection?selection():0;
    if(next>0&&!g_pCResourceSystem){if(current!=-1)restore();return;}
    const bool begin=current!=next;
    if(begin){
        auto keep=m.find<bool(*)(int,const char*,const char*)>("CyclesDemoClipKeepV1");
        for(auto it=active.begin();it!=active.end();){
            if(keep&&keep(next,it->a,it->b)){++it;continue;}
            InterlockedCompareExchangePointer(reinterpret_cast<void* volatile*>(it->stock),it->original,it->replacement);
            retain(it->addon,-1);retain(it->stock,-1);it=active.erase(it);
        }
        current=next;
    }
    else if(!next)return;
    auto pair=m.find<bool(*)(int,unsigned,const char**,const char**)>("CyclesDemoClipPairV1");
    auto batch=m.find<size_t(*)(int,bool,unsigned*,size_t)>("CyclesDemoClipBatchV1");
    auto later=m.find<void(*)(int,unsigned)>("CyclesDemoClipLaterV1");
    if(pair&&batch&&later&&next>0&&g_pCResourceSystem){
        unsigned rows[8];size_t count=batch(next,begin,rows,_countof(rows));
        if(!count&&!begin)return;
        for(size_t j=0;j<count;++j){
            auto i=rows[j];const char *a=nullptr,*b=nullptr;if(!pair(next,i,&a,&b))continue;
            if(std::any_of(active.begin(),active.end(),[a,b](auto& p){return !strcmp(p.a,a)&&!strcmp(p.b,b);}))continue;
            Binding stock=g_pCResourceSystem->PreCache(a);
            if(!stock||!*stock){later(next,i);continue;}retain(stock,1);
            Binding addon=g_pCResourceSystem->PreCache(b);
            if(!addon||!*addon){retain(stock,-1);later(next,i);continue;}
            if(stock==addon){retain(stock,-1);continue;}
            if(*stock==*addon){retain(stock,-1);later(next,i);continue;}
            retain(addon,1);
            Pair item{stock,addon,*stock,*addon,a,b};
            if(InterlockedCompareExchangePointer(reinterpret_cast<void* volatile*>(stock),item.replacement,item.original)!=item.original){
                retain(addon,-1);retain(stock,-1);later(next,i);continue;
            }
            active.push_back(item);
        }
    }
    if(auto report=m.find<void(*)(unsigned)>("CyclesDemoClipCountV1"))report(unsigned(active.size()));
}
}
