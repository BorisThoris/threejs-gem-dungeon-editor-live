// The rules ask no machine for what another would answer otherwise, and `same.py`, which sees to that, can tell.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const python = process.platform === 'win32' ? 'python' : 'python3';
const run = (script, ...args) => { const r = spawnSync(python, [script, ...args], { encoding: 'utf8' }); return { code: r.status, said: r.stdout + r.stderr }; };

test('nothing in crates/matter and crates/core asks the machine', () => {
  const r = run(path.join(here, 'same.py'), '--check');
  assert.equal(r.code, 0, `python3 scripts/same.py puts it right:\n${r.said}`);
});

/** The script in a small repository of its own, with one file of core in it. */
function on(text, ...args) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'same-'));
  try {
    for (const d of ['scripts', 'crates/core/src', 'crates/matter/src']) fs.mkdirSync(path.join(root, d), { recursive: true });
    fs.copyFileSync(path.join(here, 'same.py'), path.join(root, 'scripts/same.py'));
    const file = path.join(root, 'crates/core/src/a.rs');
    fs.writeFileSync(file, text);
    return { ...run(path.join(root, 'scripts/same.py'), ...args), text: fs.readFileSync(file, 'utf8') };
  } finally { fs.rmSync(root, { recursive: true, force: true }); }
}

test('it finds every kind, and changes nothing when it only looks', () => {
  for (const one of ['x.sin()', 'x.atan2(y)', 'f32::hypot(x, y)', 'x.powi(2)', 'x.max(0.)', 'x.min(y)', 'fold(0., f32::max)', 'v.sort_by(|a, b| a.total_cmp(b))', 'v.sort_unstable_by_key(|k| k.0)', 'x.ln()', 'x.log10()', 'x.mul_add(y, z)', 'v.select_nth_unstable_by(3, |a, b| a.0.against(&b.0))', 'std::collections::HashMap::new()', '<f32>::sin(x)', 'std::time::Instant::now()', 'n.to_ne_bytes()']) {
    const text = `fn a() { ${one}; }\n`;
    const r = on(text, '--check');
    assert.equal(r.code, 1, one);
    assert.equal(r.text, text, one);
  }
});
test('it leaves alone what is the same everywhere', () => {
  for (const one of ['n.max(1)', 'n.min(-3)', 'l.iter().max()', 'v.sort_unstable()', 'x.sqrt()', 'x.sine()', 'self.exp', 'let s = "x.sin()"', '1 // x.sin()', 'v.select_nth_unstable_by(3, |a, b| a.0.against(&b.0).then(a.1.cmp(&b.1)))']) assert.equal(on(`use gem_matter::same::{Alike, Same};\nfn a() { ${one}; }\n`, '--check').code, 0, one);
});
test('what it writes it does not write again', () => {
  const once = on('//! About it.\n\nuse crate::b;\n\nfn a() { x.sin_cos().0.max(y); f32::min(x, y); }\n');
  assert.equal(once.text, '//! About it.\n\nuse gem_matter::same::Same;\nuse gem_matter::same::Alike;\nuse crate::b;\n\nfn a() { x.sine_cosine().0.larger(y); Alike::smaller(x, y); }\n');
  assert.equal(on(once.text, '--check').code, 0);
});
test('nobody goes through what has another order every time', () => {
  const r = on('use std::collections::HashMap;\nstruct A { a: HashMap<u8, u8>, b: std::collections::HashSet<u8> } // a HashMap\n#[cfg(test)]\nmod tests {\n    use std::collections::HashMap;\n}\n');
  assert.equal(r.text, 'use gem_matter::same::Found;\nstruct A { a: Found<u8, u8>, b: gem_matter::same::Seen<u8> } // a HashMap\n#[cfg(test)]\nmod tests {\n    use std::collections::HashMap;\n}\n');
  const many = on('use std::collections::{BTreeMap, HashMap};\n');
  assert.equal(many.code, 1);
  assert.match(many.said, /a `use` of its own/);
});
