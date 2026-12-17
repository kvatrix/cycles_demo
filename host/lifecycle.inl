// The adapter owns one loader reference, including a DLL injected by HLAE.
// New calls are gated while outstanding frame/input callbacks finish.
namespace cycles_demo_host {
inline SRWLOCK lifeLock=SRWLOCK_INIT;
inline HMODULE owned=nullptr;
inline unsigned calls=0;
inline bool draining=false;
inline bool detached=false;
inline HMODULE enter(){
    AcquireSRWLockExclusive(&lifeLock);
    if(!owned&&!draining&&!detached){
        HMODULE candidate=GetModuleHandleW(L"cycles_demo.dll");
        if(candidate&&GetProcAddress(candidate,"CyclesDemoVersion")&&GetProcAddress(candidate,"CyclesDemoFrameV1"))
            owned=candidate;
    }
    HMODULE h=draining?nullptr:owned;if(h)++calls;
    ReleaseSRWLockExclusive(&lifeLock);return h;
}
inline void leave(){
    AcquireSRWLockExclusive(&lifeLock);--calls;ReleaseSRWLockExclusive(&lifeLock);
}
inline bool load(const wchar_t* path){
    AcquireSRWLockExclusive(&lifeLock);
    if(!owned)owned=LoadLibraryW(path);
    if(owned)detached=false;
    bool ok=owned&&!draining;ReleaseSRWLockExclusive(&lifeLock);return ok;
}
}
