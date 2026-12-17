#pragma once
#include "imgui.h"
#include <atomic>
#include <bit>
#include <cstdint>
// The HWND thread and the frame thread must see a complete scale pair.
namespace CyclesClientScale {
    inline std::atomic<uint64_t> pair{0x3f8000003f800000ull};
    inline bool Publish(float x,float y){
        uint64_t v=uint64_t(std::bit_cast<uint32_t>(x))<<32|std::bit_cast<uint32_t>(y);
        return pair.exchange(v,std::memory_order_relaxed)!=v;
    }
    inline ImVec2 Get(){auto v=pair.load(std::memory_order_relaxed);
        return {std::bit_cast<float>(uint32_t(v>>32)),std::bit_cast<float>(uint32_t(v))};}
}
