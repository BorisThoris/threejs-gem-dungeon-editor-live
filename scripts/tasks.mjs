#!/usr/bin/env node
// The task board: what is to be done, who does it, and what can be started now without getting in anybody's way.
//
//   node scripts/tasks.mjs list                                   every task by status, a line each
//   node scripts/tasks.mjs next [N]                               the best N (one, if not said) that can be started side by side
//   node scripts/tasks.mjs show ID                                a brief that can be handed to an agent as it is
//   node scripts/tasks.mjs take ID --owner NAME [--branch B]      the task is NAME's from now on
//   node scripts/tasks.mjs done ID [--note TEXT]                  it is finished
//   node scripts/tasks.mjs drop ID [--note TEXT]                  whoever had it lets go of it, and it is open again
//   node scripts/tasks.mjs check                                  what is wrong with the board itself
//
//   --dir FOLDER   where the board is, docs/tasks of this checkout if not said. Every *.json in it holds an array of tasks.
//   --root FOLDER  the checkout whose files the tasks name, the one around the current folder if not said
//   --wait S       how many seconds to wait while somebody else writes, 10 if not said
//
// A task has id, title, why, size (S, M, L; XL is too large), needs (ids), files, steps, proof,
// risk (what may go wrong) and value (a number, or low, medium, high).
// It may have asks_owner (what the owner has to say first), status (open, taken, done), owner, branch and note.
// A file that is still to be made is written "path (new)" in one of the tasks that name it. A folder ends in a slash, and stands for all that is in it.
//
// The lock guards one folder. Checkouts that each have a board of their own do not see each other's tasks: give them all the same --dir.
//
// Ends with 0 when it is done, 1 when `check` found something wrong, 2 for a bad request or a board that cannot be read,
// 3 when there is no such task, 4 when it cannot be done now (taken, waiting, or nothing to start), 75 when somebody else holds the lock.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const BAD = 2, UNKNOWN = 3, NOT_NOW = 4, BUSY = 75;
/** What went wrong, with the code that the program ends with. */
export class Refused extends Error { constructor(code, message) { super(message); this.code = code; } }

const STATUS = ['open', 'taken', 'done'];
/** What a task costs, by its size. */
const COST = { S: 1, M: 2, L: 4 };
const WORTH = { low: 1, medium: 2, high: 3 };

const list = (x) => (x === undefined || x === null || x === '' ? [] : Array.isArray(x) ? x : [x]);
const status = (t) => t.status ?? 'open';
const size = (t) => String(t.size ?? '').trim().toUpperCase();
/** What a task is worth, or null if its value says nothing that can be ranked. */
const worth = (t) => {
  const v = typeof t.value === 'string' ? WORTH[t.value.trim().toLowerCase()] ?? (t.value.trim() ? Number(t.value) : NaN) : t.value;
  return Number.isFinite(v) ? v : null;
};

/** A file as a task names it: { path, isNew }. What stands behind the path in brackets is a remark, and `new` in it is the mark. */
export function named(file) {
  const [, name, remark = ''] = /^\s*(.*?)\s*(?:\(([^)]*)\))?\s*$/s.exec(String(file));
  // From the first star on it is a pattern, and what can be said for certain is the folder before it.
  const star = name.indexOf('*'), whole = star < 0 ? name : name.slice(0, name.lastIndexOf('/', star) + 1) || '.';
  return { path: path.posix.normalize(whole).replace(/(.)\/$/, '$1'), isNew: /\bnew\b/i.test(remark) };
}

const within = (a, b) => b === '.' || a === b || a.startsWith(`${b}/`);
/** The files that two tasks would both change, as the first names them. */
export function shared(a, b) {
  const theirs = list(b.files).map((f) => named(f).path);
  return list(a.files).map((f) => named(f).path).filter((f) => theirs.some((g) => within(f, g) || within(g, f)));
}

/** Reads every *.json of the folder: [{ file, indent, end, tasks }]. The indent and the end are kept, so that a change shows as the lines it changes. */
export function read(dir) {
  let names;
  try { names = fs.readdirSync(dir).filter((n) => n.endsWith('.json') && !n.startsWith('.')).sort(); } catch (e) { throw new Refused(BAD, `There is no board in ${dir}: ${e.code}.`); }
  return names.map((n) => {
    const file = path.join(dir, n), text = fs.readFileSync(file, 'utf8');
    let tasks;
    try { tasks = JSON.parse(text); } catch (e) { throw new Refused(BAD, `${file} is not JSON: ${e.message}`); }
    if (!Array.isArray(tasks) || tasks.some((t) => !t || typeof t !== 'object' || typeof t.id !== 'string' || !t.id)) throw new Refused(BAD, `${file} has to be an array of tasks, each with an id that is a word.`);
    return { file, indent: /\n([ \t]+)\S/.exec(text)?.[1] ?? '  ', end: /\n?$/.exec(text)[0], tasks };
  });
}
const all = (board) => board.flatMap((b) => b.tasks);

/** Why a task cannot be started now, a sentence for each reason. An empty list means that it can. */
export function hindered(t, tasks) {
  if (status(t) !== 'open') return [status(t) === 'taken' ? `${t.id} is taken by ${t.owner ?? 'somebody'}.` : `${t.id} is ${status(t)}.`];
  const why = [];
  if (t.asks_owner) why.push(`${t.id} waits for the owner${typeof t.asks_owner === 'string' ? `: ${t.asks_owner}` : '.'}`);
  const open = list(t.needs).filter((n) => !tasks.some((o) => o.id === n && status(o) === 'done'));
  if (open.length) why.push(`${t.id} needs ${open.join(', ')} first.`);
  for (const o of tasks) {
    if (o === t || status(o) !== 'taken') continue;
    const both = shared(t, o);
    if (both.length) why.push(`${t.id} changes ${both.join(', ')}, which ${o.id} of ${o.owner ?? 'somebody'} is changing.`);
  }
  return why;
}

/** How many unfinished tasks wait for this one, directly or through others. */
export function waiting(id, tasks) {
  const found = new Set([id]);
  for (let before = 0; before !== found.size;) {
    before = found.size;
    for (const t of tasks) if (status(t) !== 'done' && list(t.needs).some((n) => found.has(n))) found.add(t.id);
  }
  return found.size - 1;
}

/** What a task brings for what it costs. Each task that waits for it counts like one more point of value. */
export const score = (t, tasks) => ((worth(t) ?? 0) + waiting(t.id, tasks)) / (COST[size(t)] ?? 2 * COST.L);

/** The best `n` tasks that can all be started now, none of which changes a file of another. */
export function next(tasks, n) {
  const rank = tasks.filter((t) => !hindered(t, tasks).length).map((t) => ({ t, score: score(t, tasks) }))
    .sort((a, b) => b.score - a.score || (a.t.id < b.t.id ? -1 : 1));
  const chosen = [];
  for (const { t } of rank) if (chosen.length < n && !chosen.some((c) => shared(t, c).length)) chosen.push(t);
  return chosen;
}

/** What is wrong with the board, a sentence for each fault. `root` is the checkout whose files are named. */
export function faults(tasks, root) {
  const found = [], byId = new Map();
  // One task makes a file and later ones go on with it: it is enough that the first says so.
  const made = new Set(tasks.flatMap((t) => list(t.files).map(named)).filter((f) => f.isNew).map((f) => f.path));
  for (const t of tasks) {
    if (byId.has(t.id)) found.push(`${t.id} is there more than once.`);
    byId.set(t.id, t);
  }
  for (const t of tasks) {
    if (!t.title) found.push(`${t.id} has no title.`);
    if (!STATUS.includes(status(t))) found.push(`${t.id} has the status ${status(t)}. It can be ${STATUS.join(', ')}.`);
    if (status(t) === 'taken' && !t.owner) found.push(`${t.id} is taken, and nobody is named as its owner.`);
    if (worth(t) === null) found.push(`${t.id} has no value that can be ranked. It can be a number, or low, medium, high.`);
    for (const n of list(t.needs)) if (!byId.has(n)) found.push(`${t.id} needs ${n}, which is not on the board.`);
    // What is finished may have moved or removed its files, and nobody has to divide it any more.
    if (status(t) === 'done') continue;
    if (!COST[size(t)]) found.push(/^X+L$/.test(size(t)) ? `${t.id} is larger than L. Divide it.` : `${t.id} has the size ${size(t) || 'of nothing'}. It can be S, M or L.`);
    for (const f of list(t.files)) {
      const { path: p } = named(f);
      if (!made.has(p) && !fs.existsSync(path.join(root, p))) found.push(`${t.id} names ${p}, which is not there, and no task marks it (new).`);
    }
  }
  const state = new Map();
  const walk = (id, way) => {
    if (state.get(id) === 'left' || !byId.has(id)) return;
    if (state.get(id) === 'on the way') { found.push(`These wait for each other: ${[...way.slice(way.indexOf(id)), id].join(' needs ')}.`); return; }
    state.set(id, 'on the way');
    for (const n of new Set(list(byId.get(id).needs))) walk(n, [...way, id]);
    state.set(id, 'left');
  };
  for (const id of byId.keys()) walk(id, []);
  return found;
}

const sleep = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
/** Does `work` while nobody else writes to the board. A lock that stays is never broken here: two who both break it would both have it. */
export function locked(dir, seconds, work) {
  const lock = path.join(dir, '.lock'), until = Date.now() + seconds * 1000;
  for (;;) {
    try { fs.writeFileSync(lock, `process ${process.pid} since ${new Date().toISOString()}`, { flag: 'wx' }); break; } catch (e) {
      if (e.code !== 'EEXIST') throw new Refused(BAD, `The board cannot be locked: ${e.message}`);
      if (Date.now() >= until) {
        let who = ''; try { who = fs.readFileSync(lock, 'utf8'); } catch { /* It was let go of just now. */ }
        throw new Refused(BUSY, `Somebody else is writing to the board (${who || 'nobody said who'}). Try again. If that process is gone, delete ${lock}.`);
      }
      sleep(20 + Math.random() * 30);
    }
  }
  try { return work(); } finally { fs.unlinkSync(lock); }
}

/** Writes a file whole or not at all: a reader sees the old one or the new one. */
function replace(file, text) {
  const beside = path.join(path.dirname(file), `.${path.basename(file)}.${process.pid}.tmp`);
  try {
    const f = fs.openSync(beside, 'w');
    try { fs.writeFileSync(f, text); fs.fsyncSync(f); } finally { fs.closeSync(f); }
    fs.renameSync(beside, file);
  } catch (e) { fs.rmSync(beside, { force: true }); throw e; }
}

function find(tasks, id) {
  const found = tasks.filter((t) => t.id === id);
  if (!found.length) throw new Refused(UNKNOWN, `There is no task ${id}.`);
  if (found.length > 1) throw new Refused(BAD, `${id} is there more than once. Ask \`check\`.`);
  return found[0];
}

/** Changes one task under the lock. `edit(task, tasks)` sees the board as it is once the lock is held, and refuses by throwing. */
export function change(dir, id, seconds, edit) {
  return locked(dir, seconds, () => {
    const board = read(dir), t = find(all(board), id), at = board.find((b) => b.tasks.includes(t));
    edit(t, all(board));
    replace(at.file, JSON.stringify(at.tasks, null, at.indent) + at.end);
    return t;
  });
}

const remark = (t, note) => { if (note) t.note = [...list(t.note), note].join('\n'); };
export const take = (dir, id, owner, branch, seconds = 10) => change(dir, id, seconds, (t, tasks) => {
  const why = hindered(t, tasks);
  if (why.length) throw new Refused(NOT_NOW, why.join('\n'));
  Object.assign(t, { status: 'taken', owner }, branch && { branch });
});
export const finish = (dir, id, note, seconds = 10) => change(dir, id, seconds, (t) => {
  if (status(t) === 'done') throw new Refused(NOT_NOW, `${id} is done already.`);
  t.status = 'done'; remark(t, note);
});
export const drop = (dir, id, note, seconds = 10) => change(dir, id, seconds, (t) => {
  if (status(t) !== 'taken') throw new Refused(NOT_NOW, `${id} is ${status(t)}, so nobody has it to let go of.`);
  t.status = 'open'; delete t.owner; delete t.branch; remark(t, note);
});

/** Everything an agent has to know that has not seen the board. */
export function brief(t, tasks, dir, root) {
  const part = (title, lines) => (lines.length ? [`## ${title}`, '', ...lines, ''] : []);
  const points = (x) => list(x).map((l) => `- ${l}`);
  const why = hindered(t, tasks);
  const needs = list(t.needs).map((n) => { const o = tasks.find((x) => x.id === n); return `- ${n}: ${o ? `${o.title} (${status(o)})${o.note ? `. ${list(o.note).join(' ')}` : ''}` : 'not on the board'}`; });
  // The board is named in full, because an agent in another checkout has a docs/tasks of its own.
  const tool = (words) => `node scripts/tasks.mjs ${words} --dir ${JSON.stringify(path.resolve(dir))}`;
  return [
    `# ${t.id}: ${t.title}`, '',
    `Size ${size(t) || 'unknown'}, value ${t.value ?? 'unknown'}. Status: ${status(t)}${t.owner ? `, ${t.owner}` : ''}${t.branch ? `, branch ${t.branch}` : ''}.`,
    `The checkout it was written for is ${root}. Work in a worktree of your own.`, '',
    ...(status(t) === 'open' && why.length ? part('It cannot be started yet', why.map((w) => `- ${w}`)) : []),
    ...part('Why', list(t.why)),
    ...part('Read first', [
      '- `AGENTS.md` and `ARCHITECTURE.md`: the rules, and who owns which fact.',
      '- `docs/TESTING.md` before any test, `docs/BUILDS.md` before any build.',
      '- `.claude/skills/house-style/SKILL.md`, and the skill beside it that fits the work.']),
    ...part('What it stands on', needs),
    ...part('Steps', list(t.steps).map((s, i) => `${i + 1}. ${s}`)),
    ...part('Files', [...points(t.files), '', 'Others are working on other files. If you need one that is not named here, say so before you change it.']),
    ...part('Proof', points(t.proof)),
    ...part('Risk', list(t.risk)),
    ...part('Note', list(t.note)),
    ...part('Hand back', [
      '- The branch and the commit, and in a sentence what is different in the game.',
      '- The proof: the exact commands, and what passed, failed, was held, deferred or filtered, each by itself.',
      '- What you did not do or are not sure of, and any file you changed that is not named above.',
      `- When it is finished: \`${tool(`done ${t.id} --note "..."`)}\`. If you give it up: \`${tool(`drop ${t.id} --note "..."`)}\`.`]),
  ].join('\n').trimEnd();
}

const line = (t) => `  ${t.id}  [${size(t) || '?'}, value ${t.value ?? '?'}]  ${t.title}${t.owner ? `  (${t.owner}${t.branch ? `, ${t.branch}` : ''})` : ''}`;

/** The checkout around a folder, or the folder itself where there is none. */
function checkout(from) {
  for (let d = path.resolve(from); ; d = path.dirname(d)) {
    if (fs.existsSync(path.join(d, '.git'))) return d;
    if (d === path.dirname(d)) return path.resolve(from);
  }
}

/** The words of a command and its --options, of which only those named are taken. */
function words(args, allowed) {
  const plain = [], options = {};
  for (let i = 0; i < args.length; i += 1) {
    if (!args[i].startsWith('--')) { plain.push(args[i]); continue; }
    const [, name, value] = /^--([^=]*)(?:=(.*))?$/s.exec(args[i]);
    if (!allowed.includes(name)) throw new Refused(BAD, `--${name} means nothing here.`);
    options[name] = value ?? args[i += 1];
    if (!options[name] || (value === undefined && options[name].startsWith('--'))) throw new Refused(BAD, `--${name} needs a value.`);
  }
  return { plain, options };
}

const TAKES = { list: [0, 0], next: [0, 1], show: [1, 1], take: [1, 1], done: [1, 1], drop: [1, 1], check: [0, 0] };
const MORE = { take: ['owner', 'branch', 'wait'], done: ['note', 'wait'], drop: ['note', 'wait'] };

export function main(args, say = console.log) {
  const command = args[0];
  if (!Object.hasOwn(TAKES, command ?? '')) throw new Refused(BAD, `usage: node scripts/tasks.mjs ${Object.keys(TAKES).join('|')} [--dir FOLDER] [--root FOLDER]. The head of the file says more.`);
  const { plain, options } = words(args.slice(1), ['dir', 'root', ...(MORE[command] ?? [])]);
  const [least, most] = TAKES[command];
  if (plain.length < least || plain.length > most) throw new Refused(BAD, least ? `${command} needs the id of one task.` : `${command} does not take ${plain.join(' ')}.`);
  const root = path.resolve(options.root ?? checkout(process.cwd())), dir = path.resolve(options.dir ?? path.join(root, 'docs/tasks'));
  const wait = Number(options.wait ?? 10), id = plain[0];
  if (!(wait >= 0)) throw new Refused(BAD, '--wait takes a number of seconds.');
  if (command === 'take') {
    if (!options.owner) throw new Refused(BAD, 'take needs --owner, so that the others know whom to ask.');
    say(`${id} is ${take(dir, id, options.owner, options.branch, wait).owner}'s now.`);
    return 0;
  }
  if (command === 'done') { finish(dir, id, options.note, wait); say(`${id} is done.`); return 0; }
  if (command === 'drop') { drop(dir, id, options.note, wait); say(`${id} is open again.`); return 0; }
  const tasks = all(read(dir));
  if (command === 'show') { say(brief(find(tasks, id), tasks, dir, root)); return 0; }
  if (command === 'check') {
    const wrong = faults(tasks, root);
    wrong.forEach((w) => say(w));
    say(wrong.length ? `${wrong.length} faults in ${tasks.length} tasks.` : `${tasks.length} tasks, and nothing is wrong with them.`);
    return wrong.length ? 1 : 0;
  }
  if (command === 'list') {
    for (const s of new Set([...STATUS, ...tasks.map(status)])) {
      const of = tasks.filter((t) => status(t) === s);
      if (of.length) say(`${s} (${of.length})\n${of.map(line).join('\n')}`);
    }
    if (!tasks.length) say('The board is empty.');
    return 0;
  }
  const n = Number(id ?? 1);
  if (!Number.isSafeInteger(n) || n < 1) throw new Refused(BAD, 'next takes how many tasks you want.');
  const chosen = next(tasks, n);
  for (const t of chosen) { const w = waiting(t.id, tasks); say(`${line(t)}${w ? `  (${w} wait for it)` : ''}${list(t.files).length ? '' : '  (names no files, so nobody can tell whom it gets in the way of)'}`); }
  if (chosen.length < n) say(`${chosen.length ? 'No more' : 'Nothing'} can be started now beside what is in progress.`);
  const asks = tasks.filter((t) => status(t) === 'open' && t.asks_owner);
  if (asks.length) say(`Waiting for the owner: ${asks.map((t) => t.id).join(', ')}. Once there is an answer, put it in the note and take asks_owner out.`);
  return chosen.length ? 0 : NOT_NOW;
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try { process.exitCode = main(process.argv.slice(2)); } catch (e) {
    if (!(e instanceof Refused)) throw e;
    console.error(e.message); process.exitCode = e.code;
  }
}
