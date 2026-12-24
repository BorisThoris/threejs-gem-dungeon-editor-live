#!/usr/bin/env node
// Checks everything the built game asks of WebGPU, without WebGPU. A page plays itself with a stand-in that draws nothing and
// writes down every call; the list is then made again on Google's Dawn, what Chrome has inside, on its backend that draws
// nothing either. So shaders, pipelines against their layouts, vertex buffers, targets, bind groups and draws are all looked at.
//   npm run check:webgpu [-- --seconds 12] [--port N]      after a build; plays dist/, and refuses an old one unless --as-built
// No graphics card is used, and nothing is drawn in its place: Chrome is not even let near 3D.
// It says nothing of how it looks or how fast it is, and Dawn here is not to the day the one in somebody's browser.
import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from './browser-safety.mjs';
import { dawn } from './dawn.mjs';
import { freePort } from './free-port.mjs';
import { mustBeFresh } from './fresh-dist.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const arg = (name, or) => { const i = process.argv.indexOf(name); return i < 0 ? or : process.argv[i + 1]; };
const [seconds, port] = [Number(arg('--seconds', 12)), Number(arg('--port', 0)) || await freePort()];

/** In the page, before anything else runs: WebGPU that only takes notes. `calls` holds [object, method, arguments, result]. */
function standIn({ limits, features }) {
  const calls = (window.calls = []);
  const ids = new WeakMap();
  let last = 0;
  const plain = (v) => {
    if (v === undefined) return { none: 1 };
    if (v === null || typeof v !== 'object') return v;
    if (ids.has(v)) return { id: ids.get(v) };
    if (ArrayBuffer.isView(v) || v instanceof ArrayBuffer) return { bytes: v.byteLength };
    if (Array.isArray(v)) return Array.from(v, plain);
    return { of: Object.fromEntries(Object.keys(v).filter((k) => v[k] !== undefined).map((k) => [k, plain(v[k])])) };
  };
  const later = { requestAdapter: 1, requestDevice: 1 };
  const made = (props = {}) => {
    const id = ++last;
    const it = new Proxy({}, {
      set: () => true,
      get: (_, k) => {
        if (k in props) return props[k];
        if (typeof k !== 'string' || k === 'then' || k.startsWith('on')) return undefined;
        if (k === 'label') return '';
        return (...args) => {
          const note = [id, k, args.map(plain), 0];
          calls.push(note);
          if (k === 'popErrorScope') return Promise.resolve(null);
          if (k === 'getCompilationInfo') return Promise.resolve({ messages: [] });
          if (k === 'mapAsync' || k === 'onSubmittedWorkDone') return Promise.resolve();
          if (k === 'getMappedRange') return new ArrayBuffer(args[1] ?? props.size);
          if (k === 'getPreferredCanvasFormat') return 'bgra8unorm';
          if (!/^(create|begin|finish|request|getCurrentTexture|getBindGroupLayout)/.test(k)) return undefined;
          const more = k === 'requestAdapter' ? { limits, features: new Set(features), info: { vendor: 'none', architecture: '', device: '', description: 'stand-in', isFallbackAdapter: false } }
            : k === 'requestDevice' ? { limits, features: new Set(args[0]?.requiredFeatures ?? []), lost: new Promise(() => {}), queue: made() }
            : k === 'createBuffer' ? { size: args[0].size, usage: args[0].usage } : {};
          if (k === 'getCurrentTexture') note.push([props.canvas.width, props.canvas.height]);
          if (k === 'requestDevice') note.push(ids.get(more.queue));
          const out = made(more);
          note[3] = ids.get(out);
          return later[k] ? Promise.resolve(out) : out;
        };
      },
    });
    ids.set(it, id);
    return it;
  };
  const gpu = made();
  Object.defineProperty(Navigator.prototype, 'gpu', { get: () => gpu, configurable: true });
  const real = HTMLCanvasElement.prototype.getContext;
  const contexts = new WeakMap();
  HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
    if (kind !== 'webgpu') return real.call(this, kind, ...rest);
    if (!contexts.has(this)) contexts.set(this, made({ canvas: this }));
    return contexts.get(this);
  };
}

/** Makes the calls again on a real device. Returns what it objected to, and what was drawn with. */
async function again(calls, adapter) {
  const real = new Map(), named = new Map(), said = new Map(), used = new Set(), pipes = new Map(), canvas = new Map();
  let device, frames = 0, draws = 0;
  const live = (v) => {
    if (v === null || typeof v !== 'object') return v;
    if (Array.isArray(v)) return v.map(live);
    if (v.none) return undefined;
    if ('id' in v) { if (!real.has(v.id)) throw new Error(`object ${v.id} was never made`); return real.get(v.id); }
    if ('bytes' in v) return new Uint8Array(v.bytes);
    return Object.fromEntries(Object.entries(v.of).map(([k, x]) => [k, live(x)]));
  };
  for (const [on, k, args, out, more] of calls) {
    if (['requestAdapter', 'getPreferredCanvasFormat', 'pushErrorScope', 'popErrorScope', 'getCompilationInfo', 'unconfigure', 'destroy'].includes(k)) { if (k === 'requestAdapter') real.set(out, adapter); continue; }
    if (k === 'requestDevice') { device = await adapter.requestDevice(live(args[0] ?? null) ?? undefined); real.set(out, device); real.set(more, device.queue); continue; }
    if (k === 'configure') { canvas.set(on, args[0].of); continue; }
    if (k === 'setPipeline') used.add(args[0].id);
    if (k.startsWith('draw')) draws++;
    device.pushErrorScope('validation');
    let threw;
    try {
      let made;
      if (k === 'getCurrentTexture') { const c = canvas.get(on); frames++; made = device.createTexture({ size: more, format: c.format, usage: c.usage ?? 16, viewFormats: live(c.viewFormats ?? []) }); }
      else { const it = real.get(on); if (typeof it?.[k] !== 'function') throw new Error(`no such call on it: ${k}`); made = it[k](...args.map(live)); }
      if (out) real.set(out, made); else if (made instanceof Promise) await made;
    } catch (e) { threw = e; }
    const error = (await device.popErrorScope()) ?? threw;
    const label = args[0]?.of?.label ?? named.get(on) ?? '';
    if (out) named.set(out, label);
    if (k === 'createRenderPipeline') pipes.set(out, label);
    if (error) { const what = `${k} "${label}": ${error.message}`; said.set(what, (said.get(what) ?? 0) + 1); }
  }
  return { said, frames, draws, pipes, idle: [...pipes].filter(([id]) => !used.has(id)).map(([, l]) => l) };
}

const adapter = await (await dawn()).requestAdapter();
const limits = {};
for (const k in adapter.limits) if (typeof adapter.limits[k] === 'number') limits[k] = adapter.limits[k];
mustBeFresh(root);
const server = spawn(process.execPath, [path.join(root, 'scripts/build-web.mjs'), '--no-build', '--serve', String(port)], { stdio: 'ignore', windowsHide: true });
let browser, bad = true;
try {
  const origin = `http://127.0.0.1:${port}`;
  for (const end = Date.now() + 60_000; ;) { try { await fetch(origin); break; } catch (e) { if (Date.now() > end) throw e; await new Promise((r) => setTimeout(r, 200)); } }
  browser = await chromium.launch({ channel: 'chrome', headless: true, args: ['--disable-gpu', '--disable-software-rasterizer'] });
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  let heard, broke;
  const reported = new Promise((r) => { heard = r; }), broken = new Promise((_, no) => { broke = no; });
  broken.catch(() => {});
  page.on('console', (m) => { if (m.text().startsWith('autoplay:')) heard(m.text()); else if (m.type() === 'error') broke(new Error(m.text())); });
  page.on('pageerror', (e) => { if (!e.message.includes('Using exceptions for control flow')) broke(new Error(e.stack)); });
  await page.addInitScript(standIn, { limits, features: [...adapter.features] });
  await page.goto(`${origin}/?autoplay=${seconds}&seed=7`);
  const late = new Promise((_, no) => setTimeout(() => no(new Error('the game never reported')), 300_000 + seconds * 1000).unref());
  const line = await Promise.race([reported, broken, late]);
  if (!line.includes('(webgpu)')) throw new Error(`it did not play on WebGPU: ${line}`);
  // The bot plays on. It never looks into the satchel, so that is opened and shut for it.
  for (let i = 0; i < 2; i++) { await page.keyboard.press('KeyI', { delay: 120 }); await Promise.race([broken, page.waitForTimeout(1500)]); }
  const calls = JSON.parse(await page.evaluate(() => JSON.stringify(window.calls)));
  await browser.close();
  const { said, frames, draws, pipes, idle } = await again(calls, adapter);
  for (const [what, n] of [...said].slice(0, 20)) console.log(`[webgpu] ${n > 1 ? `${n} times: ` : ''}${what}`);
  console.log(`[webgpu] ${calls.length} calls, ${frames} frames, ${draws} draws, ${pipes.size} pipelines; never drawn with: ${idle.join(', ') || 'none'}`);
  bad = said.size > 0 || !pipes.size || !draws;
} catch (e) { console.error(`[webgpu] ${e.message}`); } finally { await browser?.close(); server.kill(); }
console.log(`[webgpu] ${bad ? 'FAILED' : 'Dawn objects to nothing'}`);
process.exit(bad ? 1 : 0);
