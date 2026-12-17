"""Run the shipped HLAE callback offline on recorded turn angles. Requires quickjs-ng and demoparser2."""
import json, math, pathlib, sys
from demoparser2 import DemoParser
from quickjs import Context

root=pathlib.Path(__file__).resolve().parents[1]
demo=DemoParser(sys.argv[1])
rows=demo.parse_ticks(["yaw"],players=[76561198033569231],ticks=list(range(1100,1501))).sort_values("tick")
assert len(rows)>350
vm=Context()
vm.eval("""
let enabled=true, paused=false, h=11, tick=0, yaw=0, mode=2, live=true, sub;
const view={x:1,y:2,z:3,rX:4,rY:5,rZ:1,fov:90};
const pawn={isValid:()=>true,isPlayerPawn:()=>true,getHealth:()=>100,getRenderEyeAngles:()=>[0,yaw,0]};
const observer={isValid:()=>true,getObserverMode:()=>mode,getObserverTargetHandle:()=>h};
const mirv={isPlayingDemo:()=>live,isDemoPaused:()=>paused,getDemoTime:()=>tick/64,getDemoTick:()=>tick,
  getHandleEntryIndex:n=>n,isHandleValid:n=>n>0,getEntityFromIndex:n=>n===1?observer:pawn,
  getEntityFromSplitScreenPlayer:()=>({isValid:()=>true,isPlayerController:()=>true,getPlayerPawnHandle:()=>1}),
  events:{cViewRenderSetupView:{on:(id,cb)=>sub=cb}}};
globalThis.cyclesDemoSwayOn=true;
function frame(current=view,old){return sub({gameView:view,currentView:current,result:old});}
""")
vm.eval((root/"dist/assets/editor/camera_sway.js").read_text())
inputs=list(rows[["tick","yaw"]].itertuples(index=False,name=None))
def render():
    return json.loads(vm.eval("JSON.stringify("+json.dumps(inputs)+".map(([t,y])=>{tick=t;yaw=y;return (frame()?.rZ??1)-1}))"))
a=render()
angle=0.;prev=None
for (t,y),v in zip(inputs,a):
    if prev:
        dt=(t-prev[0])/64
        delta=(y-prev[1]+180)%360-180
        target=max(-3,min(3,-delta/dt*.012))
        angle+=(target-angle)*(-math.expm1(-10*dt))
        if target==0 and abs(angle)<.001:angle=0
    assert abs(angle-v)<.0001,(t,v,angle)
    prev=t,y
assert min(a)<-.5 and max(a)>.5 and max(map(abs,a))<=3
assert vm.eval("paused=true;const held=frame()?.rZ;frame()?.rZ===held")
assert vm.eval("paused=false;h=19;frame()===undefined")
assert vm.eval("++tick;yaw+=10;frame({ ...view,x:999 })===undefined")
assert vm.eval("mode=3;frame()===undefined")
assert vm.eval("mode=2;live=false;frame()===undefined")
vm.eval("live=true; h=11")
assert render()==a
print(f'{len(a)} recorded Greg ticks, roll {min(a):.3f} .. {max(a):.3f} degrees; seek replay identical')
