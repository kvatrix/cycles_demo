// Adapted from BotoxPost.cpp / vp_world_post.cpp.
// MIT License
//
// Copyright (c) 2026 koolaid
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

// Include after runtime.cpp's hook(). Its shared Call drain owns both callbacks.
namespace demo_post {
using TonemapFn = void(__fastcall*)(void*, double, void*);
using ExposureFn = void(__fastcall*)(void*, float);
using ShaderVecFn = void*(__fastcall*)(void*, uint32_t, float*);
using SetupFogFn = void(__fastcall*)(void*, void*);
using ReadComboFn = int(__fastcall*)(const void*, uint32_t, int);
using WriteComboFn = void(__fastcall*)(void*, uint32_t, int);

struct FogParams {
    uint32_t rangeKey, falloffKey, colorKey, comboKey;
    uint64_t enableXor;
    float range[4], falloff[4], color[4];
};
static_assert(sizeof(FogParams) == 72 && offsetof(FogParams, range) == 24);
extern "C" float CyclesDemoPostExposureV1();
extern "C" bool CyclesDemoPostFogV1(FogParams*);

TonemapFn originalTonemap = nullptr;
SetupFogFn originalFog = nullptr;
ExposureFn setExposure = nullptr;
ShaderVecFn fogVec = nullptr;
ReadComboFn readCombo = nullptr;
WriteComboFn writeCombo = nullptr;

void applyExposure(void* tonemap, float exposure) {
    __try {
        const auto vtable = *static_cast<const ExposureFn* const*>(tonemap);
        if (vtable && vtable[5] == setExposure)
            setExposure(tonemap, exposure);
    } __except (EXCEPTION_EXECUTE_HANDLER) {}
}

void __fastcall tonemap(void* obj, double time, void* context) {
    Call call;
    originalTonemap(obj, time, context);
    if (!obj || stopping) return;
    const float exposure = CyclesDemoPostExposureV1();
    if (exposure > 0.0f) applyExposure(obj, exposure);
}

void applyFog(uint8_t* params, const FogParams& fog) {
    alignas(16) float range[4], falloff[4], color[4];
    memcpy(range, fog.range, sizeof(range));
    memcpy(falloff, fog.falloff, sizeof(falloff));
    memcpy(color, fog.color, sizeof(color));
    __try {
        void* combos = params + 0x110;
        const int previous = readCombo(combos, fog.comboKey, -1);
        if (previous != 0 && previous != 1) return;
        auto* variantKey = reinterpret_cast<uint64_t*>(params + 0x388);
        const uint64_t oldKey = *variantKey;
        fogVec(params, fog.rangeKey, range);
        fogVec(params, fog.falloffKey, falloff);
        fogVec(params, fog.colorKey, color);
        if (previous == 0) {
            writeCombo(combos, fog.comboKey, 1);
            if (readCombo(combos, fog.comboKey, -1) == 1)
                *variantKey = oldKey ^ fog.enableXor;
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {}
}

void __fastcall setupFog(void* params, void* volumes) {
    Call call;
    originalFog(params, volumes);
    if (!params || (reinterpret_cast<uintptr_t>(params) & 15) || stopping) return;
    FogParams fog{};
    if (CyclesDemoPostFogV1(&fog)) applyFog(static_cast<uint8_t*>(params), fog);
}

uintptr_t relativeTarget(uintptr_t instruction) {
    int32_t displacement;
    memcpy(&displacement, reinterpret_cast<const void*>(instruction + 1), sizeof(displacement));
    return instruction + 5 + displacement;
}

void installNight(HMODULE scene) {
    const auto update = getAddress(scene, "40 53 48 81 EC ? ? ? ? F2 0F 10 51");
    const auto entry = getAddress(scene,
        "48 83 EC 28 0F 28 E1 E8 ? ? ? ? 0F 28 CC 48 83 C4 28 E9 ? ? ? ?");
    const auto setter = getAddress(scene,
        "0F 57 C0 0F 2F C1 72 18 F3 0F 10 89 8C 00 00 00 F3 0F 58 89 88 00 00 00 "
        "F3 0F 59 0D ? ? ? ? 33 C0 F3 0F 11 49 0C 89 41 14 89 41 20 F3 0F 11 49 08 F3 0F 11 49 10 C3");
    if (!update || !entry || !setter || relativeTarget(entry + 19) != update) return;
    setExposure = reinterpret_cast<ExposureFn>(setter);
    hook(reinterpret_cast<void*>(update), tonemap, reinterpret_cast<void**>(&originalTonemap));
}

void installFog(HMODULE client) {
    const auto builder = getAddress(client,
        "48 89 5C 24 ? 48 89 6C 24 ? 48 89 74 24 ? 48 89 4C 24 ? 57 41 54 41 55 41 56 41 57 48 83 EC 20 48 63 02");
    const auto combos = getAddress(client, "4C 8D 8B 10 01 00 00 49 8B C1 8B CD 0F 1F 44 00 00");
    const auto key = getAddress(client,
        "45 33 C0 BA 7E AD 0F 6E 49 8B C9 E8 ? ? ? ? 48 B8 88 32 B5 33 A7 A6 6B 4D 48 31 83 88 03 00 00");
    const auto read = getAddress(client, "66 0F 6E CA 4C 8D 1D ? ? ? ? 66 0F 70 C9 00 45 8B D0 4C 8B C9");
    const auto write = getAddress(client,
        "48 89 6C 24 ? 48 89 74 24 ? 57 48 83 EC 20 66 0F 6E CA 41 8B F0 66 0F 70 C9 00 8B EA 48 8B F9");
    const auto vec = getAddress(client,
        "48 89 6C 24 ? 48 89 74 24 ? 57 48 83 EC 20 66 0F 6E CA 49 8B F0 66 0F 70 C9 00 8B EA "
        "48 8B F9 45 33 C9 48 8B C1 66 66 0F 1F 84 00 ? ? ? ? 66 0F 6F C1 4C 8D 15 ? ? ? ? ? ? ? ? "
        "0F 50 C8 85 C9 75 ? 41 FF C1 48 83 C0 10 41 83 F9 02 72 ? 48 8B 87 ? ? ? ? 48 85 C0 74 ? 90 "
        "48 8D 48 ? 33 D2 66 66 0F 1F 84 00 ? ? ? ? 66 0F 6F C1 ? ? ? ? 44 0F 50 C0 "
        "45 85 C0 75 ? FF C2 48 83 C1 10 83 FA 01");
    if (!builder || !read || !write || !vec || !(builder < combos && combos < key) ||
        key - builder >= 0x400 || relativeTarget(key + 11) != write) return;
    readCombo = reinterpret_cast<ReadComboFn>(read);
    writeCombo = reinterpret_cast<WriteComboFn>(write);
    fogVec = reinterpret_cast<ShaderVecFn>(vec);
    hook(reinterpret_cast<void*>(builder), setupFog, reinterpret_cast<void**>(&originalFog));
}

unsigned install(HMODULE scene) {
    // The host polls every 100 ms. Never rescan an unsupported module each poll.
    static bool triedNight = false, triedFog = false;
    if (scene && !triedNight) {
        triedNight = true;
        installNight(scene);
    }
    if (!triedFog) {
        if (auto client = GetModuleHandleW(L"client.dll")) {
            triedFog = true;
            installFog(client);
        }
    }
    return (originalTonemap ? 16u : 0u) | (originalFog ? 32u : 0u);
}
}
