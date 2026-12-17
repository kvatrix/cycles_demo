#pragma once
#include <cstdint>
struct CameraShake{unsigned enabled;int seed;float amount,speed,detail,position[3],angles[3],fov;unsigned freecam;};
extern "C" bool demo_shake_params(CameraShake*,float*);
extern "C" void demo_optical_zoom(bool);
extern "C" bool demo_optical_active();
extern "C" bool demo_mvm_enabled();
struct Fish {unsigned enabled;int circular;float strength,zoom,chromatic,vignette,size,stretchX,stretchY,asymmetry;};
struct FishMap {float radius,bend,sine,zoom,circle,chromatic,vignette,asymmetry,axes[2],sourceAxes[2];};
extern "C" void demo_fish_map(const Fish*,float,float,FishMap*);
extern "C" void demo_fish_reset(Fish*);
extern "C" void demo_fish_spectrum(float (*)[4]);
struct MvmLens{unsigned flags;float intensity,threshold,ghosts,halo,streak,length,spikes,blades,glow,dirt,sun;unsigned tint,streakTint;};
extern "C" void demo_mvm_constants(const MvmLens*,float (*)[4],unsigned,unsigned);
extern "C" void demo_mvm_swatch(unsigned,float*);
extern "C" void demo_mvm_preset(MvmLens*,int);
extern "C" bool demo_world_request(const Fish*,const MvmLens*,unsigned,unsigned,bool);
extern "C" bool demo_world_begin(unsigned,unsigned,FishMap*,MvmLens*);
extern "C" bool demo_world_result(FishMap*);
extern "C" bool demo_world_missing();
extern "C" bool demo_world_shader(const char*,size_t);

namespace SceneLights {
constexpr unsigned Capacity=16;
struct Vec3 {float x,y,z;};
struct Light {
    uint32_t id,kind,enabled,shadows;
    Vec3 position,angles,color;
    float lumens,range,radius,width,height,inner,outer;
    struct {
        unsigned sky,occlude;int rays,ghosts;
        float intensity,glow,size,rayAmount,length,rotation,streak,stretch,ghostAmount,spacing,halo,haloSize;
    } fx;
};
struct View {float matrix[16],width,height;FishMap fish;};
struct Input {
    View view;float x,y;
    uint32_t menu,focused,blocked,pressed,down,escape,remove;
};
struct Info {
    uint64_t epoch;
    uint32_t selected,count,tool,placing,captured,available,status,pending,shutdown;
};
struct Draw {
    uint32_t kind,role,light,handle;
    float a[2],b[2],radius;uint32_t label;
};
struct Op {uint64_t epoch,revision;uint32_t slot,action;Light light;};
struct TraceRequest {uint64_t epoch,serial;Vec3 start,end;};
static_assert(sizeof(Vec3)==12 && sizeof(Light)==144 && sizeof(View)==120);
static_assert(sizeof(Input)==156 && sizeof(Info)==48 && sizeof(Draw)==40);
static_assert(sizeof(Op)==168 && sizeof(TraceRequest)==40);
struct Sprite {float x,y,rx,ry,angle;Vec3 rgb;float alpha;unsigned sides;float ring;};
extern "C" {
    bool demo_lens_view(View*);
    void cycles_lens_trace(const View*,int(*)(Vec3,Vec3,Vec3*,Vec3*));
    size_t cycles_lens_draw(const View*,Sprite*,size_t);
    void cycles_lens_preset(Light*,int);
    float cycles_lens_distance(const View*,Light*,float);
    Info cycles_lights_info();
    void cycles_lights_available(uint32_t);
    void cycles_lights_epoch(uint64_t);
    void cycles_lights_invalidate(uint64_t);
    void cycles_lights_rebind();
    uint32_t cycles_lights_hit(float,float);
    void cycles_lights_release();
    uint32_t cycles_lights_command(uint32_t,uint32_t);
    uint32_t cycles_lights_list(Light*,uint32_t);
    uint32_t cycles_lights_set(const Light*);
    void cycles_lights_input(const Input*);
    uint32_t cycles_lights_draw(Draw*,uint32_t);
    uint32_t cycles_lights_ops(Op*,uint32_t);
    void cycles_lights_ack(const Op*,uint32_t,uint32_t);
    uint32_t cycles_lights_trace(TraceRequest*);
    void cycles_lights_trace_result(const TraceRequest*,uint32_t,Vec3,Vec3);
    uint32_t cycles_lights_native_values(const Light*,Vec3*);
}
}
