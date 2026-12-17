// Draw functions from the Cycles native Widgets renderer.
constexpr float ROW_HEIGHT=24.f, BOX_SIZE=14.f;
float Animate(const char* id, float target, float speed = 14.f)
    {
        ImGuiStorage* st = ImGui::GetStateStorage();
        const ImGuiID key = ImGui::GetID(id);
        float v = st->GetFloat(key, target);
        v += (target - v) * (std::min)(1.f, ImGui::GetIO().DeltaTime * speed);
        st->SetFloat(key, v);
        return v;
    }
ImU32 Lerp(ImU32 a, ImU32 b, float t)
    {
        ImVec4 x = ImGui::ColorConvertU32ToFloat4(a);
        ImVec4 y = ImGui::ColorConvertU32ToFloat4(b);
        return ImGui::ColorConvertFloat4ToU32(ImVec4(
            x.x + (y.x - x.x) * t, x.y + (y.y - x.y) * t,
            x.z + (y.z - x.z) * t, x.w + (y.w - x.w) * t));
    }
void CheckMark(ImDrawList* dl, const ImVec2& pos, const char* label, bool on, bool hovered)
    {
        const float t = Animate("check", on ? 1.f : 0.f);
        const float h = Animate("hover", hovered ? 1.f : 0.f);

        // box
        const ImVec2 b0(pos.x, pos.y + (ROW_HEIGHT - BOX_SIZE) * 0.5f);
        const ImVec2 b1(b0.x + BOX_SIZE, b0.y + BOX_SIZE);
        dl->AddRectFilled(b0, b1, Lerp(Theme::Frame, Theme::FrameHover, h), 4.f);
        if (t > 0.01f)
        {
            dl->AddRectFilled(b0, b1, Theme::Accent(t), 4.f);
            const ImU32 mark = IM_COL32(255, 255, 255, static_cast<int>(255 * t));
            dl->PathLineTo(ImVec2(b0.x + 3.5f, b0.y + 7.5f));
            dl->PathLineTo(ImVec2(b0.x + 6.0f, b0.y + 10.0f));
            dl->PathLineTo(ImVec2(b0.x + 10.5f, b0.y + 4.5f));
            dl->PathStroke(mark, 0, 1.7f);
        }

        // label
        const float textY = pos.y + (ROW_HEIGHT - ImGui::GetFontSize()) * 0.5f;
        const ImU32 textCol = on ? Theme::Text : Lerp(Theme::TextDim, Theme::Text, h);
        dl->AddText(ImVec2(b1.x + 10.f, textY), textCol, label, ImGui::FindRenderedTextEnd(label));   // "##id" hidden
    }
bool ComboHeader(const char* label, const char* preview, const char* popupId, bool wheel = false, bool* hoveredOut = nullptr)
    {
        const ImVec2 p = ImGui::GetCursorScreenPos();
        const float w = ImGui::GetContentRegionAvail().x;
        const float boxW = w * 0.58f;
        ImDrawList* dl = ImGui::GetWindowDrawList();
        dl->AddText(ImVec2(p.x, p.y + (ROW_HEIGHT - ImGui::GetFontSize()) * 0.5f), Theme::TextDim, label, ImGui::FindRenderedTextEnd(label));

        ImGui::SetCursorScreenPos(ImVec2(p.x + w - boxW, p.y));
        const bool clicked = ImGui::InvisibleButton("box", ImVec2(boxW, ROW_HEIGHT),ImGuiButtonFlags_EnableNav);
        const bool hovered = ImGui::IsItemHovered();
        if (wheel)
            ImGui::SetItemKeyOwner(ImGuiKey_MouseWheelY);
        if (hoveredOut)
            *hoveredOut = hovered;
        const ImVec2 a(p.x + w - boxW, p.y + 2.f), b(p.x + w, p.y + ROW_HEIGHT - 2.f);
        dl->AddRectFilled(a, b, hovered ? Theme::FrameHover : Theme::Frame, 4.f);
        dl->PushClipRect(a, ImVec2(b.x - 18.f, b.y), true);
        dl->AddText(ImVec2(a.x + 8.f, p.y + (ROW_HEIGHT - ImGui::GetFontSize()) * 0.5f), Theme::Text, preview);
        dl->PopClipRect();
        const float cx = b.x - 10.f, cy = p.y + ROW_HEIGHT * 0.5f;
        dl->AddTriangleFilled(ImVec2(cx - 4.f, cy - 2.f), ImVec2(cx + 4.f, cy - 2.f), ImVec2(cx, cy + 3.f), Theme::TextDim);
        ImGui::RenderNavCursor(ImRect(a,b),ImGui::GetID("box"));
        if (clicked)
            ImGui::OpenPopup(popupId);
        ImGui::SetNextWindowPos(ImVec2(a.x, b.y + 2.f));
        return clicked;
    }
bool TabItem(const char* label, bool selected, float width)
{
    ImGui::PushID(label);
    const ImVec2 p = ImGui::GetCursorScreenPos();
    const ImVec2 size(width, 32.f);
    const bool clicked = ImGui::InvisibleButton("tab", size);
    const bool hovered = ImGui::IsItemHovered();
    const float s = Animate("sel", selected ? 1.f : 0.f);

    ImDrawList* dl = ImGui::GetWindowDrawList();
    const ImVec2 q(p.x + size.x, p.y + size.y);
    if (s > 0.01f)
    {
        dl->AddRectFilled(p, q, Theme::Accent(0.12f * s), 6.f);
        dl->AddRectFilled(ImVec2(p.x, p.y + 8.f), ImVec2(p.x + 3.f, q.y - 8.f), Theme::Accent(s), 2.f);
    }
    else if (hovered)
    {
        dl->AddRectFilled(p, q, IM_COL32(255, 255, 255, 6), 6.f);
    }

    const ImU32 col = selected ? Theme::Text : (hovered ? Theme::Text : Theme::TextDim);
    if(ImGui::IsItemActive())dl->AddRectFilled(p,q,Theme::Accent(0.18f),6.f);
    ImGui::RenderNavCursor(ImRect(p,q),ImGui::GetItemID());
    dl->PushClipRect(ImVec2(p.x+14.f,p.y),ImVec2((std::max)(p.x+14.f,q.x-8.f),q.y),true);
    dl->AddText(ImVec2(p.x + 14.f, p.y + (size.y - ImGui::GetFontSize()) * 0.5f), col, label);
    dl->PopClipRect();

    ImGui::PopID();
    return clicked;
}
