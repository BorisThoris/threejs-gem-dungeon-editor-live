import assert from 'node:assert/strict';
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { RULES, apply, region, rewrite, same } from './party.mjs';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const TEXT = `impl World {
    fn one(&mut self) { self.hurt(1); }
    fn two(&mut self) {
        self.begins();
        if near(self.player.x) { self.hurt(2); }
        self.ends();
    }
}
`;

const SAME = 'crates/matter/src/same.rs';

test('a function is found from its first line to its last', () => {
  const at = region(TEXT, 'two');
  assert.match(TEXT.slice(at.start, at.end), /^ {4}fn two[^]*ends\(\);\n {4}\}$/);
  assert.equal(TEXT.slice(region(TEXT, 'one').start, region(TEXT, 'one').end), '    fn one(&mut self) { self.hurt(1); }');
  assert.equal(region(TEXT, 'three'), null);
});

test('a line is done for everybody, once and not twice', () => {
  const rule = { file: 'x', fn: 'two', from: 'if near(' };
  const now = apply(TEXT, rule);
  assert.ok(now.includes('        self.each(|w| { if near(w.player.x) { w.hurt(2); } });\n'));
  assert.equal(apply(now, rule), now);
});

test('several lines are too, and keep what they do', () => {
  const rule = { file: 'x', fn: 'two', from: 'self.begins();', to: 'self.ends();' };
  const now = apply(TEXT, rule);
  assert.ok(now.includes('        self.each(|w| {\n            w.begins();\n            if near(w.player.x) { w.hurt(2); }\n            w.ends();\n        });\n'));
  assert.equal(apply(now, rule), now);
});

test('a block that has grown to several lines is taken whole', () => {
  const now = apply(TEXT.replace('{ self.hurt(2); }', '{\n            self.hurt(2);\n        }'), { file: 'x', fn: 'two', from: 'if near(' });
  assert.ok(now.includes('        self.each(|w| {\n            if near(w.player.x) {\n                w.hurt(2);\n            }\n        });\n'));
});

test('what is not there, or there twice, is said and not guessed', () => {
  assert.throws(() => apply(TEXT, { file: 'x', fn: 'two', find: 'self.sleeps()', put: 'self.wakes()' }), /0 times/);
  assert.throws(() => apply(TEXT, { file: 'x', find: 'self.hurt(', put: 'self.heals(' }), /2 times/);
  assert.throws(() => apply(TEXT, { file: 'x', fn: 'three', find: 'a', put: 'b' }), /no such function/);
  assert.equal(apply(TEXT, { file: 'x', fn: 'three', maybe: true, find: 'a', put: 'b' }), TEXT);
  assert.equal(apply(TEXT, { file: 'x', fn: 'two', whenever: 'self.sleeps()', find: 'self.sleeps()', put: 'self.wakes()' }), TEXT);
});

test('on this checkout it finds every place, and a second time there is nothing left to do', () => {
  const dir = mkdtempSync(join(tmpdir(), 'party-'));
  try {
    for (const d of ['src', 'examples']) cpSync(join(ROOT, 'crates/core', d), join(dir, 'crates/core', d), { recursive: true });
    // By this file it knows which words the rules are in.
    if (existsSync(join(ROOT, SAME))) cpSync(join(ROOT, SAME), join(dir, SAME));
    const first = rewrite(dir);
    assert.deepEqual(first.errors, []);
    for (const [f, t] of first.changed) writeFileSync(f, t);
    assert.equal(rewrite(dir).done, 0);
    // Whatever one of them takes away again is missed.
    const f = join(dir, 'crates/core/src/ether.rs');
    writeFileSync(f, readFileSync(f, 'utf8').replace('self.party_got();', ''));
    assert.equal(rewrite(dir).done, 1);
  } finally { rmSync(dir, { recursive: true, force: true }); }
  assert.ok(RULES.length > 80);
});

test('where sines have names of their own, a rule finds its place by them', () => {
  const r = { file: 'max(a).rs', fn: 'min', find: 'a.hypot(b).max(c) < d.max(4) && e.min(1.) > 0.', put: 'near(a.atan2(b)) && l.iter().max()' };
  assert.deepEqual(same(r), { ...r, find: 'a.hypotenuse(b).larger(c) < d.max(4) && e.smaller(1.) > 0.', put: 'near(a.arctangent2(b)) && l.iter().max()' });
});
