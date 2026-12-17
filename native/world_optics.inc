// Render on the same display-sized colour target as post_process.vfx_ps.
// The engine can use an MSAA or typeless scene texture distinct from DXGI.
std::atomic<ID3D11DeviceContext*> sceneContext{nullptr};
void request_scene(const Settings& s,int tick,UINT w,UINT h){
    bool active=demo_world_request(&s.fish,&s.lens,w,h,tick>=0);
    sceneContext.store(active?context.Get():nullptr,std::memory_order_release);
}
void world_flares(const MvmLens& lens,UINT w,UINT h,ID3D11RenderTargetView* target){
    if((lens.flags&5)==5||!SceneLights::cycles_lights_info().count||!ui||ui->FrameCount==0)return;
    SceneLights::View view{};view.width=float(w);view.height=float(h);
    if(!SceneLights::demo_lens_view(&view))return;
    ImGui::SetCurrentContext(ui);
    if(!ui->IO.Fonts->TexData||ui->IO.Fonts->TexData->Status!=ImTextureStatus_OK)return;
    // Separate list: the actual UI frame (including input) still runs once at Present.
    ImDrawList list(ImGui::GetDrawListSharedData());
    list._ResetForNewFrame();list.PushTexture(ui->IO.Fonts->TexRef);
    list.PushClipRect({0,0},{view.width,view.height});
    lighting::optics(view,&list);
    if(!list.VtxBuffer.Size)return;
    ImDrawData data;data.Valid=true;data.DisplaySize={view.width,view.height};data.FramebufferScale={1,1};
    data.AddDrawList(&list);
    // These stages and the output merger are not saved by the ImGui backend.
    ComPtr<ID3D11HullShader> hs;ComPtr<ID3D11DomainShader> ds;ComPtr<ID3D11ComputeShader> cs;
    context->HSGetShader(&hs,nullptr,nullptr);context->DSGetShader(&ds,nullptr,nullptr);context->CSGetShader(&cs,nullptr,nullptr);
    ID3D11RenderTargetView* old[8]{};ComPtr<ID3D11DepthStencilView> depth;
    context->OMGetRenderTargets(8,old,&depth);
    context->OMSetRenderTargets(1,&target,nullptr);
    ImGui_ImplDX11_RenderDrawData(&data);
    context->OMSetRenderTargets(8,old,depth.Get());for(auto p:old)if(p)p->Release();
    context->HSSetShader(hs.Get(),nullptr,0);context->DSSetShader(ds.Get(),nullptr,0);context->CSSetShader(cs.Get(),nullptr,0);
}
void after_world(ID3D11DeviceContext* ctx){
    if(sceneContext.load(std::memory_order_acquire)!=ctx)return;
    ComPtr<ID3D11PixelShader> ps;ctx->PSGetShader(&ps,nullptr,nullptr);
    if(!ps)return;
    static constexpr GUID debugName={0x429b8c22,0x9188,0x4b0c,{0x87,0x42,0xac,0xb0,0xbf,0x85,0xc2,0x00}};
    char name[512]{};UINT bytes=sizeof(name);
    if(FAILED(ps->GetPrivateData(debugName,&bytes,name))||!demo_world_shader(name,bytes))return;
    ComPtr<ID3D11RenderTargetView> target;ctx->OMGetRenderTargets(1,&target,nullptr);
    if(!target)return;
    D3D11_RENDER_TARGET_VIEW_DESC view{};target->GetDesc(&view);
    if(view.ViewDimension!=D3D11_RTV_DIMENSION_TEXTURE2DMS&&
       (view.ViewDimension!=D3D11_RTV_DIMENSION_TEXTURE2D||view.Texture2D.MipSlice))return;
    ComPtr<ID3D11Resource> res;target->GetResource(&res);
    ComPtr<ID3D11Texture2D> texture;if(FAILED(res.As(&texture)))return;
    D3D11_TEXTURE2D_DESC d{};texture->GetDesc(&d);
    D3D11_VIEWPORT viewport{};UINT count=1;ctx->RSGetViewports(&count,&viewport);
    if(d.ArraySize!=1||count!=1||viewport.TopLeftX!=0||viewport.TopLeftY!=0||
       viewport.Width!=float(d.Width)||viewport.Height!=float(d.Height))return;
    std::lock_guard guard(lock);
    FishMap map{};MvmLens lens{};
    if(ctx!=context.Get()||!demo_world_begin(d.Width,d.Height,&map,&lens))return;
    sceneContext.store(nullptr,std::memory_order_release);
    if(lens.flags&1)mvm::gpu.render(lens,texture.Get(),target.Get());
    world_flares(lens,d.Width,d.Height,target.Get());
    if(map.radius>0)mvm::fishGpu.distort(map,texture.Get(),target.Get());
}
