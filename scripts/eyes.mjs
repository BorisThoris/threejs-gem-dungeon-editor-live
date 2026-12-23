#!/usr/bin/env node
// What did a change do to the picture? Photographs a fixed set of scenes with the game as it is here and as it was at another commit,
// and shows side by side what differs. The same program always gives the same bytes, so every difference is real.
//
//   node scripts/eyes.mjs                      against where this branch left ether-engine
//   node scripts/eyes.mjs --base HEAD          against any commit: here, what is not committed yet
//   node scripts/eyes.mjs --only creature      only scenes with this in their name
//   node scripts/eyes.mjs --scenes FILE        scenes of your own instead (as in scripts/scenes.txt)
//   node scripts/eyes.mjs sheet creatures      a sheet of every creature (whole and hurt), or `stuffs`, or `rooms`
//   node scripts/eyes.mjs check                whether a scene looks the same whatever was drawn before it
//
// --as-built takes the program here as it was last built, instead of going through the queue for it. --out DIR takes the pictures (else a folder of ~/.cache/gem-eyes that the next run empties). The program of a base and its pictures are kept
// there, for every checkout: the second time costs nothing. GEM_BIN is a folder of programs by commit to share (as `look` keeps them). GEM_RUN="/path/to/queue" is put before cargo, as for check.mjs.
// Ends with 0 when all is the same, 1 when something differs, 2 when it could not be done.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { compare } from './picture-diff.mjs';

const ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const KEEP = process.env.GEM_EYES || path.join(os.homedir(), '.cache', 'gem-eyes');
/** How many bases are kept; the ones not used for longest go. */
const BASES = 6;
const PROGRAM = `capture${process.platform === 'win32' ? '.exe' : ''}`;
const BUILD = ['build', '-p', 'gem_dungeon', '--release', '--example', 'capture'];
// A sheet must not keep everybody's builds waiting.
process.env.MAGICK_THREAD_LIMIT ??= '2';
const say = (s) => console.log(`[eyes] ${s}`);

const args = process.argv.slice(2);
const get = (k) => (args.includes(k) ? args[args.indexOf(k) + 1] : undefined);

function run(cmd, rest, options = {}) {
  const r = spawnSync(cmd, rest, { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 28, ...options });
  if (r.error) throw new Error(`${cmd}: ${r.error.message}`);
  if (r.status !== 0 && !options.may) throw new Error(`${cmd} ${rest.slice(0, 6).join(' ')} ended with ${r.status}\n${r.stderr ?? ''}`);
  return r;
}
const git = (...a) => run('git', a).stdout.trim();
const seconds = (t) => `${((Date.now() - t) / 1000).toFixed(1)} s`;
function build(cwd, more = []) {
  const words = [...(process.env.GEM_RUN || '').split(' ').filter(Boolean), 'cargo', ...BUILD, ...more];
  const t = Date.now();
  // Its own target folder: cargo takes another checkout's program for this one's when they share.
  run(words[0], words.slice(1), { cwd, stdio: 'inherit', env: { ...process.env, CARGO_TARGET_DIR: path.join(cwd, 'target') } });
  say(`built ${cwd === ROOT ? 'what is here' : 'the base'} in ${seconds(t)}`);
  return path.join(cwd, 'target', 'release', 'examples', PROGRAM);
}

/** Lets one at a time into `what`, for as long as `go` takes. Whoever died in there does not keep the others out. */
function alone(what, go) {
  const lock = path.join(KEEP, `${what}.lock`);
  for (let said = false; ; ) {
    try { fs.writeFileSync(lock, String(process.pid), { flag: 'wx' }); break; } catch (e) {
      if (e.code !== 'EEXIST') throw e;
      let who = 0;
      try { who = Number(fs.readFileSync(lock, 'utf8')); } catch { continue; }
      try { if (who) process.kill(who, 0); } catch (gone) { if (gone.code === 'ESRCH') { fs.rmSync(lock, { force: true }); continue; } }
      if (!said) say(`waiting for process ${who}, which is at ${what}`);
      said = true;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 1000);
    }
  }
  try { return go(); } finally { fs.rmSync(lock, { force: true }); }
}

/** Where programs are kept by the first eight letters of the commit they were built from: a store that others use too, or our own. */
const STORE = process.env.GEM_BIN || path.join(KEEP, 'bin');
/** The program as it was at a commit. Built in one checkout that is kept for this, so that the next base is quick. */
function programOf(sha) {
  const dir = path.join(STORE, sha.slice(0, 8)), exe = path.join(dir, PROGRAM);
  if (fs.existsSync(exe)) say(`the program of before is there already: ${exe}`);
  else alone('base', () => {
    if (fs.existsSync(exe)) return;
    const src = path.join(KEEP, 'src');
    if (!fs.existsSync(path.join(src, '.git'))) run('git', ['worktree', 'add', '--detach', '--force', src, sha]);
    run('git', ['checkout', '--detach', '--force', sha], { cwd: src });
    // With what lets it read shaders from files, where it has that: then it serves for looking at things too.
    const look = /^look *=/m.test(fs.readFileSync(path.join(src, 'crates', 'game', 'Cargo.toml'), 'utf8'));
    const made = build(src, look ? ['--features', 'look'] : []);
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, 'SAFE_TO_DELETE'), `${new Date().toISOString().slice(0, 10)} gem-dungeon eyes.mjs: the capture built from ${sha.slice(0, 8)}, made again when it is needed keep-until=none\n`);
    // `look` takes any folder with this file for a program it can use.
    if (look) fs.writeFileSync(path.join(dir, 'stands-for'), `${sha}\n`);
    // Last, so that nobody finds half of it.
    fs.copyFileSync(made, `${exe}.${process.pid}`);
    fs.renameSync(`${exe}.${process.pid}`, exe);
  });
  return exe;
}
/** Keeps the pictures of the bases used last, and their programs if the store is our own: what others put somewhere is theirs. */
function tidy(sha) {
  const dir = path.join(KEEP, sha);
  fs.mkdirSync(dir, { recursive: true });
  fs.utimesSync(dir, new Date(), new Date());
  const old = fs.readdirSync(KEEP).filter((f) => /^[0-9a-f]{40}$/.test(f)).sort((a, b) => fs.statSync(path.join(KEEP, b)).mtimeMs - fs.statSync(path.join(KEEP, a)).mtimeMs);
  for (const f of old.slice(BASES)) for (const d of [path.join(KEEP, f), ...(process.env.GEM_BIN ? [] : [path.join(STORE, f.slice(0, 8))])]) fs.rmSync(d, { recursive: true, force: true });
}

/** On the graphics card, in its queue where there is one, and with nothing on the screen. */
function card(exe, words) {
  const env = { ...process.env };
  for (const k of ['DISPLAY', 'WAYLAND_DISPLAY', 'PULSE_SERVER']) delete env[k];
  const has = (c) => process.platform === 'linux' && spawnSync('which', [c]).status === 0;
  const all = [...(has('gpuq') ? ['gpuq', 'timeout', '900'] : []), ...(has('gpu-vulkan') ? ['gpu-vulkan'] : []), exe, ...words];
  return run(all[0], all.slice(1), { env, may: true });
}

/** `== name kind words` and the script under it. */
export function read(text) {
  const out = [];
  for (const l of text.split('\n')) {
    if (!l.trim() || l.startsWith('#')) continue;
    const m = /^== (\S+) (\S+) ?(.*)$/.exec(l);
    if (m) out.push({ name: m[1], kind: m[2], words: m[3].trim(), script: '' }); else out[out.length - 1].script += `${l}\n`;
  }
  return out;
}
export const write = (list) => list.map((s) => `== ${s.name} ${s.kind} ${s.words}\n${s.script}`).join('');

/** Not all have limbs to lose, so there is a cut too, seen at the moment it lands. On a sentry it does not show: that is stone. */
const HURT = 'strip ArmL,LegR; page Harm what cut; page Harm how_hard 1; do; panel off; wait 0.1';
/** A scene for each creature, stuff and room that `capture names` tells of. For three seconds a new floor is still being poured. */
export function each(names, size = '640x360') {
  return names.split('\n').filter(Boolean).map((l) => l.split(' ')).map(([kind, name, tall, wide]) => {
    const words = `--size ${size} --steady --no-hud`, id = `${kind}-${name}`;
    if (kind === 'room') return { name: id, kind: 'lab', words: `${words} --lab-room ${name}`, script: `wait 3; shot ${id}\n` };
    if (kind === 'stuff') return { name: id, kind: 'lab', words, script: `clear; wait 3; at 9.5 8.2; to 9.5 5; pitch -0.6; page Paint stuff ${tall}; do; panel off; wait 0.5; shot ${id}\n` };
    // From as far off as shows all of it, looking at its middle from the height of the eyes.
    const far = Math.min(4.2, Math.max(1, Number(tall) * 1.25, Number(wide) * 1.1)), up = Math.atan2(Number(tall) / 2 - 1.35, far);
    return { name: id, kind: 'lab', words, script: `clear; wait 3; at 9.5 ${(5 + far).toFixed(2)}; to 9.5 5; pitch ${up.toFixed(2)}; beast ${name} 9.5 5; stop; wait 0.1; shot ${id}; ${HURT}; shot ${id}-hurt\n` };
  });
}

function photograph(exe, scenes, dir) {
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  const script = path.join(dir, 'scenes');
  fs.writeFileSync(script, write(scenes));
  const t = Date.now();
  const r = card(exe, ['scenes', dir, '--script', script]);
  const last = r.stdout.split('\n').find((l) => /^\d+ scenes in /.test(l));
  if (last) {
    const failed = [...r.stdout.matchAll(/^NOT DONE (\S+)/gm)].map((m) => m[1]);
    say(`${last} (${seconds(t)} with the wait for the card)`);
    if (failed.length) say(`could not be done: ${failed.join(', ')}\n${r.stderr.split('\n').filter((l) => l && !/dzn|Escape/.test(l)).slice(0, 12).join('\n')}`);
    return failed;
  }
  if (!r.stdout.includes('capture shot|film|bench')) throw new Error(`the pictures stopped short\n${r.stdout}\n${r.stderr}`);
  // A program from before there were sets of scenes: one start for each.
  say('that program is from before `capture scenes`: one start for each scene, without sums');
  const failed = [];
  for (const s of scenes) {
    const w = s.words.split(' ').filter(Boolean);
    const one = s.kind === 'lab' ? card(exe, ['lab', dir, ...w, '--do', s.script]) : card(exe, ['shot', path.join(dir, `${s.name}.png`), ...w]);
    if (one.status !== 0) failed.push(s.name);
  }
  say(`${scenes.length} scenes in ${seconds(t)}${failed.length ? `; could not be done: ${failed.join(', ')}` : ''}`);
  return failed;
}

function mine() {
  const exe = path.join(ROOT, 'target', 'release', 'examples', PROGRAM);
  if (!args.includes('--as-built')) return build(ROOT);
  if (!fs.existsSync(exe)) throw new Error('--as-built, and nothing is');
  say(`taking the program built at ${fs.statSync(exe).mtime.toTimeString().slice(0, 8)}`);
  return exe;
}
function chosen(exe) {
  const own = get('--scenes');
  const all = own ? read(fs.readFileSync(own, 'utf8')) : [...read(fs.readFileSync(path.join(ROOT, 'scripts', 'scenes.txt'), 'utf8')), ...each(run(exe, ['names']).stdout)];
  const list = all.filter((s) => s.name.includes(get('--only') ?? ''));
  if (!list.length) throw new Error('no such scene');
  return list;
}
function folder(what) {
  const dir = get('--out') ? path.resolve(get('--out')) : path.join(KEEP, 'out', createHash('sha256').update(ROOT).digest('hex').slice(0, 8), what);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, 'SAFE_TO_DELETE'), `${new Date().toISOString().slice(0, 10)} gem-dungeon eyes.mjs pictures of ${ROOT}; keep-until=none\n`);
  return dir;
}
async function told(before, after, out) {
  const r = await compare(before, after, out);
  console.log([r.text, r.sheets ?? []].flat().join('\n'));
  return r.differ ? 1 : 0;
}

async function diff() {
  const base = git('rev-parse', '--verify', `${get('--base') ?? git('merge-base', 'HEAD', 'ether-engine')}^{commit}`);
  say(`before: ${git('log', '-1', '--format=%h %s', base)}`);
  const exe = mine(), scenes = chosen(exe), was = programOf(base), out = folder('diff');
  tidy(base);
  const kept = path.join(KEEP, base, createHash('sha256').update(write(scenes)).digest('hex').slice(0, 16));
  if (fs.existsSync(path.join(kept, 'whole'))) {
    const not = fs.readFileSync(path.join(kept, 'whole'), 'utf8');
    say(`the pictures of before are there already${not && `, without ${not}, which could not be done then (to try again, delete ${kept})`}`);
  } else alone(`${base}-pictures`, () => { if (fs.existsSync(path.join(kept, 'whole'))) return; fs.writeFileSync(path.join(kept, 'whole'), photograph(was, scenes, kept).join(', ')); });
  photograph(exe, scenes, path.join(out, 'after'));
  return told(kept, path.join(out, 'after'), path.join(out, 'compared'));
}

async function check() {
  const exe = mine(), scenes = chosen(exe), out = folder('check');
  photograph(exe, scenes, path.join(out, 'forwards'));
  photograph(exe, [...scenes].reverse(), path.join(out, 'backwards'));
  return told(path.join(out, 'forwards'), path.join(out, 'backwards'), path.join(out, 'compared'));
}

function sheet(kind) {
  const one = { creatures: 'creature', stuffs: 'stuff', rooms: 'room' }[kind];
  if (!one) throw new Error('a sheet of creatures, stuffs or rooms');
  const exe = mine(), out = folder(kind), dir = path.join(out, 'pictures');
  const scenes = each(run(exe, ['names']).stdout).filter((s) => s.name.startsWith(`${one}-`) && s.name.includes(get('--only') ?? ''));
  photograph(exe, scenes, dir);
  const pictures = scenes.flatMap((s) => [s.name, `${s.name}-hurt`]).filter((n) => fs.existsSync(path.join(dir, `${n}.png`)));
  if (!pictures.length) throw new Error('there is no picture for the sheet');
  for (const f of fs.readdirSync(out)) if (/^sheet-\d+\.png$/.test(f)) fs.rmSync(path.join(out, f));
  // Four across, and no taller than can be looked at in one piece.
  for (let n = 0; n * 20 < pictures.length; n++) {
    const to = path.join(out, `sheet-${n + 1}.png`);
    run('montage', [...pictures.slice(n * 20, n * 20 + 20).flatMap((p) => ['-label', p.replace(`${one}-`, ''), path.join(dir, `${p}.png`)]), '-tile', '4x', '-geometry', '480x270+4+4', '-font', 'DejaVu-Sans', '-pointsize', '18', '-background', '#15131a', '-fill', '#f0ece4', to]);
    console.log(to);
  }
  return 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    fs.mkdirSync(KEEP, { recursive: true });
    process.exitCode = args[0] === 'sheet' ? sheet(args[1]) : args[0] === 'check' ? await check() : args.length && !args[0].startsWith('--') && args[0] !== 'diff' ? (() => { throw new Error(`what is ${args[0]}? See the top of scripts/eyes.mjs`); })() : await diff();
  } catch (e) { console.error(`[eyes] ${e.message}`); process.exitCode = 2; }
}
