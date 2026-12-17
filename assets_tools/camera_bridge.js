// Public HLAE 2.190+ view event. The included filter is compiled from Rust.
(() => {
    if (!globalThis.cyclesDemoSwayOn) return;
    /* @RUST_FILTER@ */
    const id = 'cycles_demo.camera_sway';
    const event = mirv.events.cViewRenderSetupView;
    const entity = h => mirv.isHandleValid(h) ? mirv.getEntityFromIndex(mirv.getHandleEntryIndex(h)) : null;
    event.on(id, e => {
        const old = e.result;
        const reset = () => { filter(0,-1,0,false,0); return old; };
        if (!mirv.isPlayingDemo()) return reset();
        const ctl = mirv.getEntityFromSplitScreenPlayer(0);
        if (!ctl || !ctl.isValid() || !ctl.isPlayerController()) return reset();
        let h = ctl.getPlayerPawnHandle(), pawn = entity(h);
        if (!pawn || !pawn.isValid()) return reset();
        const mode = pawn.getObserverMode();
        // HLAE's POV observer enum is 2, independent of the spec_mode command.
        if (mode === 2) { h = pawn.getObserverTargetHandle(); pawn = entity(h); }
        else if (mode !== 0) return reset();
        if (!pawn || !pawn.isValid() || !pawn.isPlayerPawn() || pawn.getHealth() <= 0) return reset();
        const g = e.gameView, v = e.currentView;
        if (['x','y','z','rX','rY'].some(k => Math.abs((old?.[k] ?? v[k])-g[k]) > 0.01))
            return reset(); // An authored camera owns this frame.
        const tick = mirv.getDemoTick(), time = mirv.getDemoTime();
        if (!Number.isFinite(tick) || !Number.isFinite(time)) return reset();
        const roll = filter(h,tick,time,mirv.isDemoPaused(),pawn.getRenderEyeAngles()[1]);
        return roll ? Object.assign({},old,{rZ:(old?.rZ ?? v.rZ)+roll}) : old;
    });
})();
