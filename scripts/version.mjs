#!/usr/bin/env node
// Raises the version on the title page, once for everything that goes online together.
//
//   node scripts/version.mjs                 raise it if this commit changes the game and still says what is online
//   node scripts/version.mjs minor | major   the same, by a larger step
//   node scripts/version.mjs --check         only say whether it is right: exit 1 if it has to be raised
//
// package.json owns the number, and crates/game/build.rs puts it on the title page. The lock and project.meta.json repeat it.
// It is measured against origin/main, for a push of main is what goes online: however many branches are merged before that, it
// goes up once. What changes no game, such as a document, leaves it alone. merge.mjs calls this after a merge into main.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const FILES = ['package.json', 'package-lock.json', 'project.meta.json'];
/** What a player gets is made of these. A test, an example or a report changes nothing for them. */
const GAME = /^(crates\/(?![^/]+\/(tests|examples|benches)\/)|assets\/|public\/|index\.html$|Cargo\.(toml|lock)$|scripts\/build-web\.mjs$)/;
export const reachesPlayers = (file) => GAME.test(file) && !file.endsWith('.md');

const numbers = (v) => { const m = /^(\d+)\.(\d+)\.(\d+)$/.exec(v ?? ''); if (!m) throw new Error(`"${v}" is not a version like 2.1.8`); return m.slice(1).map(Number); };
export function newer(a, b) {
  const [x, y] = [numbers(a), numbers(b)], i = x.findIndex((n, k) => n !== y[k]);
  return i >= 0 && x[i] > y[i];
}
export function next(v, step = 'patch') {
  const at = ['major', 'minor', 'patch'].indexOf(step);
  if (at < 0) throw new Error(`"${step}" is no step: patch, minor or major`);
  return numbers(v).map((n, i) => (i < at ? n : i === at ? n + 1 : 0)).join('.');
}

/** Puts `to` in the places of a file that are this game's own version, and leaves every other letter as it is. */
export function put(file, text, to) {
  const places = file === 'package-lock.json' ? 2 : 1;
  let left = places;
  const out = text.replace(/^(\s*"version": ")[^"]*(")/gm, (all, a, b) => (left > 0 ? (left -= 1, `${a}${to}${b}`) : all));
  if (left) throw new Error(`${file} names no version`);
  return out;
}

/** Raises the version in the checkout at `root` and commits it, or only looks. */
export function raise(root, { step, check = false, online = 'origin/main', say = console.log } = {}) {
  const git = (...args) => { const r = spawnSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }); return { ok: r.status === 0, out: r.stdout.trim(), err: r.stderr.trim() }; };
  const must = (...args) => { const r = git(...args); if (!r.ok) throw new Error(`git ${args[0]}: ${r.err}`); return r.out; };
  const slash = online.indexOf('/');
  if (slash > 0 && !git('fetch', '-q', online.slice(0, slash), online.slice(slash + 1)).ok) say(`[version] ${online} could not be fetched: measured against what was last known of it`);
  const at = (rev) => JSON.parse(must('show', `${rev}:package.json`)).version;
  const [is, was] = [at('HEAD'), at(online)];
  const changed = must('diff', '--name-only', '--no-renames', `${online}...HEAD`).split('\n').filter(reachesPlayers);
  if (newer(is, was)) { say(`[version] ${is}, and ${was} is online: right`); return is; }
  if (!changed.length && !step) { say(`[version] ${is}: nothing here changes the game`); return is; }
  const to = next(was, step);
  if (check) { say(`[version] ${is} has to be ${to}: ${changed.length} files of the game differ from what is online. Run: npm run version:next`); return null; }
  if (must('status', '--porcelain', '--', ...FILES)) throw new Error(`${FILES.join(', ')}: something in them is not committed yet`);
  if (must('diff', '--cached', '--name-only')) throw new Error('something is staged that is not committed yet');
  for (const file of FILES) { const p = path.join(root, file); if (fs.existsSync(p)) fs.writeFileSync(p, put(file, fs.readFileSync(p, 'utf8'), to)); }
  must('commit', '-q', '-m', `Version ${to}`, '--', ...FILES.filter((f) => fs.existsSync(path.join(root, f))));
  say(`[version] ${was} is online, this is ${to}`);
  return to;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2), check = args.includes('--check'), step = args.find((a) => a !== '--check');
  try { process.exitCode = raise(path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'), { check, step }) ? 0 : 1; }
  catch (e) { console.error(`[version] ${e.message}`); process.exitCode = 2; }
}
