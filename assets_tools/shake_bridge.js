// Input: the camera after campath / import. HLAE exports the event result.
(() => {
    /* @RUST_SHAKE@ */
    const sample = asmFunc({}).shake;
    const event = mirv.events.cViewRenderSetupView;
    const id = 'cycles_demo.shake';
    event.off(id);
    event.on(id, e => {
        const p = globalThis.cyclesShake;
        if (!p || !mirv.isPlayingDemo()) return e.result;
        const t = mirv.getDemoTime();
        if (!Number.isFinite(t)) return e.result;
        const v = Object.assign({}, e.currentView, e.result);
        const axis = i => p[1] ? sample(t, p[0], i, p[2], p[3]) * p[1] * p[i+4] : 0;
        const pitch=v.rX*Math.PI/180, yaw=v.rY*Math.PI/180, roll=v.rZ*Math.PI/180;
        const cp=Math.cos(pitch), sp=Math.sin(pitch), cy=Math.cos(yaw), sy=Math.sin(yaw);
        const cr=Math.cos(roll), sr=Math.sin(roll);
        const f=axis(0), r=axis(1), u=axis(2);
        const side=r*cr-u*sr, up=u*cr+r*sr;
        v.x += f*cp*cy + side*sy + up*sp*cy;
        v.y += f*cp*sy - side*cy + up*sp*sy;
        v.z += -f*sp + up*cp;
        v.rX += axis(3); v.rY += axis(4); v.rZ += axis(5);
        v.fov = Math.max(1, Math.min(179, v.fov+axis(6)));
        // Change focal length before rasterization, including authored cameras.
        if (p[11] > 1) v.fov = 360/Math.PI * Math.atan(Math.tan(v.fov*Math.PI/360)/p[11]);
        return v;
    });
})();
