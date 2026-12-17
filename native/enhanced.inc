extern "C" const char* CyclesDemoSkyLabelV1(unsigned);
extern "C" unsigned CyclesDemoEnhancedReadyV1();
bool enhanced_menu(Enhanced& e,int tick){
    bool edit=flag("Enable enhanced visuals",e.flags,1);
    ImGui::Separator();
    const unsigned ready=CyclesDemoEnhancedReadyV1();
    auto toggle=[&](const char* name,unsigned mask){
        edit|=flag(name,e.flags,mask);
        if(tick>=0&&(e.flags&1)&&(e.flags&mask)&&!(ready&mask)&&(mask<512||(e.flags&256)))
            ImGui::TextDisabled("%s unavailable",name);
        return (e.flags&mask)!=0;
    };
    const int cols=ImGui::GetContentRegionAvail().x>=520?2:1;
    if(ImGui::BeginTable("effects",cols,ImGuiTableFlags_SizingStretchSame|ImGuiTableFlags_NoPadOuterX)){
        ImGui::TableNextColumn();
        ImGui::TextDisabled("ENVIRONMENT");
        if(toggle("Night mode",2))edit|=slider("Darkness",e.darkness,0,1,"%.2f");
        if(toggle("Volumetric fog",4)){
            ImGui::AlignTextToFramePadding();ImGui::TextDisabled("Fog colour");
            ImGui::SameLine();edit|=ImGui::ColorEdit3("##fog",e.color,ImGuiColorEditFlags_NoInputs);
            edit|=slider("Density",e.density,0,1,"%.2f");
            edit|=slider("Anisotropy",e.anisotropy,0,1,"%.2f");
            edit|=slider("Distance",e.distance,500,20000,"%.0f");
        }
        if(toggle("Sky",32)){
            const char* skies[15];
            for(unsigned i=0;i<15;i++)skies[i]=CyclesDemoSkyLabelV1(i);
            edit|=list("Preset",e.sky,skies,15);
            edit|=slider("Exposure",e.exposure,-8,8,"%.2f EV");
            edit|=slider("Yaw",e.yaw,-180,180,"%.1f deg");
            edit|=slider("Tilt",e.tilt,-90,90,"%.1f deg");
            edit|=slider("Roll",e.roll,-180,180,"%.1f deg");
            edit|=flag("Mirror sky",e.flags,64);
            edit|=flag("Animate sky",e.flags,128);
            if(e.flags&128)edit|=slider("Speed",e.speed,-180,180,"%.1f deg/s");
        }
        ImGui::Separator();ImGui::TextDisabled("MODELS");
        toggle("Model frost",8);toggle("Model wetness",16);
        ImGui::TableNextColumn();
        ImGui::TextDisabled("PARTICLES");
        toggle("Particle effects",256);
        const char* names[]={"Muzzle/shells","Tracers","Impacts","HE particles","Bomb","Fire trails"};
        const char* modes[]={"Off","On","Modern"};
        for(int i=0;i<6;i++)edit|=list(names[i],e.packs[i],modes,(i==0||i==1||i==3)?3:2);
        if(ImGui::Button("Dynamic lights",{-1,28}))ImGui::OpenPopup("lights");
        ImGui::SetNextWindowSize({360,0});
        if(ImGui::BeginPopup("lights")){
            auto light=[&](const char* name,unsigned bit,float* p){
                ImGui::PushID(name);
                if(toggle(name,bit)){
                    edit|=slider("Lifetime",p[0],.05f,5,"%.2f s");
                    edit|=slider("Lumens",p[1],0,100000,"%.0f");
                    edit|=slider("Range",p[2],8,2048,"%.0f");
                    edit|=slider("Radius",p[3],.1f,128,"%.1f");
                }
                ImGui::PopID();
            };
            light("Flashbang light",512,e.flash);light("HE light",1024,e.he);
            toggle("Molotov light",2048);
            ImGui::EndPopup();
        }
        ImGui::EndTable();
    }
    return edit;
}
