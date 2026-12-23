#!/usr/bin/env node
// Has Chrome's own reader (Tint, out of Google's Dawn) take every shader, for what naga lets through and Chrome refuses. One
// refused shader leaves the web build black. Nothing is drawn: Dawn's null backend reads and checks, and needs no graphics card.
//   npm run check:wgsl            fetches the pinned `webgpu` package into npm's cache the first time (130 MB, once)
//   npm run check:wgsl -- <crates/render/src of another checkout>
// On WebGPU the browser gets this very text. On WebGL 2 it gets what naga makes of it, and whether a pipeline fits its layout is
// not asked here either: both are for `check-web.mjs` to find, in a browser.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

// `npm exec --package` says where a package is only by what it puts on the path.
const near = (process.env.PATH ?? '').split(path.delimiter).filter((p) => p.endsWith(path.join('node_modules', '.bin'))).map((p) => path.join(p, '..', '..', 'x.js'));
const found = [fileURLToPath(import.meta.url), ...near].map((from) => { try { return createRequire(from).resolve('webgpu'); } catch { return null; } }).find((f) => f && existsSync(f));
if (!found) { console.error('[wgsl] needs the `webgpu` package: npm run check:wgsl'); process.exit(2); }
const { create, globals } = await import(pathToFileURL(found));
Object.assign(globalThis, globals);

const src = process.argv[2] ?? path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'crates', 'render', 'src');
const file = (f) => readFileSync(path.join(src, 'shaders', `${f}.wgsl`), 'utf8');
// What the game hands over, out of its own tables: `SHADERS` in gpu.rs names every file, the one in ether.rs leaves `common` out.
const modules = ['gpu.rs', 'ether.rs'].flatMap((rs) => {
  const [, count, table] = /pub const SHADERS: \[\(&str, &str\); (\d+)\] = \[([^;]*)\];/.exec(readFileSync(path.join(src, rs), 'utf8')) ?? [];
  const all = [...(table ?? '').matchAll(/\("([^"]+)", wgsl!\(([^)]*)\)\)/g)].map(([, name, files]) => ({ name, files: [...(rs === 'ether.rs' ? ['common'] : []), ...[...files.matchAll(/"([^"]+)"/g)].map((m) => m[1])] }));
  if (!all.length || all.length !== Number(count)) throw new Error(`${rs}: cannot read its table of shaders any more`);
  return all;
});
const unused = readdirSync(path.join(src, 'shaders')).map((f) => path.basename(f, '.wgsl')).filter((f) => !modules.some((m) => m.files.includes(f)));
if (unused.length) throw new Error(`in no table of shaders: ${unused.join(', ')}`);

// Held on to: once this is collected, everything that came from it crashes.
const gpu = globalThis.dawn = create(['backend=null']);
const device = await (await gpu.requestAdapter()).requestDevice();
let refused = 0;
for (const { name, files } of modules) {
  const parts = files.map((f) => ({ f, text: file(f) + '\n' }));
  // Whose line it is, of the files that were put together.
  const place = (line) => { for (const { f, text } of parts) { const n = text.split('\n').length - 1; if (line <= n) return `${f}.wgsl:${line}`; line -= n; } return 'the end'; };
  device.pushErrorScope('validation');
  const { messages } = await device.createShaderModule({ code: parts.map((p) => p.text).join('') }).getCompilationInfo();
  const error = await device.popErrorScope();
  for (const m of messages) console.log(`[wgsl] ${name}: ${place(m.lineNum)}: ${m.type}: ${m.message}`);
  if (error && !messages.length) console.log(`[wgsl] ${name}: ${error.message}`);
  if (error) refused++;
}
console.log(`[wgsl] Chrome takes ${modules.length - refused} of ${modules.length} shaders`);
process.exit(refused ? 1 : 0);
