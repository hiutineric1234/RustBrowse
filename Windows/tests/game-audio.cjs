'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const script = f => fs.readFileSync(path.resolve(__dirname, '../assets/audio/' + f + '.js'), 'utf8');
const install = script('output');
const volume = script('volume');

// Each document gets its own Web Audio prototype, as in a browser. The native
// fixture enforces unique output links, strict targeted disconnect and chaining.
function game({protocol = 'https:', cross = false, media = [], frames = []} = {}) {
  const events = new Map(), contexts = [];
  class AudioNode {
    constructor(context) {
      this.context = context;
      this.links = new Map();
    }
    connect(to, out = 0, input = 0) {
      out = +out >>> 0;
      if (to.context !== this.context || out > 2 || input > 0) throw Error('invalid connection');
      if (!this.links.has(to)) this.links.set(to, new Set());
      this.links.get(to).add(out);
      if (!to.param) return to;
    }
    disconnect(...args) {
      const targeted = args.length && typeof args[0] === 'object';
      const index = args[targeted ? 1 : 0];
      if (targeted && !this.links.has(args[0])) throw Error('missing link');
      for (const [target, ports] of this.links) {
        if (targeted && target !== args[0]) continue;
        if (index !== undefined && !ports.delete(+index >>> 0) && targeted) throw Error('missing port');
        if (index === undefined || !ports.size) this.links.delete(target);
      }
    }
  }
  class AudioContext {
    constructor() {
      contexts.push(this);
      this.state = 'running';
      this.destination = new AudioNode(this);
      this.buses = [];
    }
    createWaveShaper() {
      if (this.fail) throw Error('no processing available');
      const bus = new AudioNode(this);
      this.buses.push(bus);
      return bus;
    }
    createMediaElementSource(el) {
      if (el.node) throw Error('already owned');
      return (el.node = new AudioNode(this));
    }
  }
  const location = {protocol, origin: protocol + '//game.example'};
  const document = {querySelectorAll: s => s === 'iframe' ? frames : media};
  const w = {location, document, URL, WeakRef, FinalizationRegistry, AudioNode, AudioContext,
    addEventListener: (k, fn) => { if (!events.has(k)) events.set(k, []); events.get(k).push(fn); }};
  document.defaultView = w;
  w.window = w;
  w.top = cross ? {get location() { throw Error('cross origin'); }} : w;
  const scope = vm.createContext(w);
  const original = AudioNode.prototype.connect;
  vm.runInContext(install, scope);
  const apply = level => vm.runInContext(volume.replace('__SABLE_GAIN__', String(level)), scope);
  return {AudioNode, AudioContext, contexts, apply, document, original,
    hide: () => events.get('pagehide').forEach(fn => fn())};
}

test('existing game mixer, multiple outputs and idempotent connections use one gain stage', () => {
  const g = game(), ctx = new g.AudioContext(), dest = ctx.destination;
  const a = new g.AudioNode(ctx), b = new g.AudioNode(ctx), recorder = new g.AudioNode(ctx);
  a.connect(recorder);
  assert.equal(a.connect(dest, 1), dest);
  a.connect(dest, 2);
  b.connect(dest);
  assert.equal(ctx.buses.length, 0);
  assert.equal(g.apply(40), 1);
  const [bus] = ctx.buses;
  assert.ok(Math.abs(bus.curve[4096] - .4) < 1e-6);
  assert.ok(!a.links.has(dest) && a.links.has(recorder) && b.links.has(bus));
  assert.equal(a.connect(dest, 1), dest);
  assert.deepEqual([...a.links.get(bus)], [1, 2]);
  a.disconnect(dest, 1);
  assert.throws(() => a.disconnect(dest, 1), /missing/);
  assert.deepEqual([...a.links.get(bus)], [2]);
  assert.equal(g.apply(500), 1);
  assert.equal(bus.curve[2304], .625);
  assert.equal(g.apply(100), 1);
  assert.equal(bus.curve, null);
  assert.deepEqual([...a.links.get(dest)], [2]);
  assert.ok(!a.links.has(bus) && a.links.has(recorder) && b.links.has(dest));
  assert.equal(g.apply(50), 1);
  assert.equal(ctx.buses.length, 1);
  assert.equal(bus.curve[4096], .5);
  g.hide();
  assert.ok(!b.links.has(bus) && b.links.has(dest));
  assert.equal(bus.curve, null);
});

test('slider can precede a late connection, indexed disconnect, reconnect or a second mixer', () => {
  const g = game();
  assert.equal(g.apply(30), 2);
  assert.equal(g.contexts.length, 0);
  for (let i = 0; i < 2; i++) {
    const ctx = new g.AudioContext(), a = new g.AudioNode(ctx);
    a.connect(ctx.destination);
    assert.ok(a.links.has(ctx.buses[0]));
    a.disconnect(0);
    assert.equal(a.links.size, 0);
    a.connect(ctx.destination, 2);
    a.disconnect(ctx.destination);
    assert.equal(a.links.size, 0);
    a.connect(ctx.destination);
  }
  assert.equal(g.apply(25), 1);
  for (const ctx of g.contexts) assert.equal(ctx.buses[0].curve[4096], .25);
  g.contexts[0].state = 'closed';
  assert.equal(g.apply(50), 1);
  assert.equal(g.contexts[0].buses[0].curve[4096], .25);
  assert.equal(g.contexts[1].buses[0].curve[4096], .5);
});

test('site capture, AudioParams, offline rendering, validation and argument conversion stay native', () => {
  const g = game(), ctx = new g.AudioContext();
  const source = new g.AudioNode(ctx), param = {context:ctx, param:true};
  const offline = {}; offline.destination = new g.AudioNode(offline);
  const render = new g.AudioNode(offline);
  let conversions = 0;
  const port = {valueOf() { conversions++; return 1; }};
  assert.equal(source.connect(param, port), undefined);
  assert.equal(conversions, 1);
  assert.throws(() => source.connect(ctx.destination, 4), /invalid/);
  assert.equal(render.connect(offline.destination), offline.destination);
  assert.equal(g.apply(25), 2);
  assert.equal(ctx.buses.length, 0);
  assert.equal(source.connect(ctx.destination, port), ctx.destination);
  assert.equal(conversions, 2);
  source.disconnect(param);
  assert.ok(source.links.has(ctx.buses[0]));
  source.disconnect();
  assert.equal(source.links.size, 0);
  assert.equal(g.apply(40), 2);
  assert.ok(render.links.has(offline.destination));
});

test('mixed HTML media, site-owned mixers and nested frames never double-boost', () => {
  const clip = {currentSrc:'https://game.example/theme', readyState:3};
  const frame = game(), child = new frame.AudioContext(), node = new frame.AudioNode(child);
  node.connect(child.destination);
  const g = game({media:[clip], frames:[{contentDocument:frame.document}]});
  const context = new g.AudioContext(), src = new g.AudioNode(context);
  src.connect(context.destination);
  assert.equal(g.apply(200), 1);
  assert.equal(g.apply(300), 1);
  assert.equal(g.contexts.length, 2);
  for (const ctx of [...g.contexts, child]) {
    assert.equal(ctx.buses.length, 1);
    assert.ok(ctx.buses[0].links.has(ctx.destination));
    assert.equal(ctx.buses[0].curve[2304], .375);
  }
  assert.equal(g.apply(100), 1);
  assert.ok(src.links.has(context.destination) && node.links.has(child.destination));
  assert.equal(clip.node.context.buses[0].curve, null);
});

test('failed or protected playback cannot silently arm a later game boost', () => {
  const g = game({media:[{currentSrc:'https://game.example/movie', readyState:4, mediaKeys:{}}]});
  assert.equal(g.apply(500), -1);
  const ctx = new g.AudioContext(), a = new g.AudioNode(ctx);
  a.connect(ctx.destination);
  assert.equal(ctx.buses.length, 0);
  ctx.fail = true;
  assert.equal(g.apply(300), -1);
  assert.ok(a.links.has(ctx.destination));
  const embedded = game({frames:[{contentDocument:null}]});
  assert.equal(embedded.apply(25), -1);
});

test('no interception in other origins, local files or extension documents', () => {
  for (const opts of [{cross:true},{protocol:'file:'},{protocol:'chrome-extension:'}]) {
    const g = game(opts);
    assert.equal(g.AudioNode.prototype.connect, g.original);
    assert.equal(g.apply(50), 0);
    assert.equal(g.contexts.length, 0);
  }
});

test('a rejected boost does not change a disconnected mixer when it reconnects', () => {
  const media = [];
  const g = game({media});
  const ctx = new g.AudioContext(), a = new g.AudioNode(ctx);
  a.connect(ctx.destination);
  assert.equal(g.apply(25), 1);
  a.disconnect(ctx.destination);
  media.push({currentSrc:'https://other.example/protected', readyState:4, mediaKeys:{}});
  assert.equal(g.apply(500), -1);
  a.connect(ctx.destination);
  assert.equal(ctx.buses[0].curve[2304], .03125);
});

test('later site replacements of the global constructors do not break existing graphs', () => {
  const g = game(), ctx = new g.AudioContext(), source = new g.AudioNode(ctx);
  g.document.defaultView.AudioContext = undefined;
  g.document.defaultView.AudioNode = undefined;
  assert.equal(source.connect(ctx.destination), ctx.destination);
  assert.equal(g.apply(50), 1);
  assert.equal(ctx.buses[0].curve[4096], .5);
});
