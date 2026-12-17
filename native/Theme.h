#pragma once
#include <cmath>
#include "imgui/imgui.h"
extern "C" float cycles_menu_rounding(float);
extern "C" int cycles_menu_action_columns(float,float,float);

// Colors, ImGui style and fonts of the menu. Change the look here, not in the widgets.
namespace Theme
{
    inline ImVec2 FramebufferSize()
    {
        const auto& io=ImGui::GetIO();
        return {std::round(io.DisplaySize.x*io.DisplayFramebufferScale.x),std::round(io.DisplaySize.y*io.DisplayFramebufferScale.y)};
    }
    inline constexpr ImU32 WindowBg   = IM_COL32(14, 14, 17, 250);
    inline constexpr ImU32 SidebarBg  = IM_COL32(18, 18, 22, 255);
    inline constexpr ImU32 CardBg     = IM_COL32(21, 21, 26, 255);
    inline constexpr ImU32 PopupBg    = IM_COL32(19, 19, 24, 252);
    inline constexpr ImU32 Border     = IM_COL32(36, 36, 44, 255);
    inline constexpr ImU32 Frame      = IM_COL32(34, 34, 42, 255);
    inline constexpr ImU32 FrameHover = IM_COL32(46, 46, 56, 255);
    inline constexpr ImU32 Text       = IM_COL32(232, 232, 238, 255);
    inline constexpr ImU32 TextDim    = IM_COL32(140, 140, 152, 255);
    inline constexpr ImU32 Recording  = IM_COL32(255, 95, 80, 255); // active recording indicator
    inline constexpr ImU32 TextFaint  = IM_COL32(88, 88, 100, 255);

    inline ImFont* FontRegular = nullptr;
    inline ImFont* FontBold    = nullptr;
    inline ImFont* FontHud     = nullptr;     // movement HUD: bold Tahoma (velocity.lua's font)

    ImU32 Accent(float alphaMul = 1.f);   // Globals::menu_accent

    // Overlay fonts never change the menu fonts or the default atlas font.
    ImFont* VisualFont(bool bold = false, bool hud = false);
    ImFont* EspFont(bool bold = false, bool hud = false);

    int VisualFontCount();
    const char* VisualFontName(int index);
    int VisualFontSelection();
    void SelectVisualFont(int index);
    const char* VisualFontStatus();
    void PrepareVisualFont(); // Present, before ImGui::NewFrame, never during a locked atlas frame

    void LoadFonts();   // once, after ImGui::CreateContext()
    void Apply();       // every frame before the menu is drawn (accent can change live)
}
