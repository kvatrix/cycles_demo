ComPtr<ID3D11ShaderResourceView> skinAtlas;
bool atlasTried=false;
ComPtr<ID3D11ShaderResourceView> gloveAtlas;
bool glovesTried=false;
constexpr int AGENT_BASE=FINISH_MODELS+_countof(glove_families)-1;
constexpr int TOTAL_MODELS=AGENT_BASE+_countof(agents)-1;
void release_skin_art(){skinAtlas.Reset();gloveAtlas.Reset();atlasTried=glovesTried=false;}
bool skin_art(int model,int kit,ImVec2 a,ImVec2 b){
    static_assert(FINISH_MODELS+_countof(catalog)==32*65);
    float cx=(a.x+b.x)*.5f,cy=(a.y+b.y)*.5f;
    if(model>=AGENT_BASE){
        if(!portraitTried){portraitTried=true;load_atlas(L"editor\\agents.png",2160,1728,portraits);}
        if(!portraits)return false;
        int i=model-AGENT_BASE;
        float x=(i%10)*216.f,y=(i/10)*216.f,r=std::min(b.x-a.x,b.y-a.y)*.5f;
        ImGui::GetWindowDrawList()->AddImage((ImTextureID)(intptr_t)portraits.Get(),
            {cx-r,cy-r},{cx+r,cy+r},{(x+1)/2160,(y+1)/1728},{(x+215)/2160,(y+215)/1728});
        return true;
    }
    bool hands=model>=FINISH_MODELS;
    if(hands&&!glovesTried){
        glovesTried=true;load_atlas(L"editor\\gloves.png",1920,1008,gloveAtlas);
    }else if(!hands&&!atlasTried){
        atlasTried=true;
        load_atlas(L"editor\\skins.png",6144,7280,skinAtlas);
    }
    auto atlas=hands?gloveAtlas.Get():skinAtlas.Get();
    if(!atlas)return false;
    int slot=hands?(kit<0?model-FINISH_MODELS:8+kit):(kit<0?model:FINISH_MODELS+kit);
    int cols=hands?10:32;
    float rows=hands?9.f:65.f,x=float(slot%cols),y=float(slot/cols);
    float scale=std::min((b.x-a.x)/192,(b.y-a.y)/112);
    ImGui::GetWindowDrawList()->AddImage((ImTextureID)(intptr_t)atlas,
        {cx-96*scale,cy-56*scale},{cx+96*scale,cy+56*scale},
        {x/cols,y/rows},{(x+1)/cols,(y+1)/rows});
    return true;
}
