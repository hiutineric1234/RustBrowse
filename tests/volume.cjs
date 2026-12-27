'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const source = fs.readFileSync(path.resolve(__dirname, '../assets/audio/volume.js'), 'utf8');
const origin = 'https://player.example';
const track = (currentSrc = origin + '/clip', props = {}) => ({currentSrc, readyState: 3, ...props});

// A per-document Web Audio graph with a strict single source per media element.
function player(media, children = [], initial = 'running') {
  const events = new Map();
  const refs = new Map();
  let contexts = 0;
  class Context {
    constructor() {
      this.state = initial;
      contexts++;
    }
    async resume() { this.state = 'running'; }
    createWaveShaper() {
      return {connect() {}, disconnect() {}};
    }
    createMediaElementSource(el) {
      if (el.siteOwned || refs.has(el)) throw Error('already in use');
      return {connect(node) { refs.set(el, node); }};
    }
  }
  const on = (name, fn) => events.set(name, fn);
  const document = {
    defaultView: {AudioContext: Context, addEventListener: on},
    querySelectorAll: selector => selector === 'iframe' ? children : media,
    addEventListener: on,
  };
  const scope = vm.createContext({document, URL, location: {origin}});
  const apply = n => vm.runInContext(source.replace('__SABLE_GAIN__', String(n)), scope);
  return {document, refs, apply, contexts: () => contexts, emit: e => events.get(e)()};
}

test('unity never rewires playback until requested, reset and pagehide restore the same graph', () => {
  const clip = track();
  const w = player([clip]);
  assert.equal(w.apply(100), 1);
  assert.equal(w.contexts(), 0);
  assert.equal(w.apply(500), 1);
  const graph = w.refs.get(clip);
  assert.ok(graph);
  const curve = graph.curve;
  assert.ok(curve[2304] === .625 && curve[1792] === -.625);
  assert.ok(curve[4096] <= 1 && curve[4096] > .95 && curve[0] >= -1);
  assert.equal(curve[2048], 0);
  assert.equal(w.apply(12000), 1);
  assert.deepEqual(graph.curve, curve);
  assert.equal(w.apply(-9), 1);
  assert.ok(graph.curve.every(v => v === 0));
  assert.equal(w.apply(50), 1);
  assert.equal(graph.curve[4096], .5);
  assert.equal(w.apply(100), 1);
  assert.equal(graph.curve, null);
  assert.equal(w.apply(125), 1);
  w.emit('pagehide');
  assert.equal(graph.curve, null);
  assert.equal(w.contexts(), 1);
  assert.equal(w.refs.size, 1);
});

test('skip protected, unloaded, live, site-owned and non-CORS media', () => {
  const w = player([track('https://cdn.example/clip'), track(undefined, {mediaKeys: {}}),
    track(undefined, {srcObject: {}}), track(undefined, {readyState: 0}), track('')]);
  assert.equal(w.apply(320), -1);
  assert.equal(w.contexts(), 0);
  const owned = player([track(undefined, {siteOwned: true})]);
  assert.equal(owned.apply(20), -1);
  assert.equal(owned.refs.size, 0);
  assert.equal(player([]).apply(80), 0);
});

test('a suspended context does not claim media before a user interaction', () => {
  const w = player([track()], [], 'suspended');
  assert.equal(w.apply(130), -2);
  assert.equal(w.refs.size, 0);
  w.emit('pointerdown');
  assert.equal(w.apply(130), 1);
  assert.equal(w.refs.size, 1);
  assert.equal(w.contexts(), 1);
});

test('reachable frames, playable CORS media and same-origin blob URLs can coexist with blocked frames', () => {
  const inner = player([track('blob:' + origin + '/id'),
    track('https://cdn.example/music', {crossOrigin: 'anonymous'})]);
  const blocked = {get contentDocument() { throw Error('denied'); }};
  const frame = player([], [blocked, {contentDocument: inner.document}]);
  assert.equal(frame.apply(220), 1);
  assert.equal(inner.refs.size, 2);
  assert.equal(frame.apply(100), 1);
  assert.ok([...inner.refs.values()].every(node => node.curve === null));
});
