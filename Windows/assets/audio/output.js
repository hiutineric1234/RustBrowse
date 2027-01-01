// The tab slider runs after most games have already connected their mixer.
// Observe final speaker connections, without creating an AudioContext, an
// audio node or a new connection until the user adjusts this document.
(() => {
    'use strict';
    const key = Symbol.for('sable.media.output.v1');
    try {
        if (window[key] || !/^https?:$/.test(location.protocol) ||
            window.top.location.origin !== location.origin ||
            !window.AudioNode || !window.AudioContext || !window.WeakRef ||
            !window.FinalizationRegistry || !Object.isExtensible(window)) return;
    } catch { return; } // No cross-origin frames, local files or extension documents.

    // Some engines replace the global constructors after startup. Decide
    // against the original browser types for the entire document lifetime.
    const NodeType = window.AudioNode, ContextType = window.AudioContext;
    const proto = NodeType.prototype;
    const methods = ['connect', 'disconnect'].map(name => Object.getOwnPropertyDescriptor(proto, name));
    if (!methods.every(d => d?.writable && typeof d.value === 'function')) return;
    const [connect, disconnect] = methods.map(d => d.value);
    const call = Reflect.apply;
    const routes = new WeakMap(), mixers = new WeakMap(), ignore = new WeakSet();
    const links = new Set(), buses = new Set();
    const expired = new FinalizationRegistry(record => record.collection.delete(record));
    let curve = null;

    function track(collection, node) {
        const record = {ref: new WeakRef(node), collection};
        expired.register(node, record, record);
        collection.add(record);
        return record;
    }
    function mixer(ctx) {
        let bus = mixers.get(ctx);
        if (!bus) {
            bus = ctx.createWaveShaper();
            bus.curve = curve;
            call(connect, bus, [ctx.destination]);
            mixers.set(ctx, bus);
            track(buses, bus);
        }
        return bus;
    }
    function observe(node) {
        let record = routes.get(node);
        if (!record) {
            record = track(links, node);
            record.outputs = new Map(); // output index -> currently rerouted
            routes.set(node, record);
        }
        return record.outputs;
    }
    function direct(node, target) {
        return node instanceof NodeType && node.context instanceof ContextType &&
            !ignore.has(node.context) && target === node.context.destination;
    }
    function route(node, outputs, index) {
        const enabled = !!curve;
        if (outputs.get(index) === enabled) return;
        const ctx = node.context;
        const from = enabled ? ctx.destination : mixers.get(ctx);
        const to = enabled ? mixer(ctx) : ctx.destination;
        // Make the replacement before removing the existing link. On failure
        // roll back only our own change, leaving every site-owned output intact.
        call(connect, node, [to, index, 0]);
        try {
            call(disconnect, node, [from, index, 0]);
        } catch (err) {
            call(disconnect, node, [to, index, 0]);
            throw err;
        }
        outputs.set(index, enabled);
    }
    // Preserve native overloads, chaining and exceptions. Leave AudioParams,
    // offline contexts, capture streams and ordinary effect chains alone.
    function connectOutput(node, args) {
        const target = args[0];
        if (!direct(node, target)) return call(connect, node, args);
        const index = args.length < 2 ? 0 : (args[1] = +args[1] >>> 0);
        // Repeating a connection must not add a parallel path to the speakers.
        if (routes.get(node)?.outputs.get(index)) {
            args[0] = mixers.get(node.context);
            call(connect, node, args);
            return target;
        }
        const value = call(connect, node, args);
        const outputs = observe(node);
        outputs.set(index, false);
        if (curve) {
            try { route(node, outputs, index); } catch { /* original connection remains */ }
        }
        return value;
    }
    function disconnectOutput(node, args) {
        const record = routes.get(node);
        if (!record) return call(disconnect, node, args);
        const target = args[0], outputs = record.outputs;
        const destination = direct(node, target);
        if (!destination && args.length && (typeof target === 'object' && target !== null ||
            typeof target === 'function')) return call(disconnect, node, args);
        const slot = destination ? 1 : 0;
        const index = args.length <= slot ? undefined : (args[slot] = +args[slot] >>> 0);
        if (destination && (index === undefined ? Array.from(outputs.values()).includes(true)
            : outputs.get(index))) args[0] = mixers.get(node.context);
        const value = call(disconnect, node, args);
        if (index === undefined) outputs.clear();
        else outputs.delete(index);
        if (!outputs.size) {
            links.delete(record);
            routes.delete(node);
            expired.unregister(record);
        }
        return value;
    }
    function set(shape, arm = false) {
        const previous = curve;
        curve = shape;
        let count = 0, failed = false;
        for (const record of links) {
            const node = record.ref.deref();
            if (!node || node.context.state === 'closed') {
                links.delete(record);
                continue;
            }
            for (const index of record.outputs.keys()) {
                try {
                    route(node, record.outputs, index);
                    count++;
                } catch { failed = true; }
            }
        }
        // Commit to idle mixers only after the caller accepts the level.
        // Rejected changes must leave the previous gain on reconnect.
        if (!count && shape && (!arm || failed)) curve = previous;
        if (curve !== previous) {
            for (const record of buses) {
                const bus = record.ref.deref();
                if (!bus || bus.context.state === 'closed') {
                    buses.delete(record);
                } else {
                    try { bus.curve = curve; } catch { failed = true; }
                }
            }
        }
        return count || (failed ? -1 : 0);
    }
    Object.defineProperties(proto, {
        connect: {...methods[0], value: new Proxy(connect, {apply: (_, node, args) => connectOutput(node, args)})},
        disconnect: {...methods[1], value: new Proxy(disconnect, {apply: (_, node, args) => disconnectOutput(node, args)})},
    });
    Object.defineProperty(window, key, {value: Object.freeze({set, exclude: ctx => ignore.add(ctx)})});
    window.addEventListener('pagehide', () => set(null));
})();
