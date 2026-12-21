#!/usr/bin/env node
// Opens the built game in a real browser on the graphics card, lets it play itself, and says how it went.
//   node scripts/check-web.mjs [--webgl | --both] [--seconds 12] [--phone] [--shot out.png]
// --both plays it twice in one browser, on WebGPU and then on WebGL 2; the pictures are out-webgpu.png and out-webgl.png.
// On Windows it must run through Start-IsolatedProcess.ps1 (see AGENTS.md); browser-safety.mjs refuses otherwise.
// Programs in that station run below normal priority: on a busy PC each one can take half a minute to start, so the
// waits here are long. They end as soon as the thing happens.
import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from './browser-safety.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const arg = (name, or) => { const i = process.argv.indexOf(name); return i < 0 ? or : process.argv[i + 1]; };
const has = (name) => process.argv.includes(name);
const seconds = Number(arg('--seconds', 12));
const port = Number(arg('--port', 4117));
const patience = 240_000;
const software = /swiftshader|llvmpipe|softpipe|lavapipe|warp|basic render/i;
const began = Date.now();
const say = (s) => console.log(`[web ${((Date.now() - began) / 1000).toFixed(0)}s] ${s}`);

/** One run on one backend. Throws if the game does not play, or plays on another backend than the one asked for. */
async function play(context, webgl, shot) {
  const page = await context.newPage();
  const lines = [];
  let heard, broke;
  const reported = new Promise((r) => { heard = r; });
  // Whichever wait is on when the page breaks ends there and then.
  const broken = new Promise((_, no) => { broke = no; });
  broken.catch(() => {});
  page.on('console', (m) => { lines.push(m.text()); console.log(`[${m.type()}] ${m.text()}`); if (m.type() === 'error') broke(new Error(m.text())); if (m.text().startsWith('autoplay: seed')) heard(true); });
  // winit leaves its event loop by throwing; that one is not a failure.
  page.on('pageerror', (e) => { if (e.message.includes('Using exceptions for control flow')) return; console.log(`[page error] ${e.message}`); broke(e); });
  await page.goto(`http://127.0.0.1:${port}/?autoplay=${seconds}&seed=7${webgl ? '&webgl' : ''}`, { timeout: patience });
  const gpu = await page.evaluate(async () => {
    const gl = document.createElement('canvas').getContext('webgl2');
    const e = gl?.getExtension('WEBGL_debug_renderer_info');
    const a = await navigator.gpu?.requestAdapter({ powerPreference: 'high-performance' });
    const i = a?.info;
    return { webgl2: e ? gl.getParameter(e.UNMASKED_RENDERER_WEBGL) : 'none', webgpu: i ? `${i.vendor} ${i.architecture} ${i.device} ${i.description}`.trim() + (i.isFallbackAdapter ? ' (fallback: swiftshader)' : '') : 'none' };
  });
  say(`${webgl ? 'WebGL 2' : 'WebGPU'} asked for. This browser's WebGL 2: ${gpu.webgl2} | WebGPU: ${gpu.webgpu}`);
  const used = webgl ? gpu.webgl2 : gpu.webgpu;
  if (used === 'none' || software.test(used)) throw new Error(`no graphics card (${used}): nothing measured`);
  await Promise.race([broken, page.waitForSelector('#load.gone', { state: 'attached', timeout: patience })]);
  say('loaded');
  await page.waitForTimeout(seconds * 700);
  if (shot) { await page.screenshot({ path: shot, timeout: patience }); say(`picture: ${shot}`); }
  if (!await Promise.race([broken, reported, page.waitForTimeout(patience + seconds * 1000)])) throw new Error('the game never reported');
  const line = lines.find((l) => l.startsWith('autoplay:'));
  if (!line.includes(webgl ? '(gl)' : '(webgpu)')) throw new Error('it played on another backend than the one asked for');
  await Promise.race([broken, page.close()]);
}

const server = spawn(process.execPath, [path.join(root, 'scripts/build-web.mjs'), '--no-build', '--serve', String(port)], { stdio: 'inherit', windowsHide: true });
let browser;
let failed = false;
try {
  for (const end = Date.now() + patience; ;) { try { await fetch(`http://127.0.0.1:${port}/`); break; } catch (e) { if (Date.now() > end) throw e; await new Promise((r) => setTimeout(r, 200)); } }
  say('serving');
  browser = await chromium.launch({ channel: 'chrome', headless: true, timeout: patience, args: ['--enable-gpu', '--ignore-gpu-blocklist', '--enable-unsafe-webgpu', '--use-angle=d3d11', '--mute-audio', '--autoplay-policy=no-user-gesture-required'] });
  say(`Chrome ${browser.version()}`);
  const context = await browser.newContext(has('--phone') ? { viewport: { width: 844, height: 390 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true } : { viewport: { width: 1280, height: 720 } });
  const shot = arg('--shot');
  for (const webgl of has('--both') ? [false, true] : [has('--webgl')]) {
    try { await play(context, webgl, shot && has('--both') ? shot.replace(/(\.\w+)$/, `-${webgl ? 'webgl' : 'webgpu'}$1`) : shot); } catch (e) { failed = true; console.error(`[web] ${webgl ? 'WebGL 2' : 'WebGPU'}: ${e.message}`); }
  }
} catch (e) { failed = true; console.error(`[web] ${e.message}`); } finally { await browser?.close(); server.kill(); }
say(failed ? 'FAILED' : 'passed');
process.exit(failed ? 1 : 0);
