// node --test scripts/suite.test.mjs
import assert from 'node:assert/strict';
import test from 'node:test';
import { baseline, counted, programs, runAll } from './suite.mjs';

const fine = (n) => `running ${n} tests\ntest result: ok. ${n} passed; 0 failed; 1 ignored; 0 measured; 0 filtered out\n`;

test('only programs that hold tests are run', () => {
  const said = (over) => JSON.stringify({ reason: 'compiler-artifact', manifest_path: '/r/crates/core/Cargo.toml', profile: { test: true }, target: { name: 'heat', kind: ['test'] }, executable: '/t/heat-1', ...over });
  const out = [said(), said({ target: { name: 'gem_core', kind: ['lib'] }, executable: '/t/gem_core-1' }), said({ profile: { test: false }, target: { name: 'trace', kind: ['example'] } }), said({ executable: null }), '{"reason":"build-finished","success":true}', ''].join('\n');
  assert.deepEqual(programs(out), [{ name: 'core/heat', file: '/t/heat-1', dir: '/r/crates/core' }, { name: 'core/gem_core (lib)', file: '/t/gem_core-1', dir: '/r/crates/core' }]);
});

test('a program fails by its code, by its count, and by saying nothing', async () => {
  const says = { good: { code: 0, said: fine(3) }, code: { code: 101, said: fine(1) }, count: { code: 0, said: 'test result: FAILED. 1 passed; 2 failed; 0 ignored; 0 measured\n' }, silent: { code: 0, said: '' }, killed: { code: null, said: 'running 4 tests\n' } };
  const done = await runAll(Object.keys(says).map((name) => ({ name })), 2, {}, async (p) => says[p.name]);
  assert.deepEqual(done.filter((d) => d.ok).map((d) => d.name), ['good']);
  assert.equal(done.length, 5);
  assert.deepEqual(counted(says.count.said), { passed: 1, failed: 2, ignored: 0 });
});

test('the unknown and the longest go first, and no more at once than allowed', async () => {
  const order = [];
  let now = 0, most = 0;
  await runAll(['short', 'long', 'new', 'middle'].map((name) => ({ name })), 2, { short: 1, long: 9, middle: 5 }, async (p) => {
    order.push(p.name); most = Math.max(most, ++now); await new Promise((r) => setTimeout(r, 5)); now -= 1; return { code: 0, said: fine(1) };
  });
  assert.deepEqual([order, most], [['new', 'long', 'middle', 'short'], 2]);
});

test('a baseline is only written of the commit the bots played', () => {
  const kept = { commit: 'a'.repeat(40), changed: false, ok: true, said: 'escaped 42/60, past the first floor 58/60\n' }, why = (k, head = kept.commit, changed = false) => baseline(k, head, changed).why;
  assert.equal(baseline(kept, kept.commit, false).name, 'base-aaaaaaaa-playthrough.txt');
  assert.match(baseline(kept, kept.commit, false).text, /^# .*a{40}.*\nescaped 42/);
  for (const w of [why(null), why(kept, 'b'.repeat(40)), why(kept, kept.commit, true), why({ ...kept, changed: true }), why({ ...kept, ok: false }), why({ ...kept, said: 'ok' })]) assert.ok(w);
});
