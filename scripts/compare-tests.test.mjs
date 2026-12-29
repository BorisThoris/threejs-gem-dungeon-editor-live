// What scripts/compare-tests.mjs makes of test programs, on a made-up checkout whose build and programs are small scripts.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { broken, clean, diff, main, oddity, programs, run, share, verdicts } from './compare-tests.mjs';

const TOOL = fileURLToPath(new URL('./compare-tests.mjs', import.meta.url));
const calm = { load: () => 1 };
const ended = (passed, failed = 0, ignored = 0) => `test result: ${failed ? 'FAILED' : 'ok'}. ${passed} passed; ${failed} failed; ${ignored} ignored; 0 measured; 0 filtered out; finished in 0.00s`;
/** What a program prints whose tests came to this. */
const said = (tests) => { const n = (k) => Object.values(tests).filter((v) => v === k).length; return [...Object.entries(tests).map(([t, v]) => `test ${t} ... ${v}`), ended(n('ok'), n('FAILED'), n('ignored'))].join('\n'); };
const program = (tests, before = '') => `#!/bin/sh\n${before}\ncat <<'END'\n${said(tests)}\nEND\nexit ${Object.values(tests).includes('FAILED') ? 101 : 0}\n`;

const artifact = (dir, name, file, kind = 'test') => JSON.stringify({ reason: 'compiler-artifact', manifest_path: path.join(dir, 'crates/game/Cargo.toml'), profile: { test: true }, target: { name, kind: [kind] }, executable: file });
const error = (name) => JSON.stringify({ reason: 'compiler-message', target: { name, kind: ['test'] }, message: { level: 'error', rendered: `error: ${name} is wrong` } });

function folder(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gem-compare-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}
/** A checkout with these programs ({ name: script }), whose scripts/ether-build answers as cargo does and ends with `code`. */
function checkout(t, scripts, { code = 0, errors = [] } = {}) {
  const dir = folder(t), put = (file, text) => { fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true }); fs.writeFileSync(path.join(dir, file), text, { mode: 0o755 }); return path.join(dir, file); };
  put('Cargo.toml', ''); put('crates/game/Cargo.toml', '');
  const lines = Object.entries(scripts).map(([name, text]) => artifact(dir, name, put(`target/${name}`, text)));
  put('scripts/ether-build', `#!/bin/sh\necho "$@" > "${dir}/asked"\nenv > "${dir}/env"\ncat <<'END'\nnot JSON\n{ nor this\n${[...lines, ...errors.map(error)].join('\n')}\nEND\nexit ${code}\n`);
  return dir;
}

test('programs and broken targets are read from what cargo says', () => {
  const out = [artifact('/r', 'heat', '/t/heat-1'), artifact('/r', 'gem_core', '/t/gem_core-1', 'lib'), JSON.stringify({ reason: 'compiler-artifact', profile: { test: false }, target: { name: 'x', kind: ['bin'] } }), error('wet'), error('wet'), '{"reason":"build-finished"}'].join('\n');
  assert.deepEqual(programs(out).map((p) => [p.name, p.target, p.dir]), [['heat', 'heat', '/r/crates/game'], ['gem_core (lib)', 'gem_core', '/r/crates/game']]);
  assert.deepEqual(broken(out), ['wet']);
});

test('a test passes, fails, is ignored, or passes without asking everything', () => {
  const out = 'test a::b ... ok\ntest c - should panic ... ok\ntest d ... FAILED\ntest e ... ignored, by hand\ntest f ... ok\ntest slow has been running for over 60 seconds\n';
  assert.deepEqual(verdicts(out, '[asked] not asked: f: it measures time (GEM_FULL=1 asks it)\n'), { 'a::b': 'ok', c: 'ok', d: 'FAILED', e: 'ignored', f: 'deferred' });
});

test('only an end that says how the tests went is an even one', () => {
  const how = (code, out, over) => oddity({ code, signal: null, ...over }, out, verdicts(out), 5);
  assert.equal(how(0, said({ a: 'ok' })), null);
  assert.equal(how(101, said({ a: 'FAILED' })), null);
  assert.match(how(0, ''), /never said/);
  assert.match(how(101, said({ a: 'ok' })), /0 failed tests/);
  assert.match(how(0, `test a ... ok\n${ended(2)}`), /other tests/);
  assert.match(how(3, said({ a: 'ok' })), /ended with 3/);
  assert.match(how(null, '', { signal: 'SIGSEGV' }), /SIGSEGV/);
  assert.match(how(null, '', { signal: 'SIGKILL', expired: true }), /stopped after 5 s/);
});

test('no more than 24 threads are ever used', () => {
  for (let w = 1; w <= 12; w += 1) assert.ok(share(w) >= 2 && share(w) * w <= 24, `${w} workers`);
  for (const w of [0, 13, 1.5, NaN]) assert.throws(() => share(w), { code: 2 });
});

test('a run keeps what each program said, stops what hangs, and never renews', async (t) => {
  const dir = checkout(t, {
    good: program({ a: 'ok', b: 'ignored' }, 'echo "$GEM_TEST_WORKERS $CARGO_MANIFEST_DIR $PWD $1 renew=$GEM_RENEW" >&2'),
    bad: program({ a: 'ok', c: 'FAILED' }),
    crash: '#!/bin/sh\necho "test a ... ok"\nkill -SEGV $$\n',
    hang: '#!/bin/sh\necho "test a ... ok"\nsleep 300 &\necho $! > "$CARGO_MANIFEST_DIR/child"\nwait\n',
  });
  const out = path.join(dir, 'results/r.json');
  const r = await run(dir, { out, name: 'gem_dungeon', limit: 1 }, { ...calm, env: { ...process.env, GEM_RENEW: '1', GEM_RENEW_DIR: '/x' } });
  assert.deepEqual(JSON.parse(fs.readFileSync(out, 'utf8')), r);
  assert.deepEqual(r.programs.bad, { odd: null, seconds: r.programs.bad.seconds, tests: { a: 'ok', c: 'FAILED' } });
  assert.match(r.programs.crash.odd, /SIGSEGV/);
  assert.match(r.programs.hang.odd, /stopped after 1 s/);
  assert.deepEqual(r.programs.hang.tests, { a: 'ok' });
  const own = path.join(dir, 'crates/game');
  assert.equal(fs.readFileSync(`${out}.logs/good.err.log`, 'utf8'), `1 ${own} ${own} --test-threads=3 renew=\n`);
  assert.match(fs.readFileSync(path.join(dir, 'asked'), 'utf8'), /^exec cargo build -p gem_dungeon --tests /);
  assert.doesNotMatch(fs.readFileSync(path.join(dir, 'env'), 'utf8'), /GEM_RENEW/);
  assert.deepEqual(clean({ GEM_RENEW: '1', GEM_FULL: '1' }), { GEM_FULL: '1' });
  // The child of the program that hung is stopped with it, or is dead and only waits to be counted.
  const child = fs.readFileSync(path.join(own, 'child'), 'utf8').trim();
  await new Promise((go) => setTimeout(go, 200));
  const state = fs.existsSync(`/proc/${child}/stat`) ? fs.readFileSync(`/proc/${child}/stat`, 'utf8').split(') ')[1][0] : 'gone';
  assert.ok(['gone', 'Z', 'X'].includes(state), state);
});

test('no more programs run at once than were asked for', async (t) => {
  const one = program({ a: 'ok' }, 'mkdir -p "$CARGO_MANIFEST_DIR/now"; touch "$CARGO_MANIFEST_DIR/now/$$"; ls "$CARGO_MANIFEST_DIR/now" | wc -l >&2; sleep 0.2; rm "$CARGO_MANIFEST_DIR/now/$$"');
  const dir = checkout(t, Object.fromEntries(['a', 'b', 'c', 'd', 'e'].map((n) => [n, one]))), out = path.join(dir, 'r.json');
  await run(dir, { out, workers: 2 }, calm);
  const most = Math.max(...fs.readdirSync(`${out}.logs`).filter((f) => f.endsWith('.err.log')).map((f) => Number(fs.readFileSync(path.join(`${out}.logs`, f), 'utf8'))));
  assert.equal(most, 2);
});

test('above a load of 48 nothing is built, and nothing is run if it rises meanwhile', async (t) => {
  const dir = checkout(t, { a: program({ a: 'ok' }) }), out = path.join(dir, 'r.json');
  await assert.rejects(run(dir, { out }, { load: () => 48.5 }), { code: 75 });
  assert.ok(!fs.existsSync(path.join(dir, 'asked')));
  let asked = 0;
  await assert.rejects(run(dir, { out }, { load: () => ((asked += 1) === 1 ? 1 : 60) }), { code: 75 });
  assert.ok(!fs.existsSync(out));
});

test('a queue that is busy, a build that is refused and a name nobody has write nothing', async (t) => {
  const out = path.join(folder(t), 'r.json');
  await assert.rejects(run(checkout(t, {}, { code: 75 }), { out }, calm), { code: 75 });
  await assert.rejects(run(checkout(t, {}, { code: 2 }), { out }, calm), { code: 2 });
  await assert.rejects(run(checkout(t, { a: program({ a: 'ok' }) }), { out, only: ['b'] }, calm), { code: 2 });
  await assert.rejects(run(out, { out }, calm), { code: 2 });
  assert.ok(!fs.existsSync(out));
});

test('a program that no longer compiles is an odd end and not merely gone', async (t) => {
  const home = folder(t), at = (n) => path.join(home, n), lines = [], world = { ...calm, say: (l) => lines.push(l) };
  const before = checkout(t, { a: program({ a: 'ok' }), b: program({ b: 'ok' }) }), after = checkout(t, { a: program({ a: 'ok' }) }, { code: 101, errors: ['b'] });
  assert.equal(await main(['run', before, '--out', at('1')], world), 0);
  assert.equal(await main(['run', after, '--out', at('2')], world), 1);
  assert.match(lines.join('\n'), /error: b is wrong/);
  lines.length = 0;
  assert.equal(await main(['diff', at('1'), at('2')], world), 1);
  assert.match(lines.join('\n'), /Ended oddly \(1\)\n {2}b did not compile/);
  // Nobody asked for the broken one here.
  assert.equal(await main(['run', after, '--out', at('3'), '--only', 'a'], world), 0);
  await assert.rejects(main(['diff', at('1'), at('3')], world), { code: 2 });
});

const result = (programs, over = {}) => ({ checkout: '/r', commit: null, changed: false, package: 'gem_core', only: [], full: false, workers: 7, limit: 400, build: { code: 0, broken: [] }, missing: [],
  programs: Object.fromEntries(Object.entries(programs).map(([n, [tests, seconds = 1, odd = null]]) => [n, { tests, seconds, odd }])), ...over });

test('a comparison names each kind of difference and nothing else', () => {
  const before = result({ p: [{ same: 'ok', red: 'FAILED', breaks: 'ok', heals: 'FAILED', goes: 'ok', rests: 'ok' }, 10], tiny: [{ t: 'ok' }, 0.1], old: [{ o: 'ok' }], hang: [{ h: 'ok', i: 'ok' }] });
  const after = result({ p: [{ same: 'ok', red: 'FAILED', breaks: 'FAILED', heals: 'ok', comes: 'ok', worse: 'FAILED', rests: 'ignored' }, 21], tiny: [{ t: 'ok' }, 0.9], hang: [{ h: 'ok' }, 400, 'stopped after 400 s'] });
  assert.deepEqual(diff(before, after), {
    failing: ['p/breaks', 'p/worse (not seen before)'], odd: ['hang stopped after 400 s'], passing: ['p/heals'],
    gone: ['p/goes', 'p/rests (ignored now)', 'old/o'].sort((a, b) => ['hang', 'old', 'p'].indexOf(a.split('/')[0]) - ['hang', 'old', 'p'].indexOf(b.split('/')[0])), fresh: ['p/comes'], slower: ['p: 10 s, now 21 s'],
  });
  assert.ok(Object.values(diff(before, before)).every((l) => !l.length));
  assert.throws(() => diff(before, result({}, { full: true })), { code: 2 });
});

test('only a new failure or an odd end makes the comparison fail', (t) => {
  const dir = folder(t), put = (n, r) => { fs.writeFileSync(path.join(dir, n), JSON.stringify(r)); return path.join(dir, n); };
  const code = (a, b) => spawnSync(process.execPath, [TOOL, 'diff', put('a', a), put('b', b)], { encoding: 'utf8' }).status;
  const red = result({ p: [{ a: 'FAILED', b: 'ok' }] }), good = result({ p: [{ a: 'ok', b: 'ok' }] });
  assert.equal(code(red, red), 0);
  assert.equal(code(red, good), 0);
  assert.equal(code(good, result({ p: [{ a: 'ok' }, 50] })), 0);
  assert.equal(code(good, red), 1);
  assert.equal(code(good, result({ p: [{ a: 'ok', b: 'ok' }, 1, 'ended by SIGSEGV'] })), 1);
  assert.equal(code(good, {}), 2);
  assert.equal(spawnSync(process.execPath, [TOOL, 'run'], { encoding: 'utf8' }).status, 2);
});

test('whoever stops a run stops its programs too', { skip: os.loadavg()[0] > 40 && 'the machine is too busy for a run' }, async (t) => {
  const dir = checkout(t, { hang: '#!/bin/sh\necho $$ > "$CARGO_MANIFEST_DIR/pid"\nexec sleep 300\n' }), pid = path.join(dir, 'crates/game/pid');
  const p = spawn(process.execPath, [TOOL, 'run', dir, '--out', path.join(dir, 'r.json')], { stdio: 'ignore' }), over = new Promise((end) => p.on('close', end));
  for (let i = 0; i < 100 && !(fs.existsSync(pid) && fs.readFileSync(pid, 'utf8')); i += 1) await new Promise((go) => setTimeout(go, 50));
  p.kill('SIGTERM');
  assert.equal(await over, 143);
  await new Promise((go) => setTimeout(go, 200));
  assert.throws(() => process.kill(Number(fs.readFileSync(pid, 'utf8')), 0), { code: 'ESRCH' });
});
