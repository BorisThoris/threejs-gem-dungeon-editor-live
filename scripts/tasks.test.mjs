// What the task board offers, refuses and writes, on made-up boards. Two who want the same task are real processes here.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import { drop, faults, finish, hindered, named, next, score, shared, take, waiting } from './tasks.mjs';

const TOOL = fileURLToPath(new URL('./tasks.mjs', import.meta.url));
const task = (id, over = {}) => ({ id, title: `The work ${id}`, why: 'It is seen in the game.', size: 'S', needs: [], files: [`${id}.rs`], steps: ['Do it.'], proof: ['cargo test'], risk: 'low', value: 1, ...over });
const ids = (tasks) => tasks.map((t) => t.id);
/** A board in a folder of its own, gone when the test is over: { a: [tasks] } becomes a.json. */
function board(t, files) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gem-tasks-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  for (const [name, tasks] of Object.entries(files)) fs.writeFileSync(path.join(dir, `${name}.json`), JSON.stringify(tasks, null, 2) + '\n');
  return dir;
}
const kept = (dir, name = 'a') => JSON.parse(fs.readFileSync(path.join(dir, `${name}.json`), 'utf8'));
const cli = (dir, ...words) => { const r = spawnSync(process.execPath, [TOOL, ...words, '--dir', dir, '--root', dir], { encoding: 'utf8' }); return { code: r.status, out: r.stdout, err: r.stderr }; };

test('a file may carry a remark, and a pattern stands for its folder', () => {
  assert.deepEqual(named('crates/core/src/a.rs'), { path: 'crates/core/src/a.rs', isNew: false });
  assert.deepEqual(named('crates/core/src/a.rs (new)'), { path: 'crates/core/src/a.rs', isNew: true });
  assert.deepEqual(named('crates/core/src/a.rs (the kick)'), { path: 'crates/core/src/a.rs', isNew: false });
  assert.deepEqual(named('crates/core/tests/*.rs'), { path: 'crates/core/tests', isNew: false });
  assert.deepEqual(named('*.md'), { path: '.', isNew: false });
});

test('a folder is shared with all that is in it, and with nothing that only begins alike', () => {
  const files = (...f) => ({ files: f });
  assert.deepEqual(shared(files('crates/core/'), files('crates/core/src/a.rs')), ['crates/core']);
  assert.deepEqual(shared(files('crates/core/src/a.rs'), files('./crates/core/src/a.rs (new)')), ['crates/core/src/a.rs']);
  assert.deepEqual(shared(files('crates/core'), files('crates/core2/a.rs')), []);
});

test('the best tasks come first, and none gets in the way of another', () => {
  const tasks = [
    task('dear', { size: 'L', value: 'high' }), task('cheap', { value: 'high' }), task('beside', { value: 'high', files: ['cheap.rs'] }),
    task('root', { value: 1 }), task('leaf', { needs: ['root'], value: 9 }), task('far', { needs: ['leaf'], value: 9 }), task('far2', { needs: ['leaf'] }),
  ];
  assert.equal(waiting('root', tasks), 3);
  assert.equal(score(tasks[0], tasks), 0.75);
  assert.deepEqual(ids(next(tasks, 9)), ['root', 'beside', 'dear']);
  assert.deepEqual(ids(next(tasks, 1)), ['root']);
});

test('a task waits for what it needs, for the owner, and for whoever has its files', () => {
  const tasks = [task('a', { status: 'taken', owner: 'Ada', files: ['src/'] }), task('b', { needs: ['a'] }), task('c', { asks_owner: 'Red or blue?' }), task('d', { files: ['src/x.rs'] }), task('e', { needs: ['f'] }), task('f', { status: 'done', files: ['src/'] })];
  assert.deepEqual(ids(next(tasks, 9)), ['e']);
  assert.match(hindered(tasks[1], tasks).join(), /needs a first/);
  assert.match(hindered(tasks[2], tasks).join(), /Red or blue/);
  assert.match(hindered(tasks[3], tasks).join(), /a of Ada is changing/);
});

test('needs that lead round are found once and do not hang the count', () => {
  const tasks = [task('a', { needs: ['b'] }), task('b', { needs: ['c'] }), task('c', { needs: ['b'] })];
  const said = faults(tasks, '/').filter((f) => f.includes('wait for each other'));
  assert.deepEqual(said, ['These wait for each other: b needs c needs b.']);
  assert.equal(waiting('c', tasks), 2);
});

test('check names every kind of fault, and none on a good board', (t) => {
  const dir = board(t, {});
  fs.writeFileSync(path.join(dir, 'there.rs'), '');
  assert.deepEqual(faults([task('a', { files: ['there.rs', 'later.rs (new)'] }), task('b', { status: 'done', files: ['moved.rs'] }), task('c', { files: ['later.rs'] })], dir), []);
  const said = faults([task('a', { files: ['gone.rs'], needs: ['nobody'], size: 'XL' }), task('a', { files: [], size: 'huge', value: 'nice', status: 'maybe', title: '' })], dir).join('\n');
  for (const fault of [/more than once/, /names gone\.rs/, /needs nobody, which is not on the board/, /larger than L/, /the size HUGE/, /no value/, /the status maybe/, /no title/]) assert.match(said, fault);
});

test('taking, letting go and finishing change that task and nothing else', (t) => {
  const dir = board(t, { a: [task('a', { extra: { kept: 1 } }), task('b')], z: [task('z', { note: 'Old.' })] }), other = fs.readFileSync(path.join(dir, 'z.json'), 'utf8');
  take(dir, 'a', 'Ada', 'agent-ada');
  assert.deepEqual(kept(dir), [task('a', { extra: { kept: 1 }, status: 'taken', owner: 'Ada', branch: 'agent-ada' }), task('b')]);
  assert.throws(() => take(dir, 'a', 'Bo'), { code: 4, message: 'a is taken by Ada.' });
  drop(dir, 'a');
  assert.deepEqual(kept(dir)[0], task('a', { extra: { kept: 1 }, status: 'open' }));
  assert.throws(() => drop(dir, 'a'), { code: 4 });
  assert.equal(fs.readFileSync(path.join(dir, 'z.json'), 'utf8'), other);
  finish(dir, 'z', 'New.');
  assert.equal(kept(dir, 'z')[0].note, 'Old.\nNew.');
  assert.throws(() => finish(dir, 'z'), { code: 4 });
  assert.deepEqual(fs.readdirSync(dir).sort(), ['a.json', 'z.json']);
  fs.writeFileSync(path.join(dir, 'a.json'), '[\n {\n  "id": "a",\n  "status": "open"\n }\n]');
  finish(dir, 'a');
  assert.equal(fs.readFileSync(path.join(dir, 'a.json'), 'utf8'), '[\n {\n  "id": "a",\n  "status": "done"\n }\n]');
});

test('the program ends with a code that says what happened', (t) => {
  const dir = board(t, { a: [task('a'), task('b', { needs: ['a'] })] });
  assert.equal(cli(dir, 'list').code, 0);
  assert.match(cli(dir, 'next', '5').out, /^ {2}a /);
  assert.equal(cli(dir, 'check').code, 1);
  assert.equal(cli(dir, 'take', 'a').code, 2);
  assert.equal(cli(dir, 'take', 'a', '--owner').code, 2);
  assert.equal(cli(dir, 'list', '--colour', 'red').code, 2);
  assert.equal(cli(dir, 'show', 'nobody').code, 3);
  assert.equal(cli(dir, 'take', 'b', '--owner', 'Bo').code, 4);
  assert.equal(cli(dir, 'take', 'a', '--owner', 'Ada').code, 0);
  assert.equal(cli(dir, 'next').code, 4);
  fs.writeFileSync(path.join(dir, '.lock'), 'process 1');
  const busy = cli(dir, 'done', 'a', '--wait', '0');
  assert.equal(busy.code, 75);
  assert.match(busy.err, /process 1/);
  fs.unlinkSync(path.join(dir, '.lock'));
  fs.writeFileSync(path.join(dir, 'a.json'), '[{');
  assert.equal(cli(dir, 'list').code, 2);
  assert.equal(cli(path.join(dir, 'nowhere'), 'list').code, 2);
});

test('a brief holds all that an agent needs', (t) => {
  const dir = board(t, { a: [task('a', { status: 'done', note: 'The edge is in bank.rs.' }), task('b', { needs: ['a'], steps: ['Look.', 'Mend.'], proof: ['One named test.'] })] });
  const said = cli(dir, 'show', 'b').out;
  for (const part of ['# b: The work b', 'It is seen in the game.', 'AGENTS.md', 'docs/TESTING.md', 'house-style', 'The edge is in bank.rs.', '1. Look.\n2. Mend.', '- b.rs', 'One named test.', 'Hand back', `done b --note "..." --dir ${JSON.stringify(dir)}`]) assert.ok(said.includes(part), `${part} is not in\n${said}`);
});

/** Starts all at once: they are up and stand before the lock when it is taken away. */
async function race(dir, takes) {
  const lock = path.join(dir, '.lock');
  fs.writeFileSync(lock, 'the test');
  const running = takes.map(([id, owner]) => new Promise((end) => {
    const p = spawn(process.execPath, [TOOL, 'take', id, '--owner', owner, '--dir', dir, '--root', dir, '--wait', '60'], { stdio: 'ignore' });
    p.on('close', (code) => end({ owner, code }));
  }));
  await new Promise((r) => setTimeout(r, 700));
  fs.unlinkSync(lock);
  return Promise.all(running);
}

test('of two who take one task at the same time, one has it', async (t) => {
  for (let round = 0; round < 6; round += 1) {
    const dir = board(t, { a: [task('a'), task('b')] });
    const ended = await race(dir, [['a', 'Ada'], ['a', 'Bo']]);
    assert.deepEqual(ended.map((e) => e.code).sort(), [0, 4], `round ${round}`);
    assert.equal(kept(dir)[0].owner, ended.find((e) => e.code === 0).owner);
  }
});

test('of many who take different tasks at the same time, nobody writes over another', async (t) => {
  const many = Array.from({ length: 8 }, (_, i) => `t${i}`), dir = board(t, { a: many.map((id) => task(id)) });
  const ended = await race(dir, many.map((id) => [id, `owner of ${id}`]));
  assert.ok(ended.every((e) => e.code === 0));
  assert.deepEqual(kept(dir).map((k) => k.owner), many.map((id) => `owner of ${id}`));
});
