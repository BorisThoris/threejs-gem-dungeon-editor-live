#!/usr/bin/env node
// Builds the web version into dist/: the Rust program as WebAssembly, its loader, the page and the static files.
//
//   npm run build            what Cloudflare Pages runs
//   npm run build -- --serve [port]   build, then serve dist/ locally (--no-build: serve what is there)
//
// Needs Rust. On a build host without it (CI set, no cargo) one is installed first.
// Names carry a content hash, so everything but the page itself can be cached for good.
import { queue } from './build-queue.mjs';
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import zlib from 'node:zlib';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const diagnostics = process.argv.includes('--diagnostics');
// Development-only inspector builds must never replace deployable assets.
const dist = path.join(root, diagnostics ? 'target/diagnostics' : 'dist');
const has = (cmd) => spawnSync(cmd, ['--version'], { stdio: 'ignore' }).status === 0;
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: 'inherit' });

/** The released binary on Linux, checked against a sum kept here, because building it takes as long as the game does. */
const BINDGEN = { '0.2.130': '9687f3bb551b9f66f37ed32a40d7913a00f7962db653054e56857bc306c3227f' };
async function fetchBindgen(version) {
  const sum = process.platform === 'linux' && process.arch === 'x64' && BINDGEN[version];
  if (!sum) { run('cargo', ['install', 'wasm-bindgen-cli', '--version', version, '--locked']); return; }
  const name = `wasm-bindgen-${version}-x86_64-unknown-linux-musl`;
  const got = Buffer.from(await (await fetch(`https://github.com/wasm-bindgen/wasm-bindgen/releases/download/${version}/${name}.tar.gz`)).arrayBuffer());
  if (createHash('sha256').update(got).digest('hex') !== sum) throw new Error(`${name} is not the file it was`);
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'bindgen-'));
  fs.writeFileSync(path.join(dir, 'b.tar.gz'), got);
  run('tar', ['-xzf', path.join(dir, 'b.tar.gz'), '-C', dir]);
  process.env.PATH = path.join(dir, name) + path.delimiter + process.env.PATH;
}

async function build() {
  if (!has('cargo')) {
    if (!process.env.CI && !process.env.CF_PAGES) throw new Error('Rust is needed: https://rustup.rs');
    execFileSync('sh', ['-c', 'curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal'], { stdio: 'inherit' });
    process.env.PATH = path.join(process.env.CARGO_HOME ?? path.join(process.env.HOME, '.cargo'), 'bin') + path.delimiter + process.env.PATH;
  }
  if (spawnSync('rustup', ['--version'], { stdio: 'ignore' }).status === 0) run('rustup', ['target', 'add', 'wasm32-unknown-unknown']);
  const [runner, ...args] = [...queue().split(/\s+/).filter(Boolean), 'cargo', 'build', '--locked',
    '--profile', 'web', '--target', 'wasm32-unknown-unknown', '-p', 'gem_dungeon', '--lib'];
  if (diagnostics) args.push('--features', 'diagnostics');
  run(runner, args);

  // The loader generator must be the very version the program was compiled against.
  const lock = fs.readFileSync(path.join(root, 'Cargo.lock'), 'utf8');
  const version = /name = "wasm-bindgen"\r?\nversion = "([^"]+)"/.exec(lock)[1];
  const bindgen = spawnSync('wasm-bindgen', ['--version'], { encoding: 'utf8' });
  if (!bindgen.stdout?.includes(version)) await fetchBindgen(version);

  const target = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 26 })).target_directory;
  fs.rmSync(dist, { recursive: true, force: true });
  fs.cpSync(path.join(root, 'public'), dist, { recursive: true });
  run('wasm-bindgen', [path.join(target, 'wasm32-unknown-unknown', 'web', 'gem_dungeon.wasm'), '--out-dir', dist, '--out-name', 'game', '--target', 'web', '--no-typescript']);

  const wasm = path.join(dist, 'game_bg.wasm');
  try {
    const { default: binaryen } = await import('binaryen');
    const m = binaryen.readBinary(fs.readFileSync(wasm));
    // What rustc itself uses, and every browser with WebGL 2 reads. Features.All writes encodings that Chrome 159 refuses.
    const F = binaryen.Features;
    m.setFeatures(F.MutableGlobals | F.SignExt | F.NontrappingFPToInt | F.BulkMemory | F.BulkMemoryOpt | F.ReferenceTypes | F.Multivalue);
    binaryen.setOptimizeLevel(2);
    binaryen.setShrinkLevel(1);
    // Without a limit it puts whole trees of functions into one, and then spends more than half its time on that giant.
    binaryen.setOneCallerInlineMaxSize(300);
    m.optimize();
    fs.writeFileSync(wasm, m.emitBinary());
  } catch (e) {
    console.warn(`[web] not shrunk further: ${e.message}`);
  }
  if (!WebAssembly.validate(fs.readFileSync(wasm))) throw new Error('the program is not WebAssembly this Node can read, so browsers may not either');

  const hashed = (file, ext) => {
    const name = `game-${createHash('sha256').update(fs.readFileSync(file)).digest('hex').slice(0, 10)}${ext}`;
    fs.renameSync(file, path.join(dist, name));
    return name;
  };
  const wasmName = hashed(wasm, '.wasm');
  const js = path.join(dist, 'game.js');
  fs.writeFileSync(js, fs.readFileSync(js, 'utf8').replaceAll('game_bg.wasm', wasmName));
  const jsName = hashed(js, '.js');
  const bytes = fs.statSync(path.join(dist, wasmName)).size;
  const page = fs.readFileSync(path.join(root, 'index.html'), 'utf8').replaceAll('%GAME_JS%', `/${jsName}`).replaceAll('%GAME_WASM%', `/${wasmName}`).replaceAll('%GAME_BYTES%', String(bytes)).replaceAll('%BUILD_ID%', wasmName.slice(5, 15));
  if (page.includes('%GAME')) throw new Error('index.html has a placeholder nobody filled');
  if (diagnostics) {
    fs.copyFileSync(path.join(root, 'scripts/diagnostics/inspect.js'), path.join(dist, 'inspect.js'));
    fs.writeFileSync(path.join(dist, 'build.json'), JSON.stringify({ revision: execFileSync('git', ['rev-parse', 'HEAD'], { cwd: root, encoding: 'utf8' }).trim(), wasmName, jsName }));
  }
  fs.writeFileSync(path.join(dist, 'index.html'), diagnostics ? page.replace('<!-- diagnostic-tools -->', '<script src="/inspect.js"></script>') : page);
  fs.writeFileSync(path.join(dist, '_headers'), '/game-*\n  Cache-Control: public, max-age=31536000, immutable\n');

  const size = (f) => { const b = fs.readFileSync(path.join(dist, f)); return `${f}: ${(b.length / 1024).toFixed(0)} KB, gzip ${(zlib.gzipSync(b, { level: 9 }).length / 1024).toFixed(0)} KB, brotli ${(zlib.brotliCompressSync(b).length / 1024).toFixed(0)} KB`; };
  for (const f of [wasmName, jsName, 'index.html']) console.log(`[web] ${size(f)}`);
}
if (!process.argv.includes('--no-build')) await build();

const at = process.argv.indexOf('--serve');
if (at > 0) {
  const port = Number(process.argv[at + 1]) || 4116;
  const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm', '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.ico': 'image/x-icon', '.mp4': 'video/mp4', '.webmanifest': 'application/manifest+json' };
  http.createServer((q, r) => {
    const f = path.join(dist, path.normalize(decodeURIComponent(new URL(q.url, 'http://x').pathname)).replace(/[\\/]$/, '/index.html'));
    if (!f.startsWith(dist) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) { r.writeHead(404).end(); return; }
    r.writeHead(200, { 'content-type': types[path.extname(f)] ?? 'application/octet-stream' });
    fs.createReadStream(f).pipe(r);
  }).listen(port, '127.0.0.1', () => console.log(`[web] http://127.0.0.1:${port}/`));
}
