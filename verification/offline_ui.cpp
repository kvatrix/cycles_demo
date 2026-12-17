// Test-only Win32 bridge. No visible window, input dispatch or game process.
#include <windows.h>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <wrl/client.h>
#include "imgui.h"
using Microsoft::WRL::ComPtr;
extern "C" int demo_draw(IDXGISwapChain*,void*,int);
extern "C" void demo_page(int);
extern "C" void demo_show(int);
extern "C" void demo_shutdown();
extern "C" void demo_after_world(ID3D11DeviceContext*);
extern "C" void fixture_arm_scene(void*,UINT,UINT);
static HWND hwnd;
static ComPtr<IDXGISwapChain> swap;
static ComPtr<ID3D11Device> dev;
static ComPtr<ID3D11DeviceContext> ctx;
static ComPtr<ID3D11PixelShader> sceneShader,hudShader;
static bool shader(const char* name,ComPtr<ID3D11PixelShader>& ps){
    const char code[]="float4 main():SV_Target{return 1;}";
    ComPtr<ID3DBlob> blob;
    if(FAILED(D3DCompile(code,sizeof(code)-1,nullptr,nullptr,nullptr,"main","ps_5_0",0,0,&blob,nullptr))||
       FAILED(dev->CreatePixelShader(blob->GetBufferPointer(),blob->GetBufferSize(),nullptr,&ps)))return false;
    static constexpr GUID id={0x429b8c22,0x9188,0x4b0c,{0x87,0x42,0xac,0xb0,0xbf,0x85,0xc2,0x00}};
    return SUCCEEDED(ps->SetPrivateData(id,UINT(strlen(name)),name));
}
static void scene(void* s,ID3D11RenderTargetView* target,bool hudOnly=false){
    D3D11_VIEWPORT viewport{0,0,1280,720,0,1};
    ctx->RSSetViewports(1,&viewport);
    ctx->OMSetRenderTargets(1,&target,nullptr);
    fixture_arm_scene(s,1280,720);
    ctx->PSSetShader(hudShader.Get(),nullptr,0);
    demo_after_world(ctx.Get());
    if(!hudOnly){
        ctx->PSSetShader(sceneShader.Get(),nullptr,0);
        demo_after_world(ctx.Get());
        demo_after_world(ctx.Get()); // second draw in the pass must not warp twice
    }
    ctx->OMSetRenderTargets(0,nullptr,nullptr);
}
extern "C" bool fixture_start(int w,int h){
    hwnd=CreateWindowExW(0,L"STATIC",L"",WS_POPUP,0,0,w,h,nullptr,nullptr,nullptr,nullptr);
    DXGI_SWAP_CHAIN_DESC d{};d.BufferCount=1;d.BufferDesc.Width=w;d.BufferDesc.Height=h;
    d.BufferDesc.Format=DXGI_FORMAT_R8G8B8A8_UNORM;d.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;
    d.OutputWindow=hwnd;d.SampleDesc.Count=1;d.Windowed=TRUE;
    demo_page(1);demo_show(1);
    return hwnd&&SUCCEEDED(D3D11CreateDeviceAndSwapChain(nullptr,D3D_DRIVER_TYPE_WARP,nullptr,0,nullptr,0,
        D3D11_SDK_VERSION,&d,&swap,&dev,nullptr,&ctx))&&shader("csgo/post_process.vfx_ps",sceneShader)&&shader("panorama.vfx_ps",hudShader);
}
extern "C" void fixture_frame(void* s,float x,float y,bool down){
    if(ImGui::GetCurrentContext()){
        auto& io=ImGui::GetIO();io.AddMousePosEvent(x,y);io.AddMouseButtonEvent(0,down);
    }
    ComPtr<ID3D11Texture2D> back;swap->GetBuffer(0,IID_PPV_ARGS(&back));
    ComPtr<ID3D11RenderTargetView> view;dev->CreateRenderTargetView(back.Get(),nullptr,&view);
    float bg[]={.12f,.12f,.12f,1};ctx->ClearRenderTargetView(view.Get(),bg);
    scene(s,view.Get());
    demo_draw(swap.Get(),s,1);
}
extern "C" void fixture_image(void* s,const BYTE* p,int width){
    ComPtr<ID3D11Texture2D> back;swap->GetBuffer(0,IID_PPV_ARGS(&back));
    ctx->UpdateSubresource(back.Get(),0,nullptr,p,width*4,0);
    ComPtr<ID3D11RenderTargetView> view;dev->CreateRenderTargetView(back.Get(),nullptr,&view);
    scene(s,view.Get());
    demo_draw(swap.Get(),s,1);
}
extern "C" bool fixture_hud(void* s,bool hudOnly){
    ComPtr<ID3D11Texture2D> back,world;swap->GetBuffer(0,IID_PPV_ARGS(&back));
    D3D11_TEXTURE2D_DESC d{};back->GetDesc(&d);
    d.Format=DXGI_FORMAT_R8G8B8A8_TYPELESS;d.SampleDesc.Count=4;d.BindFlags=D3D11_BIND_RENDER_TARGET;
    if(FAILED(dev->CreateTexture2D(&d,nullptr,&world)))return false;
    D3D11_RENDER_TARGET_VIEW_DESC r{};r.Format=DXGI_FORMAT_R8G8B8A8_UNORM;r.ViewDimension=D3D11_RTV_DIMENSION_TEXTURE2DMS;
    ComPtr<ID3D11RenderTargetView> view;if(FAILED(dev->CreateRenderTargetView(world.Get(),&r,&view)))return false;
    float bg[]={.25f,.25f,.25f,1};ctx->ClearRenderTargetView(view.Get(),bg);
    scene(s,view.Get(),hudOnly);
    ctx->ResolveSubresource(back.Get(),0,world.Get(),0,r.Format);
    // HUD test chart: high-contrast lines both inside and outside the lens.
    UINT line[1280];for(int i=0;i<1280;i++)line[i]=(i&1)?0xff00ff00:0xffff00ff;
    D3D11_BOX box{0,300,0,1280,301,1};ctx->UpdateSubresource(back.Get(),0,&box,line,sizeof(line),0);
    demo_draw(swap.Get(),s,1);
    return true;
}
extern "C" bool fixture_pixels(BYTE* p){
    ComPtr<ID3D11Texture2D> back,staging;swap->GetBuffer(0,IID_PPV_ARGS(&back));
    D3D11_TEXTURE2D_DESC d{};back->GetDesc(&d);d.Usage=D3D11_USAGE_STAGING;
    d.BindFlags=0;d.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
    if(FAILED(dev->CreateTexture2D(&d,nullptr,&staging)))return false;
    ctx->CopyResource(staging.Get(),back.Get());D3D11_MAPPED_SUBRESOURCE m{};
    if(FAILED(ctx->Map(staging.Get(),0,D3D11_MAP_READ,0,&m)))return false;
    for(UINT i=0;i<d.Height;i++)memcpy(p+i*d.Width*4,(BYTE*)m.pData+i*m.RowPitch,d.Width*4);
    ctx->Unmap(staging.Get(),0);return true;
}
extern "C" void fixture_stop(){
    demo_shutdown();sceneShader.Reset();hudShader.Reset();swap.Reset();ctx.Reset();dev.Reset();DestroyWindow(hwnd);
}
