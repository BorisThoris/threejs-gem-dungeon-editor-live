// What scripts/check.mjs picks for a change, on made-up crates and on this repository's own.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { choose, crates, fresh, lines, reads, run, started, world } from './check.mjs';

const dep = (name, kind = null) => ({ name, kind });
const made = (root, sep = '/') => {
  const at = (...p) => [root, ...p].join(sep);
  const crate = (dir, dependencies, targets = []) => ({
    name: dir === 'game' ? 'gem_dungeon' : `gem_${dir}`, manifest_path: at('crates', dir, 'Cargo.toml'), dependencies,
    targets: [{ kind: ['lib'], name: dir, src_path: at('crates', dir, 'src', 'lib.rs') }, ...targets.map(([kind, name]) => ({ kind: [kind], name, src_path: at('crates', dir, `${kind}s`, `${name}.rs`) }))],
  });
  return { workspace_root: root, packages: [
    crate('matter', []),
    crate('core', [dep('gem_matter')], [['test', 'heat'], ['test', 'wet'], ['test', 'common'], ['example', 'trace']]),
    crate('audio', [dep('gem_core'), dep('cpal')], [['test', 'sound']]),
    crate('ui', [dep('gem_core')]),
    crate('bench', [dep('gem_audio', 'dev')]),
    crate('game', [dep('gem_audio'), dep('gem_ui')]),
  ] };
};
const list = crates(made('/r'));
const sources = {
  'crates/core/tests/wet.rs': 'mod common;\n// "../../../docs/WORDS.md"',
  'crates/ui/src/lib.rs': 'static A: &[u8] = include_bytes!("../../../assets/a.png");\n#[path = "../examples/shared/stage.rs"] mod stage;',
  'crates/audio/tests/sound.rs': 'concat!(env!("CARGO_MANIFEST_DIR"), "/../../music/")',
};
const scripts = { 'scripts/a.mjs': '', 'scripts/b.mjs': "import './a.mjs'", 'scripts/a.test.mjs': "import './b.mjs'", 'scripts/c.mjs': '', 'scripts/c.test.mjs': "import './c.mjs'" };
const place = { crates: list, reads: reads(sources, list), scripts };
const picks = (files, all) => choose(files, place, all).steps.map((s) => s.cmd.join(' '));
const cargo = (...files) => picks(files).filter((c) => c.startsWith('cargo') || c.endsWith('suite.mjs'));
const strict = '--no-deps --message-format=json -- --cap-lints warn';
const everything = [`cargo clippy --workspace --all-targets ${strict}`, 'cargo check -p gem_dungeon --target wasm32-unknown-unknown --lib', 'node scripts/suite.mjs'];

test('a crate is linted by itself and tested with all that use it, also only in their tests', () => {
  assert.deepEqual(cargo('crates/audio/src/lib.rs'), [
    `cargo clippy -p gem_audio --all-targets ${strict}`,
    'cargo check -p gem_dungeon --target wasm32-unknown-unknown --lib',
    'cargo test -p gem_audio -p gem_bench -p gem_dungeon --release',
  ]);
  assert.equal(cargo('crates/matter/src/lib.rs').at(-1), 'node scripts/suite.mjs');
  assert.deepEqual(cargo('crates/bench/src/lib.rs').map((c) => c.split(' ')[1]), ['clippy', 'test'], 'what the web build does not use');
});

test('a test file alone runs only that test, an example is only linted', () => {
  assert.deepEqual(cargo('crates/core/tests/heat.rs'), [`cargo clippy -p gem_core --test heat ${strict}`, 'cargo test -p gem_core --test heat --release']);
  assert.deepEqual(cargo('crates/core/examples/trace.rs'), [`cargo clippy -p gem_core --example trace ${strict}`]);
  assert.deepEqual(cargo('crates/core/tests/heat.rs', 'crates/audio/tests/sound.rs').at(-1), 'cargo test -p gem_core -p gem_audio --test heat --test sound --release');
  assert.ok(cargo('crates/core/tests/heat.rs', 'crates/audio/src/lib.rs').includes('cargo test -p gem_core --test heat --release'), 'a test beside a change that does not reach it');
  assert.equal(cargo('crates/core/tests/heat.rs', 'crates/core/src/lib.rs').filter((c) => c.includes('test heat')).length, 0, 'nothing twice');
});

test('a test file that others use, one that is gone and one that is no target count as the crate', () => {
  for (const f of ['crates/core/tests/common.rs', 'crates/core/tests/gone.rs', 'crates/core/tests/data/x.txt']) assert.equal(cargo(f).length, 3, f);
});

test('words compile nothing, unless a crate reads them', () => {
  assert.deepEqual(picks(['docs/ETHER.md', '.claude/skills/a/SKILL.md', '.agents/skills', 'docs/a.png', 'README.md', 'crates/core/NOTES.md', 'docs/WORDS.md']), []);
  const read = { ...place, reads: reads({ 'crates/ui/src/lib.rs': 'include_str!("../../../docs/ETHER.md")' }, list) };
  assert.ok(choose(['docs/ETHER.md'], read).steps.some((s) => s.name === 'tests, gem_ui gem_dungeon'));
});

test('files outside the crates reach the crates that read them', () => {
  assert.equal(cargo('assets/a.png').at(-1), 'cargo test -p gem_ui -p gem_dungeon --release');
  assert.equal(cargo('music/a.ogg').at(-1), 'cargo test -p gem_audio -p gem_bench -p gem_dungeon --release');
  assert.equal(cargo('crates/ui/examples/shared/stage.rs').length, 3);
});

test('manifests, the lock and what nobody knows run everything', () => {
  for (const f of ['Cargo.toml', 'Cargo.lock', '.cargo/config.toml', 'crates/core/Cargo.toml', 'rust-toolchain.toml', 'crates/new/src/lib.rs', 'assets/unread.bin']) assert.deepEqual(cargo(f), everything, f);
  assert.deepEqual(cargo('docs/a.md', 'clippy.toml'), everything, 'words beside it change nothing');
  assert.deepEqual(picks([], 'asked for').slice(-3), everything);
  assert.ok(choose(['docs/a.md'], { ...place, crates: [], reads: [] }).all, 'no word from cargo');
});

test('a script runs the tests that name it, through others too', () => {
  const tests = (...f) => picks(f).filter((c) => c.includes('--test ')).map((c) => c.split(' ').filter((w) => w.endsWith('.test.mjs')).join(' '));
  assert.deepEqual(tests('scripts/a.mjs'), ['scripts/a.test.mjs']);
  assert.deepEqual(tests('scripts/c.test.mjs'), ['scripts/c.test.mjs']);
  assert.deepEqual(tests('index.html'), ['scripts/a.test.mjs scripts/c.test.mjs']);
  assert.ok(picks(['scripts/c.mjs']).includes('node --check scripts/c.mjs'));
  assert.deepEqual(cargo('scripts/a.mjs', 'public/x.png', 'steam/README.md', '.github/workflows/verify.yml'), []);
});

test('what is left out is said', () => {
  const { left } = choose(['crates/core/tests/heat.rs', 'steam/app_build.vdf'], place);
  assert.ok(left.some((l) => l.includes('the others of gem_core') && l.includes('gem_audio')), left.join('\n'));
  assert.ok(left.some((l) => l.includes('steam/app_build.vdf')));
  assert.ok(left.some((l) => l.startsWith('web build')));
});

test('paths of Windows are the same crates', () => {
  assert.deepEqual(crates(made('C:\\r', '\\')), list);
});

test('it stops at the first failure, and what could not start or was killed is one', () => {
  const steps = ['a', 'b', 'c'].map((name) => ({ name }));
  for (const bad of [1, null]) {
    const r = run(steps, (s) => (s.name === 'b' ? bad : 0));
    assert.deepEqual([r.passed.length, r.failed.name, r.unrun.map((s) => s.name)], [1, 'b', ['c']]);
  }
  assert.equal(run(steps, () => 0).failed, null);
});

test('clippy counts for changed lines, and a real error everywhere', () => {
  const changed = lines('--- a/x.rs\n+++ b/x.rs\n@@ -3 +3,2 @@ fn a\n+a\n+b\n@@ -9,2 +10,0 @@\n-c\n-d\n--- a/gone.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-e\n');
  assert.deepEqual(changed, { 'x.rs': [[3, 4], [10, 11]] });
  const say = (file_name, line_start, line_end, level = 'warning') => JSON.stringify({ reason: 'compiler-message', message: { level, rendered: `${level} ${file_name}:${line_start}`, spans: [{ file_name, line_start, line_end, is_primary: true }] } });
  const out = ['   not json', '{"reason":"build-finished"}', say('x.rs', 4, 4), say('x.rs', 4, 4), say('x.rs', 5, 9), say('x.rs', 1, 20), say('y.rs', 3, 3), say('y.rs', 8, 8, 'error')].join('\n');
  assert.deepEqual(fresh(out, changed), { mine: ['warning x.rs:4', 'warning x.rs:1', 'error y.rs:8'], old: 2 });
  const bare = (level) => JSON.stringify({ reason: 'compiler-message', message: { level, rendered: level, spans: [] } });
  assert.deepEqual(fresh(`${bare('error')}\n${bare('warning')}`, changed), { mine: ['error'], old: 0 }, 'an error without a place');
  assert.equal(fresh(out, undefined).old, 0, 'nobody knows what changed: all of it');
});

test('the prefix goes before cargo and nothing else', () => {
  assert.deepEqual(started(['cargo', 'test'], ' /q/heavy  -x '), ['/q/heavy', '-x', 'cargo', 'test']);
  assert.deepEqual(started(['cargo', 'test']), ['cargo', 'test']);
  assert.deepEqual(started(['node', 'a.mjs'], '/q/heavy'), [process.execPath, 'a.mjs']);
  assert.deepEqual(started(['node', 'scripts/suite.mjs'], '/q/heavy'), ['/q/heavy', process.execPath, 'scripts/suite.mjs'], 'it compiles');
});

const real = world();
test('this repository: its edges are found', { skip: !real.crates.length && 'no cargo here' }, () => {
  const names = (f) => choose([f], real).steps.map((s) => s.name);
  assert.ok(names('assets/color.png').some((n) => n.startsWith('clippy') && n.includes('gem_art') && n.includes('gem_ui')), 'pictures are read by two crates');
  assert.ok(names('crates/render/src/shaders/ui.wgsl').some((n) => n.startsWith('tests, ') && n.includes('gem_dungeon') && n.includes('gem_render')));
  assert.ok(names('crates/ui/examples/shared/stage.rs').some((n) => n.startsWith('tests, ') && n.includes('gem_ui')));
  assert.ok(names('build/icon.ico').some((n) => n === 'clippy, gem_dungeon'));
  assert.deepEqual(names('crates/core/tests/heat.rs'), ['clippy, heat', 'tests, heat']);
  assert.ok(names('crates/matter/src/bank.rs').includes('tests, all crates'));
  assert.deepEqual(names('docs/ETHER.md'), []);
  for (const f of ['index.html', 'package.json', 'scripts/build-web.mjs', 'steam/STORE.md', '.gitignore']) assert.equal(choose([f], real).all, '', f);
});
