#!/usr/bin/env node
// What scripts/merge.mjs settles, what it refuses, and that a refused merge is left as git leaves it.
//
//   node --test scripts/merge.test.mjs
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { lex, lost, settle, settleFile, twice } from './merge.mjs';

const TOOL = path.join(path.dirname(fileURLToPath(import.meta.url)), 'merge.mjs');
const settled = (o, a, b, before) => settle(a, o, b, before).text;
const refuses = (why, o, a, b, before) => assert.throws(() => settle(a, o, b, before), why);

test('words come back as they were', () => {
  const s = `/// It's "so".\nlet a = b'"'; // x\nlet r = r#"a " b"#; /* a /* b */ c */ f::<'a>('\\'', 1..2, 0.5_f32, 1.max(2));\n`;
  const { words, tail } = lex(s);
  assert.equal(words.map((w) => w.pre + w.t).join('') + tail, s);
  assert.ok(words.some((w) => w.t === `b'"'`) && words.some((w) => w.t === 'r#"a " b"#') && words.some((w) => w.t === "'\\''"));
});

test('different words of one line', () => {
  assert.equal(settled('go(a, first + 1, last);\n', 'go(b, first + 1, last);\n', 'go(a, first + 1, end);\n', 'fn f() {\n'), 'go(b, first + 1, end);\n');
  assert.equal(settled('fn w(k: K) -> bool { matches!(k, K::A | K::B) }\n', 'fn w(k: K) -> bool { matches!(k, K::A | K::B | K::C) }\n', 'fn w(k: K) -> bool { made(k) || matches!(k, K::A | K::B) }\n'),
    'fn w(k: K) -> bool { made(k) || matches!(k, K::A | K::B | K::C) }\n');
});

test('both kept, ours first', () => {
  const kept = [
    ['pub mod a;\n', 'pub mod b;\n', ''],
    ['    X,\n', '    Y,\n', 'enum E {\n'],
    ['    x: u8,\n', '    /// Why.\n    pub y: u8,\n', 'struct S {\n'],
    ['        E::X => 1,\n', '        E::Y | E::Z => { go(); 2 }\n', 'fn f() { match e {\n'],
    ['    A B\n', '    // Two more.\n    C\n', 'figures! {\n'],
    ['/// One.\n', '/// Two.\n', ''],
    ['    X, // so\n', '    Y,\n', 'enum E {\n'],
    ['    X,\n', '    Y, // so\n', 'enum E {\n'],
    ['    pub fn a(&self) { one(); }\n', '    pub fn b(&self) { two(); }\n', 'impl World {\n'],
    ['pub mod a {\n    pub const LAPS: u8 = 1;\n}\n', 'pub mod b {\n    pub const LAPS: u8 = 2;\n}\n', ''],
  ];
  for (const [a, b, before] of kept) assert.equal(settled('', a, b, before), a + b, before);
  assert.equal(settled('matches!(k, A)\n', 'matches!(k, A | B)\n', 'matches!(k, A | C)\n', 'fn f() {\n'), 'matches!(k, A | B | C)\n');
});

test('nothing ends up behind a comment', () => {
  const out = settled('    Gather, Notice,\n', '    Gather, /// Cut down.\n    Reap, Notice,\n', '    Gather, /// Struck.\n    Hollow, // so\n    Notice,\n', 'enum Ev {\n');
  assert.deepEqual(lex(out).words.filter((w) => !w.note && w.t !== ',').map((w) => w.t), ['Gather', 'Reap', 'Hollow', 'Notice']);
});

test('what it must not settle', () => {
  const F = 'fn f() {\n', M = 'fn f() { match e {\n';
  refuses(/changed the same words/, 'let a = 1;\n', 'let a = 2;\n', 'let a = 3;\n', F);
  refuses(/counted only its own/, '[u8; 3] = [1, 2, 3, X];\n', '[u8; 4] = [1, 2, 3, X, Y];\n', '[u8; 4] = [1, Z, 2, 3, X];\n', 'const A: ');
  refuses(/took out what the other changed/, 'go(a, b);\nstop();\n', 'stop();\n', 'go(a, c);\nstop();\n', F);
  refuses(/both put in `x`/, '', 'fn x() { a() }\n', 'fn x() { b() }\n');
  refuses(/both put in `X`/, '', '    X,\n', '    X(u8),\n', 'enum E {\n');
  refuses(/both put in `impl World lands`/, '', 'impl World { fn lands(&self) {} }\n', 'impl World { fn lands(&self) { 1; } }\n');
  refuses(/go in turn/, '', '    self.a();\n', '    self.b();\n', F);
  refuses(/round brackets/, 'go(a)\n', 'go(a, b)\n', 'go(a, c)\n', F);
  refuses(/repr/, '', '    x: f32,\n', '    y: f32,\n', '#[repr(C)] pub struct S {\n');
  refuses(/guard/, '', '        X if a => 1,\n', '        Y => 2,\n', M);
  refuses(/catches more/, '', '        x => 1,\n', '        Y => 2,\n', M);
  refuses(/worked out in turn/, '', '    rng.next(),\n', '    x.into(),\n', 'let a = [\n');
  refuses(/by their place/, '', '    1.,\n', '    2.,\n', 'let a = [\n');
  refuses(/of a comment/, '/// It goes.\n', '/// It goes on.\n', '/// It goes off.\n');
  refuses(/without what it is about/, '    A,\n', '    /// Mine.\n    A,\n', '    X,\n    A,\n', 'enum E {\n');
});

test('the check after settling finds what is gone', () => {
  const [o, a, b] = ['A, Z', 'A, one, Z', 'A, two, Z'];
  assert.equal(lost(a, o, b, 'A, one, two, Z'), null);
  assert.match(lost(a, o, b, 'A, one, Z'), /two|,/);
  assert.match(lost('A, one two, Z', o, b, 'A, one, two two, Z'), /one/);
  assert.match(lost('A, one, Z', o, b, 'A, , one two, Z'), /between/);
  assert.match(lost(a, o, b, 'A, Z, two, one'), /one|,/);
  assert.match(lost('A, k, x, k, Z', o, 'A, k, Z', 'A, k, x, k, Z'), /k|,/);
});

test('one name from both sides at two spots', () => {
  const f = (x, y) => `fn f() { match e {\n    A => 1,${x}\n    B => 2,\n    C => 3,${y}\n    _ => 0,\n} }\n`;
  assert.deepEqual(twice(f(' X => 4,', ' X => 5,'), f(' X => 4,', ''), f('', ' X => 5,')).map((t) => [t.name, t.line]), [['X', 4]]);
  assert.deepEqual(twice(f(' X => 4,', ' Y => 5,'), f(' X => 4,', ''), f('', ' Y => 5,')), []);
  const cfg = '#[cfg(a)] fn x() {}\n#[cfg(b)] fn x() {}\n';
  assert.deepEqual(twice(cfg, cfg, ''), []);
});

const marked = (a, o, b) => `<<<<<<< HEAD\n${a}||||||| 123\n${o}=======\n${b}>>>>>>> it\n`;
test('a file keeps the markers of what is left, and names the line', () => {
  const side = (e, f) => `enum E {\n${e}    Z,\n}\nfn f() {\n${f}}\n`;
  const text = `enum E {\n${marked('    X,\n', '', '    Y,\n')}    Z,\n}\nfn f() {\n${marked('    a();\n', '', '    b();\n')}}\n`;
  const sides = [side('    X,\n', '    a();\n'), side('', ''), side('    Y,\n', '    b();\n')];
  const r = settleFile(text, sides);
  assert.equal(r.text, `enum E {\n    X,\n    Y,\n    Z,\n}\nfn f() {\n${marked('    a();\n', '', '    b();\n')}}\n`);
  assert.deepEqual([r.settled.map((s) => s.line), r.refused.map((s) => s.line)], [[2], [7]]);
  const dos = (s) => s.replaceAll('\n', '\r\n');
  assert.equal(settleFile(dos(text), sides.map(dos)).text, dos(r.text));
});

test('one name at two spots of one conflict is refused too', () => {
  const f = (x, y) => `    A => 1,${x} B => (2, 2, 2),${y} _ => 0,\n`, whole = (s) => `fn f() { match e {\n${s}} }\n`;
  const [a, o, b] = [f(' X => 4,', ''), f('', ''), f('', ' X => 5,')], text = whole(marked(a, o, b));
  const r = settleFile(text, [a, o, b].map(whole));
  assert.deepEqual([r.text, r.settled, r.refused], [text, [], [{ line: 2, why: 'both added `X`' }]]);
});

test('a base in conflict with itself holds up only the conflicts it is in', () => {
  const nested = '<<<<<<<<< one\n    1\n=========\n    2\n>>>>>>>>> two\n', put = (x, y) => `enum E {\n${x}    Z,\n}\nfn f() -> u8 {\n${y}}\n`;
  const left = marked('    3\n', nested, '    4\n'), sides = [put('    X,\n', '    3\n'), put('', nested), put('    Y,\n', '    4\n')];
  const r = settleFile(put(marked('    X,\n', '', '    Y,\n'), left), sides);
  assert.equal(r.text, put('    X,\n    Y,\n', left));
  assert.deepEqual(r.refused.map((s) => s.why), ['the common ancestor is itself in conflict']);
  assert.equal(settleFile(put(marked('    X,\n', '', '    Y,\n'), left), [sides[0], sides[1], sides[1]]).settled.length, 0);
});

/** A repository of its own with `base`, and the two sides of it: { file: text, or null to delete }. */
function repository(t, base, ours, theirs) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'merge-test-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const git = (...a) => { const r = spawnSync('git', ['-c', 'core.autocrlf=false', ...a], { cwd: dir, encoding: 'utf8' }); assert.ok(r.status === 0, `git ${a.join(' ')}: ${r.stderr}`); return r.stdout.trim(); };
  const put = (files, message) => {
    for (const [f, s] of Object.entries(files)) if (s === null) fs.rmSync(path.join(dir, f)); else { fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true }); fs.writeFileSync(path.join(dir, f), s); }
    git('add', '-A'); git('commit', '-q', '--allow-empty', '-m', message);
  };
  git('init', '-q', '-b', 'main');
  for (const [k, v] of [['user.name', 'x'], ['user.email', 'x@example.invalid'], ['core.autocrlf', 'false'], ['commit.gpgsign', 'false'], ['core.hooksPath', '.none']]) git('config', k, v);
  put(base, 'base'); git('checkout', '-q', '-b', 'it'); put(theirs, 'theirs'); git('checkout', '-q', 'main'); put(ours, 'ours');
  return { dir, git, read: (f) => fs.readFileSync(path.join(dir, f), 'utf8'), merge: (...a) => spawnSync(process.execPath, [TOOL, ...(a.length ? a : ['it'])], { cwd: dir, encoding: 'utf8' }) };
}

test('merges, commits, and git undoes it', (t) => {
  const r = repository(t, { 'a.rs': 'enum E {\n    Z,\n}\n' }, { 'a.rs': 'enum E {\n    X,\n    Z,\n}\n' }, { 'a.rs': 'enum E {\n    Y,\n    Z,\n}\n' });
  const was = r.git('rev-parse', 'HEAD'), out = r.merge('it', '-m', 'Both\n\nBy: x');
  assert.equal(out.status, 0, out.stderr);
  assert.equal(r.read('a.rs'), 'enum E {\n    X,\n    Y,\n    Z,\n}\n');
  assert.equal(r.git('log', '-1', '--format=%B|%P').replace(/\s+/g, ' '), `Both By: x |${was} ${r.git('rev-parse', 'it')}`);
  r.git(.../git (reset --keep \w+)/.exec(out.stdout)[1].split(' '));
  assert.equal(r.git('rev-parse', 'HEAD') + r.git('status', '--porcelain'), was);
});

test('a refused merge stays open and uncommitted, and aborts', (t) => {
  const r = repository(t, { 'a.rs': 'fn f() {\n    a(1);\n}\n', 'n.txt': '1\n', 'd.rs': 'fn d() {}\n' },
    { 'a.rs': 'fn f() {\n    a(2);\n}\n', 'n.txt': '2\n', 'd.rs': null }, { 'a.rs': 'fn f() {\n    a(3);\n}\n', 'n.txt': '3\n', 'd.rs': 'fn d() { 1; }\n' });
  const was = r.git('rev-parse', 'HEAD'), out = r.merge();
  assert.equal(out.status, 1);
  assert.match(out.stdout, /REFUSED {2}a\.rs:2 {2}both changed the same words/);
  assert.match(out.stdout, /REFUSED {2}n\.txt:1 {2}not Rust/);
  assert.match(out.stdout, /REFUSED {2}d\.rs:1 {2}one side deleted/);
  for (const f of ['a.rs', 'n.txt']) assert.match(r.read(f), /^<{7} [^]*^\|{7} [^]*^={7}\n[^]*^>{7} /m);
  assert.equal(r.git('rev-parse', 'HEAD'), was);
  assert.equal(r.git('diff', '--name-only', '--diff-filter=U').split('\n').length, 3);
  assert.equal(r.merge().status, 2, 'a second merge on top of an open one');
  r.git('merge', '--abort');
  assert.equal(r.git('status', '--porcelain'), '');
});

test('a name both added where git sees no conflict', (t) => {
  const mid = '\n    fn m() {}\n\n    fn n() {}\n\n', f = (a, b) => `impl World {\n${a}${mid}${b}}\n`, l = (x) => `    fn lands() { ${x} }\n`;
  const r = repository(t, { 'a.rs': f('', '') }, { 'a.rs': f(l('1'), '') }, { 'a.rs': f('', l('2')) }), was = r.git('rev-parse', 'HEAD'), out = r.merge();
  assert.equal(out.status, 1);
  assert.match(out.stdout, /REFUSED {2}a\.rs:8 {2}both added `lands`/);
  assert.equal(r.git('rev-parse', 'HEAD'), was);
});

test('a method both gave one type, in different files', (t) => {
  const f = (x) => `impl World {\n    fn old() {}\n${x}}\n`, a = 'c/src/a.rs', b = 'c/src/b.rs', lands = '    fn lands() {}\n';
  const r = repository(t, { [a]: f(''), [b]: f('') }, { [a]: f(lands) }, { [b]: f(lands) }), out = r.merge();
  assert.equal(out.status, 1);
  assert.match(out.stdout, /REFUSED {2}c\/src\/b\.rs:3 {2}both added `impl World lands`, the other in c\/src\/a\.rs/);
  const fine = repository(t, { [a]: f(''), [b]: f('') }, { [a]: f(lands) }, { [b]: f(lands).replace('World', 'Mob') });
  assert.equal(fine.merge().status, 0);
});

test('does not begin on a tree that is not clean, or without a branch', (t) => {
  const r = repository(t, { 'a.rs': '' }, {}, { 'a.rs': 'mod x;\n' });
  assert.equal(r.merge('nobody').status, 2);
  assert.equal(r.merge('--no-ff').status, 2);
  fs.writeFileSync(path.join(r.dir, 'new'), '');
  assert.equal(r.merge().status, 2);
  assert.equal(r.git('rev-list', '--count', '--merges', 'HEAD'), '0');
});
