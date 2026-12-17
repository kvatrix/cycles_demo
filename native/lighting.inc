namespace lighting {
using namespace SceneLights;
void blend(const ImDrawList*,const ImDrawCmd*){context->OMSetBlendState(additive.Get(),nullptr,~0u);}
void optics(const View& v,ImDrawList* dl){
    static Sprite atlas[1024];
    auto n=cycles_lens_draw(&v,atlas,_countof(atlas));
    if(!n)return;
    if(!additive){
        D3D11_BLEND_DESC desc{};auto& rt=desc.RenderTarget[0];
        rt.BlendEnable=TRUE;rt.SrcBlend=D3D11_BLEND_SRC_ALPHA;rt.DestBlend=D3D11_BLEND_ONE;
        rt.BlendOp=rt.BlendOpAlpha=D3D11_BLEND_OP_ADD;rt.SrcBlendAlpha=D3D11_BLEND_ZERO;
        rt.DestBlendAlpha=D3D11_BLEND_ONE;rt.RenderTargetWriteMask=7;
        if(FAILED(device->CreateBlendState(&desc,&additive)))return;
    }
    dl->AddCallback(blend,nullptr);
    auto uv=ImGui::GetFontTexUvWhitePixel();
    for(size_t j=0;j<n;++j){
        auto& s=atlas[j];float sn=sinf(s.angle),cs=cosf(s.angle);
        auto col=ImGui::ColorConvertFloat4ToU32({s.rgb.x,s.rgb.y,s.rgb.z,s.alpha});
        auto clear=col&~IM_COL32_A_MASK;
        const unsigned k=s.ring>0?3:2;
        dl->PrimReserve(s.sides*(k-1)*6,s.sides*k);
        const unsigned first=dl->_VtxCurrentIdx;
        for(unsigned i=0;i<s.sides;++i){
            float t=2*IM_PI*i/s.sides,x=s.rx*cosf(t),y=s.ry*sinf(t);
            float dx=x*cs-y*sn,dy=y*cs+x*sn;
            auto vertex=[&](float r,ImU32 c){dl->PrimWriteVtx({s.x+dx*r,s.y+dy*r},uv,c);};
            if(k==3)vertex(2*s.ring-1,clear);
            vertex(s.ring,col);vertex(1,clear);
            for(unsigned b=0;b+1<k;++b){
                unsigned a=first+i*k+b,c=first+(i+1)%s.sides*k+b;
                for(unsigned idx:{a,a+1,c,c,a+1,c+1})dl->PrimWriteIdx(ImDrawIdx(idx));
            }
        }
    }
    dl->AddCallback(ImDrawCallback_ResetRenderState,nullptr);
}
void swatches(const char* label,unsigned& index,int offset,int count){
    ImGui::PushID(label);ImGui::TextDisabled("%s",label);
    float width=(ImGui::GetContentRegionAvail().x-7*ImGui::GetStyle().ItemSpacing.x)/8;
    for(int i=0;i<count;i++){
        if(i)ImGui::SameLine();
        ImGui::PushID(i);ImVec4 color;demo_mvm_swatch(offset+i,&color.x);
        if(ImGui::ColorButton("##tint",color,ImGuiColorEditFlags_NoDragDrop,{width,21}))index=i;
        if(index==i){
            auto a=ImGui::GetItemRectMin(),b=ImGui::GetItemRectMax();
            ImGui::GetWindowDrawList()->AddRect({a.x-2,a.y-2},{b.x+2,b.y+2},Theme::Accent(),4,0,2);
        }
        ImGui::PopID();
    }
    ImGui::PopID();
}
void automatic(MvmLens& l){
    ImGui::PushID("mvm");
    flag("SourceMVM auto flare",l.flags,1,62);
    ImGui::SameLine();if(ImGui::SmallButton("Reset")){demo_mvm_preset(&l,0);l.flags&=1;}
    if(l.flags&1){
        if(mvm::gpu.failed)ImGui::TextDisabled("Lens shader unavailable");
        if(ImGui::BeginTabBar("Optics")){
            if(ImGui::BeginTabItem("Look")){
                const char* names[]={"Cinematic","Anamorphic","Classic","Star","Dreamy"};
                float w=(ImGui::GetContentRegionAvail().x-2*ImGui::GetStyle().ItemSpacing.x)/3;
                for(int i=0;i<5;i++){
                    if(i%3)ImGui::SameLine();
                    if(ImGui::Button(names[i],{w,23}))demo_mvm_preset(&l,i);
                }
                slider("Intensity",l.intensity,0,2,"%.2fx");
                slider("Source threshold",l.threshold,.75f,1,"%.3f");
                slider("Ghosts",l.ghosts,0,8,"%.0f");
                slider("Halo",l.halo,0,2,"%.2fx");
                slider("Streak",l.streak,0,3,"%.2fx");
                slider("Spikes",l.spikes,0,3,"%.2fx");
                slider("Glow",l.glow,0,3,"%.2fx");
                ImGui::EndTabItem();
            }
            if(ImGui::BeginTabItem("Detail")){
                slider("Streak length",l.length,.05f,1,"%.2f");
                slider("Aperture blades",l.blades,3,12,"%.0f");
                slider("Sun",l.sun,0,2,"%.2fx");
                flag("Sun only",l.flags,4);
                slider("Lens dirt",l.dirt,0,1,"%.2f");
                swatches("Flare colour",l.tint,0,8);swatches("Streak colour",l.streakTint,8,6);
                ImGui::EndTabItem();
            }
            ImGui::EndTabBar();
        }
        flag("Flare only",l.flags,2);
    }
    ImGui::PopID();
}
void panel(const View& v,bool camera,MvmLens& lens){
    auto info=cycles_lights_info();
    if(info.placing){
        ImGui::SetNextWindowPos({v.width*.5f,14},ImGuiCond_Always,{.5f,0});
        ImGui::Begin("##place",nullptr,ImGuiWindowFlags_NoDecoration|ImGuiWindowFlags_AlwaysAutoResize);
        ImGui::TextUnformatted(info.status==5?"No surface. Try again":info.placing==5?"Click to place sun":info.placing==4?"Click to place flare":"Click a surface");
        ImGui::SameLine();if(ImGui::SmallButton("Cancel  Esc"))cycles_lights_command(5,0);
        ImGui::End();return;
    }
    ImGui::SetNextWindowPos({16,24},ImGuiCond_FirstUseEver);
    ImGui::SetNextWindowSize({std::min(v.width-24,376.f),0},ImGuiCond_Always);
    ImGui::SetNextWindowSizeConstraints({0,0},{v.width-24,v.height-48});
    bool show=true;
    if(ImGui::Begin("Lens flares & lights",&show,ImGuiWindowFlags_NoResize)){
        float gap=ImGui::GetStyle().ItemSpacing.x,w=ImGui::GetContentRegionAvail().x;
        ImGui::BeginDisabled(!camera||!info.available||info.count>=Capacity);
        if(ImGui::Button("+ Flare",{(w-gap)*.5f,28}))cycles_lights_command(1,3);
        ImGui::SameLine();if(ImGui::Button("+ Sun",{(w-gap)*.5f,28}))cycles_lights_command(1,4);
        const char* types[]={"Point","Spot","Area","Flare","Sun"};
        for(int i=0;i<3;i++){
            if(i)ImGui::SameLine();
            if(ImGui::Button(types[i],{(w-gap*2)/3,26}))cycles_lights_command(1,i);
        }
        ImGui::EndDisabled();
        if(!camera||!info.available)ImGui::TextDisabled(!camera?"Waiting for demo camera":"Surface picking unavailable");
        if(info.count>=Capacity)ImGui::TextDisabled("16 sources maximum");
        ImGui::Separator();automatic(lens);
        Light ls[Capacity]{};auto count=cycles_lights_list(ls,Capacity);
        if(count){
            ImGui::Separator();
            char labels[Capacity][48];const char* names[Capacity];int sel=0;
            for(unsigned i=0;i<count;i++){
                auto& l=ls[i];sprintf_s(labels[i],"%s %u%s",types[l.fx.sky?4:l.kind],l.id,l.enabled?"":" (off)");
                names[i]=labels[i];if(l.id==info.selected)sel=i;
            }
            if(list("Source",sel,names,count))cycles_lights_command(4,ls[sel].id);
            auto& l=ls[sel];bool dirty=false;
            ImGui::PushID(int(l.id));
            if(l.kind!=3){
                const char* tools[]={"Move","Rotate","Size","Range","Cone"};
                const char* point[]={"Move","Size","Range"};
                int tool=cycles_lights_info().tool;
                if(!l.kind&&tool>0)--tool;
                if(list("Handle",tool,l.kind?tools:point,l.kind?5:3))cycles_lights_command(3,!l.kind&&tool?tool+1:tool);
            }
            dirty|=flag("Enabled",l.enabled,1);
            if(l.kind==3){
                dirty|=flag("Hide behind geometry and players",l.fx.occlude,1);
                if(ImGui::Button("Flare preset",{-1,23}))ImGui::OpenPopup("looks");
                if(ImGui::BeginPopup("looks")){
                    const char* looks[]={"Classic","Sun star","Anamorphic","Rainbow halo"};
                    for(int i=0;i<4;i++)if(ImGui::Selectable(looks[i])){cycles_lens_preset(&l,i);dirty=true;}
                    ImGui::EndPopup();
                }
            }else dirty|=flag("Native shadows",l.shadows,1);
            ImGui::SetNextItemWidth(-1);dirty|=ImGui::ColorEdit3("##colour",&l.color.x);
            if(l.kind==3){
                auto& f=l.fx;
                dirty|=slider("Intensity",f.intensity,0,5,"%.2f");
                dirty|=slider("Glow",f.glow,0,2,"%.2f");
                dirty|=slider("Glow size",f.size,.005f,.6f,"%.3f");
                dirty|=slider("Streak",f.streak,0,2,"%.2f");
                dirty|=slider("Streak length",f.stretch,0,2,"%.2f");
                dirty|=slider("Rotation",f.rotation,-180,180,"%.1f deg");
                if(ImGui::CollapsingHeader("Rays, ghosts & halo")){
                    float rays=float(f.rays),ghosts=float(f.ghosts);
                    if(slider("Rays",rays,0,24,"%.0f")){f.rays=int(rays);dirty=true;}
                    dirty|=slider("Ray brightness",f.rayAmount,0,2,"%.2f");
                    dirty|=slider("Ray length",f.length,0,1,"%.2f");
                    if(slider("Ghosts",ghosts,0,16,"%.0f")){f.ghosts=int(ghosts);dirty=true;}
                    dirty|=slider("Ghost brightness",f.ghostAmount,0,2,"%.2f");
                    dirty|=slider("Spacing",f.spacing,0,1,"%.2f");
                    dirty|=slider("Halo",f.halo,0,2,"%.2f");
                    dirty|=slider("Halo radius",f.haloSize,0,1,"%.2f");
                }
            }else{
                dirty|=slider("Lumens",l.lumens,0,100000,"%.0f lm");
                dirty|=slider("Range",l.range,8,4096,"%.1f");
                dirty|=slider("Radius",l.radius,.1f,128,"%.1f");
                if(l.kind==1)dirty|=slider("Inner cone",l.inner,0,l.outer,"%.1f deg");
                if(l.kind)dirty|=slider(l.kind==2?"Spread":"Outer cone",l.outer,1,170,"%.1f deg");
                if(l.kind==2){
                    dirty|=slider("Width",l.width,1,512,"%.1f");
                    dirty|=slider("Height",l.height,1,512,"%.1f");
                }
                if(l.kind){ImGui::SetNextItemWidth(-1);dirty|=ImGui::DragFloat3("##angles",&l.angles.x,.25f,-180,180,"%.1f deg");}
                if(info.status==3||info.status==4){
                    ImGui::TextDisabled(info.status==3?"Lamp resource unavailable":"Lamp update failed");
                    ImGui::SameLine();if(ImGui::SmallButton("Retry"))cycles_lights_command(6,0);
                }
            }
            float distance=cycles_lens_distance(&v,&l,0);
            if(distance>0){
                ImGui::SetNextItemWidth(-1);
                if(ImGui::DragFloat("##depth",&distance,std::max(.1f,distance*.004f),1,200000,"Distance  %.1f u")){
                    cycles_lens_distance(&v,&l,distance);dirty=true;
                }
            }
            ImGui::SetNextItemWidth(-1);
            dirty|=ImGui::DragFloat3("##xyz",&l.position.x,l.fx.sky?20.f:.25f,-200000,200000,"%.2f");
            if(dirty)cycles_lights_set(&l);
            if(ImGui::Button("Delete source",{-1,24}))cycles_lights_command(2,0);
            ImGui::PopID();
        }
        ImGui::Separator();
        if(ImGui::Button("Back to editor",{-1,24}))show=false;
    }
    ImGui::End();if(!show){page=0;cycles_lights_release();}
}
void render(ImVec2 size,int tick,bool editing,MvmLens& lens,bool composed,const FishMap& map){
    if(!editing&&(tick<0||composed||!cycles_lights_info().count))return;
    Input in{};auto& v=in.view;v.width=size.x;v.height=size.y;
    bool camera=tick>=0&&(editing||cycles_lights_info().count)&&demo_lens_view(&v);
    auto dl=ImGui::GetBackgroundDrawList();
    if(camera&&!composed&&(lens.flags&5)!=5)optics(v,dl);
    if(composed)v.fish=map;
    if(!editing)return;
    auto& io=ImGui::GetIO();
    bool popup=ImGui::IsPopupOpen(nullptr,ImGuiPopupFlags_AnyPopupId|ImGuiPopupFlags_AnyPopupLevel);
    panel(v,camera,lens);
    in.menu=page==5&&camera;in.focused=!io.AppFocusLost;
    in.x=io.MousePos.x;in.y=io.MousePos.y;
    in.blocked=popup||ImGui::IsWindowHovered(ImGuiHoveredFlags_AnyWindow)||ImGui::IsAnyItemActive()||io.WantTextInput;
    in.pressed=ImGui::IsMouseClicked(0);in.down=ImGui::IsMouseDown(0);
    in.escape=ImGui::IsKeyPressed(ImGuiKey_Escape,false)||ImGui::IsMouseClicked(1);
    in.remove=ImGui::IsKeyPressed(ImGuiKey_Delete,false);
    cycles_lights_input(&in);
    Draw items[512];auto n=cycles_lights_draw(items,512);
    const char* labels[]={"","X","Y","Z","W","H","Size","Range","Cone"};
    for(unsigned i=0;i<n;++i){
        auto& d=items[i];ImVec2 a{d.a[0],d.a[1]},b{d.b[0],d.b[1]};
        ImU32 color=d.role==1?Theme::Accent():d.role==2?Theme::TextDim:Theme::Text;
        for(int pass=0;pass<2;pass++){
            auto c=pass?color:IM_COL32_BLACK;float thick=pass?2.f:4.f;
            if(!d.kind)dl->AddLine(a,b,c,thick);
            else if(d.kind==1)dl->AddCircle(a,d.radius,c,20,thick);
            else dl->AddRect({a.x-d.radius,a.y-d.radius},{a.x+d.radius,a.y+d.radius},c,0,0,thick);
        }
        if(d.label&&d.label<9)dl->AddText({b.x+4,b.y+4},Theme::Text,labels[d.label]);
    }
    auto info=cycles_lights_info();
    if(info.captured||info.placing)ImGui::SetMouseCursor(ImGuiMouseCursor_ResizeAll);
}
}
