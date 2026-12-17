// ImGui bridge. Rust owns navigation, filtering and per-player paint edits.
struct SkinBrowser {
    int target,model,category;
    char query[96];
    float seed,wear;
    uint16_t editing;
};
struct SkinTile {int model,kit,knife,count;char name[128];};
extern "C" bool CyclesDemoSkinPanelV1(Settings*,const char*);
extern "C" bool CyclesDemoSkinActionV1(SkinBrowser*,Settings*,int,int);
extern "C" size_t CyclesDemoSkinRowsV1(const SkinBrowser*,const Settings*,bool,SkinTile*,size_t);
extern "C" void CyclesDemoSkinDetailV1(SkinBrowser*,const Settings*,SkinTile*,bool);
enum SkinAction { Category, Model, Back, ClearKnife, ApplyPaint, ClearPaint, ResetPaint, EquipKnife, Tune, Personalize, SetAgent };
#include "skin_art.inc"
const char* finish_label(const SkinTile& t){
    if(t.model>=AGENT_BASE)return "Agent";
    if(t.kit<0)return t.model>=FINISH_MODELS?"Choose a finish":"Default (demo)";
    return t.model>=FINISH_MODELS?gloves[t.kit]:catalog[t.kit].label;
}

void skin_caption(ImVec2 a,ImVec2 b,const char* text,ImU32 color,float align=.5f){
    auto size=ImGui::CalcTextSize(text);
    auto pos=ImVec2(a.x+std::max(0.f,(b.x-a.x-size.x)*align),a.y+(b.y-a.y-size.y)*.5f);
    ImGui::PushStyleColor(ImGuiCol_Text,color);
    ImGui::RenderTextEllipsis(ImGui::GetWindowDrawList(),pos,b,b.x,text,nullptr,&size);
    ImGui::PopStyleColor();
}
bool skin_tile(const SkinTile& t,float w,bool compact,bool models,bool selected){
    const float h=compact?56:120;
    auto p=ImGui::GetCursorScreenPos();auto end=ImVec2(p.x+w,p.y+h);
    auto dl=ImGui::GetWindowDrawList();
    const char* label=models?t.name:finish_label(t);
    ImGui::PushID(models||compact?t.model:t.kit);
    bool clicked=ImGui::InvisibleButton(label,{w,h},ImGuiButtonFlags_EnableNav);
    if(ImGui::IsItemVisible()){
        bool hover=ImGui::IsItemHovered();
        float fade=Animate("hover",hover?1.f:0.f);
        dl->AddRectFilled(p,end,Lerp(Theme::Frame,Theme::FrameHover,fade),6);
        if(ImGui::IsItemActive())dl->AddRectFilled(p,end,Theme::Accent(.18f),6);
        if(selected){
            dl->AddRect(p,end,Theme::Accent(),6);
            ImGui::RenderCheckMark(dl,{end.x-22,p.y+8},Theme::Text,14);
        }
        ImVec2 a(p.x+8,p.y+8),b(compact?p.x+80:end.x-8,compact?end.y-8:end.y-28);
        if(!skin_art(t.model,models?-1:t.kit,a,b))
            skin_caption(a,b,compact?"N/A":"No preview",Theme::TextDim);
        if(compact){
            skin_caption({p.x+88,p.y+8},{end.x-8,p.y+28},t.name,Theme::Text,0);
            skin_caption({p.x+88,p.y+28},{end.x-8,end.y-8},label,Theme::TextDim,0);
        }else skin_caption({a.x,end.y-28},{b.x,end.y-8},label,Theme::Text);
        if(hover&&ImGui::IsItemHovered(ImGuiHoveredFlags_DelayNormal)&&
           (models||ImGui::CalcTextSize(label).x>(compact?w-96:w-16))){
            ImGui::BeginTooltip();
            if(t.model>=AGENT_BASE)ImGui::TextUnformatted(t.name);
            else if(models)ImGui::Text("%s  /  %d finishes",t.name,t.count);
            else ImGui::Text("%s  /  %s",t.name,label);
            ImGui::EndTooltip();
        }
        ImGui::RenderNavCursor(ImRect(p,end),ImGui::GetItemID());
    }
    ImGui::PopID();return clicked;
}

extern "C" bool demo_skin_panel(Settings* s,SkinBrowser* b,const char* player){
    bool edited=false;
    auto action=[&](SkinAction a,int v=0){edited|=CyclesDemoSkinActionV1(b,s,a,v);};
    constexpr auto popup="Skin library###skin-library";
    const int t=s->target;
    const int knife=s->knives[t];
    float w=ImGui::GetContentRegionAvail().x;
    ImGui::AlignTextToFramePadding();ImGui::TextDisabled("Knife");
    ImGui::SameLine(ImGui::GetCursorPosX()+w*.42f);
    if(ImGui::Button(knife?knives[knife]:t?"Inherit all players":"Default (demo)",{w*.58f-(knife?80:0),24})){
        action(Category,2);ImGui::OpenPopup(popup);
    }
    if(knife){ImGui::SameLine();if(ImGui::Button("Reset##knife",{72,24}))action(ClearKnife);}
    ImGui::SeparatorText("Skins");
    float third=(w-16)/3;
    if(ImGui::Button("Browse skins",{third,28})){action(Category);ImGui::OpenPopup(popup);}
    ImGui::SameLine();
    if(ImGui::Button("Gloves",{third,28})){action(Category,4);ImGui::OpenPopup(popup);}
    ImGui::SameLine();
    if(ImGui::Button("Agents",{-1,28})){action(Category,5);ImGui::OpenPopup(popup);}
    SkinTile own[FINISH_MODELS+2];
    int count=int(CyclesDemoSkinRowsV1(b,s,true,own,_countof(own)));
    if(count){
        int cols=w>=480?2:1;
        const float h=std::min(3,(count+cols-1)/cols)*60.f-4;
        ImGui::BeginChild("Assigned skins",{w,h});
        float cw=(ImGui::GetContentRegionAvail().x-(cols-1)*8)/cols;
        int openModel=-1;
        for(int i=0;i<count;++i){
            if(i%cols)ImGui::SameLine();
            if(skin_tile(own[i],cw,true,false,false))openModel=own[i].model;
        }
        ImGui::EndChild();
        if(openModel>=0){
            if(openModel>=AGENT_BASE)action(Category,5);
            else{action(Category,openModel>=FINISH_MODELS?4:3);action(Model,openModel);}
            ImGui::OpenPopup(popup);
        }
    }
    if(!ImGui::IsPopupOpen(popup))return edited;
    auto area=ImGui::GetIO().DisplaySize;
    ImGui::SetNextWindowSize({std::min(920.f,area.x-24),std::min(620.f,area.y-24)});
    ImGui::SetNextWindowPos({area.x*.5f,area.y*.5f},ImGuiCond_Always,{.5f,.5f});
    ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing,{8,8});
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding,{12,12});
    if(ImGui::BeginPopupModal(popup,nullptr,ImGuiWindowFlags_NoResize|ImGuiWindowFlags_NoMove|ImGuiWindowFlags_NoTitleBar)){
        SkinTile detail{};
        bool models=b->model<0;
        if(!models)CyclesDemoSkinDetailV1(b,s,&detail,ImGui::IsAnyItemActive());
        const float width=ImGui::GetContentRegionAvail().x;
        const auto top=ImGui::GetCursorScreenPos();
        if(!models){
            if(ImGui::Button("< Models",{96,28}))action(Back);
            ImGui::SameLine();
        }
        const float titleX=ImGui::GetCursorScreenPos().x;
        ImGui::PushFont(Theme::FontBold,22);
        skin_caption({titleX,top.y},{top.x+width*.55f,top.y+28},models?"Skin library":detail.name,Theme::Text,0);
        ImGui::PopFont();
        skin_caption({top.x+width*.55f+8,top.y},{top.x+width-96,top.y+28},player,Theme::TextDim,1);
        ImGui::SetCursorScreenPos({top.x+width-88,top.y});
        if(ImGui::Button("Done",{88,28})||ImGui::IsKeyPressed(ImGuiKey_Escape,false))ImGui::CloseCurrentPopup();
        if(models){
            const char* categories[]={"All","Weapons","Knives","Assigned","Gloves","Agents"};
            for(int i:{0,1,2,4,5,3}){
                if(i)ImGui::SameLine();
                if(i==b->category)ImGui::PushStyleColor(ImGuiCol_Button,Theme::Accent(.45f));
                bool selected=i==b->category;
                bool click=ImGui::Button(categories[i],{std::min(i?88.f:56.f,(width-40)/6),28});
                if(selected)ImGui::PopStyleColor();
                if(click)action(Category,i);
            }
            if(width>696)ImGui::SameLine();
        }
        ImGui::PushID(b->model);ImGui::PushID(b->category);
        ImGui::SetNextItemWidth(-1);
        ImGui::PushStyleVar(ImGuiStyleVar_FramePadding,{8,(28-ImGui::GetFontSize())*.5f});
        bool changed=ImGui::InputTextWithHint("##find",!models?"Search finishes":b->category==5?"Search agents":b->category==4?"Search gloves":"Search models",b->query,sizeof b->query);
        ImGui::PopStyleVar();
        if(models&&b->category==5){
            int id=s->agents[t];
            ImGui::BeginDisabled(!id);
            if(ImGui::Button(t?"Inherit all players":"Reset agent",{144,28}))action(SetAgent);
            ImGui::EndDisabled();ImGui::SameLine();
            ImGui::AlignTextToFramePadding();
            ImGui::Text("%s%s",!id&&t?"Inherited: ":"",agents[id?id:s->agents[0]]);
        }
        if(models==(b->model<0)){
            bool stacked=width<540&&!models;
            const float gridW=models||stacked?width:width-268;
            const float gridH=stacked?std::max(128.f,ImGui::GetContentRegionAvail().y*.5f):0;
            ImGui::BeginChild("Gallery",{gridW,gridH});
            if(changed||ImGui::IsWindowAppearing())ImGui::SetScrollY(0);
            std::vector<SkinTile> tiles(models?TOTAL_MODELS:_countof(catalog));
            int n=int(CyclesDemoSkinRowsV1(b,s,false,tiles.data(),tiles.size()));
            if(!n)ImGui::TextDisabled("%s",!b->query[0]&&models?"No skins assigned":"No matches");
            float avail=ImGui::GetContentRegionAvail().x;
            int cols=std::clamp(int((avail+8)/152),1,5);
            float tw=(avail-8*(cols-1))/cols;
            ImGuiListClipper clip;clip.Begin((n+cols-1)/cols,128);
            int pick=-1;
            while(clip.Step())for(int i=clip.DisplayStart*cols;i<std::min(n,clip.DisplayEnd*cols);i++){
                if(i%cols)ImGui::SameLine();
                auto& row=tiles[i];
                if(skin_tile(row,tw,false,models,models?row.kit>=0:row.kit==detail.kit))
                    pick=models?row.model:row.kit;
            }
            ImGui::EndChild();
            if(pick>=0)action(!models?ApplyPaint:pick>=AGENT_BASE?SetAgent:Model,pick);
            if(!models){
                if(!stacked)ImGui::SameLine();
                ImGui::BeginChild("Inspector",{0,0},ImGuiChildFlags_Borders|ImGuiChildFlags_AlwaysUseWindowPadding);
                CyclesDemoSkinDetailV1(b,s,&detail,ImGui::IsAnyItemActive());
                const auto p=ImGui::GetCursorScreenPos();const float iw=ImGui::GetContentRegionAvail().x;
                const ImVec2 end(p.x+iw,p.y+128);
                if(!skin_art(detail.model,detail.kit,p,end))skin_caption(p,end,"No preview",Theme::TextDim);
                ImGui::Dummy({iw,128});
                ImGui::TextWrapped("%s",finish_label(detail));
                if(detail.knife && knife!=detail.knife && ImGui::Button("Equip knife",{iw,28}))action(EquipKnife);
                const bool hands=detail.model>=FINISH_MODELS;
                const auto e=hands?PaintEntry{}:s->finishes[t][detail.model];
                const bool own=hands?(detail.kit>0&&detail.kit==(t?s->personal_glove[t]:s->glove)):e.id!=0;
                if(own){
                    ImGui::PushID(detail.kit);
                    if(!hands||CyclesDemoGlovePaintableV1(detail.kit)){
                    float lo=hands?0.f:catalog[detail.kit].lo,hi=hands?1.f:catalog[detail.kit].hi;
                    slider("Pattern seed",b->seed,0,1000,"%.0f");
                    if(ImGui::IsItemDeactivatedAfterEdit())action(Tune);
                    ImGui::BeginDisabled(lo==hi);
                    slider("Wear",b->wear,lo,hi,"%.4f");
                    if(ImGui::IsItemDeactivatedAfterEdit())action(Tune);
                    ImGui::EndDisabled();
                    if(ImGui::Button("Reset seed and wear",{iw,28}))action(ResetPaint);
                    }
                    int status=hands?0:CyclesDemoPaintStatusV1(e.id,e.seed,e.wear,false);
                    if(hands&&CyclesDemoGlovePendingV1(t,detail.kit))ImGui::TextWrapped("Gloves update on the next demo tick");
                    if(status==1)ImGui::TextDisabled("Waiting for weapon");
                    if(status==2)ImGui::TextWrapped("Native compositor unavailable");
                    ImGui::Separator();
                    if(ImGui::Button(t?"Inherit all players":hands?"Remove gloves":"Remove skin",{iw,28}))action(ClearPaint);
                    ImGui::PopID();
                }else if(detail.kit>=0){
                    ImGui::TextDisabled("Inherited from all players");
                    if(ImGui::Button("Customize for player",{iw,28}))action(Personalize);
                }
                ImGui::EndChild();
            }
        }
        ImGui::PopID();ImGui::PopID();ImGui::EndPopup();
    }
    ImGui::PopStyleVar(2);
    return edited;
}
