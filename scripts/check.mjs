#!/usr/bin/env node
// The check before a push, or while working: finds out what a change can reach and runs only that, cheapest first.
// It stops at the first failure and says what was run and what was left out.
//
//   node scripts/check.mjs                 what differs from ether-engine (without it, or on it, from origin/main)
//   node scripts/check.mjs --base HEAD     only what is not committed yet
//   node scripts/check.mjs --dry           say what it would run
//   node scripts/check.mjs --all           everything
//
// GEM_RUN="/path/to/queue" is put before every cargo call that compiles (split at spaces). CARGO_BUILD_JOBS limits cargo's jobs.
// In doubt it runs more. Clippy fails only for what it says about changed lines: there are old warnings. No check here covers: pictures, the built web page, cargo features that are off by default.
import { queue } from './build-queue.mjs';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const slashes = (p) => p.replaceAll('\\', '/');
const within = (file, dir) => dir === '.' || file === dir || file.startsWith(dir + '/');

/** From `cargo metadata --no-deps`: each crate with its directory, its tests and examples by file, and the crates here that it uses. */
export function crates(metadata) {
  const root = slashes(metadata.workspace_root) + '/';
  const local = (p) => { p = slashes(p); return p.startsWith(root) ? p.slice(root.length) : p; };
  const names = new Set(metadata.packages.map((p) => p.name));
  return metadata.packages.map((p) => ({
    name: p.name,
    dir: path.posix.dirname(local(p.manifest_path)),
    targets: Object.fromEntries(p.targets.filter((t) => t.kind[0] === 'test' || t.kind[0] === 'example').map((t) => [local(t.src_path), [t.kind[0], t.name]])),
    // Dependencies of tests and build scripts count too; `ships` leaves out those of tests.
    uses: [...new Set(p.dependencies.map((d) => d.name).filter((n) => names.has(n)))],
    ships: [...new Set(p.dependencies.filter((d) => d.kind !== 'dev').map((d) => d.name).filter((n) => names.has(n)))],
  }));
}

/** What a crate's sources read that cargo does not tell of: pictures, shared modules, another crate's files. `sources` is { file: text }. */
export function reads(sources, list) {
  const found = [];
  // A crate's own folder, or one that holds other crates, is on the way to something and not what is read.
  const above = (p) => p === '.' || list.some((c) => c.dir !== p && within(c.dir, p));
  for (const [file, text] of Object.entries(sources)) {
    const crate = list.find((c) => within(file, c.dir));
    if (!crate) continue;
    const here = path.posix.dirname(file);
    const add = (dir, to) => { const p = path.posix.join(dir, to).replace(/\/$/, ''); if (!p.startsWith('..') && p !== crate.dir && !above(p)) found.push({ crate: crate.name, path: p }); };
    for (const line of text.split('\n')) {
      if (line.trimStart().startsWith('//')) continue;
      for (const [, name] of line.matchAll(/\bmod\s+(\w+)\s*;/g)) { add(here, `${name}.rs`); add(here, `${name}/mod.rs`); }
      // Upwards: from the file, or from the crate, which is where cargo starts a test.
      for (const [s] of line.matchAll(/[\w./-]*\.\.\/[\w./-]*/g)) { add(here, s); add(crate.dir, s); }
      if (/#\[path|include\w*!/.test(line)) for (const [, s] of line.matchAll(/"([^"]*)"/g)) add(here, s);
      if (line.includes('CARGO_MANIFEST_DIR')) for (const [, s] of line.matchAll(/"([^"]*)"/g)) add(crate.dir, s);
    }
  }
  return found;
}

/** Everything that uses one of `names`, directly or not, and they themselves. */
function reached(names, list, key) {
  const all = new Set(names);
  for (let before = -1; before !== all.size;) {
    before = all.size;
    for (const c of list) if (c[key].some((n) => all.has(n))) all.add(c.name);
  }
  return list.map((c) => c.name).filter((n) => all.has(n));
}

/** The script tests that name one of the changed scripts, directly or through a script that they name. `scripts` is { file: text }. */
function testsOf(changed, scripts) {
  const seen = new Set(changed);
  for (let before = -1; before !== seen.size;) {
    before = seen.size;
    for (const [f, text] of Object.entries(scripts)) if ([...seen].some((s) => text.includes(path.posix.basename(s)))) seen.add(f);
  }
  return Object.keys(scripts).filter((f) => f.endsWith('.test.mjs') && seen.has(f));
}

const WORDS = (f) => f.endsWith('.md') || f.startsWith('docs/') || f === '.agents/skills';
const PAGE = (f) => /^(index\.html|package(-lock)?\.json|project\.meta\.json|\.githooks\/.*|(public|project-media|scripts)\/.*)$/.test(f);
const UNCHECKED = (f) => /^(\.gitignore|(\.github|steam)\/.*)$/.test(f);
/** The card check asks the same three scripts as this test, but only warns of old trailers, as the hook does: they are old after every change to the game. */
const CARD_TEST = 'the link-preview card, icons and rendered media are current';

/** All the tests, the programs side by side. */
const SUITE = 'scripts/suite.mjs';

/** Clippy reports and `fresh` judges, because the sources hold old warnings; capped, so that an old error does not hide the crates behind it. */
const LINT = ['--no-deps', '--message-format=json', '--', '--cap-lints', 'warn'];

/** The changed lines of `git diff -U0`: { file: [[first, last]] }. Where something was only taken out, the lines on both sides count. */
export function lines(diff) {
  const found = {};
  let file;
  for (const l of diff.split('\n')) {
    if (l.startsWith('+++ ')) file = l.startsWith('+++ b/') ? l.slice(6).replace(/\t$/, '') : null;
    const at = /^@@ -\S+ \+(\d+)(?:,(\d+))? @@/.exec(l);
    if (at && file) { const a = Number(at[1]), n = Number(at[2] ?? 1); (found[file] ??= []).push(n ? [a, a + n - 1] : [a, a + 1]); }
  }
  return found;
}

/** Sorts what `cargo clippy --message-format=json` says into what touches a changed line, and how much else there is. Without `changed` all of it counts. */
export function fresh(output, changed) {
  const mine = new Set(), old = new Set();
  for (const l of output.split('\n')) {
    if (!l.startsWith('{')) continue;
    const { reason, message: m } = JSON.parse(l);
    if (reason !== 'compiler-message' || (!m.spans.length && m.level !== 'error')) continue; // "3 warnings emitted"
    const hit = !changed || m.level === 'error' || m.spans.some((s) => s.is_primary && changed[slashes(s.file_name)]?.some(([a, b]) => s.line_start <= b && s.line_end >= a));
    (hit ? mine : old).add(m.rendered);
  }
  return { mine: [...mine], old: old.size };
}

const SAME = 'scripts/same.test.mjs';

/**
 * What to run for these changed files. Pure.
 * world: { crates, reads, scripts }; all: a reason to run everything whatever changed.
 * Gives { all, steps: [{ name, cmd }], left: [what is not run, and why] }.
 */
export function choose(files, world, all = '') {
  const list = world.crates;
  const touched = new Set(), narrow = new Map(), scripts = [], unchecked = [];
  let page = false;
  if (!list.length) all ||= 'cargo did not say what crates there are';
  for (const f of files) {
    const readers = world.reads.filter((r) => within(f, r.path)).map((r) => r.crate);
    const crate = list.find((c) => within(f, c.dir));
    const base = path.posix.basename(f);
    if (['scripts/ether-build', 'scripts/ether-build.test.py', 'scripts/queued/cargo'].includes(f)) continue;
    if (base === 'Cargo.toml' || base === 'Cargo.lock' || /(^|\/)\.cargo\//.test(f)) { all ||= `${f} changed`; continue; }
    for (const r of readers) touched.add(r);
    if (PAGE(f)) {
      page = true;
      if (f.endsWith('.mjs')) scripts.push(f);
    } else if (WORDS(f)) continue;
    else if (crate) {
      if (crate.targets[f] && !readers.length) narrow.set(f, { crate: crate.name, target: crate.targets[f] });
      else touched.add(crate.name);
    } else if (UNCHECKED(f)) unchecked.push(f);
    else if (!readers.length) all ||= `nobody told this script what ${f} reaches`;
  }

  const steps = [], left = [];
  const names = list.map((c) => c.name);
  const ps = (l) => l.flatMap((n) => ['-p', n]);
  const step = (name, ...cmd) => steps.push({ name, cmd });

  if (process.platform === 'linux' && (all || files.some((f) => f.startsWith('scripts/ether-') || f === 'scripts/build-queue.mjs' || f === 'scripts/queued/cargo'))) {
    step('build admission', 'python3', 'scripts/ether-build.test.py');
  }
  if (all || page) step('card and icons', 'node', 'scripts/refresh-project-meta.mjs', '--check', '--no-shots', '--warn-meta');
  else left.push('card and icons: nothing they are made from changed');

  const every = Object.keys(world.scripts).filter((f) => f.endsWith('.test.mjs'));
  // What the page is made of is looked at by tests that do not name it.
  const tests = all || files.some((f) => PAGE(f) && !f.endsWith('.mjs')) ? every : testsOf(scripts, world.scripts);
  for (const f of all ? Object.keys(world.scripts) : scripts.filter((f) => f in world.scripts)) step(`${f} can be read`, 'node', '--check', f);
  if (tests.length) {
    step('script tests', 'node', '--test', `--test-skip-pattern=${CARD_TEST}`, ...tests);
    if (tests.some((f) => world.scripts[f].includes(CARD_TEST))) left.push(`script test "${CARD_TEST}": the card check stands for it, and only warns of old trailers`);
  }
  if (tests.length < every.length) left.push(`script tests: ${every.filter((f) => !tests.includes(f)).join(', ')}`);

  // Two who play together part if a rule asks the machine for a sine.
  if (SAME in world.scripts && (all || ['gem_core', 'gem_matter'].some((n) => touched.has(n)))) step('the rules are the same on every machine', 'node', '--test', SAME);

  const one = [...narrow.values()].filter((n) => !touched.has(n.crate));
  const pick = (l) => [...ps([...new Set(l.map((n) => n.crate))]), ...l.flatMap((n) => [`--${n.target[0]}`, n.target[1]])];
  const lint = names.filter((n) => touched.has(n) || one.some((o) => o.crate === n));
  if (all) step('clippy, all crates', 'cargo', 'clippy', '--workspace', '--all-targets', ...LINT);
  else {
    if (touched.size) step(`clippy, ${lint.join(' ')}`, 'cargo', 'clippy', ...ps(lint), '--all-targets', ...LINT);
    else if (one.length) step(`clippy, ${one.map((n) => n.target[1]).join(' ')}`, 'cargo', 'clippy', ...pick(one), ...LINT);
    const not = names.filter((n) => !lint.includes(n));
    if (not.length) left.push(`clippy: ${not.length === names.length ? 'no crate touched' : `${not.join(' ')} (not touched)`}`);
  }

  const web = list.length ? reached(touched, list, 'ships').includes('gem_dungeon') : false;
  if (all || web) step('the web build compiles', 'cargo', 'check', '-p', 'gem_dungeon', '--target', 'wasm32-unknown-unknown', '--lib');
  else left.push('web build: nothing in it changed');

  const reach = all ? names : reached(touched, list, 'uses');
  // A change reaching the entire game still needs the bounded suite. The test
  // helper has no game dependencies and would otherwise force a broad cargo test.
  const wholeGame = names.length > 0 && names.every((n) => n === 'gem_asked' || reach.includes(n));
  if (all || wholeGame) step('tests, all crates', 'node', SUITE);
  else {
    // The narrow ones first: they are what was being worked on.
    const alone = one.filter((n) => n.target[0] === 'test' && !reach.includes(n.crate));
    if (alone.length) step(`tests, ${alone.map((n) => n.target[1]).join(' ')}`, 'cargo', 'test', ...pick(alone), '--release');
    if (reach.length) step(`tests, ${reach.join(' ')}`, 'cargo', 'test', ...ps(reach), '--release');
    const not = names.filter((n) => !reach.includes(n));
    if (not.length === names.length && !alone.length) left.push('crate tests: no crate reached');
    else left.push(`tests: ${not.map((n) => (alone.some((a) => a.crate === n) ? `the others of ${n}` : n)).join(', ')} (not reached)`);
  }
  if (unchecked.length) left.push(`nothing here checks ${unchecked.join(', ')}`);
  return { all, steps, left };
}

/** Runs the steps until one fails. `start(cmd)` gives an exit code, or null when it could not start or was killed. */
export function run(steps, start) {
  for (const [i, s] of steps.entries()) if (start(s) !== 0) return { passed: steps.slice(0, i), failed: s, unrun: steps.slice(i + 1) };
  return { passed: steps, failed: null, unrun: [] };
}

/** What is really started: the prefix goes before what compiles, node is the one running this. */
export const started = (cmd, prefix = '') => [...(cmd[0] === 'cargo' || cmd[1] === SUITE ? prefix.split(/\s+/).filter(Boolean) : []), ...(cmd[0] === 'node' ? [process.execPath, ...cmd.slice(1)] : cmd)];

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const ask = (cmd, args) => { const r = spawnSync(cmd, args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }); return r.status === 0 ? r.stdout : null; };
const git = (...args) => ask('git', args);

/** The crates, what they read and the scripts, as they are on disk now. */
export function world() {
  const said = ask('cargo', ['metadata', '--format-version', '1', '--no-deps', '--offline']);
  const list = said ? crates(JSON.parse(said)) : [];
  const text = (dir, ext) => Object.fromEntries((fs.existsSync(path.join(root, dir)) ? fs.readdirSync(path.join(root, dir), { recursive: true }) : [])
    .map((f) => `${dir}/${slashes(f)}`).filter((f) => f.endsWith(ext)).sort().map((f) => [f, fs.readFileSync(path.join(root, f), 'utf8')]));
  return { crates: list, reads: reads(Object.assign({}, ...list.map((c) => text(c.dir, '.rs'))), list), scripts: text('scripts', '.mjs') };
}

/** The changed files and what they are compared with, or a reason why nobody can say. */
function changes(asked) {
  const known = (ref) => git('rev-parse', '--verify', '--quiet', `${ref}^{commit}`)?.trim();
  if (asked && !known(asked)) { console.error(`[check] there is no ${asked}`); process.exit(2); }
  const on = git('rev-parse', '--abbrev-ref', 'HEAD')?.trim();
  const base = asked ?? ['ether-engine', 'origin/main'].find((r) => r !== on && known(r));
  const from = base && git('merge-base', base, 'HEAD')?.trim();
  if (!from) return { why: `no common commit with ${base ?? 'ether-engine or origin/main'}` };
  const z = (s) => s?.split('\0').filter(Boolean);
  // Both sides of a move count, and what is deleted.
  const differ = z(git('diff', '--name-only', '--no-renames', '-z', from)), added = z(git('ls-files', '--others', '--exclude-standard', '-z'));
  const diff = git('-c', 'core.quotePath=false', 'diff', '--no-renames', '--no-ext-diff', '--no-color', '--src-prefix=a/', '--dst-prefix=b/', '-U0', from);
  if (!differ || !added || diff === null) return { why: 'git did not say what changed' };
  return { files: [...new Set([...differ, ...added])].sort(), changed: { ...lines(diff), ...Object.fromEntries(added.map((f) => [f, [[1, Infinity]]])) }, since: `${from.slice(0, 7)} (${base})`, dirty: git('status', '--porcelain') !== '' };
}

function main(args) {
  const at = args.indexOf('--base');
  const asked = at < 0 ? undefined : args[at + 1];
  const odd = args.filter((a, i) => !['--base', '--all', '--dry'].includes(a) && (at < 0 || i !== at + 1));
  if (odd.length || (at >= 0 && (!asked || asked.startsWith('--')))) { console.error('usage: node scripts/check.mjs [--base <ref>] [--all] [--dry]'); process.exit(2); }
  const say = (s) => console.log(`[check] ${s}`);
  const { files = [], changed, since, why, dirty } = changes(asked);
  const { all, steps, left } = choose(files, world(), args.includes('--all') ? 'asked for' : why);
  const prefix = (s) => queue(process.env, undefined, s.cmd[1] === SUITE);
  const shown = (s) => started(s.cmd, prefix(s)).map((w) => (w === process.execPath ? 'node' : /\s/.test(w) ? `"${w}"` : w)).join(' ');
  if (since) say(`${files.length} changed file${files.length === 1 ? '' : 's'} since ${since}${dirty ? ', some of it not committed' : ''}`);
  if (all) say(`everything: ${all}`);
  const leave = () => { for (const l of left) say(`left out  ${l}`); };
  if (args.includes('--dry')) {
    for (const s of steps) say(`would run ${shown(s)}`);
    leave();
    return 0;
  }
  const took = new Map();
  const { passed, failed, unrun } = run(steps, (s) => {
    say(`${s.name}: ${shown(s)}`);
    const [cmd, ...rest] = started(s.cmd, prefix(s));
    const t = Date.now();
    const lint = rest.includes('clippy');
    const r = spawnSync(cmd, rest, { cwd: root, stdio: ['inherit', lint ? 'pipe' : 'inherit', 'inherit'], encoding: 'utf8', maxBuffer: 1 << 30 });
    if (r.error) console.error(`[check] ${cmd}: ${r.error.message}`);
    if (lint && r.stdout) {
      const { mine, old } = fresh(r.stdout, changed);
      for (const m of mine) console.log(m);
      say(`clippy: ${mine.length} on changed lines, ${old} elsewhere`);
      if (mine.length) r.status ||= 1;
    }
    took.set(s, `${((Date.now() - t) / 1000).toFixed(0)} s`);
    return r.status;
  });
  console.log('');
  for (const s of passed) say(`passed    ${s.name}, ${took.get(s)}`);
  if (failed) say(`FAILED    ${failed.name}, ${took.get(failed)}`);
  for (const s of unrun) say(`not run   ${s.name}`);
  leave();
  say(failed ? 'stopped at the first failure' : !steps.length ? 'nothing to run' : all ? 'everything passed' : 'what the change can reach passed; the rest was not run');
  return failed ? 1 : 0;
}
if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
