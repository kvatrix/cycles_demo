// SOURCE:MVM LensFx flare passes, adapted to the demo swap chain.
// The deferred context isolates game pipeline state and never retains the back buffer.
namespace mvm {
// Equisolid inverse projection in pixel space, as in T6Iris Lens.
static const char fishShader[]=R"HLSL(
cbuffer Lens : register(b0){
    float radius,bend,sine,zoom;
    float circle,chromatic,vignette,asymmetry;
    float2 axes,sourceAxes;
    float2 dimensions;
    float linearInput;
    float4 spectrum[17];
};
Texture2D scene : register(t0);
SamplerState linearClamp : register(s0);
SamplerState footprintFilter : register(s1);
float4 VS(uint id:SV_VertexID):SV_Position {
    return float4(id==2?3:-1,id==1?3:-1,0,1);
}
// Catmull-Rom reconstruction: merge the two positive lobes per axis
// into a bilinear sample, retaining the negative detail lobes.
float4 reconstruct(float2 uv,float2 dx,float2 dy){
    float2 footprint=float2(length(dx*dimensions),length(dy*dimensions));
    float shrink=smoothstep(1.05,1.8,max(footprint.x,footprint.y));
    float4 filtered=scene.SampleGrad(footprintFilter,uv,dx,dy);
    if(shrink>=1)return filtered;
    float2 pointPx=uv*dimensions-.5, base=floor(pointPx), t=pointPx-base;
    float2 a=-.5*t*(1-t)*(1-t), b=-.5*t*t*(1-t);
    float2 mid=1-a-b,w=t*(.5+t*(2-1.5*t))/mid;
    float3 xs=(base.x+float3(-.5,.5+w.x,2.5))/dimensions.x;
    float3 ys=(base.y+float3(-.5,.5+w.y,2.5))/dimensions.y;
    float3 wx=float3(a.x,mid.x,b.x),wy=float3(a.y,mid.y,b.y);
    float4 result=0;
    [unroll] for(int j=0;j<3;j++) [unroll] for(int i=0;i<3;i++)
        result+=scene.SampleLevel(linearClamp,float2(xs[i],ys[j]),0)*wx[i]*wy[j];
    // Restore local contrast only where the lens magnifies the source.
    // Limit overshoot at hard edges (fences, cables and text in the world).
    float2 texel=1/dimensions;
    float3 l=scene.SampleLevel(linearClamp,uv-float2(texel.x,0),0).rgb;
    float3 h=scene.SampleLevel(linearClamp,uv+float2(texel.x,0),0).rgb;
    float3 u=scene.SampleLevel(linearClamp,uv-float2(0,texel.y),0).rgb;
    float3 d=scene.SampleLevel(linearClamp,uv+float2(0,texel.y),0).rgb;
    float3 center=scene.SampleLevel(linearClamp,uv,0).rgb;
    float3 lo=min(center,min(min(l,h),min(u,d))), hi=max(center,max(max(l,h),max(u,d)));
    float3 detail=result.rgb-.25*(l+h+u+d);
    float gain=.48*(1-smoothstep(.55,1.05,min(footprint.x,footprint.y)));
    result.rgb=clamp(result.rgb+gain*detail,lo-.04*(hi-lo),hi+.04*(hi-lo));
    return lerp(max(0,result),filtered,shrink);
}
float4 FishPS(float4 pos:SV_Position):SV_Target {
    float2 p=(pos.xy-dimensions*.5)/(radius*axes);
    float r=length(p);
    float pixel=max(1e-6,fwidth(r));
    float t=r/zoom;
    float s=min(.7,t*sine);
    // tan(2*asin(s)), using the same parameters as Rust's picking ray.
    float k=(bend>0 && t>0)?2*s*sqrt(1-s*s)/((1-2*s*s)*t*bend):1;
    float2 delta=p*sourceAxes*(radius*k/zoom)/dimensions;
    float2 uv=.5+delta;
    float2 dx=ddx(uv),dy=ddy(uv);
    if(circle>.5 && r>=1) return float4(0,0,0,1);
    float4 color=reconstruct(uv,dx,dy);
    if(chromatic>0){
        // Radial and decentring terms in lens space (Lensfun ACM model).
        // Stable in camera coordinates: no screen noise or frame jitter.
        float r2=r*r;
        float2 tilt=float2(.095,-.068)*asymmetry;
        float2 field=p*(.06+r2*(.48+r2*.46))+2*dot(tilt,p)*p+tilt*r2;
        float2 spread=field*sourceAxes*(radius*k*chromatic/zoom)/dimensions;
        float weight=smoothstep(.03,1.15,length(spread*dimensions));
        if(weight>0){
            float3 energy=0;
            [unroll] for(int i=0;i<17;i++){
                float4 band=spectrum[i];
                float3 c=scene.SampleGrad(footprintFilter,uv+spread*band.w,dx,dy).rgb;
                energy+=(linearInput>0?c:c*c)*band.rgb;
            }
            color.rgb=lerp(color.rgb,linearInput>0?energy:sqrt(energy),weight);
        }
    }
    float edge=circle>.5?1-smoothstep(1-pixel,1,r):1;
    color.rgb*=edge*(1-vignette*smoothstep(.22,1.,r));
    return color;
}
)HLSL";
struct Image{
    ComPtr<ID3D11Texture2D> texture;
    ComPtr<ID3D11ShaderResourceView> srv;
    ComPtr<ID3D11RenderTargetView> target;
    UINT w=0,h=0;
    bool create(UINT width,UINT height,DXGI_FORMAT format=DXGI_FORMAT_R16G16B16A16_FLOAT,bool mips=false){
        w=width;h=height;
        D3D11_TEXTURE2D_DESC d{};d.Width=w;d.Height=h;d.ArraySize=d.SampleDesc.Count=1;
        d.Format=format;d.MipLevels=mips?0:1;d.MiscFlags=mips?D3D11_RESOURCE_MISC_GENERATE_MIPS:0;
        d.BindFlags=D3D11_BIND_RENDER_TARGET|D3D11_BIND_SHADER_RESOURCE;
        return SUCCEEDED(device->CreateTexture2D(&d,nullptr,&texture))&&
           SUCCEEDED(device->CreateShaderResourceView(texture.Get(),nullptr,&srv))&&
           SUCCEEDED(device->CreateRenderTargetView(texture.Get(),nullptr,&target));
    }
};
struct Pipeline{
    DXGI_FORMAT fmt{};
    ComPtr<ID3D11DeviceContext> c;
    ComPtr<ID3D11VertexShader> vs;
    ComPtr<ID3D11PixelShader> ps[10];
    ComPtr<ID3D11Buffer> buffer;
    ComPtr<ID3D11SamplerState> sampler,anisotropic;
    Image src,halfB,quarter,eighth,sourceQ,sourceE,sourceH,aperture,ghost,streak,glowH,glow,sun;
    float k[33][4]{};
    bool failed=false;
    bool init(const D3D11_TEXTURE2D_DESC& d,bool fish){
        using namespace Filmmaker::Lens;
        fmt=d.Format;
        UINT w=d.Width,h=d.Height,a=(w+1)/2,b=(h+1)/2,q=(w+3)/4,r=(h+3)/4,e=(w+7)/8,f=(h+7)/8;
        if(FAILED(device->CreateDeferredContext(0,&c))||!src.create(w,h,fmt,fish))return false;
        if(!fish&&(!halfB.create(a,b)||!quarter.create(q,r)||
            !eighth.create(e,f)||!sourceQ.create(q,r)||!sourceE.create(e,f,DXGI_FORMAT_R16G16B16A16_FLOAT,true)||
            !sourceH.create(e,b)||!aperture.create(q,r)||!ghost.create(q,r)||!streak.create(a,b)||!glowH.create(e,f)||
            !glow.create(e,f)||!sun.create(1,1,DXGI_FORMAT_R32_FLOAT)))return false;
        D3D11_BUFFER_DESC bd{};bd.ByteWidth=sizeof(k);bd.BindFlags=D3D11_BIND_CONSTANT_BUFFER;
        if(FAILED(device->CreateBuffer(&bd,nullptr,&buffer)))return false;
        D3D11_SAMPLER_DESC sd{};sd.Filter=D3D11_FILTER_MIN_MAG_MIP_LINEAR;sd.MaxLOD=D3D11_FLOAT32_MAX;
        sd.AddressU=sd.AddressV=sd.AddressW=D3D11_TEXTURE_ADDRESS_CLAMP;sd.ComparisonFunc=D3D11_COMPARISON_NEVER;
        if(FAILED(device->CreateSamplerState(&sd,&sampler)))return false;
        if(fish){
            sd.Filter=D3D11_FILTER_ANISOTROPIC;sd.MaxAnisotropy=8;
            if(FAILED(device->CreateSamplerState(&sd,&anisotropic)))return false;
        }
        std::string source=fish?std::string(fishShader):std::string(kShaderCommon)+kShaderDof+kShaderFlare+kShaderComposite;
        const char* names[]={"BrightPS","Down13PS","SourcePS","SourceHPS","ApertureBlurPS","GhostPS","StreakPS","GlowHPS","GlowVPS","CompositePS","VS"};
        for(int i=10;i>=(fish?9:0);i--){
            ComPtr<ID3DBlob> code;
            if(FAILED(D3DCompile(source.data(),source.size(),"LensFx",nullptr,nullptr,fish&&i==9?"FishPS":names[i],i==10?"vs_5_0":"ps_5_0",
                        D3DCOMPILE_ENABLE_STRICTNESS,0,&code,nullptr)))return false;
            auto p=code->GetBufferPointer();auto n=code->GetBufferSize();
            if(FAILED(i==10?device->CreateVertexShader(p,n,nullptr,&vs):device->CreatePixelShader(p,n,nullptr,&ps[i])))return false;
        }
        return true;
    }
    void pass(int index,Image& output,std::initializer_list<std::pair<UINT,Image*>> inputs,ID3D11RenderTargetView* finalView=nullptr){
        ID3D11ShaderResourceView* tex[24]{};
        for(auto& pair:inputs)tex[pair.first]=pair.second->srv.Get();
        ID3D11RenderTargetView* rt=finalView?finalView:output.target.Get();
        c->OMSetRenderTargets(1,&rt,nullptr);
        c->PSSetShaderResources(0,24,tex);
        D3D11_VIEWPORT viewport{0,0,float(output.w),float(output.h),0,1};
        c->RSSetViewports(1,&viewport);
        c->PSSetShader(ps[index].Get(),nullptr,0);
        c->Draw(3,0);
        ID3D11ShaderResourceView* clear[24]{};c->PSSetShaderResources(0,24,clear);
    }
    bool begin(ID3D11Texture2D* back,bool fish,ID3D11RenderTargetView* target){
        D3D11_TEXTURE2D_DESC d{};back->GetDesc(&d);
        D3D11_RENDER_TARGET_VIEW_DESC view{};target->GetDesc(&view);
        d.Format=view.Format;
        if(c&&(src.w!=d.Width||src.h!=d.Height||fmt!=d.Format))*this={};
        if(failed)return false;
        if(!c&&!init(d,fish)){failed=true;return false;}
        if(d.SampleDesc.Count>1)c->ResolveSubresource(src.texture.Get(),0,back,0,fmt);
        else c->CopySubresourceRegion(src.texture.Get(),0,0,0,0,back,0,nullptr);
        if(fish){
            c->GenerateMips(src.srv.Get());
            c->PSSetSamplers(1,1,anisotropic.GetAddressOf());
        }
        c->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        c->VSSetShader(vs.Get(),nullptr,0);
        c->PSSetSamplers(0,1,sampler.GetAddressOf());
        c->PSSetConstantBuffers(0,1,buffer.GetAddressOf());
        return true;
    }
    void distort(const FishMap& map,ID3D11Texture2D* back,ID3D11RenderTargetView* target){
        if(!begin(back,true,target))return;
        memcpy(k,&map,sizeof(map));k[3][0]=float(src.w);k[3][1]=float(src.h);
        k[3][2]=(fmt==DXGI_FORMAT_R8G8B8A8_UNORM_SRGB||fmt==DXGI_FORMAT_B8G8R8A8_UNORM_SRGB||fmt==DXGI_FORMAT_R16G16B16A16_FLOAT)?1.f:0.f;
        if(map.chromatic>0)demo_fish_spectrum(k+4);
        c->UpdateSubresource(buffer.Get(),0,nullptr,k,0,0);
        pass(9,src,{{0,&src}},target);
        finish();
    }
    void render(const MvmLens& lens,ID3D11Texture2D* back,ID3D11RenderTargetView* target){
        if(!begin(back,false,target))return;
        demo_mvm_constants(&lens,k,src.w,src.h);
        float white[4]={1,1,1,1};c->ClearRenderTargetView(sun.target.Get(),white);
        auto source=[&](const Image& image){
            k[19][0]=1.f/image.w;k[19][1]=1.f/image.h;
            c->UpdateSubresource(buffer.Get(),0,nullptr,k,0,0);
        };
        source(src);pass(0,halfB,{{8,&src}});
        source(halfB);pass(1,quarter,{{9,&halfB}});
        source(quarter);pass(1,eighth,{{9,&quarter}});
        pass(2,sourceQ,{{8,&src},{9,&quarter},{14,&eighth},{22,&sun}});
        pass(1,sourceE,{{9,&sourceQ}});
        c->OMSetRenderTargets(0,nullptr,nullptr);c->GenerateMips(sourceE.srv.Get());
        pass(3,sourceH,{{17,&sourceQ}});
        pass(4,aperture,{{18,&sourceE}});
        pass(5,ghost,{{16,&aperture}});
        pass(6,streak,{{17,&sourceQ},{19,&sourceH}});
        pass(7,glowH,{{18,&sourceE}});
        pass(8,glow,{{12,&glowH}});
        pass(9,src,{{0,&src},{10,&ghost},{11,&streak},{12,&glow},{14,&eighth},{22,&sun}},target);
        finish();
    }
    void finish(){
        c->ClearState();
        ComPtr<ID3D11CommandList> cmds;
        if(SUCCEEDED(c->FinishCommandList(FALSE,&cmds)))context->ExecuteCommandList(cmds.Get(),TRUE);
        else failed=true;
    }
};
Pipeline gpu,fishGpu;
}
