#!/usr/bin/env node
// The tests as `cargo test` runs them, but several test programs at once: cargo starts one after another, and most wait on one slow test.
//
//   node scripts/suite.mjs                     every crate, --release; each law on a few seeds, and neither shares nor times: what is not asked is said
//   node scripts/suite.mjs --full              everything on every seed, and at the end, one at a time, what measures time: before a release
//   node scripts/suite.mjs -p gem_core ...     what else `cargo test` takes to choose what is built
//   node scripts/suite.mjs --bots <folder>     after a run: writes how its sixty bots fared to <folder>/base-<commit>-playthrough.txt,
//                                              to compare a change with. Builds and runs nothing.
//
// The longest of the last time go first. Shows what a program said only if it failed, and at the end what took most of the processor.
// How much a test asks is up to `gem_asked` (crates/asked).
// CARGO_BUILD_JOBS sets the budget. See test-budget.mjs for the ceilings.
import { budget, programWorkers, auditWorkspace, side } from './test-budget.mjs';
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

/** What a program did not ask, and why: { name of the test: why }. */
export function notAsked(said) { return Object.fromEntries([...said.matchAll(/\[asked\] not asked: (\S+): (.*) \(GEM_FULL=1 asks it\)/g)].map((m) => [m[1], m[2]])); }
/** Why a test that measures time is not asked: the words of `gem_asked::clock`. */
export const CLOCK = 'it measures time';
/** What the tests are told of how much to ask. Time is never measured beside other tests. */
export const level = (full) => ({ GEM_FULL: full ? '1' : '0', GEM_CLOCK: '0' });

/** Seconds of the processor in a line of /proc/<pid>/stat: its own, or those of the children it has waited for. */
export function spent(stat, children = false) {
  const f = stat?.slice(stat.lastIndexOf(')') + 2).split(' ');
  return f ? (Number(f[children ? 13 : 11]) + Number(f[children ? 14 : 12])) / 100 : null;
}

/** Runs `list` with `wide` at once, the longest of `before` ({ name: seconds }) first and those nobody knows before them.
 *  `start(program)` gives { code, said, cpu }. A program that says nothing of its tests has failed, whatever its code. */
export async function runAll(list, wide, before, start) {
  const wait = [...list].sort((a, b) => (before[b.name] ?? Infinity) - (before[a.name] ?? Infinity) || 0), done = [];
  await Promise.all(Array.from({ length: wide }, async () => {
    for (let p; (p = wait.shift());) {
      const t = Date.now(), { code, said, cpu } = await start(p), count = counted(said);
      done.push({ ...p, said, count, cpu, ok: code === 0 && count?.failed === 0, seconds: (Date.now() - t) / 1000 });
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

const stat = (pid) => { try { return fs.readFileSync(`/proc/${pid}/stat`, 'utf8'); } catch { return null; } };

/** Starts a test program and gives { code, said, cpu } when it ends. `cpu` is what it had used when it was last looked at, or null where there is no /proc. */
export function begin(p, words, env, limit = env.GEM_FULL === '1' ? 1_800_000 : 180_000) {
  return new Promise((end) => {
    const said = [], child = spawn(p.file, words, { cwd: p.dir, env: { ...process.env, CARGO_MANIFEST_DIR: p.dir, ...env }, stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
    let cpu = null, expired = false;
    const deadline = setTimeout(() => {
      expired = true;
      child.kill('SIGKILL');
    }, limit);
    const look = setInterval(() => { cpu = spent(stat(child.pid)) || cpu; }, 250);
    child.stdout.on('data', (d) => said.push(d)); child.stderr.on('data', (d) => said.push(d));
    child.on('error', (e) => { clearTimeout(deadline); clearInterval(look); end({ code: -1, said: e.message, cpu }); });
    child.on('close', (code) => {
      clearTimeout(deadline);
      clearInterval(look);
      const note = expired ? `\n[suite] TIMEOUT after ${limit / 1000}s. Incomplete program.\n` : '';
      end({ code: expired ? 124 : code, said: Buffer.concat(said).toString() + note, cpu });
    });
  });
}

async function main(args) {
  const full = args.includes('--full');
  if (full && args.includes('--quick')) { console.error('Choose one suite level'); return 2; }
  args = args.filter((a) => a !== '--full' && a !== '--quick');
  if (args[0] === '--bots') { if (args.length !== 2) { console.error('usage: node scripts/suite.mjs --bots <folder>'); return 2; } return bots(args[1]); }
  if (args.includes('--')) { console.error('[suite] nothing goes to the tests themselves: for that, cargo test ... -- ...'); return 2; }
  const issues = auditWorkspace(root);
  if (issues.length) { console.error(issues.join('\n')); return 2; }
  const { threads, each, wide: usual } = budget(process.env.CARGO_BUILD_JOBS, full);
  // Side by side each takes longer by the clock, and so may.
  const wide = side(usual, full, process.env.GEM_SUITE_WIDE, process.env.LANE);
  const began = Date.now(), at = tree();
  console.log(`[suite] ${threads} build jobs, ${wide} programs of up to ${each} workers each`);
  const built = spawnSync('cargo', ['test', ...(args.length ? args : ['--workspace']), '--release', '-j', String(threads), '--no-run', '--message-format=json-render-diagnostics'], { cwd: root, stdio: ['ignore', 'pipe', 'inherit'], encoding: 'utf8', maxBuffer: 1 << 30 });
  if (built.status !== 0) { console.error(`[suite] not built${built.error ? `: ${built.error.message}` : ''}`); return 1; }
  const list = programs(built.stdout), compiled = Date.now();
  if (!list.length) { console.error('[suite] there is no test program'); return 1; }
  const target = folder(), kept = path.join(target, full ? 'suite-times-full.json' : 'suite-times.json'), before = read(kept) ?? {};
  const used = spent(stat('self'), true);
  const done = await runAll(list, wide, before, async (p) => {
    const from = Date.now(), r = await begin(p, p.name === BOTS ? ['--show-output'] : [], { ...programWorkers(p, each), ...level(full) }, wide > usual ? 3_600_000 : undefined);
    // Said at once too, for a run that is stopped before its end.
    if (r.code !== 0) console.log(`[suite] red so far: ${p.name}, ${((Date.now() - from) / 1000).toFixed(0)} s\n${r.said.split('\n').filter((l) => /FAILED|panicked at|TIMEOUT/.test(l)).join('\n')}`);
    return r;
  });
  const left = done.flatMap((d) => Object.entries(notAsked(d.said)).map(([test, why]) => ({ d, test, why })));
  // With nobody beside them, and one after the other.
  if (full) for (const d of done) {
    const tests = left.filter((l) => l.d === d && l.why === CLOCK).map((l) => l.test);
    if (!tests.length) continue;
    const r = await begin(d, ['--exact', ...tests, '--test-threads=1'], { GEM_FULL: '1', GEM_CLOCK: '1', GEM_TEST_WORKERS: '1' }), count = counted(r.said);
    if (r.code !== 0 || count?.failed !== 0 || count.passed !== tests.length || Object.keys(notAsked(r.said)).length) { d.ok = false; d.said += `\n[suite] alone, for time:\n${r.said}`; d.count = { ...d.count, failed: (d.count?.failed ?? 0) + (count?.failed || 1) }; }
  }
  const cpu = used === null ? null : spent(stat('self'), true) - used;
  fs.writeFileSync(kept, JSON.stringify({ ...before, ...Object.fromEntries(done.map((d) => [d.name, d.seconds])) }));
  const unasked = left.filter((l) => !full || l.why !== CLOCK);
  if (full) for (const l of unasked) l.d.ok = false;
  const played = done.find((d) => d.name === BOTS), now = tree();
  if (played && full) fs.writeFileSync(path.join(target, 'suite-bots.json'), JSON.stringify({ commit: at.commit, changed: at.changed || now.changed || now.commit !== at.commit, ok: played.ok, said: played.said }));
  const bad = done.filter((d) => !d.ok), sum = (k) => done.reduce((n, d) => n + (d.count?.[k] ?? 0), 0);
  for (const d of bad) console.log(`\n[suite] FAILED ${d.name}${d.count ? '' : ', which never got to the end'}\n${d.said}`);
  for (const l of unasked) console.log(`[suite] not asked: ${l.d.name} ${l.test}: ${l.why}`);
  console.log(`[suite] level: ${full ? 'full, every seed, and times measured alone' : `quick, a law on about one seed in twenty; ${unasked.length} tests not asked, named above. --full asks everything`}`);
  const dear = (d) => d.cpu ?? d.seconds;
  console.log(`[suite] dearest: ${[...done].sort((a, b) => dear(b) - dear(a)).slice(0, 12).map((d) => `${d.name} ${dear(d).toFixed(0)} s`).join(', ')}${cpu === null ? '' : `; ${cpu.toFixed(0)} s of the processor in all`}`);
  console.log(`[suite] ${Math.max(0, sum('passed') - unasked.length)} passed, ${unasked.length} deferred, ${sum('failed')} failed, ${sum('ignored')} ignored in ${done.length} programs; built in ${((compiled - began) / 1000).toFixed(0)} s, ran in ${((Date.now() - compiled) / 1000).toFixed(0)} s`);
  if (bad.length) console.log(`[suite] FAILED: ${bad.map((d) => d.name).join(', ')}`);
  return bad.length ? 1 : 0;
}
if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = await main(process.argv.slice(2));
