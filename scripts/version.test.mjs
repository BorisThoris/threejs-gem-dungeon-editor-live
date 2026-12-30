#!/usr/bin/env node
// That the version goes up once for each time the game goes online, and for nothing else.
//
//   node --test scripts/version.test.mjs
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { newer, next, put, raise, reachesPlayers } from './version.mjs';

const MERGE = path.join(import.meta.dirname, 'merge.mjs');

/** A checkout of a game at 2.1.9, with what is online beside it. */
function game(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gem-version-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const here = path.join(dir, 'here'), env = { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' };
  const run = (...args) => execFileSync('git', args, { cwd: here, encoding: 'utf8', env }).trim();
  execFileSync('git', ['init', '-q', '--bare', '-b', 'main', path.join(dir, 'online')], { env });
  fs.mkdirSync(here);
  run('init', '-q', '-b', 'main');
  for (const [k, v] of [['user.name', 'a'], ['user.email', 'a@example.invalid'], ['commit.gpgsign', 'false']]) run('config', k, v);
  const write = (file, text) => { fs.mkdirSync(path.dirname(path.join(here, file)), { recursive: true }); fs.writeFileSync(path.join(here, file), text); };
  const commit = (file, text) => { write(file, text); run('add', '-A'); run('commit', '-qm', file); };
  write('package.json', '{\n    "name": "g",\n    "version": "2.1.9"\n}\n');
  write('package-lock.json', '{\n    "version": "2.1.9",\n    "packages": {\n        "": {\n            "version": "2.1.9"\n        },\n        "x": {\n            "version": "2.1.9"\n        }\n    }\n}\n');
  write('project.meta.json', '{\n    "version": "2.1.9"\n}\n');
  commit('crates/core/src/a.rs', 'pub fn a() {}\n');
  run('remote', 'add', 'origin', path.join(dir, 'online'));
  run('push', '-q', 'origin', 'main');
  const lines = [], look = (o) => raise(here, { say: (l) => lines.push(l), ...o });
  return { here, run, commit, look, env, says: (f) => JSON.parse(fs.readFileSync(path.join(here, f), 'utf8')) };
}

test('numbers go up as numbers', () => {
  assert.equal(next('2.1.9'), '2.1.10');
  assert.equal(next('2.1.9', 'minor'), '2.2.0');
  assert.equal(next('2.1.9', 'major'), '3.0.0');
  assert.ok(newer('2.1.10', '2.1.9') && newer('3.0.0', '2.9.9') && !newer('2.1.9', '2.1.9') && !newer('2.1.9', '2.1.10'));
  assert.throws(() => next('2.1'), /not a version/);
  assert.throws(() => next('2.1.9', 'huge'), /no step/);
  assert.throws(() => put('package.json', '{}', '1.0.0'), /names no version/);
});

test('only what players get counts', () => {
  for (const f of ['crates/core/src/a.rs', 'crates/core/rooms/x.txt', 'Cargo.lock', 'index.html', 'public/icon.svg']) assert.ok(reachesPlayers(f), f);
  for (const f of ['docs/ETHER.md', 'crates/core/tests/a.rs', 'crates/game/examples/capture.rs', 'scripts/merge.mjs', 'package.json', 'AGENTS.md']) assert.ok(!reachesPlayers(f), f);
});

test('it goes up once for all that goes online together, and again for the next', (t) => {
  const g = game(t);
  assert.equal(g.look({ check: true }), '2.1.9');
  g.commit('docs/a.md', 'words\n');
  assert.equal(g.look(), '2.1.9', 'a document is no new version');
  g.commit('crates/core/src/a.rs', 'pub fn a() { one(); }\n');
  assert.equal(g.look({ check: true }), null);
  assert.equal(g.look(), '2.1.10');
  assert.deepEqual(['package.json', 'package-lock.json', 'project.meta.json'].map((f) => g.says(f).version), Array(3).fill('2.1.10'));
  assert.deepEqual([g.says('package-lock.json').packages[''].version, g.says('package-lock.json').packages.x.version], ['2.1.10', '2.1.9'], 'a dependency keeps its own');
  assert.equal(g.run('log', '-1', '--format=%s'), 'Version 2.1.10');
  g.commit('crates/core/src/b.rs', 'pub fn b() {}\n');
  assert.equal(g.look(), '2.1.10', 'the second branch goes online with the first');
  g.run('push', '-q', 'origin', 'main');
  g.commit('crates/core/src/b.rs', 'pub fn b() { two(); }\n');
  assert.equal(g.look(), '2.1.11');
});

test('somebody else was online first, and nobody is given a number twice', (t) => {
  const g = game(t);
  g.run('switch', '-qc', 'mine');
  g.commit('crates/core/src/b.rs', 'pub fn b() {}\n');
  g.run('switch', '-q', 'main');
  g.commit('crates/core/src/c.rs', 'pub fn c() {}\n');
  assert.equal(g.look(), '2.1.10');
  g.run('push', '-q', 'origin', 'main');
  g.run('switch', '-q', 'mine');
  assert.equal(g.look({ check: true }), null, 'mine still says 2.1.9');
  assert.equal(g.look(), '2.1.11');
});

test('what is not committed is left alone', (t) => {
  const g = game(t);
  g.commit('crates/core/src/a.rs', 'pub fn a() { one(); }\n');
  const text = fs.readFileSync(path.join(g.here, 'package.json'), 'utf8').replace('"g"', '"h"');
  fs.writeFileSync(path.join(g.here, 'package.json'), text);
  assert.throws(() => g.look(), /not committed/);
  assert.equal(fs.readFileSync(path.join(g.here, 'package.json'), 'utf8'), text);
});

test('a merge into main raises it, and one into another branch does not', (t) => {
  const g = game(t);
  g.run('switch', '-qc', 'theirs');
  g.commit('crates/core/src/b.rs', 'pub fn b() {}\n');
  const merge = () => execFileSync(process.execPath, [MERGE, 'theirs'], { cwd: g.here, encoding: 'utf8', env: g.env });
  g.run('switch', '-qc', 'work', 'main');
  merge();
  assert.equal(g.says('package.json').version, '2.1.9');
  g.run('switch', '-q', 'main');
  assert.match(merge(), /this is 2\.1\.10/);
  assert.equal(g.says('package.json').version, '2.1.10');
  assert.equal(g.run('status', '--porcelain'), '');
});
