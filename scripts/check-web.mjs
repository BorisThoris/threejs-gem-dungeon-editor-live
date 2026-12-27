#!/usr/bin/env node
// Opens the built game in a real browser on the graphics card, lets it play itself, and says how it went.
//   node scripts/check-web.mjs [--webgl | --both] [--seconds 12] [--phone] [--shot out.png] [--url https://...] [--mouse] [--yard]
//     [--flags "<Chrome flags>"] [--gpu "RTX 3090"] [--warmup 25] [--quality 0]
// --both plays it twice in one browser, on WebGPU and then on WebGL 2; the pictures are out-webgpu.png and out-webgl.png.
// --url plays a build that is already served somewhere, such as a preview deploy, instead of dist/.
// It refuses a dist/ that is older than its source; --as-built plays it all the same.
// --mouse then starts a run by hand and checks that the page takes the mouse and gives it back without a complaint.
// --warmup measures submitted frames using real time after this many seconds of play. The picture comes after that window.
// --quality 0 leaves quality automatic. 1 chooses Full, 2 Lighter, and 3 Coarse for the autoplay run.
// --phone plays on a small screen with two pixels to each unit, then starts a run by touch. It fails when the canvas has fewer pixels
// than the screen, or when a touch lands anywhere but under the finger. The scale is Chrome's own flag: the one Playwright pretends
// never reaches the size of the canvas. Chrome keeps 87 units of the window for itself, which leaves the page 844x390.
// In the Linux VM: gpuq node scripts/check-web.mjs --flags "$(gpu-chromium-flags)" --gpu "RTX 3090" --webgl. --gpu refuses any other card.
// On Windows it must run through Start-IsolatedProcess.ps1 (see AGENTS.md); browser-safety.mjs refuses otherwise.
// Programs in that station run below normal priority: on a busy PC each one can take half a minute to start, so the
// waits here are long. They end as soon as the thing happens.
import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from './browser-safety.mjs';
import { preflight } from './diagnostics/adapter.mjs';
import { decode, region } from './diagnostics/pixels.mjs';
import { freePort } from './free-port.mjs';
import { mustBeFresh } from './fresh-dist.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const arg = (name, or) => { const i = process.argv.indexOf(name); return i < 0 ? or : process.argv[i + 1]; };
const has = (name) => process.argv.includes(name);
const seconds = Number(arg('--seconds', 12));
const warmup = has('--warmup') ? Number(arg('--warmup')) : undefined;
const quality = Number(arg('--quality', 0));
if (!Number.isFinite(seconds) || seconds <= 0) throw new Error('--seconds needs a positive number');
if (warmup !== undefined && (!Number.isFinite(warmup) || warmup < 0)) throw new Error('--warmup needs a nonnegative number');
if (![0, 1, 2, 3].includes(quality)) throw new Error('--quality needs 0, 1, 2 or 3');
const port = Number(arg('--port', 0)) || await freePort();
const origin = new URL(arg('--url', `http://127.0.0.1:${port}`)).origin;
const patience = 900_000;
const software = /swiftshader|llvmpipe|softpipe|lavapipe|warp|basic render/i;
// What Chrome says, as a mere warning, when it throws a frame away: a refused shader, an invalid pipeline or buffer.
const refused = /Error while parsing WGSL|\[Invalid |While (calling|encoding|finishing) \[|GL_INVALID|GL ERROR/;
const began = Date.now();
const say = (s) => console.log(`[web ${((Date.now() - began) / 1000).toFixed(0)}s] ${s}`);

/** A page that ends whichever wait is on when something breaks on it. */
async function watched(context) {
  const page = await context.newPage();
  const lines = [];
  let heard, broke;
  const reported = new Promise((r) => { heard = r; });
  const broken = new Promise((_, no) => { broke = no; });
  broken.catch(() => {});
  page.on('console', (m) => { lines.push(m.text()); if (lines.length < 60 || m.type() === 'log') console.log(`[${m.type()}] ${m.text()}`); if (m.type() === 'error' || refused.test(m.text())) broke(new Error(m.text())); if (m.text().startsWith('autoplay: seed')) heard(true); });
  // winit leaves its event loop by throwing; that one is not a failure. A promise nobody caught arrives here too.
  page.on('pageerror', (e) => { if (e.message.includes('Using exceptions for control flow')) return; console.log(`[page error] ${e.message}`); broke(e); });
  return { page, lines, reported, broken };
}

/** Starts a run with the keyboard, as a player would. The mouse here is the page's own, not the one on the desk. */
async function mouse(context, shot) {
  const { page, broken } = await watched(context);
  const held = () => page.evaluate(() => document.pointerLockElement?.id ?? null);
  const until = async (want, what, act) => {
    for (let i = 0; i < 20; i++) { await act?.(i); await Promise.race([broken, page.waitForTimeout(1500)]); if (await held() === want) { say(`mouse: ${what}`); return; } }
    if (shot) await page.screenshot({ path: shot, timeout: patience });
    throw new Error(`never happened: ${what}`);
  };
  await page.goto(`${origin}/${has('--webgl') ? '?webgl' : '?webgpu'}`, { timeout: patience });
  await Promise.race([broken, page.waitForSelector('#load.gone', { state: 'attached', timeout: patience })]);
  // Linux Chrome refuses raw movement, and the game then asks for the ordinary kind: that is no failure. `until` has the say.
  await page.evaluate(() => document.addEventListener('pointerlockerror', () => console.log('the mouse was refused once')));
  await until('game', 'taken', () => page.keyboard.press('Enter'));
  for (let i = 0; i < 20; i++) await page.mouse.move(640 + i * 6, 360);
  await Promise.race([broken, page.waitForTimeout(1000)]);
  if (await held() !== 'game') throw new Error('it let go of the mouse by itself');
  if (shot) await page.screenshot({ path: shot, timeout: patience });
  await until(null, 'given back on Escape', (i) => i ? undefined : page.keyboard.press('Escape'));
  await Promise.race([broken, page.close()]);
}

/** Fails unless the game draws a pixel for every pixel of the screen. */
async function sharp(page) {
  const [ratio, w, h, cw, ch] = await page.evaluate(() => { const c = document.getElementById('game'); return [devicePixelRatio, c.width, c.height, c.clientWidth, c.clientHeight]; });
  say(`phone: ${cw}x${ch} on the page, ${w}x${h} drawn, ${ratio} pixels to a unit`);
  if (ratio !== 2 || Math.abs(w - cw * 2) > 2 || Math.abs(h - ch * 2) > 2) throw new Error('the canvas is not drawn at twice its size on the page');
}

/** Starts a run with a finger: "Descend" on the title is one narrow line, so a touch that lands elsewhere starts nothing. */
async function touch(context, webgl, shot) {
  const { page, broken } = await watched(context);
  const wait = (ms) => Promise.race([broken, page.waitForTimeout(ms)]);
  const run = () => page.evaluate(() => localStorage.getItem('gem-dungeon.run') ?? '');
  await page.goto(`${origin}/${webgl ? '?webgl' : '?webgpu'}`, { timeout: patience });
  await Promise.race([broken, page.waitForSelector('#load.gone', { state: 'attached', timeout: patience })]);
  await wait(3000);
  await sharp(page);
  if (await run()) throw new Error('a run was there before anything was touched');
  const { w, h } = await page.evaluate(() => ({ w: innerWidth, h: innerHeight }));
  await page.touchscreen.tap(w * 0.07 + 25, h * 0.42 + 10);
  // The first touch on a card picks it, the second goes down.
  for (let i = 0; i < 8 && !await run(); i++) { await wait(1500); await page.touchscreen.tap(w / 2, h / 2); }
  await wait(3000);
  if (shot) await page.screenshot({ path: shot, timeout: patience });
  if (!await run()) throw new Error('touching "Descend" and then a delver started no run');
  say('phone: a run started by touch');
  await Promise.race([broken, page.close()]);
}

/** One run on one backend. Throws if the game does not play, or plays on another backend than the one asked for. */
async function play(context, webgl, shot) {
  const { page, lines, reported, broken } = await watched(context);
  const opened = Date.now();
  const url = new URL('/', origin);
  url.searchParams.set('autoplay', seconds);
  url.searchParams.set('seed', 7);
  url.searchParams.set(webgl ? 'webgl' : 'webgpu', '');
  if (has('--yard')) url.searchParams.set('yard', '');
  if (warmup !== undefined) url.searchParams.set('warmup', warmup);
  if (quality) url.searchParams.set('quality', quality);
  await page.goto(url.href, { timeout: patience });
  const gpu = await page.evaluate(async () => {
    const gl = document.createElement('canvas').getContext('webgl2');
    const e = gl?.getExtension('WEBGL_debug_renderer_info');
    const a = await navigator.gpu?.requestAdapter({ powerPreference: 'high-performance' });
    const i = a?.info;
    return { webgl2: e ? gl.getParameter(e.UNMASKED_RENDERER_WEBGL) : 'none', webgpu: i ? `${i.vendor} ${i.architecture} ${i.device} ${i.description}`.trim() + (i.isFallbackAdapter ? ' (fallback: swiftshader)' : '') : 'none' };
  });
  say(`${webgl ? 'WebGL 2' : 'WebGPU'} asked for. This browser's WebGL 2: ${gpu.webgl2} | WebGPU: ${gpu.webgpu}`);
  const used = webgl ? gpu.webgl2 : gpu.webgpu;
  if (has('--gpu') && !used.includes(arg('--gpu'))) throw new Error(`not on ${arg('--gpu')} (${used}): nothing measured`);
  if (used === 'none' || software.test(used)) throw new Error(`no graphics card (${used}): nothing measured`);
  await Promise.race([broken, page.waitForSelector('#load.gone', { state: 'attached', timeout: patience })]);
  say(`loaded, ${((Date.now() - opened) / 1000).toFixed(1)} s after the page was asked for: ${await page.evaluate(() => performance.getEntriesByType('resource').map((e) => e.name.split('/').pop()).filter((n) => n.endsWith('.wasm')).join())}`);
  if (has('--phone')) await sharp(page);
  const report = async () => {
    if (!await Promise.race([broken, reported, page.waitForTimeout(patience + (seconds + (warmup ?? 0)) * 1000)])) throw new Error('the game never reported');
    const line = lines.find((l) => l.startsWith('autoplay:'));
    if (!line?.includes(webgl ? '(gl)' : '(webgpu)')) throw new Error('it played on another backend than the one asked for');
    if (warmup !== undefined && !line.startsWith('autoplay: window ')) throw new Error('the game did not measure a separate play window');
    if (quality && !line.includes(`, quality ${quality - 1},`)) throw new Error('it played at another quality than the one asked for');
    if (warmup !== undefined && has('--yard') && !lines.some((l) => l.startsWith('autoplay: seed 7 depth 0 Play '))) throw new Error('the yard measurement ended outside play on the surface');
  };
  if (warmup === undefined) await Promise.race([broken, page.waitForTimeout(seconds * 700)]);
  else await report();
  for (let attempt = 0; attempt < 3; attempt++) {
    const picture = await page.screenshot({ path: shot, timeout: patience });
    const stats = region(decode(picture), [.1, .15, .8, .7]);
    if (!stats.suspect) break;
    say('low contrast in play area: ' + JSON.stringify(stats));
    if (attempt === 2) throw new Error('the play area stayed nearly empty');
    await Promise.race([broken, page.waitForTimeout(200)]);
  }
  if (shot) say('picture: ' + shot);
  if (warmup === undefined) await report();
  await Promise.race([broken, page.close()]);
}

const probe = has('--probe');
if (probe && (!has('--webgl') || !has('--gpu'))) throw new Error('--probe requires --webgl and --gpu');
if (!probe && !has('--url')) mustBeFresh(root);
const server = probe || has('--url') ? null : spawn(process.execPath, [path.join(root, 'scripts/build-web.mjs'), '--no-build', '--serve', String(port)], { stdio: 'inherit', windowsHide: true });
let browser;
let failed = false, wrongCard = false;
try {
  if (!probe) for (const end = Date.now() + patience; ;) { try { await fetch(origin); break; } catch (e) { if (Date.now() > end) throw e; await new Promise((r) => setTimeout(r, 200)); } }
  if (!probe) say(`playing ${origin}`);
  browser = await chromium.launch({ channel: 'chrome', headless: true, timeout: patience, args: [...arg('--flags', '--enable-gpu --ignore-gpu-blocklist --enable-unsafe-webgpu --use-angle=d3d11').split(' ').filter(Boolean), '--mute-audio', '--autoplay-policy=no-user-gesture-required', ...(has('--phone') ? ['--force-device-scale-factor=2', '--window-size=844,477'] : [])] });
  say(`Chrome ${browser.version()}`);
  const open = () => browser.newContext(has('--phone') ? { viewport: null, hasTouch: true } : { viewport: { width: 1280, height: 720 } });
  if (probe) await preflight(await open(), origin, 'webgl', arg('--gpu'));
  const shot = arg('--shot');
  for (const webgl of probe ? [] : has('--both') ? [false, true] : [has('--webgl')]) {
    const context = await open();
    const phone = shot?.replace(/(\.\w+)$/, `-touch${webgl ? '-webgl' : ''}$1`);
    try { await preflight(context, origin, webgl ? 'webgl' : 'webgpu', arg('--gpu')); await play(context, webgl, shot && has('--both') ? shot.replace(/(\.\w+)$/, `-${webgl ? 'webgl' : 'webgpu'}$1`) : shot); if (has('--phone')) { const own = await browser.newContext({ viewport: null, hasTouch: true }); await touch(own, webgl, phone); await own.close(); } } catch (e) { failed = true; console.error(`[web] ${webgl ? 'WebGL 2' : 'WebGPU'}: ${e.message}`); if (e.message.endsWith('nothing measured')) wrongCard = true; } finally { await context.close(); }
  }
  if (!probe && has('--mouse') && !wrongCard) try { const context = await open(); await preflight(context, origin, has('--webgl') ? 'webgl' : 'webgpu', arg('--gpu')); await mouse(context, shot?.replace(/(\.\w+)$/, '-mouse$1')); } catch (e) { failed = true; console.error(`[web] mouse: ${e.message}`); }
} catch (e) { failed = true; console.error(`[web] ${e.message}`); } finally { await browser?.close(); server?.kill(); }
say(failed ? 'FAILED' : 'passed');
process.exit(failed ? 1 : 0);
