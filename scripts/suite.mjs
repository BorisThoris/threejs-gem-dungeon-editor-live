#!/usr/bin/env node
// The tests as `cargo test` runs them, but several test programs at once: cargo starts one after another, and most wait on one slow test.
//
//   node scripts/suite.mjs                     every crate, --release
//   node scripts/suite.mjs -p gem_core ...     what else `cargo test` takes to choose what is built
//   node scripts/suite.mjs --bots <folder>     after a run: writes how its sixty bots fared to <folder>/base-<commit>-playthrough.txt,
//                                              to compare a change with. Builds and runs nothing.
//
// The longest of the last time go first. Shows what a program said only if it failed, and the slowest at the end.
// CARGO_BUILD_JOBS (12 if not given) is how many threads it may use, for building and for testing.
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/** The one whose words are kept: what it counts is compared, not only whether it passes. */
const BOTS = 'core/playthrough';
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/** The test programs in what `cargo test --no-run --message-format=json` says: { name, file, dir }. */
export function programs(output) {
  return output.split('\n').filter((l) => l.startsWith('{')).map((l) => JSON.parse(l))
    .filter((m) => m.reason === 'compiler-artifact' && m.profile.test && m.executable)
    .map((m) => ({ name: `${path.basename(path.dirname(m.manifest_path))}/${m.target.name}${m.target.kind[0] === 'test' ? '' : ` (${m.target.kind[0]})`}`, file: m.executable, dir: path.dirname(m.manifest_path) }));
}

/** What a test program counted, or null if it never got to the end. */
export function counted(said) {
  const m = [...said.matchAll(/^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored/gm)].at(-1);
  return m ? { passed: Number(m[1]), failed: Number(m[2]), ignored: Number(m[3]) } : null;
}

/** Runs `list` with `wide` at once, the longest of `before` ({ name: seconds }) first and those nobody knows before them.
 *  `start(program)` gives { code, said }. A program that says nothing of its tests has failed, whatever its code. */
export async function runAll(list, wide, before, start) {
  const wait = [...list].sort((a, b) => (before[b.name] ?? Infinity) - (before[a.name] ?? Infinity) || 0), done = [];
  await Promise.all(Array.from({ length: wide }, async () => {
    for (let p; (p = wait.shift());) {
      const t = Date.now(), { code, said } = await start(p), count = counted(said);
      done.push({ ...p, said, count, ok: code === 0 && count?.failed === 0, seconds: (Date.now() - t) / 1000 });
    }
  }));
  return done;
}

/** The baseline of a commit from what the last run kept: { name, text }, or { why } there is none. `head` and `changed` are the tree as it is now. */
export function baseline(kept, head, changed) {
  if (!kept) return { why: 'no run has kept its bots here: run the suite first' };
  if (kept.changed || changed) return { why: 'the tree is not as committed, or was not when the tests ran' };
  if (kept.commit !== head) return { why: `the last run was on ${kept.commit.slice(0, 8)}, and this is ${head.slice(0, 8)}: run the suite first` };
  if (!kept.ok || !/^escaped \d+\/\d+/m.test(kept.said)) return { why: 'the bots did not get through the last run' };
  return { name: `base-${head.slice(0, 8)}-playthrough.txt`, text: `# the bots of tests/playthrough.rs on ${head}, --release\n${kept.said}` };
}

const git = (...a) => spawnSync('git', a, { cwd: root, encoding: 'utf8' }).stdout.trim();
/** The commit, and whether anything here differs from it. */
const tree = () => ({ commit: git('rev-parse', 'HEAD'), changed: git('status', '--porcelain') !== '' });
const folder = () => JSON.parse(spawnSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--offline'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }).stdout).target_directory;
const read = (file) => { try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return null; } };

function bots(to) {
  const { commit, changed } = tree(), { why, name, text } = baseline(read(path.join(folder(), 'suite-bots.json')), commit, changed);
  if (why) { console.error(`[suite] ${why}`); return 1; }
  fs.writeFileSync(path.join(to, name), text);
  console.log(`[suite] ${path.join(to, name)}: ${/^escaped .*/m.exec(text)[0]}`);
  return 0;
}

async function main(args) {
  if (args[0] === '--bots') { if (args.length !== 2) { console.error('usage: node scripts/suite.mjs --bots <folder>'); return 2; } return bots(args[1]); }
  if (args.includes('--')) { console.error('[suite] nothing goes to the tests themselves: for that, cargo test ... -- ...'); return 2; }
  const threads = Number(process.env.CARGO_BUILD_JOBS) || 12, began = Date.now(), at = tree();
  const built = spawnSync('cargo', ['test', ...(args.length ? args : ['--workspace']), '--release', '-j', String(threads), '--no-run', '--message-format=json-render-diagnostics'], { cwd: root, stdio: ['ignore', 'pipe', 'inherit'], encoding: 'utf8', maxBuffer: 1 << 30 });
  if (built.status !== 0) { console.error(`[suite] not built${built.error ? `: ${built.error.message}` : ''}`); return 1; }
  const list = programs(built.stdout), compiled = Date.now();
  if (!list.length) { console.error('[suite] there is no test program'); return 1; }
  const target = folder(), kept = path.join(target, 'suite-times.json'), before = read(kept) ?? {};
  const each = Math.min(4, threads);
  const done = await runAll(list, Math.max(1, Math.floor(threads / each)), before, (p) => new Promise((end) => {
    const said = [], child = spawn(p.file, p.name === BOTS ? ['--show-output'] : [], { cwd: p.dir, env: { ...process.env, CARGO_MANIFEST_DIR: p.dir, RUST_TEST_THREADS: String(each) }, stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
    child.stdout.on('data', (d) => said.push(d)); child.stderr.on('data', (d) => said.push(d));
    child.on('error', (e) => end({ code: -1, said: e.message }));
    const from = Date.now();
    child.on('close', (code) => {
      const all = Buffer.concat(said).toString();
      // Said at once too, for a run that is stopped before its end.
      if (code !== 0) console.log(`[suite] red so far: ${p.name}, ${((Date.now() - from) / 1000).toFixed(0)} s\n${all.split('\n').filter((l) => /FAILED|panicked at/.test(l)).join('\n')}`);
      end({ code, said: all });
    });
  }));
  fs.writeFileSync(kept, JSON.stringify({ ...before, ...Object.fromEntries(done.map((d) => [d.name, d.seconds])) }));
  const played = done.find((d) => d.name === BOTS), now = tree();
  if (played) fs.writeFileSync(path.join(target, 'suite-bots.json'), JSON.stringify({ commit: at.commit, changed: at.changed || now.changed || now.commit !== at.commit, ok: played.ok, said: played.said }));
  const bad = done.filter((d) => !d.ok), sum = (k) => done.reduce((n, d) => n + (d.count?.[k] ?? 0), 0);
  for (const d of bad) console.log(`\n[suite] FAILED ${d.name}${d.count ? '' : ', which never got to the end'}\n${d.said}`);
  console.log(`[suite] slowest: ${[...done].sort((a, b) => b.seconds - a.seconds).slice(0, 5).map((d) => `${d.name} ${d.seconds.toFixed(0)} s`).join(', ')}`);
  console.log(`[suite] ${sum('passed')} passed, ${sum('failed')} failed, ${sum('ignored')} ignored in ${done.length} programs; built in ${((compiled - began) / 1000).toFixed(0)} s, ran in ${((Date.now() - compiled) / 1000).toFixed(0)} s`);
  if (bad.length) console.log(`[suite] FAILED: ${bad.map((d) => d.name).join(', ')}`);
  return bad.length ? 1 : 0;
}
if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = await main(process.argv.slice(2));
