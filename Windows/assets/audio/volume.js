// Called only by a user volume action. The host substitutes a bounded integer.
// No network calls, audio capture, page data extraction or persistent settings.
(percent => {
    const key = Symbol.for("sable.media.volume.v1");
    const level = Math.min(500, Math.max(0, percent));
    // Keep low samples linear and ease loud peaks towards 1 instead of hard clipping.
    function curve() {
        if (level === 100) return null;
        const shape = new Float32Array(4097);
        for (let i = 0; i < shape.length; i++) {
            const x = (i / 2048 - 1) * level / 100;
            const a = Math.abs(x);
            shape[i] = level <= 100 || a <= .85 ? x
                : Math.sign(x) * (.85 + .15 * Math.tanh((a - .85) / .15));
        }
        return shape;
    }
    const shape = curve();
    // A media-element source permanently reroutes its element for the life of
    // the document. Never connect encrypted or unapproved cross-origin streams.
    function eligible(el) {
        if (el.mediaKeys || el.srcObject || !el.currentSrc || el.readyState < 1) return false;
        try {
            const url = new URL(el.currentSrc);
            return url.origin === location.origin || (el.crossOrigin != null && el.readyState >= 2);
        } catch { return false; }
    }
    let changed = 0, blocked = false, locked = false;
    const pending = [];
    function apply(doc) {
        const w = doc.defaultView;
        if (!w) return;
        // Games often have only a Web Audio mixer, with no media elements.
        const output = w[Symbol.for("sable.media.output.v1")];
        if (output) {
            try {
                const count = output.set(shape);
                if (count > 0) changed++;
                else if (count < 0) blocked = true;
                else pending.push(output);
            } catch { blocked = true; }
        }
        const nodes = Array.from(doc.querySelectorAll("audio,video"));
        let state = w[key];
        if (state) {
            state.shape = shape;
            // Update existing graphs, including paused players.
            for (const el of nodes) {
                const graph = state.nodes.get(el);
                if (graph) { graph.curve = shape; changed++; }
            }
        }
        if (level === 100 || !nodes.length) return;
        const candidates = nodes.filter(el => !state?.nodes.has(el));
        if (!candidates.length) return;
        const ready = candidates.filter(eligible);
        if (ready.length !== candidates.length) blocked = true;
        if (!ready.length || !w.AudioContext) return;
        if (!state) {
            const ctx = new w.AudioContext();
            // Never apply the same gain twice to an HTML media element.
            output?.exclude(ctx);
            state = {ctx, nodes: new WeakMap(), shape};
            Object.defineProperty(w, key, {value:state, configurable:true});
            // A restored back/forward-cache entry always comes back at unity.
            w.addEventListener("pagehide", () => {
                state.shape = null;
                for (const el of doc.querySelectorAll("audio,video")) {
                    const graph = state.nodes.get(el);
                    if (graph) graph.curve = null;
                }
            });
        }
        const ctx = state.ctx;
        if (ctx.state !== "running") {
            // Only a real page interaction can unlock Web Audio on some sites.
            if (!state.unlock) {
                state.unlock = () => {
                    ctx.resume().catch(() => {});
                    state.unlock = null;
                };
                doc.addEventListener("pointerdown", state.unlock, {once:true, capture:true});
            }
            locked = true;
            return;
        }
        for (const el of ready) {
            let source, shaper;
            try {
                shaper = ctx.createWaveShaper();
                shaper.curve = shape;
                shaper.connect(ctx.destination);
                source = ctx.createMediaElementSource(el);
                source.connect(shaper);
                state.nodes.set(el, shaper);
                changed++;
            } catch {
                // Existing site-owned audio graphs must keep their current routing.
                if (source) { try { source.connect(ctx.destination); } catch {} }
                if (shaper) { try { shaper.disconnect(); } catch {} }
                blocked = true;
            }
        }
    }
    function visit(doc, depth) {
        try { apply(doc); } catch { blocked = true; }
        if (depth < 4) for (const frame of doc.querySelectorAll("iframe")) {
            try {
                if (frame.contentDocument) visit(frame.contentDocument, depth + 1);
                else blocked = true;
            }
            catch { blocked = true; }
        }
    }
    visit(document, 0);
    if (level === 100) return 1;
    if (!changed && (locked || blocked)) return locked ? -2 : -1;
    for (const output of pending) {
        try { output.set(shape, true); } catch { blocked = true; }
    }
    return changed ? 1 : blocked ? -1 : pending.length ? 2 : 0;
})(__SABLE_GAIN__)
