#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <wincodec.h>
#include <wrl/client.h>
#include <algorithm>
#include <atomic>
#include <mutex>
#include <vector>
#include "Theme.h"
#include "SceneLights.h"
#include <d3dcompiler.h>
#include <string>
#include "LensFxShaders.h"
#include "imgui_internal.h"
#include "imgui_impl_dx11.h"
#include "imgui_impl_win32.h"
using Microsoft::WRL::ComPtr;
static ImVec4 U32ToVec4(ImU32 c){return ImGui::ColorConvertU32ToFloat4(c);}
ImU32 Theme::Accent(float a){return IM_COL32(130,90,255,int(255*a));}
#include "theme_apply.inc"
#include "catalog.inc"
#include "clips.inc"
#include "gloves.inc"
#include "models.inc"
struct Section{unsigned flags;int material;float color[4];};
struct Sun{unsigned flags;float color[3],brightness,dir[3],speed,yaw,pitch;};
struct GrenadeProfile{unsigned enabled;int pull,over,middle,under;};
struct AnimProfile{unsigned enabled;int global,weapons[_countof(anim_weapons)][5];GrenadeProfile grenades;};
extern "C" bool CyclesDemoGlovePendingV1(size_t,int);
extern "C" int CyclesDemoKnifeFinishModelV1(size_t,int);
struct PaintEntry{uint16_t id,seed;float wear;};
extern "C" int CyclesDemoPaintStatusV1(uint16_t,uint16_t,float,bool);
extern "C" int CyclesDemoComboWheelV1(int,int,float,bool,bool);
extern "C" bool CyclesDemoGlovePaintableV1(size_t);
struct GlovePaint{unsigned seed;float wear;};
struct Enhanced{
    unsigned flags;float darkness,color[3],density,anisotropy,distance;
    int packs[6];float flash[4],he[4];int sky;float yaw,tilt,roll,exposure,speed;
};
static_assert(sizeof(Enhanced)==112);
struct DeathTuning{int mode,clip;float blendIn,blendOutFraction,strength;};
extern "C" unsigned CyclesDemoDeathBanksV1();
extern "C" bool CyclesDemoDeathNameV1(int,char (*)[48]);
extern "C" void CyclesDemoPlayingClipV1(const DeathTuning*,char (*)[96]);
struct Settings{Section section[7];PaintEntry finishes[65][FINISH_MODELS];AnimProfile animation;int target;int glove,personal_glove[65],agents[65],knives[65];unsigned physics;Sun sun;unsigned sway;GlovePaint glovePaints[65][_countof(gloves)];int ragdollSeed;Enhanced enhanced;DeathTuning death;int deathTarget,deathClips[65];CameraShake shake;MvmLens lens;Fish fish;};
extern "C" int CyclesDemoDeathPreviewV1(int,double,int*);
extern "C" void CyclesDemoNamesV1(char (*)[65][64]);
extern "C" void CyclesDemoRequestUnloadV1();
extern "C" int CyclesDemoKeyEventV1(unsigned,bool);
extern "C" int CyclesDemoMenuKeysV1(unsigned char (*)[2][4],int*);
extern "C" void CyclesDemoCaptureKeyV1(int);
extern "C" void CyclesDemoResetMenuKeysV1();
extern "C" void CyclesDemoSaveMenuKeysV1();
extern "C" unsigned CyclesDemoRuntimeStatusV1();
extern "C" bool CyclesDemoAssetPathV1(const wchar_t*,wchar_t*,size_t);
extern "C" int CyclesDemoSubmittedSeedV1(int);
extern IMGUI_IMPL_API LRESULT ImGui_ImplWin32_WndProcHandler(HWND,UINT,WPARAM,LPARAM);
namespace {
#include "widgets.inc"
std::recursive_mutex lock; ImGuiContext* ui=nullptr;bool open=true;int page=0,section=0; HWND window=nullptr;
ComPtr<ID3D11Device> device;ComPtr<ID3D11DeviceContext> context;
ComPtr<ID3D11ShaderResourceView> portraits;
ComPtr<ID3D11BlendState> additive;
#include "mvm.inc"
bool portraitTried=false;
void load_atlas(const wchar_t* path,UINT width,UINT height,ComPtr<ID3D11ShaderResourceView>& texture){
    if(!device)return;
    wchar_t filename[32768];
    if(!CyclesDemoAssetPathV1(path,filename,_countof(filename)))return;
    HRESULT apartment=CoInitializeEx(nullptr,COINIT_MULTITHREADED);
    if(FAILED(apartment)&&apartment!=RPC_E_CHANGED_MODE)return;
    {
        ComPtr<IWICImagingFactory> f;ComPtr<IWICBitmapDecoder> d;ComPtr<IWICBitmapFrameDecode> b;ComPtr<IWICFormatConverter> c;
        UINT w=0,h=0;
        if(SUCCEEDED(CoCreateInstance(CLSID_WICImagingFactory,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&f)))&&
           SUCCEEDED(f->CreateDecoderFromFilename(filename,nullptr,GENERIC_READ,WICDecodeMetadataCacheOnLoad,&d))&&
           SUCCEEDED(d->GetFrame(0,&b))&&SUCCEEDED(b->GetSize(&w,&h))&&w==width&&h==height&&
           SUCCEEDED(f->CreateFormatConverter(&c))&&SUCCEEDED(c->Initialize(b.Get(),GUID_WICPixelFormat32bppRGBA,WICBitmapDitherTypeNone,nullptr,0,WICBitmapPaletteTypeCustom))){
            std::vector<BYTE> pixels(size_t(w)*h*4);
            if(SUCCEEDED(c->CopyPixels(nullptr,w*4,UINT(pixels.size()),pixels.data()))){
                D3D11_TEXTURE2D_DESC desc{};desc.Width=w;desc.Height=h;desc.MipLevels=1;desc.ArraySize=1;
                desc.Format=DXGI_FORMAT_R8G8B8A8_UNORM;desc.SampleDesc.Count=1;desc.Usage=D3D11_USAGE_IMMUTABLE;desc.BindFlags=D3D11_BIND_SHADER_RESOURCE;
                D3D11_SUBRESOURCE_DATA data{pixels.data(),w*4,0};ComPtr<ID3D11Texture2D> tex;
                if(SUCCEEDED(device->CreateTexture2D(&desc,&data,&tex)))device->CreateShaderResourceView(tex.Get(),nullptr,&texture);
            }
        }
    }
    if(SUCCEEDED(apartment))CoUninitialize();
}
void release_skin_art();
void release_death_art();
bool init(IDXGISwapChain* swap,HWND hwnd){
    ComPtr<ID3D11Device> dev;if(FAILED(swap->GetDevice(IID_PPV_ARGS(&dev))))return false;
    if(ui && dev.Get()==device.Get()&&window==hwnd){ImGui::SetCurrentContext(ui);return true;}
    if(ui){ImGui::SetCurrentContext(ui);ImGui_ImplWin32_Shutdown();ImGui_ImplDX11_Shutdown();ImGui::DestroyContext(ui);ui=nullptr;}
    portraits.Reset();portraitTried=false;release_skin_art();release_death_art();additive.Reset();mvm::gpu={};mvm::fishGpu={};
    window=hwnd;device=dev;dev->GetImmediateContext(context.ReleaseAndGetAddressOf());
    ui=ImGui::CreateContext();auto& io=ImGui::GetIO();io.IniFilename=nullptr;io.LogFilename=nullptr;
    wchar_t dir[MAX_PATH];if(GetWindowsDirectoryW(dir,MAX_PATH)){
        char font[MAX_PATH];snprintf(font,sizeof font,"%ls\\Fonts\\segoeui.ttf",dir);
        if(GetFileAttributesA(font)!=INVALID_FILE_ATTRIBUTES)Theme::FontRegular=io.Fonts->AddFontFromFileTTF(font,15);
        snprintf(font,sizeof font,"%ls\\Fonts\\segoeuib.ttf",dir);
        if(GetFileAttributesA(font)!=INVALID_FILE_ATTRIBUTES)Theme::FontBold=io.Fonts->AddFontFromFileTTF(font,22);
    }
    io.ConfigFlags|=ImGuiConfigFlags_NavEnableKeyboard;Theme::Apply();
    if(!ImGui_ImplWin32_Init(hwnd)){ImGui::DestroyContext(ui);ui=nullptr;return false;}
    if(!ImGui_ImplDX11_Init(dev.Get(),context.Get())){ImGui_ImplWin32_Shutdown();ImGui::DestroyContext(ui);ui=nullptr;return false;}return true;
}
bool flag(const char* label,unsigned& bits,unsigned mask,float reserve=0){
    ImGui::PushID(label);auto p=ImGui::GetCursorScreenPos();
    bool clicked=ImGui::InvisibleButton("row",{std::max(1.f,ImGui::GetContentRegionAvail().x-reserve),ROW_HEIGHT},ImGuiButtonFlags_EnableNav);
    if(clicked)bits^=mask;CheckMark(ImGui::GetWindowDrawList(),p,label,bits&mask,ImGui::IsItemHovered());
    ImGui::RenderNavCursor(ImGui::GetCurrentContext()->LastItemData.Rect,ImGui::GetItemID());ImGui::PopID();return clicked;
}
bool list(const char* label,int& index,const char*const* items,int count){
    ImGui::PushID(label);float w=ImGui::GetContentRegionAvail().x*.58f;
    bool hovered=false;const auto& io=ImGui::GetIO();
    ComboHeader(label,items[index],"choices",io.KeyCtrl,&hovered);
    const int next=CyclesDemoComboWheelV1(index,count,io.MouseWheel,io.KeyCtrl,hovered&&!ImGui::IsPopupOpen("choices"));
    bool changed=next!=index;index=next;
    ImGui::SetNextWindowSizeConstraints({w,0},{std::max(w,240.f),320});
    ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding,{6,6});ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing,{4,2});
    if(ImGui::BeginPopup("choices")){
        for(int i=0;i<count;++i){
            ImGui::PushID(i);
            if(ImGui::Selectable(items[i],i==index)){index=i;changed=true;}
            ImGui::PopID();
        }
        ImGui::EndPopup();
    }
    ImGui::PopStyleVar(2);ImGui::PopID();return changed;
}
bool slider(const char* label,float& value,float lo,float hi,const char* fmt){
    ImGui::PushID(label);auto p=ImGui::GetCursorScreenPos();float w=ImGui::GetContentRegionAvail().x;
    ImGui::GetWindowDrawList()->AddText({p.x,p.y+(ImGui::GetFrameHeight()-ImGui::GetFontSize())*.5f},Theme::TextDim,label);
    ImGui::SetCursorScreenPos({p.x+w*.42f,p.y});ImGui::SetNextItemWidth(w*.58f);
    bool changed=ImGui::SliderFloat("##slider",&value,lo,hi,fmt,ImGuiSliderFlags_AlwaysClamp);ImGui::PopID();return changed;
}
#include "enhanced.inc"
#include "skin_browser.inc"
#include "death_gallery.inc"
#include "lighting.inc"
#include "world_optics.inc"
bool fisheye_menu(Fish& f){
    auto old=f;
    ImGui::PushID("fish");
    flag("Fisheye",f.enabled,1,62);
    if(f.enabled){
        ImGui::SameLine();if(ImGui::SmallButton("Reset"))demo_fish_reset(&f);
        if(mvm::fishGpu.failed)ImGui::TextDisabled("Fisheye shader unavailable");
        else if(demo_world_missing())ImGui::TextDisabled("Fisheye paused: waiting for the pre-HUD scene");
        const char* modes[]={"Full frame","Circular"};
        list("Projection",f.circular,modes,2);
        slider("Strength",f.strength,0,1,"%.2f");
        slider("Scene zoom",f.zoom,1,2.5f,"%.2fx");
        if(f.zoom>1&&!demo_optical_active())ImGui::TextDisabled("Digital zoom. Optical zoom requires HLAE.");
        if(f.circular){
            slider("Lens size",f.size,.25f,3,"%.2fx");
            slider("Horizontal stretch",f.stretchX,.25f,3,"%.2fx");
            slider("Vertical stretch",f.stretchY,.25f,3,"%.2fx");
        }
        slider("Vignette",f.vignette,0,1,"%.2f");
        slider("Chromatic aberration",f.chromatic,0,1,"%.2f");
        if(f.chromatic>0)slider("Asymmetry",f.asymmetry,0,1,"%.2f");
    }
    ImGui::PopID();
    return memcmp(&old,&f,sizeof(f))!=0;
}
void bind_row(const char* label,const unsigned char (&keys)[4],int index,int capture){
    char name[160]{};
    if(capture==index)strcpy_s(name,"Press a key combination");
    else for(auto vk:keys)if(vk){
        wchar_t wide[48]{};char key[64]{};
        auto scan=MapVirtualKeyW(vk,MAPVK_VK_TO_VSC_EX);
        const bool extended=(scan&0xff00)||(vk>=VK_PRIOR&&vk<=VK_DOWN)||vk==VK_INSERT||vk==VK_DELETE||vk==VK_DIVIDE;
        LONG param=((scan&255)<<16)|(extended?1<<24:0);
        if(GetKeyNameTextW(param,wide,_countof(wide)))WideCharToMultiByte(CP_UTF8,0,wide,-1,key,_countof(key),nullptr,nullptr);
        if(!key[0])snprintf(key,sizeof(key),"VK %u",vk);
        if(name[0])strcat_s(name," + ");
        strncat_s(name,key,_TRUNCATE);
    }
    if(!name[0])strcpy_s(name,"Unbound");
    ImGui::PushID(index);
    auto p=ImGui::GetCursorScreenPos();float w=ImGui::GetContentRegionAvail().x;
    ImGui::GetWindowDrawList()->AddText({p.x,p.y+(ROW_HEIGHT-ImGui::GetFontSize())*.5f},Theme::TextDim,label);
    ImGui::SetCursorScreenPos({p.x+w*.42f,p.y});
    if(ImGui::Button(name,{w*.58f,ROW_HEIGHT}))CyclesDemoCaptureKeyV1(capture==index?-1:index);
    ImGui::PopID();
}
extern "C" int CyclesDemoConfigSaveV1(const Settings*);
extern "C" int CyclesDemoConfigLoadV1(Settings*);
void menu_settings(Settings* s,bool& edited){
    unsigned char keys[2][4]{};int status=0;
    int capture=CyclesDemoMenuKeysV1(&keys,&status);
    ImGui::TextDisabled("MENU KEYS");
    bind_row("Open / close",keys[0],0,capture);
    bind_row("Alternative",keys[1],1,capture);
    if(capture>=0)ImGui::TextDisabled("Release to apply. Esc cancels; Backspace clears.");
    float each=(ImGui::GetContentRegionAvail().x-ImGui::GetStyle().ItemSpacing.x)*.5f;
    if(ImGui::Button("Save keys",{each,26}))CyclesDemoSaveMenuKeysV1();
    ImGui::SameLine();
    if(ImGui::Button("Reset keys",{each,26}))CyclesDemoResetMenuKeysV1();
    if(status)ImGui::TextDisabled("%s",status>0?"Menu keys saved":"Could not save menu keys");
    ImGui::SeparatorText("Configuration");
    static const char* message=nullptr;
    bool save=ImGui::Button("Save config",{each,28});
    ImGui::SameLine();
    bool load=ImGui::Button("Load config",{each,28});
    if(save||load){
        int rc=save?CyclesDemoConfigSaveV1(s):CyclesDemoConfigLoadV1(s);
        edited|=load&&rc==1;
        message=rc==1?(save?"Config saved":"Config loaded"):rc==0?"No saved config":
            rc==-2?"Invalid or incompatible config":save?"Could not save config":"Could not read config";
    }
    if(message)ImGui::TextDisabled("%s",message);
    ImGui::SeparatorText("Session");
    unsigned runtime=CyclesDemoRuntimeStatusV1();
    if((runtime&15)!=15)ImGui::TextDisabled("Runtime: render %s, game %s, sun %s, materials %s",
        runtime&1?"ready":"waiting",runtime&2?"ready":"waiting",runtime&4?"ready":"waiting",runtime&8?"ready":"waiting");
    if(ImGui::Button("Unload",{ImGui::GetContentRegionAvail().x,28})) {
        CyclesDemoCaptureKeyV1(-1);open=false;CyclesDemoRequestUnloadV1();
    }
}
void animations(AnimProfile& a,bool& edited){
    static const char*const banks[]={"Original","mazafaka_strike","CS2 2025"};
    ImGui::SeparatorText("All weapons");
    edited|=flag("Addon animations",a.enabled,1);
    edited|=list("Set",a.global,banks,_countof(banks));
    ImGui::SeparatorText("Weapon overrides");
    static int gun=0;list("Weapon",gun,anim_weapons,_countof(anim_weapons));
    static const char*const parts[]={"Own animations","Draw","Inspect","Reload","Attack"};
    int parent=a.enabled?a.global:0;
    for(int i=0;i<5;++i){
        auto& own=a.weapons[gun][i];unsigned on=own>=0;
        int selected=on?own:parent;
        ImGui::PushID(i);
        // Same check/combo row as Cycles: choosing a source enables the override.
        const auto p=ImGui::GetCursorScreenPos();const float w=ImGui::GetContentRegionAvail().x;
        if(flag(parts[i],on,1,w*.58f)){own=on?selected:-1;edited=true;}
        ImGui::SetCursorScreenPos(p);
        if(list("##bank",selected,banks,_countof(banks))){own=selected;edited=true;}
        if(!i&&own>=0)parent=own;
        ImGui::PopID();
    }
    ImGui::SeparatorText("Grenades");
    auto& g=a.grenades;
    edited|=flag("COD grenade animations",g.enabled,1);
    if(g.enabled){
        static const char*const pull[]={"CS2","COD"},*const throws[]={"CS2","Frag","Flash"};
        edited|=list("Pull pin",g.pull,pull,_countof(pull));
        edited|=list("LMB",g.over,throws,_countof(throws));
        edited|=list("LMB + RMB",g.middle,throws,_countof(throws));
        edited|=list("RMB",g.under,throws,_countof(throws));
    }
}
}
extern "C" int demo_input(HWND w,UINT msg,WPARAM wp,LPARAM lp){
    std::lock_guard guard(lock);
    if(msg==WM_KILLFOCUS){CyclesDemoKeyEventV1(0,false);SceneLights::cycles_lights_release();}
    if(msg==WM_KEYDOWN||msg==WM_SYSKEYDOWN||msg==WM_KEYUP||msg==WM_SYSKEYUP){
        auto out=CyclesDemoKeyEventV1(unsigned(wp),msg==WM_KEYDOWN||msg==WM_SYSKEYDOWN);
        if(out==2){open=!open;if(!open)SceneLights::cycles_lights_release();return 1;}
        if(out==1)return 1;
    }
    if(!ui||!open||window!=w)return 0;
    ImGui::SetCurrentContext(ui);ImGui_ImplWin32_WndProcHandler(w,msg,wp,lp);const auto& io=ImGui::GetIO();
    if(page==5&&msg>=WM_MOUSEFIRST&&msg<=WM_MOUSELAST)return 1;
    return (io.WantCaptureMouse&&(msg>=WM_MOUSEFIRST&&msg<=WM_MOUSELAST))||
        (io.WantCaptureKeyboard&&(msg>=WM_KEYFIRST&&msg<=WM_KEYLAST));
}
extern "C" void demo_after_world(ID3D11DeviceContext* ctx){after_world(ctx);}
#ifdef CYCLES_OFFLINE_UI
extern "C" void fixture_arm_scene(Settings* s,UINT w,UINT h){request_scene(*s,1,w,h);}
#endif
extern "C" void demo_show(int yes){std::lock_guard guard(lock);open=yes!=0;if(!open){CyclesDemoCaptureKeyV1(-1);SceneLights::cycles_lights_release();}}
extern "C" void demo_page(int which){std::lock_guard guard(lock);if(page==5&&which!=5)SceneLights::cycles_lights_release();page=which;}
extern "C" void demo_shutdown(){
    std::lock_guard guard(lock);
    sceneContext.store(nullptr);
    if(ui){ImGui::SetCurrentContext(ui);ImGui_ImplDX11_Shutdown();ImGui_ImplWin32_Shutdown();ImGui::DestroyContext(ui);ui=nullptr;}
    window=nullptr;portraits.Reset();release_skin_art();release_death_art();additive.Reset();mvm::gpu={};mvm::fishGpu={};context.Reset();device.Reset();
}
extern "C" int demo_draw(IDXGISwapChain* swap,Settings* s,int tick){
    std::lock_guard guard(lock);
    sceneContext.store(nullptr);
    FishMap map{};bool composed=demo_world_result(&map);
    if(mvm::fishGpu.failed)map={};
    if(!open&&(tick<0||(!s->fish.enabled&&!(s->lens.flags&1)&&!SceneLights::cycles_lights_info().count))){
        demo_world_request(&s->fish,&s->lens,0,0,false);return 0;
    }
    DXGI_SWAP_CHAIN_DESC desc{};
    if(FAILED(swap->GetDesc(&desc))||!init(swap,desc.OutputWindow))return 0;
    ComPtr<ID3D11Texture2D> back;ComPtr<ID3D11RenderTargetView> target;
    if(FAILED(swap->GetBuffer(0,IID_PPV_ARGS(&back)))||FAILED(device->CreateRenderTargetView(back.Get(),nullptr,&target)))return 0;
    D3D11_TEXTURE2D_DESC d{};back->GetDesc(&d);
    if(!composed&&tick>=0&&(s->lens.flags&1))mvm::gpu.render(s->lens,back.Get(),target.Get());
    if(!open&&(composed||!SceneLights::cycles_lights_info().count)){
        request_scene(*s,tick,d.Width,d.Height);
        return 0;
    }
    ImGui_ImplDX11_NewFrame();ImGui_ImplWin32_NewFrame();
#ifdef CYCLES_OFFLINE_UI
    // Hidden WARP frames run without vsync. Advance the widget clock at 60 Hz.
    ImGui::GetIO().DeltaTime=1.f/60.f;
#endif
    ImGui::NewFrame();
    auto area=ImGui::GetIO().DisplaySize;
    bool edited=false;
    auto oldLens=s->lens;
    lighting::render(area,tick,open&&page==5,s->lens,composed,map);
    edited|=memcmp(&oldLens,&s->lens,sizeof(oldLens))!=0;
    if(open&&page!=5){
    ImGui::SetNextWindowSize({std::min(780.f,area.x),std::min(640.f,area.y)},ImGuiCond_FirstUseEver);
    ImGui::SetNextWindowPos({area.x*.5f,area.y*.5f},ImGuiCond_FirstUseEver,{.5f,.5f});
    ImGui::SetNextWindowSizeConstraints({std::min(640.f,area.x),std::min(484.f,area.y)},area);
    if(ImGui::Begin("cycles_demo",&open,ImGuiWindowFlags_NoTitleBar|ImGuiWindowFlags_NoCollapse)){
        auto wp=ImGui::GetWindowPos();float sidebar=160;float height=ImGui::GetWindowHeight();auto dl=ImGui::GetWindowDrawList();
        dl->AddRectFilled(wp,{wp.x+sidebar,wp.y+height},Theme::SidebarBg);dl->AddLine({wp.x+sidebar,wp.y},{wp.x+sidebar,wp.y+height},Theme::Border);
        ImGui::SetCursorPos({20,18});ImGui::PushFont(Theme::FontBold,22);ImGui::TextColored(U32ToVec4(Theme::Accent()),"cycles");ImGui::PopFont();
        ImGui::SetCursorPos({20,44});ImGui::TextDisabled("demo");
        ImGui::SetCursorPos({10,84});if(TabItem("Visuals",page==0,sidebar-20))page=0;
         ImGui::SetCursorPos({10,120});if(TabItem("Skins",page==1,sidebar-20))page=1;
          ImGui::SetCursorPos({10,156});if(TabItem("Animations",page==3,sidebar-20))page=3;
          ImGui::SetCursorPos({10,192});if(TabItem("Enhanced visuals",page==4,sidebar-20))page=4;
          ImGui::SetCursorPos({10,228});if(TabItem("Lens flares & lights",page==5,sidebar-20))page=5;
          ImGui::SetCursorPos({10,264});if(TabItem("Settings",page==2,sidebar-20))page=2;
         if(page!=2){unsigned char keys[2][4]{};int status=0;if(CyclesDemoMenuKeysV1(&keys,&status)>=0)CyclesDemoCaptureKeyV1(-1);}
        ImGui::SetCursorPos({sidebar+12,18});ImGui::BeginGroup();
          ImGui::TextUnformatted(page==0?"Visuals / World":page==1?"Skins / Players":page==3?"Weapon animations":page==4?"Enhanced visuals":"Settings");
        ImGui::PushStyleVar(ImGuiStyleVar_WindowPadding,{12,10});ImGui::PushStyleVar(ImGuiStyleVar_ItemSpacing,{8,4});
        ImGui::PushStyleColor(ImGuiCol_ChildBg,Theme::CardBg);
        if(page==0)ImGui::BeginChild("VisualsScroll",{-1,ImGui::GetContentRegionAvail().y-28},0,ImGuiWindowFlags_NoBackground);
        if(page==4)ImGui::SetNextWindowSizeConstraints({0,0},{FLT_MAX,ImGui::GetContentRegionAvail().y-28});
        ImGui::BeginChild(page==4?"Effects":"Card",{-1,0},ImGuiChildFlags_Borders|ImGuiChildFlags_AutoResizeY|ImGuiChildFlags_AlwaysUseWindowPadding);
          if(page==4)edited|=enhanced_menu(s->enhanced,tick);
          else if(page==0){
             edited|=flag("Custom ragdoll physics",s->physics,1);
             if(s->physics){
                 auto p=ImGui::GetCursorScreenPos();float w=ImGui::GetContentRegionAvail().x;
                 ImGui::AlignTextToFramePadding();ImGui::TextDisabled("Ragdoll seed");
                 ImGui::SameLine();ImGui::SetCursorScreenPos({p.x+w*.42f,p.y});
                 ImGui::SetNextItemWidth(w*.58f);
                 if(ImGui::InputInt("##ragdoll-seed",&s->ragdollSeed,1,100)){
                     s->ragdollSeed=std::clamp(s->ragdollSeed,0,9999);edited=true;
                 }
                 auto& d=s->death;
                 const char* types[]={"Physics","Baked clip + physics"};
                 edited|=list("Ragdoll type",d.mode,types,2);
                 if(d.mode==1){
                     edited|=death_gallery(*s);
                     if(s->deathTarget)ImGui::TextDisabled("Shared settings");
                     edited|=slider("Blend in",d.blendIn,0,1,"%.2f s");
                     float tail=d.blendOutFraction*100;
                     if(slider("Blend out",tail,0,100,"%.0f%%")){d.blendOutFraction=tail/100;edited=true;}
                     float percent=d.strength*100;
                     if(slider("Strength",percent,10,100,"%.0f%%")){d.strength=percent/100;edited=true;}
                 }
                 if(tick>=0){
                     int count=CyclesDemoSubmittedSeedV1(s->ragdollSeed);
                     if(count>0&&d.mode==1){
                         char playing[96]{};
                         CyclesDemoPlayingClipV1(&d,&playing);
                         ImGui::TextDisabled("%s   Seed: %d   Bodies: %d",playing[0]?playing:"Updating clip...",s->ragdollSeed,count);
                     }
                     else if(count>0)ImGui::TextDisabled("Applied seed: %d   Custom bodies: %d",s->ragdollSeed,count);
                     else if(count<0)ImGui::TextDisabled("Updating pose...");
                     else ImGui::TextDisabled("No custom bodies. Replay from before the death.");
                 }
             }
             edited|=flag("Camera sway",s->sway,1);
             auto& sh=s->shake;
             edited|=flag("Camera shake",sh.enabled,1);
             if(sh.enabled){
                 ImGui::PushID("shake");
                 if(!GetModuleHandleW(L"AfxHookSource2.dll"))ImGui::TextDisabled("Camera shake requires HLAE");
                 edited|=flag("Freecam: last to ownLast",sh.freecam,1);
                 if(ImGui::IsItemHovered())ImGui::SetTooltip("Use for mirv_input offsetMode last. Restores last when switched off.");
                 edited|=slider("Amplitude",sh.amount,0,5,"%.2f");
                 edited|=slider("Frequency",sh.speed,.05f,30,"%.2f Hz");
                 edited|=slider("Fine shake",sh.detail,0,1,"%.2f");
                 float seed=float(sh.seed);
                 if(slider("Seed",seed,0,9999,"%.0f")){sh.seed=int(seed);edited=true;}
                 const char* pos[]={"Forward","Side","Vertical"},*rot[]={"Pitch","Yaw","Roll"};
                 for(int i=0;i<3;i++)edited|=slider(pos[i],sh.position[i],0,20,"%.3f u");
                 for(int i=0;i<3;i++)edited|=slider(rot[i],sh.angles[i],0,10,"%.3f deg");
                 edited|=slider("FOV",sh.fov,0,10,"%.3f deg");
                 ImGui::PopID();
             }
             edited|=fisheye_menu(s->fish);
             ImGui::Separator();
             ImGui::TextDisabled("WORLD COLOUR");
            const char* sections[]={"All world","Map geometry","Props","Foliage","Sky","Clouds","Sun disc"};
            list("Section",section,sections,7);
            auto& item=s->section[section];edited|=flag("Colour",item.flags,1,32);
            ImGui::SameLine();edited|=ImGui::ColorEdit3("##Colour",item.color,ImGuiColorEditFlags_NoInputs);
             ImGui::EndChild();
             ImGui::BeginChild("SunAndShadows",{-1,0},ImGuiChildFlags_Borders|ImGuiChildFlags_AutoResizeY|ImGuiChildFlags_AlwaysUseWindowPadding);
             ImGui::TextDisabled("SUN & SHADOWS");
             auto& sun=s->sun;
             edited|=flag("Sun colour",sun.flags,1,32);ImGui::SameLine();
             edited|=ImGui::ColorEdit3("##Sun colour",sun.color,ImGuiColorEditFlags_NoInputs);
             if(sun.flags&1)edited|=slider("Sun brightness",sun.brightness,0,5,"%.2f");
             edited|=flag("Shadow direction",sun.flags,2);
             if(sun.flags&2){edited|=slider("Shadow X",sun.dir[0],-1,1,"%.2f");edited|=slider("Shadow Y",sun.dir[1],-1,1,"%.2f");edited|=slider("Shadow Z",sun.dir[2],-1,1,"%.2f");}
             edited|=flag("Animate sun",sun.flags,4);
             if(sun.flags&4){edited|=slider("Sun speed",sun.speed,0,90,"%.0f deg/s");edited|=slider("Sun swing",sun.yaw,0,180,"%.0f deg");edited|=slider("Sun height swing",sun.pitch,0,45,"%.0f deg");}
          }else if(page==1){
             char roster[65][64]{};CyclesDemoNamesV1(&roster);
             int slots[65]{},nPlayers=1,currentPlayer=0;const char* players[65]={"All players"};
             for(int i=1;i<=64;++i)if(roster[i][0]){if(i==s->target)currentPlayer=nPlayers;slots[nPlayers]=i;players[nPlayers++]=roster[i];}
             if(s->target&&!currentPlayer){currentPlayer=nPlayers;slots[nPlayers]=s->target;players[nPlayers++]="Player unavailable";}
             if(list("Player",currentPlayer,players,nPlayers)){s->target=slots[currentPlayer];edited=true;}
             const int target=s->target;
              edited|=CyclesDemoSkinPanelV1(s,players[currentPlayer]);
              int glove=target?s->personal_glove[target]:s->glove;
              if(tick>=0&&CyclesDemoGlovePendingV1(target,glove?glove:s->glove))ImGui::TextDisabled("Glove model changes on the next demo tick");
          }else if(page==3)animations(s->animation,edited);else menu_settings(s,edited);
        ImGui::EndChild();if(page==0)ImGui::EndChild();
        ImGui::PopStyleColor();ImGui::PopStyleVar(2);
        if(tick>=0)ImGui::TextDisabled("Demo tick %d",tick);
        else ImGui::TextDisabled("Open a demo to apply world and player changes");
        ImGui::EndGroup();
    }
    ImGui::End();}
    ImGui::Render();
    ID3D11RenderTargetView* old[D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT]{};ComPtr<ID3D11DepthStencilView> depth;
    context->OMGetRenderTargets(_countof(old),old,&depth);context->OMSetRenderTargets(1,target.GetAddressOf(),nullptr);
    ImGui_ImplDX11_RenderDrawData(ImGui::GetDrawData());context->OMSetRenderTargets(_countof(old),old,depth.Get());for(auto p:old)if(p)p->Release();
    request_scene(*s,tick,d.Width,d.Height);
    return edited;
}
