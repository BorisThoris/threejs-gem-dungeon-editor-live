#!/usr/bin/env node
// Whether a change broke a test: runs the test programs of one package in two checkouts, and says only what differs.
//
//   node scripts/compare-tests.mjs run CHECKOUT --out FILE [--package gem_core] [--only a,b] [--workers N] [--limit SECONDS]
//   node scripts/compare-tests.mjs diff BEFORE AFTER
//
// `run` builds once, through the checkout's own scripts/ether-build where it has one, and starts --workers programs at once (7 if not said),
// each stopped after --limit seconds (400 if not said). FILE gets what each test said, and FILE.logs/ all that each program said.
// --only chooses among the programs once they are built. How much a law asks is up to GEM_FULL, as everywhere: use the same for both runs.
// The programs run beside the shared queue and not in it, so no more than 24 threads are used, and nothing starts above a load of 48.
//
// `run` ends with 0 when every program got to its end, whether or not its tests passed; 1 when one was not built or ended oddly (FILE is
// written all the same); 2 for a bad request; 75 when the machine or the queue is busy, and nothing is written.
// `diff` ends with 1 when a test fails that did not fail before or a program of AFTER ended oddly; 2 when the two cannot be compared; else 0.
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const BAD = 2, BUSY = 75;
export const THREADS = 24, LOAD = 48;
/** With one thread libtest writes a test's name before it runs and the verdict after it, and what the test prints comes between. */
const LEAST = 2, USUAL = 3;
/** Below this many seconds a program that takes twice as long says more about the machine than about the change. */
const NOISE = 1;
export class Refused extends Error { constructor(code, message) { super(message); this.code = code; } }

const messages = (output) => output.split('\n').filter((l) => l.startsWith('{')).flatMap((l) => { try { return [JSON.parse(l)]; } catch { return []; } });
const called = (target) => (target.kind[0] === 'test' ? target.name : `${target.name} (${target.kind[0]})`);

/** The test programs in what cargo says with --message-format=json: { name, target, file, dir }. */
export const programs = (output) => messages(output).filter((m) => m.reason === 'compiler-artifact' && m.profile.test && m.executable)
  .map((m) => ({ name: called(m.target), target: m.target.name, file: m.executable, dir: path.dirname(m.manifest_path) }));
/** The targets that did not compile. */
export const broken = (output) => [...new Set(messages(output).filter((m) => m.reason === 'compiler-message' && m.message.level.startsWith('error')).map((m) => called(m.target)))].sort();

/** What the compiler said of its errors, which cargo keeps from the terminal when it answers in JSON. */
const complaints = (output) => messages(output).filter((m) => m.reason === 'compiler-message' && m.message.level.startsWith('error')).map((m) => m.message.rendered ?? m.message.message).join('\n');

/** What the tests of a program came to: { name: ok | FAILED | ignored | deferred }. A deferred one passed without asking all it should. */
export function verdicts(out, err = '') {
  const tests = Object.fromEntries([...out.matchAll(/^test (\S+)(?: - should panic)? \.\.\. (ok|FAILED|ignored)/gm)].map((m) => [m[1], m[2]]));
  for (const [, name] of `${out}\n${err}`.matchAll(/\[asked\] not asked: (\S+): /g)) if (tests[name] === 'ok') tests[name] = 'deferred';
  return tests;
}

/** What is odd about how a program ended, or null. A failed test is not odd; a program that does not say how its tests went is. */
export function oddity({ code, signal, expired }, out, tests, limit) {
  if (expired) return `stopped after ${limit} s`;
  if (signal) return `ended by ${signal}`;
  if (code !== 0 && code !== 101) return `ended with ${code}`;
  const said = [...out.matchAll(/^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored/gm)].at(-1);
  if (!said) return `ended with ${code} and never said how its tests went`;
  const states = Object.values(tests), failed = states.filter((s) => s === 'FAILED').length;
  if ((code === 101) !== failed > 0) return `ended with ${code} and ${failed} failed tests`;
  if (Number(said[1]) + Number(said[2]) + Number(said[3]) !== states.length) return 'counted other tests than it named';
  return null;
}

/** How many threads each of `workers` programs may use. */
export function share(workers) {
  if (!Number.isSafeInteger(workers) || workers < 1 || workers * LEAST > THREADS) throw new Refused(BAD, `--workers takes 1 to ${THREADS / LEAST}: each program needs ${LEAST} threads, and ${THREADS} are the most.`);
  return Math.min(USUAL, Math.floor(THREADS / workers));
}

/** Nothing here may write new expectations over the ones it is meant to compare. */
export const clean = (env) => Object.fromEntries(Object.entries(env).filter(([k]) => !k.startsWith('GEM_RENEW')));

const quiet = (load) => { const now = load(); if (now > LOAD) throw new Refused(BUSY, `The load is ${now.toFixed(0)}, and above ${LOAD} nothing is started. Try again later: what is built stays built.`); };
/** Programs that are running, each the head of a process group. A program that is stopped takes its children with it. */
const running = new Set();
const stop = (pid) => { try { process.kill(-pid, 'SIGKILL'); } catch { /* It has ended by itself. */ } };

function build(checkout, name, env) {
  const guard = path.join(checkout, 'scripts/ether-build'), guarded = fs.existsSync(guard);
  const words = ['build', '-p', name, '--tests', '--offline', '--keep-going', '--message-format=json'];
  const [file, args] = guarded ? [guard, ['exec', 'cargo', ...words]] : ['cargo', [...words, '--release', '--locked']];
  return new Promise((end, fail) => {
    const said = [], child = spawn(file, args, { cwd: checkout, env: { ...env, CARGO_BUILD_JOBS: env.CARGO_BUILD_JOBS ?? '4' }, stdio: ['ignore', 'pipe', 'inherit'] });
    child.stdout.on('data', (d) => said.push(d));
    child.on('error', (e) => fail(new Refused(BAD, `The build did not start: ${e.message}`)));
    child.on('close', (code) => end({ code: code ?? -1, output: Buffer.concat(said).toString() }));
  });
}

/** Runs one program with its words going straight to files, so that a program that is stopped leaves what it had said. */
function one(p, threads, limit, env, logs) {
  const log = path.join(logs, p.name.replace(/[^\w.-]+/g, '_')), out = `${log}.out.log`, err = `${log}.err.log`;
  return new Promise((end) => {
    const files = [fs.openSync(out, 'w'), fs.openSync(err, 'w')], from = performance.now();
    const child = spawn(p.file, [`--test-threads=${threads}`], { cwd: p.dir, detached: true, stdio: ['ignore', ...files], env: { ...env, CARGO_MANIFEST_DIR: p.dir, GEM_TEST_WORKERS: '1' } });
    files.forEach((f) => fs.closeSync(f));
    if (child.pid) running.add(child.pid);
    let expired = false, over = false;
    const clock = setTimeout(() => { expired = true; stop(child.pid); }, limit * 1000);
    const finish = (how) => {
      if (over) return;
      over = true;
      clearTimeout(clock);
      // What it started and left behind would take time from the others.
      if (child.pid) { stop(child.pid); running.delete(child.pid); }
      const said = fs.readFileSync(out, 'utf8'), tests = verdicts(said, fs.readFileSync(err, 'utf8'));
      end({ odd: how.error ? `did not start: ${how.error}` : oddity({ ...how, expired }, said, tests, limit), seconds: Math.round((performance.now() - from) / 100) / 10, tests });
    };
    child.on('error', (e) => finish({ error: e.message }));
    child.on('exit', (code, signal) => finish({ code, signal }));
  });
}

const git = (dir, ...a) => { const r = spawnSync('git', ['--no-optional-locks', ...a], { cwd: dir, encoding: 'utf8' }); return r.status === 0 ? r.stdout.trim() : null; };

/** Builds and runs the programs of a checkout and writes FILE. Gives what it wrote. `load` says how busy the machine is. */
export async function run(checkout, { out, name = 'gem_core', only = [], workers = 7, limit = 400 }, { load = () => os.loadavg()[0], env = process.env, say = () => {} } = {}) {
  const threads = share(workers);
  if (!(limit > 0 && limit <= 86_400)) throw new Refused(BAD, '--limit takes a number of seconds, a day at the most.');
  if (!/^\w+$/.test(name)) throw new Refused(BAD, '--package takes the name of one package.');
  checkout = path.resolve(checkout);
  if (!fs.existsSync(path.join(checkout, 'Cargo.toml'))) throw new Refused(BAD, `${checkout} is no checkout: it has no Cargo.toml.`);
  quiet(load);
  env = clean(env);
  const commit = git(checkout, 'rev-parse', 'HEAD'), changed = Boolean(git(checkout, 'status', '--porcelain'));
  const built = await build(checkout, name, env);
  if (built.code === BUSY) throw new Refused(BUSY, 'The queue did not let the build through, or the sources changed under it.');
  if (built.code === BAD) throw new Refused(BAD, 'The build was refused.');
  if (built.code) say(complaints(built.output));
  const found = programs(built.output), list = found.filter((p) => !only.length || only.includes(p.target)).sort((a, b) => (a.name < b.name ? -1 : 1));
  const failed = broken(built.output).filter((b) => !only.length || only.some((o) => b === o || b.startsWith(`${o} (`)) || b.endsWith('(lib)'));
  if (built.code === 0 && !list.length) throw new Refused(BAD, only.length ? `No test program of ${name} is called ${only.join(' or ')}.` : `${name} has no test programs.`);
  quiet(load);
  const logs = `${path.resolve(out)}.logs`;
  fs.rmSync(logs, { recursive: true, force: true });
  fs.mkdirSync(logs, { recursive: true });
  const wait = [...list], ran = {};
  await Promise.all(Array.from({ length: workers }, async () => {
    for (let p; (p = wait.shift());) { ran[p.name] = await one(p, threads, limit, env, logs); if (ran[p.name].odd) say(`${p.name} ${ran[p.name].odd}`); }
  }));
  const result = {
    checkout, commit, changed, package: name, only: [...only].sort(), full: env.GEM_FULL === '1', workers, limit,
    build: { code: built.code, broken: failed }, missing: only.filter((o) => !found.some((p) => p.target === o)).sort(),
    programs: Object.fromEntries(list.map((p) => [p.name, ran[p.name]])),
  };
  const beside = `${path.resolve(out)}.${process.pid}.tmp`;
  fs.writeFileSync(beside, JSON.stringify(result, null, 1) + '\n');
  fs.renameSync(beside, path.resolve(out));
  return result;
}

/** What of a run did not get to its end, a line each. */
export function odd(r) {
  // With --only, a build may break in a program nobody asked for.
  const unbuilt = r.build.broken.length ? r.build.broken.map((b) => `${b} did not compile`) : r.build.code !== 0 && !r.only.length ? [`the build ended with ${r.build.code}`] : [];
  const lost = r.missing.filter((m) => !r.build.broken.some((b) => b === m || b.startsWith(`${m} (`))).map((m) => `${m} was asked for and is not there`);
  return [...unbuilt, ...lost, ...Object.entries(r.programs).filter(([, p]) => p.odd).map(([n, p]) => `${n} ${p.odd}`)];
}

/** What differs between two runs: a list of lines for each kind of difference. */
export function diff(before, after) {
  for (const k of ['package', 'only', 'full']) if (JSON.stringify(before[k]) !== JSON.stringify(after[k])) throw new Refused(BAD, `These cannot be compared: ${k} is ${JSON.stringify(before[k])} in one and ${JSON.stringify(after[k])} in the other.`);
  const found = { failing: [], odd: [], passing: [], gone: [], fresh: [], slower: [] };
  const were = odd(before);
  found.odd = odd(after).map((o) => (were.includes(o) ? `${o}, as before` : o));
  const names = [...new Set([...Object.keys(before.programs), ...Object.keys(after.programs)])].sort();
  for (const n of names) {
    const a = before.programs[n], b = after.programs[n];
    for (const t of new Set([...Object.keys(a?.tests ?? {}), ...Object.keys(b?.tests ?? {})])) {
      const was = a?.tests[t], is = b?.tests[t], full = `${n}/${t}`;
      if (is === 'FAILED') { if (was !== 'FAILED') found.failing.push(was ? full : `${full} (not seen before)`); }
      else if (was === undefined) found.fresh.push(full);
      // A test that an odd end kept from speaking is not gone, and the odd end is told of already.
      else if (is === undefined) { if (b ? !b.odd : !after.build.code) found.gone.push(full); }
      else if (is === 'ignored' && was !== 'ignored') found.gone.push(`${full} (ignored now)`);
      else if (is === 'deferred' && was !== 'deferred') found.gone.push(`${full} (deferred now)`);
      else if (was === 'FAILED') found.passing.push(full);
    }
    if (a && b && !a.odd && !b.odd && b.seconds > 2 * a.seconds && b.seconds - a.seconds >= NOISE) found.slower.push(`${n}: ${a.seconds} s, now ${b.seconds} s`);
  }
  return found;
}
const TITLES = { failing: 'Newly failing', odd: 'Ended oddly', passing: 'Newly passing', gone: 'Gone', fresh: 'New', slower: 'Slower than double' };

const count = (r) => { const s = Object.values(r.programs).flatMap((p) => Object.values(p.tests)), n = (k) => s.filter((x) => x === k).length; return `${n('ok')} passed, ${n('FAILED')} failed, ${n('deferred')} deferred, ${n('ignored')} ignored in ${Object.keys(r.programs).length} programs`; };
const which = (r) => `${r.checkout}${r.commit ? ` at ${r.commit.slice(0, 9)}` : ''}${r.changed ? ' with changes' : ''}`;

function load(file) {
  try { const r = JSON.parse(fs.readFileSync(file, 'utf8')); if (r.programs && r.build && r.only && r.missing) return r; } catch (e) { throw new Refused(BAD, `${file} cannot be read: ${e.message}`); }
  throw new Refused(BAD, `${file} was not written by \`run\`.`);
}

const USAGE = 'usage: node scripts/compare-tests.mjs run CHECKOUT --out FILE [--package gem_core] [--only a,b] [--workers N] [--limit SECONDS]\n       node scripts/compare-tests.mjs diff BEFORE AFTER';
export async function main(args, { say = console.log, ...world } = {}) {
  const [command, ...rest] = args, plain = [], options = {};
  for (let i = 0; i < rest.length; i += 1) {
    if (!rest[i].startsWith('--')) { plain.push(rest[i]); continue; }
    const [, name, value] = /^--([^=]*)(?:=(.*))?$/s.exec(rest[i]);
    if (command !== 'run' || !['out', 'package', 'only', 'workers', 'limit'].includes(name)) throw new Refused(BAD, `--${name} means nothing here.\n${USAGE}`);
    options[name] = value ?? rest[i += 1];
    if (!options[name] || (value === undefined && options[name].startsWith('--'))) throw new Refused(BAD, `--${name} needs a value.`);
  }
  if (command === 'run' && plain.length === 1 && options.out) {
    const only = [...new Set((options.only ?? '').split(',').map((s) => s.trim()).filter(Boolean))];
    const r = await run(plain[0], { out: options.out, name: options.package, only, workers: options.workers && Number(options.workers), limit: options.limit && Number(options.limit) }, { say, ...world });
    say(`${which(r)}: ${count(r)}`);
    const wrong = odd(r);
    if (wrong.length) say(`Ended oddly:\n${wrong.map((l) => `  ${l}`).join('\n')}`);
    return wrong.length ? 1 : 0;
  }
  if (command === 'diff' && plain.length === 2) {
    const [before, after] = plain.map(load), found = diff(before, after);
    say(`Before: ${which(before)}: ${count(before)}\nAfter:  ${which(after)}: ${count(after)}`);
    for (const [k, title] of Object.entries(TITLES)) if (found[k].length) say(`${title} (${found[k].length})\n${found[k].map((l) => `  ${l}`).join('\n')}`);
    if (Object.values(found).every((l) => !l.length)) say('Nothing differs.');
    if (found.slower.length && (before.workers !== after.workers)) say('The two ran with different --workers, so their times say little.');
    return found.failing.length || found.odd.length ? 1 : 0;
  }
  throw new Refused(BAD, USAGE);
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  // The programs are in groups of their own, so whoever stops this has to have them stopped as well.
  for (const [signal, code] of [['SIGINT', 130], ['SIGTERM', 143], ['SIGHUP', 129]]) process.on(signal, () => { running.forEach(stop); process.exit(code); });
  try { process.exitCode = await main(process.argv.slice(2)); } catch (e) {
    if (!(e instanceof Refused)) throw e;
    console.error(e.message); process.exitCode = e.code;
  }
}
