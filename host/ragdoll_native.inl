// Rendering-only native ABI imported by assets_tools/import_ragdoll_bridge.py.
namespace demo_rag_native {
struct Vector{float x,y,z;Vector operator+(Vector a)const{return{x+a.x,y+a.y,z+a.z};}Vector operator-(Vector a)const{return{x-a.x,y-a.y,z-a.z};}Vector operator*(float a)const{return{x*a,y*a,z*a};}};
    struct KvKey { uint32_t hash; int32_t unused; const char* name; };

    using SpawnGroupFn  = uint32_t(__fastcall*)(void* entsys);                                        // the current spawn group
    using SpawnCtxFn    = const void*(__fastcall*)(void* entsys);                                     // 0x30 bytes of spawn context
    using KvCtorFn      = void*(__fastcall*)(void* mem, void* allocator, uint8_t type);              // CEntityKeyValues(mem, entsys+0xD50, 3)
    using KvFindFn      = void*(__fastcall*)(void* kv, const KvKey* key);                            // the key's value slot (made if missing)
    using KvSetStrFn    = void(__fastcall*)(void* kv, void* slot, const char* value);
    using KvSetVecFn    = void(__fastcall*)(void* kv, const KvKey* key, const float* vec3);
    using FindClassFn   = void*(__fastcall*)(void* entsys, const char* classname, void** nameOut);
    using CreateFn      = void*(__fastcall*)(void* entsys, uint32_t group, void* cls, const char* name, int, int index, int serial, bool);
    using SpawnFn       = void(__fastcall*)(void* entsys, void* entity, void* kv);
    using ActivateFn    = void(__fastcall*)(void* entsys);
    using RemoveFn      = void(__fastcall*)(void* entity);                                           // UTIL_Remove
    using SetOriginFn   = void(__fastcall*)(void* sceneNode, const float* origin);                   // CGameSceneNode::SetAbsOrigin
    using PrecacheFn    = void(__fastcall*)(void* mgr, uint32_t group, int count, void* items, const void* ctx);   // manager vfunc 0x118

    SpawnGroupFn fSpawnGroup = nullptr;
    SpawnCtxFn   fSpawnCtx = nullptr;
    KvCtorFn     fKvCtor = nullptr;
    KvFindFn     fKvFind = nullptr;
    KvSetStrFn   fKvSetStr = nullptr;
    KvSetVecFn   fKvSetVec = nullptr;
    FindClassFn  fFindClass = nullptr;
    CreateFn     fCreate = nullptr;
    SpawnFn      fSpawn = nullptr;
    ActivateFn   fActivate = nullptr;
    RemoveFn     fRemove = nullptr;
    SetOriginFn  fSetOrigin = nullptr;
    void**       g_mgrSlot = nullptr;       // the resource manager global ([client+0x2714A88] on 10.08)
    void*        g_memAlloc = nullptr;      // tier0 g_pMemAlloc (IMemAlloc*)
    int          g_found = 0;
    constexpr int FN_COUNT = 14;

    uint32_t TokenHash(const char* s)
    {
        uint8_t buf[64];
        int len = 0;
        for (; s[len] && len < 64; ++len)
            buf[len] = static_cast<uint8_t>(s[len] >= 'A' && s[len] <= 'Z' ? s[len] + 32 : s[len]);
        const uint32_t m = 0x5BD1E995;
        uint32_t h = 0x31415926u ^ static_cast<uint32_t>(len);
        int i = 0, rest = len;
        for (; rest >= 4; i += 4, rest -= 4)
        {
            uint32_t k;
            std::memcpy(&k, buf + i, 4);
            k *= m; k ^= k >> 24; k *= m;
            h *= m; h ^= k;
        }
        switch (rest)
        {
        case 3: h ^= static_cast<uint32_t>(buf[i + 2]) << 16; [[fallthrough]];
        case 2: h ^= static_cast<uint32_t>(buf[i + 1]) << 8; [[fallthrough]];
        case 1: h ^= buf[i]; h *= m;
        }
        h ^= h >> 13; h *= m; h ^= h >> 15;
        return h;
    }


    void* EntSys(){return g_pEntityList?*g_pEntityList:nullptr;}
    void* Alloc(size_t size)
    {
        using AllocFn = void*(__fastcall*)(void* self, size_t size);
        return g_memAlloc ? (*reinterpret_cast<AllocFn**>(g_memAlloc))[1](g_memAlloc, size) : nullptr;
    }

    void SetStr(void* kv, const char* key, const char* value)
    {
        const KvKey k{ TokenHash(key), -1, key };
        if (void* slot = fKvFind(kv, &k))
            fKvSetStr(kv, slot, value);
    }

    void SetVec(void* kv, const char* key, const float* v)
    {
        const KvKey k{ TokenHash(key), -1, key };
        fKvSetVec(kv, &k, v);
    }

    // the preview scene's sequence: key values, class, create, precache, spawn, activate

    void* SpawnPropRaw(const char* model, const float* origin, const char* targetName, bool shadows,
                       const char* classname,
                       void (*initialize)(uintptr_t, const void*) = nullptr, const void* data = nullptr)
    {

        void* es = EntSys();
        if (!es) return nullptr;
        const uint32_t group = fSpawnGroup(es);
        alignas(16) uint8_t ctx[0x30];
        std::memcpy(ctx, fSpawnCtx(es), sizeof(ctx));

        void* mem = Alloc(0x38);
        if (!mem) return nullptr;
        void* kv = fKvCtor(mem, static_cast<uint8_t*>(es) + 0xD50, 3);
        ++*reinterpret_cast<int16_t*>(static_cast<uint8_t*>(kv) + 0x20);          // its reference, as the spawner takes it

        SetStr(kv, "classname", classname);
        if (model && *model) SetStr(kv, "model", model);
        SetStr(kv, "solid", "0");
        SetStr(kv, "disableshadows", shadows ? "0" : "1");
        SetStr(kv, "targetname", targetName);              // found again after an unload / re-inject (orphans)
        SetVec(kv, "origin", origin);

        void* nameOut = nullptr;
        void* cls = fFindClass(es, classname, &nameOut);
        if (!cls) return nullptr;

        void* ent = fCreate(es, group, cls, nameOut ? static_cast<const char*>(nameOut) : "", 0, -1, -1, false);
        if (!ent) return nullptr;
        if (initialize) initialize(reinterpret_cast<uintptr_t>(ent), data);

        void* identity = *reinterpret_cast<void**>(static_cast<uint8_t*>(ent) + 0x10);
        struct { void* identity; void* kv; int32_t a; int32_t b; } item{ identity, kv, -1, 0x1FFFF };
        void* mgr = g_mgrSlot ? *g_mgrSlot : nullptr;
        if (mgr)
            (*reinterpret_cast<PrecacheFn**>(mgr))[0x118 / 8](mgr, group, 1, &item, ctx);

        if (!((*reinterpret_cast<const uint32_t*>(static_cast<uint8_t*>(identity) + 0x30) >> 9) & 1))
        {
            fSpawn(es, ent, kv);

            fActivate(es);
        }

        return ent;
    }

    bool init(){auto scan=[](const char* s){return getAddress(GetModuleHandleW(L"client.dll"),s);};
    fSpawnGroup = reinterpret_cast<SpawnGroupFn>(scan("8B 81 ?? ?? ?? ?? C3 CC CC CC CC CC CC CC CC CC 40 53 55"));
    fSpawnCtx   = reinterpret_cast<SpawnCtxFn>(scan("83 B9 ?? ?? ?? ?? 01 48 8D 81 ?? ?? ?? ??"));
    fKvCtor     = reinterpret_cast<KvCtorFn>(scan("48 89 5C 24 08 57 48 83 EC 20 33 FF 48 8B D9 48 89 79 28"));
    fKvFind     = reinterpret_cast<KvFindFn>(scan("48 83 EC 38 8B 02 45 33 C0"));
    fKvSetStr   = reinterpret_cast<KvSetStrFn>(scan("48 89 5C 24 10 48 89 6C 24 18 56 48 83 EC 20 48 83 39 00"));
    fKvSetVec   = reinterpret_cast<KvSetVecFn>(scan("40 53 48 83 EC 40 8B 02 49 8B D8 89 44 24 30 8B 42 04"));
    fFindClass  = reinterpret_cast<FindClassFn>(scan("48 89 5C 24 08 48 89 74 24 18 48 89 54 24 10"));
    fCreate     = reinterpret_cast<CreateFn>(scan("48 89 5C 24 08 48 89 6C 24 10 56 57 41 56 48 83 EC 40 4D 8B F1"));
    fSpawn      = reinterpret_cast<SpawnFn>(scan("48 8B 52 10 E9 ?? ?? ?? ?? CC"));
    fActivate   = reinterpret_cast<ActivateFn>(scan("48 89 5C 24 08 57 48 81 EC 00 01 00 00 FF 81 ?? ?? ?? ??"));
    fRemove     = reinterpret_cast<RemoveFn>(scan("48 83 EC 28 48 85 C9 0F 84 ?? ?? ?? ?? 48 8B 51 10"));
    fSetOrigin  = reinterpret_cast<SetOriginFn>(scan("48 89 5C 24 18 57 48 81 EC 10 01 00 00 8B 02 48 8B FA 25 00 00 80 7F"));
    g_mgrSlot = reinterpret_cast<void**>(getGlobal(GetModuleHandleW(L"client.dll"),"48 8B 0D ?? ?? ?? ?? 48 8D 55 ?? 44 89 ?? 24 ?? 4C 8D 4C 24 ?? C7 44 24 ?? FF FF 01 00"));
    if (HMODULE tier0 = GetModuleHandleA("tier0.dll"))
        if (void** p = reinterpret_cast<void**>(GetProcAddress(tier0, "g_pMemAlloc")))
            g_memAlloc = *p;
    const void* all[FN_COUNT] = { fSpawnGroup, fSpawnCtx, fKvCtor, fKvFind, fKvSetStr, fKvSetVec, fFindClass, fCreate,
                                  fSpawn, fActivate, fRemove, fSetOrigin, g_mgrSlot, g_memAlloc };
    g_found = 0;
    for (const void* p : all) g_found += p != nullptr;
return g_found==FN_COUNT;}

namespace Trace
{
    // mask used by the game's TraceHull script helper (solid world + player clips)
    constexpr uint64_t MASK_PLAYER_SOLID = 0x80001;

    struct Result
    {
        bool      hit = false;
        bool      startSolid = false;
        float     fraction = 1.f;
        Vector    end;               // start + (end - start) * fraction
        Vector    normal;
        uintptr_t entity = 0;
        // v147 (the mesh TB): CGameTrace +0x18 / +0x20 (the body / shape pointers), +0xB0 the triangle of the hit mesh
        uintptr_t body = 0, shape = 0;
        int       triangle = -1;
    };

    bool Init();      // resolves signatures, call once from Hooks::Setup
    // Optional caller-owned CGameTrace snapshot. No shared "last trace" state or TLS.
    struct RawResult { alignas(16) uint8_t bytes[0x100] = {}; };
    bool Ready();
    int  Faults();
    const char* Status();   // for the debug overlay

    // Sweeps an axis-aligned box (mins/maxs relative to the position) from start to end.
    // skipEntity: entity to ignore (the local pawn), may be 0.
    // usePlayerMovement: build the filter with the game's player-movement filter builder
    // (mask = the pawn's m_nInteractsWith, collision group 11), i.e. collide exactly like movement does
    bool Hull(const Vector& start, const Vector& end, const Vector& mins, const Vector& maxs,
              uintptr_t skipEntity, uint64_t mask, Result& out, bool usePlayerMovement = false,
              int group = 11, RawResult* raw = nullptr); // movement group: 11 player movement, 8 player
}

namespace
{
    // bool TraceShape(CGamePhysicsQueryInterface*, Ray_t*, Vector* start, Vector* end, CTraceFilter*, CGameTrace*)
    using TraceShapeFn     = bool(__fastcall*)(void* mgr, void* ray, const Vector* start, const Vector* end, void* filter, void* trace);
    using InitGameTraceFn  = void(__fastcall*)(void* trace);
    using GetHandleFn      = uint32_t(__fastcall*)(uintptr_t entity);
    using GetHierarchyFn   = uint16_t(__fastcall*)(uintptr_t entity);

    TraceShapeFn    g_traceShape = nullptr;
    InitGameTraceFn g_initTrace = nullptr;
    GetHandleFn     g_getHandle = nullptr;
    GetHierarchyFn  g_getHierarchy = nullptr;
    uintptr_t*      g_managerPtr = nullptr;   // global holding the query interface pointer
    void*           g_filterVtable = nullptr;

    using MovementFilterFn = void*(__fastcall*)(void* filter, uintptr_t pawn, uint64_t mask, int group);
    MovementFilterFn g_movementFilter = nullptr;

    // ---- Ray_t (0x30): [0x00] mins / start offset, [0x0C] maxs / radius, [0x28] type (0 line, 2 hull)
    struct alignas(16) RayBuf    { uint8_t b[0x30]; };
    // ---- CTraceFilter (script helper layout), padded
    struct alignas(16) FilterBuf { uint8_t b[0x50]; };
    // ---- CGameTrace, padded (fields used up to 0xBB)
    struct alignas(16) TraceBuf  { uint8_t b[0x100]; };

    // A bad trace must never take the tick down with it: every call into the game is guarded.
    // Records 29.09 (server): the old rule switched traces off for good after 5 faults in a session
    // (a map change / reconnect is enough) - prediction path went yellow (flat), pixelsurf align,
    // edgebug and edgejump lost their traces. Now a burst of faults only pauses traces for a moment.
    constexpr int   BURST_FAULTS = 5;         // faults ...
    constexpr DWORD BURST_MS = 1000;          // ... within this time
    constexpr DWORD PAUSE_MS = 1500;          // pause traces this long, then try again
    int   g_faults = 0;                       // total (debug)
    int   g_burst = 0;
    DWORD g_burstStart = 0;
    DWORD g_pausedUntil = 0;
    bool  g_disabled = false;                 // paused right now
    int   g_pauses = 0;
    char  g_lastFault[48] = "";
    char  g_status[128] = "";

    int OnFault(const char* stage, DWORD code)
    {
        ++g_faults;
        const DWORD now = GetTickCount();
        if (now - g_burstStart > BURST_MS) { g_burstStart = now; g_burst = 0; }
        if (++g_burst >= BURST_FAULTS)
        {
            g_disabled = true;
            g_pausedUntil = now + PAUSE_MS;
            g_burst = 0;
            ++g_pauses;
        }
        _snprintf_s(g_lastFault, sizeof(g_lastFault), _TRUNCATE, "%s 0x%08X", stage, static_cast<unsigned>(code));
        return EXCEPTION_EXECUTE_HANDLER;
    }

    bool Paused()
    {
        if (g_disabled && static_cast<int>(GetTickCount() - g_pausedUntil) >= 0)
            g_disabled = false;
        return g_disabled;
    }

    bool Sane(const Vector& v, float lim)
    {
        return std::isfinite(v.x) && std::isfinite(v.y) && std::isfinite(v.z) &&
               std::fabs(v.x) < lim && std::fabs(v.y) < lim && std::fabs(v.z) < lim;
    }

    bool GuardedTrace(void* mgr, void* ray, Vector* s, Vector* e, void* filter, void* trace,
                      uintptr_t skip, uint32_t* handleOut, uint16_t* hierOut, bool fillFilter,
                      uint64_t movementMask = 0, int group = 11)
    {
        __try
        {
            if (movementMask)
            {
                g_movementFilter(filter, skip, movementMask, group);
                return true;
            }
            if (fillFilter)
            {
                *handleOut = skip ? g_getHandle(skip) : 0xFFFFFFFF;
                *hierOut   = skip ? g_getHierarchy(skip) : 0;
                return true;
            }
            g_initTrace(trace);
            g_traceShape(mgr, ray, s, e, filter, trace);
            return true;
        }
        __except (OnFault(movementMask ? "filter" : fillFilter ? "handle" : "trace", GetExceptionCode()))
        {
            return false;
        }
    }

    template <typename T> T& At(void* base, size_t off) { return *reinterpret_cast<T*>(static_cast<uint8_t*>(base) + off); }

    uintptr_t Rip(uintptr_t insn, int dispOffset, int insnLen)
    {
        return insn + insnLen + *reinterpret_cast<int32_t*>(insn + dispOffset);
    }
}

bool Trace::Init()
{
    g_traceShape   = reinterpret_cast<TraceShapeFn>(getAddress(GetModuleHandleW(L"client.dll"), "48 89 54 24 10 48 89 4C 24 08 55 53 56 57 41 54 41 56 41 57 48 8D AC 24 F0 DB FF FF"));
    g_initTrace    = reinterpret_cast<InitGameTraceFn>(getAddress(GetModuleHandleW(L"client.dll"), "40 55 41 55 41 57 48 83 EC 30 4C 8B 3D ?? ?? ?? ??"));
    g_getHandle    = reinterpret_cast<GetHandleFn>(getAddress(GetModuleHandleW(L"client.dll"), "48 85 C9 74 32 48 8B 49 10 48 85 C9 74 29 44 8B 41 10 BA FF 7F 00 00"));
    g_getHierarchy = reinterpret_cast<GetHierarchyFn>(getAddress(GetModuleHandleW(L"client.dll"), "40 53 48 83 EC 20 48 8B D9 48 85 C9 74 23 66 90"));

    if (const uintptr_t m = getAddress(GetModuleHandleW(L"client.dll"), "4C 8B 35 ?? ?? ?? ?? 24 C9 0C 49 66 0F 7F 45 A0"))
        g_managerPtr = reinterpret_cast<uintptr_t*>(Rip(m, 3, 7));
    if (const uintptr_t v = getAddress(GetModuleHandleW(L"client.dll"), "48 8D 05 ?? ?? ?? ?? 89 7D B4 48 89 45 90"))
        g_filterVtable = reinterpret_cast<void*>(Rip(v, 3, 7));

    g_movementFilter = reinterpret_cast<MovementFilterFn>(getAddress(GetModuleHandleW(L"client.dll"), "48 89 5C 24 08 48 89 74 24 10 57 48 83 EC 20 0F B6 41 39 33 FF C7 41 34 FF FF 00 0F"));

    return Ready();
}

int Trace::Faults() { return g_faults; }

const char* Trace::Status()
{
    if (Paused())
    {
        _snprintf_s(g_status, sizeof(g_status), _TRUNCATE, "PAUSED (fault burst #%d, last: %s)", g_pauses, g_lastFault);
        return g_status;
    }
    if (g_faults && g_traceShape && g_managerPtr && *g_managerPtr)
    {
        _snprintf_s(g_status, sizeof(g_status), _TRUNCATE, "ok, recovered (pauses %d, last: %s)", g_pauses, g_lastFault);
        return g_status;
    }
    if (!g_traceShape || !g_initTrace || !g_getHandle || !g_getHierarchy) return "sig missing";
    if (!g_managerPtr || !g_filterVtable) return "global missing";
    if (!*g_managerPtr) return "no world";
    return g_movementFilter ? "ok (movement filter)" : "ok (script filter)";
}

bool Trace::Ready()
{
    return !Paused() && g_traceShape && g_initTrace && g_getHandle && g_getHierarchy && g_managerPtr && g_filterVtable;
}

bool Trace::Hull(const Vector& start, const Vector& end, const Vector& mins, const Vector& maxs,
                 uintptr_t skipEntity, uint64_t mask, Result& out, bool usePlayerMovement, int group, RawResult* raw)
{
    out = Result{};
    if (raw) *raw = RawResult{};
    if (!Ready())
        return false;
    // garbage in (NaN bone, uninitialised vector) faults inside the game's sweep: refused here
    if (!Sane(start, 65536.f) || !Sane(end, 65536.f) || !Sane(mins, 512.f) || !Sane(maxs, 512.f))
        return false;
    {
        const Vector d = end - start;
        if (d.x * d.x + d.y * d.y + d.z * d.z > 16384.f * 16384.f)
            return false;
    }

    void* mgr = reinterpret_cast<void*>(*g_managerPtr);
    if (!mgr)
        return false;

    // ---- ray (Ray_t::Init(mins, maxs))
    RayBuf ray{};
    const bool point = mins.x == maxs.x && mins.y == maxs.y && mins.z == maxs.z;
    At<Vector>(ray.b, 0x00) = mins;
    if (point)
    {
        At<float>(ray.b, 0x0C) = 0.f;
        ray.b[0x28] = 0;
    }
    else
    {
        At<Vector>(ray.b, 0x0C) = maxs;
        ray.b[0x28] = 2;
    }

    FilterBuf filter{};

    if (usePlayerMovement && g_movementFilter && skipEntity && mask)
    {
        // exactly the filter the game's movement code builds for the player
        if (!GuardedTrace(nullptr, nullptr, nullptr, nullptr, filter.b, nullptr, skipEntity, nullptr, nullptr, false, mask, group))
            return false;
    }
    else
    {
    // ---- filter (same fields as the game's TraceHull helper)
    At<void*>(filter.b, 0x00)    = g_filterVtable;
    At<uint64_t>(filter.b, 0x08) = mask;
    uint32_t skipHandle = 0xFFFFFFFF;
    uint16_t skipHierarchy = 0;
    if (!GuardedTrace(nullptr, nullptr, nullptr, nullptr, nullptr, nullptr, skipEntity, &skipHandle, &skipHierarchy, true))
        return false;
    At<uint32_t>(filter.b, 0x20) = skipHandle;
    At<uint32_t>(filter.b, 0x24) = 0xFFFFFFFF;
    At<uint32_t>(filter.b, 0x28) = 0xFFFFFFFF;
    At<uint32_t>(filter.b, 0x2C) = 0xFFFFFFFF;
    At<uint16_t>(filter.b, 0x30) = skipHierarchy;
    At<uint32_t>(filter.b, 0x32) = 0xFFFF0000;
    At<uint16_t>(filter.b, 0x36) = 0x0F00;
    filter.b[0x38] = 4;
    filter.b[0x39] = 0x49;
    filter.b[0x40] = 0;
    }

    // ---- result (pre-set fields, then the game's initializer)
    TraceBuf trace{};
    At<float>(trace.b, 0x3C)    = 1.f;
    At<uint64_t>(trace.b, 0x50) = 0;
    At<uint64_t>(trace.b, 0x58) = 0;
    At<uint64_t>(trace.b, 0x60) = 0;
    At<int32_t>(trace.b, 0x68)  = 0;
    At<int32_t>(trace.b, 0x6C)  = -1;
    At<int32_t>(trace.b, 0x70)  = 0;
    At<int32_t>(trace.b, 0x74)  = 0x7000000;
    At<int64_t>(trace.b, 0xB0)  = -1;
    Vector s = start, e = end;
    if (!GuardedTrace(mgr, ray.b, &s, &e, filter.b, trace.b, 0, nullptr, nullptr, false))
        return false;

    out.fraction   = At<float>(trace.b, 0xAC);
    out.startSolid = trace.b[0xBB] != 0;
    out.normal     = At<Vector>(trace.b, 0x90);
    out.entity     = At<uintptr_t>(trace.b, 0x08);
    out.body       = At<uintptr_t>(trace.b, 0x18);
    out.shape      = At<uintptr_t>(trace.b, 0x20);
    out.triangle   = At<int32_t>(trace.b, 0xB0);
    if (raw) std::memcpy(raw->bytes, trace.b, sizeof(raw->bytes));
    out.hit        = out.fraction < 1.f || out.startSolid;
    out.end        = start + (end - start) * out.fraction;
    return true;
}

}
