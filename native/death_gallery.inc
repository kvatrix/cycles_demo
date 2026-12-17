struct DeathArt {
    ComPtr<ID3D11ShaderResourceView> texture;
    bool tried=false;
};
DeathArt deathArt[32];
void release_death_art(){for(auto& art:deathArt)art={};}

bool death_gallery(Settings& s){
    ImGui::PushID("death");
    char names[65][64]{};CyclesDemoNamesV1(&names);
    int slots[65]{},count=1,current=0;
    const char* players[65]={"All players"};
    for(int i=1;i<=64;++i)if(names[i][0]||i==s.deathTarget){
        if(i==s.deathTarget)current=count;
        slots[count]=i;players[count++]=names[i][0]?names[i]:"Player unavailable";
    }
    bool edited=list("Player",current,players,count);
    s.deathTarget=slots[current];
    int& choice=current?s.deathClips[s.deathTarget]:s.death.clip;
    const unsigned banks=CyclesDemoDeathBanksV1();
    const char* packs[]={"MW 2019","Classic","Extra","Alyx"};
    int effective=choice<0?s.death.clip:choice;
    char label[48]="Auto",header[80];
    if(effective>=5&&effective<=8)strcpy_s(label,packs[effective-5]);
    else if(effective)CyclesDemoDeathNameV1(effective,&label);
    sprintf_s(header,"%s%s",choice<0?"Inherit: ":"",label);
    ComboHeader("Clip",header,"gallery");
    auto vp=ImGui::GetMainViewport();
    ImGui::SetNextWindowPos(vp->GetCenter(),ImGuiCond_Always,{.5f,.5f});
    ImGui::SetNextWindowSize({std::min(810.f,vp->Size.x-24),std::min(626.f,vp->Size.y-24)});
    if(ImGui::BeginPopup("gallery",ImGuiWindowFlags_NoMove)){
        auto select=[&](int id){choice=id;edited=true;ImGui::CloseCurrentPopup();};
        auto option=[&](int id,const char* text){
            if(ImGui::Selectable(text,choice==id,0,{ImGui::CalcTextSize(text).x+14,24}))select(id);
        };
        if(current){option(-1,"Inherit");ImGui::SameLine();}
        option(0,"Auto");
        for(int i=0;i<4;i++)if(banks&(1u<<i)){ImGui::SameLine();option(i+5,packs[i]);}
        ImGui::Separator();
        auto& thumbs=deathArt[0];
        if(!thumbs.tried){
            thumbs.tried=true;
            load_atlas(L"editor\\deaths\\thumbs.png",1024,384,thumbs.texture);
        }
        if(!thumbs.texture)ImGui::TextDisabled("Preview images unavailable");
        const float width=ImGui::GetContentRegionAvail().x;
        int cols=std::clamp(int((width+8)/150),1,5);
        float cell=(width-(cols-1)*8)/cols;
        int tile=0;
        for(int i=1;i<32;++i){
            char name[48]{};
            if(!CyclesDemoDeathNameV1(i,&name))continue;
            if(tile++%cols)ImGui::SameLine(0,8);
            ImGui::PushID(i);
            auto p=ImGui::GetCursorScreenPos();
            if(ImGui::InvisibleButton(name,{cell,134},ImGuiButtonFlags_EnableNav))select(i);
            bool hot=ImGui::IsItemHovered()||ImGui::IsItemFocused();
            auto storage=ImGui::GetStateStorage();
            auto key=ImGui::GetID("start");
            float now=float(ImGui::GetTime()),start=storage->GetFloat(key,-1);
            if(!hot||ImGui::IsWindowAppearing())start=-1;
            if(hot&&start<0)start=now;
            storage->SetFloat(key,start);
            auto dl=ImGui::GetWindowDrawList();
            ImVec2 end{p.x+cell,p.y+134};
            dl->AddRectFilled(p,end,choice==i?Theme::Accent(.22f):hot?Theme::FrameHover:Theme::CardBg,5);
            int rows=0,frame=CyclesDemoDeathPreviewV1(i,hot?now-start:-1,&rows);
            if(hot){
                auto& sheet=deathArt[i];
                if(!sheet.tried){
                    sheet.tried=true;
                    wchar_t path[128];swprintf_s(path,L"editor\\deaths\\%hs.jpg",name);
                    load_atlas(path,1024,rows*128,sheet.texture);
                }
                if(!sheet.texture){hot=false;frame=CyclesDemoDeathPreviewV1(i,-1,&rows);}
            }
            auto tex=deathArt[hot?i:0].texture.Get();
            float x=p.x+(cell-104)/2;
            if(tex&&frame>=0){
                float u=float(frame%8),v=float(frame/8);
                dl->AddImage((ImTextureID)(intptr_t)tex,{x,p.y+4},{x+104,p.y+108},
                    {(u+.004f)/8,(v+.004f)/rows},{(u+.996f)/8,(v+.996f)/rows});
            }
            char caption[48];strcpy_s(caption,name);
            if(auto part=strstr(caption,"death_"))memmove(part,part+6,strlen(part+6)+1);
            for(char& c:caption)if(c=='_')c=' ';
            caption[0]=char(toupper(caption[0]));
            float tw=ImGui::CalcTextSize(caption).x;
            if(tw>cell-8){auto space=strchr(caption,' ');if(space)memmove(caption,space+1,strlen(space+1)+1);}
            dl->AddText({p.x+(cell-ImGui::CalcTextSize(caption).x)/2,p.y+111},Theme::Text,caption);
            if(choice==i||hot)dl->AddRect(p,end,Theme::Accent(choice==i?1.f:.55f),5,0,2);
            if(ImGui::IsItemHovered(ImGuiHoveredFlags_DelayNormal))ImGui::SetTooltip("%s",name);
            ImGui::PopID();
        }
        ImGui::EndPopup();
    }
    if(effective>=5&&effective<=8&&!(banks&(1u<<(effective-5))))ImGui::TextDisabled("SourceMVM bank missing. Using Auto.");
    ImGui::PopID();
    return edited;
}
