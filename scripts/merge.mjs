#!/usr/bin/env node
// Merges a branch into the current one, and settles in Rust files what git leaves in conflict, word by word.
//
//   node scripts/merge.mjs <branch> [-m <message>]
//
// It never guesses. What it cannot settle keeps git's own markers and is named with file, line and reason; the merge then
// stays open and nothing is committed. Exit: 0 merged, 1 something is left to settle, 2 not begun.
//
// Settled: the two sides changed different words; or both put something in at one place, and each put in whole things of a
// kind whose order says nothing: definitions, enum variants, fields, elements, match arms, `|` alternatives, comment lines.
// Both are kept, always the current branch's first, so that lists that go together in several files stay in step. (What
// casts an enum to a number, as the floor fingerprint does, sees new variants in that order.)
// Refused too, where git sees no conflict: one name both gave to one place of a file, or to one type of a crate.
// Refused: both changed the same words; one took out what the other changed; both added one name; and wherever the order
// says something: statements (they draw from one rng), arguments, #[repr] fields, arms with a guard or that catch all,
// elements that are numbers or call methods. Everything that is not Rust text is left to git.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { raise } from './version.mjs';

class Unsettled extends Error {}
const no = (why) => { throw new Unsettled(why); };

// ---- Words

const WORD = /[\p{L}\p{N}_]+/uy, NUMBER = /\d\w*(?:\.\d\w*|\.(?![.\w]))?/y, SPACE = /\s*/y;
const STRING = /b?c?"(?:[^"\\]|\\[^])*"|b?'(?:[^'\\\n]|\\(?:u\{[^}]*\}|x..|.))'/uy, RAW = /[bc]?r(#*)"[^]*?"\1/y;
const SIGN = /::|=>|->|\|\||&&|\.\.=?|[=!<>+\-*/%^&|]=|[^]/uy;

/** Rust text as words: `t` the word, `pre` the space before it, `note` whether it is in a comment. A comment is cut into
 *  words too, and the end of a line comment is one, for it means something. A string is one word. */
export function lex(text) {
  const words = [];
  let i = 0, line = false, depth = 0;
  const eat = (re) => { re.lastIndex = i; return re.exec(text)?.[0]; };
  for (;;) {
    let pre = eat(SPACE);
    const end = line ? pre.indexOf('\n') : -1;
    if (end >= 0) pre = pre.slice(0, end);
    i += pre.length;
    if (i >= text.length) {
      if (depth) no('a comment that does not end');
      return { words, tail: pre, line };
    }
    let t, note = line || depth > 0;
    if (end >= 0) { t = '\n'; line = false; }
    else if (depth) {
      t = text.startsWith('*/', i) || text.startsWith('/*', i) ? text.slice(i, i + 2) : eat(WORD) ?? eat(SIGN).slice(0, 1);
      depth += t === '/*' ? 1 : t === '*/' ? -1 : 0;
    } else if (line) t = eat(WORD) ?? String.fromCodePoint(text.codePointAt(i));
    else if (text.startsWith('//', i)) { t = /\/\/[/!]?/y.exec(text.slice(i))[0]; line = note = true; }
    else if (text.startsWith('/*', i)) { t = '/*'; depth = 1; note = true; }
    else {
      t = eat(RAW) ?? eat(STRING) ?? eat(NUMBER) ?? eat(WORD) ?? eat(SIGN);
      if (t === '"') no('a string that does not end');
    }
    words.push({ t, pre, note });
    i += t.length;
  }
}
const write = (words) => words.map((w) => w.pre + w.t).join('');
const same = (a, b) => a.t === b.t && a.note === b.note;
const sameAll = (a, b) => a.length === b.length && a.every((w, i) => same(w, b[i]));
const isWord = (w) => /[\p{L}\p{N}_"]/u.test(w.t);
const plain = (words) => words.filter((w) => !w.note).map((w) => w.t).join(' ');

/** Which words of `a` are which of `b`: pairs [i, j]. A break costs something, so what was rewritten stays in one piece
 *  and is not strung out over its commas. */
function align(a, b) {
  let s = 0, n = a.length, m = b.length;
  while (s < n && s < m && same(a[s], b[s])) s += 1;
  while (n > s && m > s && same(a[n - 1], b[m - 1])) { n -= 1; m -= 1; }
  const N = n - s, M = m - s, W = M + 1, pairs = [];
  if (N * M > 6e7) no('too long to compare');
  for (let i = 0; i < s; i++) pairs.push([i, i]);
  if (N && M) {
    // 0: this pair is the same word; 1: a word of `a` alone; 2: a word of `b` alone. `from` holds where each came from.
    const open = 2, low = -1e9;
    let was = [0, 1, 2].map(() => new Int32Array(W).fill(low)), now = [0, 1, 2].map(() => new Int32Array(W));
    const from = new Uint8Array((N + 1) * W);
    const best = (x, y, z) => (x >= y && x >= z ? 0 : y >= z ? 1 : 2);
    for (let i = 0; i <= N; i++) {
      for (let j = 0; j <= M; j++) {
        if (!i && !j) { now[0][0] = 0; now[1][0] = now[2][0] = low; continue; }
        let f = 0;
        now[0][j] = now[1][j] = now[2][j] = low;
        if (i && j && same(a[s + i - 1], b[s + j - 1])) {
          const k = best(was[0][j - 1], was[1][j - 1], was[2][j - 1]);
          now[0][j] = was[k][j - 1] + (isWord(a[s + i - 1]) ? 3 : 1); f |= k;
        }
        if (i) { const k = best(was[0][j] - open, was[1][j], was[2][j] - open); now[1][j] = was[k][j] - (k === 1 ? 0 : open); f |= k << 2; }
        if (j) { const k = best(now[0][j - 1] - open, now[1][j - 1] - open, now[2][j - 1]); now[2][j] = now[k][j - 1] - (k === 2 ? 0 : open); f |= k << 4; }
        from[i * W + j] = f;
      }
      [was, now] = [now, was];
    }
    const mid = [];
    let i = N, j = M, k = best(was[0][M], was[1][M], was[2][M]);
    while (i || j) {
      const f = from[i * W + j], next = (f >> (2 * k)) & 3;
      if (k === 0) mid.push([s + --i, s + --j]); else if (k === 1) i -= 1; else j -= 1;
      k = next;
    }
    pairs.push(...mid.reverse());
  }
  for (let i = 0; n + i < a.length; i++) pairs.push([n + i, m + i]);
  return pairs;
}

/** What a side did: at `s` to `e` of the base it has its own words `i` to `j` instead. What is only put in can often be read
 *  as put in a little earlier or later (`A, [B,] C` or `A[, B], C`): `lo` and `hi` are how far. */
function edits(base, side) {
  const out = [];
  let s = 0, i = 0;
  for (const [p, q] of [...align(base, side), [base.length, side.length]]) {
    if (p > s || q > i) {
      const e = { s, e: p, i, j: q, lo: 0, hi: 0 };
      if (s === p) {
        while (s + e.lo > 0 && i + e.lo > 0 && same(base[s + e.lo - 1], side[q + e.lo - 1]) && same(base[s + e.lo - 1], side[i + e.lo - 1])) e.lo -= 1;
        while (s + e.hi < base.length && q + e.hi < side.length && same(base[s + e.hi], side[i + e.hi]) && same(base[s + e.hi], side[q + e.hi])) e.hi += 1;
      }
      out.push(e);
    }
    s = p + 1; i = q + 1;
  }
  return out;
}

// ---- What two sides put in at one place

const CLOSES = { '(': ')', '[': ']', '{': '}' };
const isOpen = (w) => !w.note && w.t in CLOSES;
const isClose = (w) => !w.note && /^[)\]}]$/.test(w.t);

/** What the end of these words is inside of: comment, file, block, match, enum, struct, literal, use, impl, macro, or ( or [. */
function inside(words) {
  const last = words.at(-1);
  if (last?.note && last.t !== '\n' && last.t !== '*/') return { kind: 'comment' };
  const code = words.filter((w) => !w.note), stack = [];
  code.forEach((w, i) => {
    if (isOpen(w)) stack.push(i);
    else if (isClose(w) && CLOSES[code[stack.pop()]?.t] !== w.t) no('brackets that do not match before it');
  });
  return stack.length ? holds(code, stack.at(-1)) : { kind: 'file' };
}
/** What the bracket at `at` holds, by what stands before it: that is `head`. */
function holds(code, at) {
  const head = [];
  for (let i = at - 1, deep = 0; i >= 0; i--) {
    if (isClose(code[i])) { if (!deep && code[i].t === '}') break; deep += 1; }
    else if (isOpen(code[i])) { if (!deep) break; deep -= 1; }
    else if (!deep && code[i].t === ';') break;
    head.unshift(code[i].t);
  }
  if (head.at(-1) === '!' || (head.at(-2) === '!' && isWord(code[at - 1]))) return { kind: 'macro', open: code[at].t };
  if (code[at].t !== '{') return { kind: code[at].t };
  if (head.includes('impl') && !head.includes('fn')) return { kind: 'impl', head: head.join(' ') };
  const key = head.findLast((t) => /^(match|if|else|for|while|loop|fn|enum|struct|union|trait|mod|use|unsafe|move|async|const)$/.test(t));
  const kind = { match: 'match', enum: 'enum', struct: 'struct', union: 'struct', trait: 'impl', mod: 'file', use: 'use' }[key];
  if (kind) return { kind, repr: head.includes('repr'), head: head.join(' ') };
  return { kind: /^([\p{Lu}]\w*|>)$/u.test(head.at(-1) ?? '') && !/^(if|for|while|fn)$/.test(key ?? '') ? 'literal' : 'block' };
}

/** Cuts words into things that end where `ends` says; each is its words with the comments before it. */
function cut(words, ends) {
  const out = [];
  let one = [], depth = 0;
  words.forEach((w, i) => {
    one.push(w);
    if (isOpen(w)) depth += 1;
    if (isClose(w) && --depth < 0) no('what was put in cuts through brackets');
    if (!depth && !w.note && ends(w, () => { let k = i + 1; while (words[k]?.note) k += 1; return words[k]; }, one)) { out.push(one); one = []; }
  });
  if (depth) no('what was put in cuts through brackets');
  if (one.some((w) => !w.note)) { out.push(one); one = []; }
  // A comment left over belongs to the last thing if it is on its line, else to what comes after.
  if (one.length && (!out.length || one[0].pre.includes('\n') || one.filter((w) => w.t === '\n').length > 1)) no('a comment was put in without what it is about');
  return { out, rest: one };
}

/** The code of a thing without its attributes and how far it is seen. */
function bare(words) {
  let code = words.filter((w) => !w.note).map((w) => w.t);
  const skip = () => { let d = 0, i = 0; do { d += /^[([]$/.test(code[i]) ? 1 : /^[)\]]$/.test(code[i]) ? -1 : 0; i += 1; } while (d && i < code.length); code = code.slice(i); };
  while (code[0] === '#') { code = code.slice(1); skip(); }
  if (code[0] === 'pub') { code = code.slice(1); if (code[0] === '(') skip(); }
  return code;
}

/** Definitions one by one: what each is, and its name. */
function defined(words) {
  const begins = (one) => { let c = bare(one); while (/^(unsafe|async|default)$/.test(c[0]) || (c[0] === 'const' && /^(fn|unsafe|async)$/.test(c[1] ?? ''))) c = c.slice(1); return c; };
  const { out } = cut(words, (w, _, one) => w.t === ';' || (w.t === '}' && /^(fn|struct|enum|union|trait|impl|mod)$/.test(begins(one)[0])));
  return out.map((one) => {
    const c = begins(one), head = c.slice(0, c.indexOf('{')).join(' ');
    if (!/^(fn|struct|enum|union|trait|impl|mod|const|static|type|use)$/.test(c[0]) || !/^[;}]$/.test(c.at(-1))) return { c };
    const line = one[0].line;
    return { c, line, name: c[0] === 'use' ? c.join(' ') : c[0] === 'impl' ? head : c[1] === 'mut' ? c[2] : c[1] };
  });
}
/** The names two sides must not share. The methods of an `impl` count, not the `impl`. */
function definitions(words) {
  return defined(words).flatMap(({ c, name }) => {
    if (!name) no('what was put in is not whole definitions');
    return c[0] !== 'impl' || name.includes(' for ') ? [name] : c.flatMap((t, i) => (t === 'fn' ? [`${name} ${c[i + 1]}`] : []));
  });
}

/** The things in a list with commas: their names, and whether a comma stands before and after them. */
function listed(words, { kind, repr }) {
  if (repr && kind === 'struct') no('the order of #[repr] fields is their meaning');
  const code = words.filter((w) => !w.note), first = code[0]?.t === ',';
  if (first) { const i = words.findIndex((w) => !w.note); words = [...words.slice(0, i), ...words.slice(i + 1)]; }
  const arm = (one) => kind === 'match' && one.at(-1).t === '}' && blockArm(one);
  const { out } = cut(words, (w, next, one) => w.t === ',' || (arm(one) && next()?.t !== ','));
  if (!out.length) no('both put in a comma');
  const last = out.at(-1).findLast((w) => !w.note), names = [];
  for (const one of out) {
    const c = bare(one);
    if (c.at(-1) === ',') c.pop();
    if (!c.length) no('what was put in is not whole');
    let depth = 0;
    const top = c.filter((t) => { if (/^[)\]}]$/.test(t)) depth -= 1; const is = !depth; if (t in CLOSES) depth += 1; return is; });
    if (top.includes(';')) no('both put in statements at one place, and those go in turn');
    if (top.includes('=>') !== (kind === 'match')) no('what was put in is not whole');
    if (kind === 'match') names.push(...arms(c.slice(0, c.indexOf('=>'))));
    else if (kind === 'enum' || kind === 'struct') names.push(c[0]);
    else if (kind === 'use') names.push(c.join(' '));
    else {
      if (c[0] === '..') no('what a literal takes from another has to stand last');
      if (kind !== 'literal' && /^[-\d]/.test(c[0])) no('numbers in a list go by their place');
      if (c.some((t, i) => t === '?' || t === 'mut' || (t === '.' && /^[a-z_]/.test(c[i + 1] ?? '') && c.slice(i + 2).find((x) => x !== '::') === '(' ))) no('elements that call something are worked out in turn');
      names.push(kind === 'literal' ? c[0] : c.join(' '));
    }
  }
  return { names, first, last: last.t === ',' || arm(out.at(-1)) };
}
function blockArm(one) {
  const c = one.filter((w) => !w.note);
  let depth = 0;
  for (let i = 0; i < c.length; i++) {
    if (!depth && c[i].t === '=>') return c[i + 1]?.t === '{';
    if (isOpen(c[i])) depth += 1; else if (isClose(c[i])) depth -= 1;
  }
  return false;
}
/** The names a match arm answers to. Two arms may change places only if neither can take what the other is for. */
function arms(pattern, whole = false) {
  if (pattern.includes('if') || pattern.some((t) => t.startsWith('..')) || pattern.includes('@')) no('an arm with a guard or a range: the first that fits is taken');
  const out = [[]];
  let depth = 0;
  for (const t of pattern) {
    if (t === '|' && !depth) { out.push([]); continue; }
    depth += t in CLOSES ? 1 : /^[)\]}]$/.test(t) ? -1 : 0;
    out.at(-1).push(t);
  }
  return out.filter((p) => p.length).map((p) => {
    const by = whole || /^[([&]$/.test(p[0]) ? p : p.slice(0, p.findIndex((t) => t in CLOSES) >>> 0);
    if (/^[([&]$/.test(p[0]) ? p.some((t) => /^[a-z_]/.test(t)) : p.length === 1 && /^[a-z_]/.test(p[0]) && !/^(true|false)$/.test(p[0])) no('an arm that catches more than its own: the first that fits is taken');
    return by.join(' ');
  });
}
/** Alternatives between `|`. */
function alternatives(words, comment) {
  const t = words.map((w) => w.t), first = t[0] === '|', last = t.at(-1) === '|';
  if (first === last) return null;
  const names = [[]];
  let depth = 0;
  for (const w of first ? words.slice(1) : words.slice(0, -1)) {
    if (w.note !== comment || w.t === '\n') return null;
    if (w.t === '|' && !depth) names.push([]);
    else {
      if (!comment && !depth && !(isWord(w) || w.t === '::' || w.t in CLOSES || /^[)\]}]$/.test(w.t))) return null;
      depth += w.t in CLOSES ? 1 : /^[)\]}]$/.test(w.t) ? -1 : 0;
      names.at(-1).push(w.t);
    }
  }
  if (depth || names.some((n) => !n.length)) return null;
  return { names: names.map((n) => n.join(' ')), first, last };
}

/** Whether both may stand here, `ours` first; says no if not. `before` is all that comes before the place. */
function bothFit(before, ours, theirs) {
  const at = inside(before), two = [ours, theirs];
  let got;
  if (at.kind === 'comment') got = two.map((w) => alternatives(w, true) ?? no('both put words into one place of a comment'));
  else if (two.every((w) => w.every((x) => x.note))) {
    if (!two.every((w) => w[0].t.startsWith('//') && w[0].pre.includes('\n') && w.at(-1).t === '\n')) no('both put in comments that are not whole lines');
    got = two.map(() => ({ names: [] }));
  } else if (two.every((w) => alternatives(w, false))) got = two.map((w) => alternatives(w, false));
  else if (at.kind === 'macro' && two.every((w) => w.every((x) => x.note || /^\p{L}\w*$/u.test(x.t)))) {
    got = two.map((w) => { cut(w, () => true); return { names: w.filter((x) => !x.note).map((x) => x.t) }; });
  } else if (at.kind === 'file' || at.kind === 'impl') got = two.map((w) => ({ names: definitions(w) }));
  else if (at.kind === 'block') no('both put in statements at one place, and those go in turn');
  else if (at.kind === '(' || (at.kind === 'macro' && at.open !== '[')) no('both put something between the same round brackets, where the place is the meaning');
  else got = two.map((w) => listed(w, at.kind === 'macro' ? { kind: '[' } : at));
  const [a, b] = got;
  if (a.first !== undefined && a.last === b.first) no('the two do not join: a separator too many or too few');
  const twice = a.names.find((n) => b.names.includes(n));
  if (twice) no(`both put in \`${twice}\``);
}

/** What is named twice in one place of a file: definitions, methods, variants, fields, arms. Name to how often and the last line. */
function doubles(text) {
  const { words } = lex(text), code = [], found = new Map(), stack = [];
  let line = 1;
  for (const w of words) {
    line += w.pre.split('\n').length - 1;
    if (!w.note) code.push({ ...w, line });
    line += w.t.split('\n').length - 1;
  }
  const count = (names) => { for (const [k, at] of names) found.set(k, { n: (found.get(k)?.n ?? 0) + 1, at }); };
  const each = (inner, ends, name) => {
    let one = [], depth = 0;
    inner.forEach((w, i) => {
      one.push(w); depth += isOpen(w) ? 1 : isClose(w) ? -1 : 0;
      if (i === inner.length - 1 || (!depth && ends(w, inner[i + 1], one))) { try { name(one); } catch (e) { if (!(e instanceof Unsettled)) throw e; } one = []; }
    });
  };
  const look = (kind, head, inner) => {
    if (kind === 'file' || kind === 'impl') return count(defined(inner).filter((d) => d.name && (d.c[0] !== 'impl' || d.name.includes(' for '))).map((d) => [`${head} | ${d.name}`, d.line]));
    const names = new Map();
    each(inner, (w, next, one) => w.t === ',' || (kind === 'match' && w.t === '}' && next?.t !== ',' && blockArm(one)), (one) => {
      const c = bare(one), by = kind === 'match' ? arms(c.slice(0, c.indexOf('=>')), true) : [c[0]];
      if (kind === 'match' && !c.includes('=>')) return;
      for (const n of by) if (n) names.set(n, [...(names.get(n) ?? []), one[0].line]);
    });
    for (const [n, at] of names) if (at.length > 1) count(at.map((line) => [`${head} | ${n}`, line]));
  };
  code.forEach((w, i) => {
    if (isOpen(w)) stack.push(i);
    if (!isClose(w)) return;
    const at = stack.pop();
    if (w.t !== '}' || at === undefined) return;
    const { kind, head } = holds(code, at);
    if (/^(match|enum|struct|impl|file)$/.test(kind)) look(kind, head, code.slice(at + 1, i));
  });
  look('file', '', code);
  return found;
}
/** Names that stand twice in one place of the result and in neither side: both added them, though not at one spot. */
export function twice(result, ours, theirs) {
  const [r, a, b] = [result, ours, theirs].map(doubles), out = [];
  for (const [k, { n, at }] of r) if (n > Math.max(1, a.get(k)?.n ?? 0, b.get(k)?.n ?? 0)) out.push({ name: k.split(' | ').at(-1), line: at });
  return out;
}

/** The methods a file gives to types, as `impl World lands`. */
function methods(text) {
  try { return [...doubles(text).keys()].filter((k) => /^(.*\] )?impl /.test(k) && !k.includes(' for ')).map((k) => k.replace(/^.*?(?=impl )/, '').replace(' | ', ' ')); } catch (e) { if (!(e instanceof Unsettled)) throw e; return []; }
}
/** Methods both sides gave one type of one crate, in different files, where git can see nothing. `changed` tells of a side
 *  each file it changed: its crate, and its methods now and before. */
function acrossFiles(changed, ours) {
  const added = (side) => {
    const files = changed(side), old = new Set([...files.values()].flatMap(({ crate, was }) => was.map((n) => `${crate}\0${n}`)));
    return new Map([...files].flatMap(([f, { crate, now }]) => now.map((n) => `${crate}\0${n}`).filter((k) => !old.has(k)).map((k) => [k, f])));
  };
  const a = added(ours), b = added('MERGE_HEAD');
  return [...b].filter(([k, f]) => a.has(k) && a.get(k) !== f).map(([k, file]) => ({ name: k.split('\0')[1], file, other: a.get(k) }));
}

// ---- One conflict

/** The space before the first word of theirs, which had `pre`, now that it comes after `last` of ours, where `then` was: on a
 *  line of its own if ours went on to one, with a line free if ours left one. The end of a comment is a line end itself. */
function begin(pre, last, then) {
  const lines = (s) => s.split('\n').length - 1, had = lines(pre) > 0, noted = last.note && last.t === '\n';
  if (!noted && !/^[,;}]$/.test(last.t)) return pre;
  if (noted && had) pre = pre.slice(pre.indexOf('\n') + 1);
  if (!had) return noted || lines(then) ? then : pre;
  return '\n'.repeat(Math.max(0, lines(then) - lines(pre))) + pre;
}

/** Settles one conflict: the text both sides want, and how it was come by. `before` is the file up to it. Throws `Unsettled`. */
export function settle(ours, base, theirs, before = '') {
  // A line end before each, so that the first word of a conflict knows that it begins a line.
  const [o, a, b] = [base, ours, theirs].map((s) => lex(`\n${s}`));
  if (o.line || a.line || b.line) no('it ends inside a comment');
  const head = lex(before), parts = { o: o.words, a: a.words, b: b.words };
  if (head.line) no('it begins inside a comment');
  const A = edits(o.words, a.words), B = edits(o.words, b.words);
  const all = [...A.map((e) => ({ ...e, side: 'a' })), ...B.map((e) => ({ ...e, side: 'b' }))].sort((x, y) => x.s + x.lo - y.s - y.lo);
  const knots = [];
  for (const e of all) {
    const k = knots.at(-1);
    if (k && e.s + e.lo <= k.hi) { k.edits.push(e); k.hi = Math.max(k.hi, e.e + e.hi); } else knots.push({ edits: [e], hi: e.e + e.hi });
  }
  const out = [], shift = { a: 0, b: 0 }, shared = new Map();
  let at = 0, how = 'words', after = -1;
  // The space before a word both have kept: that of the side which changed it.
  const space = (x, y, z) => (y === x ? z : z === x || y === z || y.includes('\n') ? y : z);
  // After what both put in, that of theirs, which stands last.
  const gapAt = (i, x, y, z) => (i === after ? z : space(x, y, z));
  const keep = (to) => { for (; at < to; at++) { const w = parts.o[at]; out.push({ ...w, pre: gapAt(at, w.pre, parts.a[at + shift.a].pre, parts.b[at + shift.b].pre) }); } };
  const apply = (e, by = 0) => { keep(e.s + by); out.push(...parts[e.side].slice(e.i + by, e.j + by)); at = e.e + by; shift[e.side] = e.j - e.e; };
  for (const { edits: es } of knots) {
    const x = es.filter((e) => e.side === 'a'), y = es.filter((e) => e.side === 'b');
    if (!x.length || !y.length) { es.sort((p, q) => p.s - q.s).forEach((e) => apply(e)); continue; }
    const [p] = x, [q] = y, one = x.length === 1 && y.length === 1;
    const mine = (e) => parts[e.side].slice(e.i, e.j);
    if (one && p.s === q.s && p.e === q.e && sameAll(mine(p), mine(q))) {
      if (p.e > p.s && mine(p).some((w) => !w.note && /^\d/.test(w.t))) no('both changed one number alike, and each may have counted only its own');
      for (const w of mine(p)) shared.set(w.t, (shared.get(w.t) ?? 0) + 1);
      apply(p); shift.b = q.j - q.e;
      continue;
    }
    if (!one || p.s !== p.e || q.s !== q.e) no(es.some((e) => e.i === e.j) ? 'one side took out what the other changed' : 'both changed the same words');
    let why, done = false;
    for (let g = Math.max(p.s + p.lo, q.s + q.lo); !done && g <= Math.min(p.s + p.hi, q.s + q.hi); g++) {
      const m = parts.a.slice(p.i + g - p.s, p.j + g - p.s), n = parts.b.slice(q.i + g - q.s, q.j + g - q.s).map((w) => ({ ...w }));
      const kept = out.length, stood = at;
      keep(g);
      try {
        bothFit([...head.words, ...out], m, n);
        n[0].pre = begin(n[0].pre, m.at(-1), parts.a[p.j + g - p.s]?.pre ?? a.tail);
        out.push(...m, ...n);
        shift.a = p.j - p.s; shift.b = q.j - q.s;
        done = true; how = 'both kept'; after = g;
      } catch (e) {
        if (!(e instanceof Unsettled)) throw e;
        why ??= e.message;
        out.length = kept; at = stood;
      }
    }
    if (!done) no(why ?? 'both put something in at one place');
  }
  keep(parts.o.length);
  const text = (write(out) + gapAt(parts.o.length, o.tail, a.tail, b.tail)).slice(1);
  const bad = lost(ours, base, theirs, text, shared);
  if (bad) no(`settling it would have lost something: ${bad}`);
  if (!sameAll(lex(`\n${text}`).words, out)) no('settling it would have run words together');
  return { text, how };
}

const tally = (words) => { const m = new Map(); for (const w of words) m.set(w.t, (m.get(w.t) ?? 0) + 1); return m; };
/** The check after settling, which knows nothing of how it was done: every word is there as often as both sides together make
 *  it (`shared`: words of a change both made alike), and all that a side has, but for what the other took out,
 *  stands in the result in its order, and every run of words it added in one piece. */
export function lost(ours, base, theirs, result, shared = new Map()) {
  const [a, o, b, r] = [ours, base, theirs, result].map((s) => lex(`\n${s}`).words);
  for (const note of [false, true]) {
    const [ca, co, cb, cr] = [a, o, b, r].map((w) => tally(w.filter((x) => x.note === note)));
    const n = (m, t) => m.get(t) ?? 0;
    for (const t of new Set([...ca.keys(), ...cb.keys()])) if (n(cr, t) < n(ca, t) + n(cb, t) - n(co, t) - n(shared, t)) return JSON.stringify(t);
  }
  // As every word is there, a separator missing in one place is one too many in another.
  const code = r.filter((w) => !w.note), two = code.findIndex((w, i) => /^[,|]$/.test(w.t) && code[i + 1]?.t === w.t);
  if (two >= 0) return `what should stand between two \`${code[two].t}\``;
  for (const [side, other] of [[a, b], [b, a]]) {
    const gone = new Set(edits(o, other).flatMap((e) => Array.from({ length: e.e - e.s }, (_, k) => e.s + k)));
    const out = new Set(align(o, side).filter(([i]) => gone.has(i)).map(([, j]) => j));
    let at = 0;
    for (const [i, w] of side.entries()) {
      if (out.has(i)) continue;
      while (at < r.length && !same(r[at], w)) at += 1;
      if (at++ >= r.length) return JSON.stringify(side.slice(i, i + 8).map((x) => x.t).join(' '));
    }
    for (const e of edits(o, side)) {
      // What was put in may have been read as beginning a little earlier or later.
      const runs = Array.from({ length: e.hi - e.lo + 1 }, (_, k) => side.slice(e.i + e.lo + k, e.j + e.lo + k));
      if (!r.some((_, i) => runs.some((run) => run.every((w, k) => r[i + k] && same(w, r[i + k]))))) return JSON.stringify(runs[0].slice(0, 8).map((x) => x.t).join(' '));
    }
  }
  return null;
}

// ---- One file

const CONFLICT = /^<<<<<<< [^\n]*\n([^]*?)^\|\|\|\|\|\|\| [^\n]*\n([^]*?)^=======\n([^]*?)^>>>>>>> [^\n]*(?:\n|$)/gm;
const MARK = /^(<{7}|\|{7}|={7}|>{7})/m;
const lineOf = (text) => text.split('\n').length;

/** Settles a file as `git merge` left it with diff3 markers. `sides` is [ours, base, theirs] whole. Gives the text with what
 *  could be settled settled and git's markers about the rest, and both lists with lines. */
export function settleFile(marked, sides, veto = new Map()) {
  const crlf = marked.includes('\r\n');
  if (crlf) {
    if (/[^\r]\n/.test(marked.replace(/^(<<<<<<<|\|\|\|\|\|\|\||=======|>>>>>>>).*\n/gm, ''))) return refuseAll(marked, 'line ends of two sorts');
    marked = marked.replaceAll('\r\n', '\n');
  }
  sides = sides.map((s) => s.replaceAll('\r\n', '\n'));
  const back = (s) => (crlf ? s.replaceAll('\n', '\r\n') : s);
  // The base may have some, where two branches have merged each other before: only the conflicts that hold them are refused.
  if (MARK.test(sides[0]) || MARK.test(sides[2])) return refuseAll(back(marked), 'the file has lines of its own that look like markers');
  const settled = [], refused = [], woven = new Set(), given = marked;
  // `as` is the file with ours where a conflict is left, to know what a later one stands in.
  let text = '', as = '', from = 0;
  for (const m of marked.matchAll(CONFLICT)) {
    const [whole, a, o, b] = m, gap = marked.slice(from, m.index);
    text += gap; as += gap; from = m.index + whole.length;
    const line = lineOf(text);
    try {
      if (veto.has(m.index)) no(veto.get(m.index));
      if (MARK.test(o)) no('the common ancestor is itself in conflict');
      const r = settle(a, o, b, as);
      settled.push({ line, how: r.how, id: m.index, to: line + r.text.split('\n').length - 2 });
      text += r.text; as += r.text;
      for (const l of `${a}${b}`.split('\n')) woven.add(l.trim());
    } catch (e) {
      if (!(e instanceof Unsettled)) throw e;
      refused.push({ line, why: e.message });
      text += whole; as += a;
    }
  }
  text += marked.slice(from); as += marked.slice(from);
  if (!settled.length && !refused.length) return refuseAll(back(marked), 'no conflict git marks in the text');
  // The whole file once more: every line a side added is there, or was in a conflict and passed the check on words.
  const had = new Set(sides[1].split('\n').map((l) => l.trim())), has = new Set(as.split('\n').map((l) => l.trim()));
  const gone = refused.length ? null : [...sides[0].split('\n'), ...sides[2].split('\n')].map((l) => l.trim()).find((l) => !had.has(l) && !has.has(l) && !woven.has(l));
  let bad = gone && `a line would have been lost: ${gone.slice(0, 80)}`;
  if (!bad && settled.length) try { if (inside(lex(as).words).kind !== 'file') no('brackets do not close'); } catch (e) { if (!(e instanceof Unsettled)) throw e; bad = `settled, the file is not whole: ${e.message}`; }
  if (!bad && !refused.length) {
    const two = twice(text, sides[0], sides[2]);
    for (const { name, line } of two) {
      const in_ = settled.find((s) => line >= s.line && line <= s.to);
      if (in_) return settleFile(back(given), sides, new Map([...veto, [in_.id, `both added \`${name}\``]]));
      refused.push({ line, why: `both added \`${name}\`, and git saw no conflict in it` });
    }
  }
  return bad ? refuseAll(back(marked), bad) : { text: back(text), settled, refused };
}
function refuseAll(text, why) {
  const lines = text.split('\n').flatMap((l, i) => (l.startsWith('<<<<<<< ') ? [i + 1] : []));
  return { text, settled: [], refused: (lines.length ? lines : [1]).map((line) => ({ line, why })) };
}

// ---- The merge

function main(args) {
  const git = (...a) => { const r = spawnSync('git', a, { maxBuffer: 1 << 28 }); if (r.error) throw r.error; return { ok: r.status === 0, raw: r.stdout, out: r.stdout.toString().trim(), err: r.stderr.toString().trim() }; };
  const stop = (code, ...says) => { says.forEach((s) => console.error(s)); process.exit(code); };
  const m = args.indexOf('-m'), message = m >= 0 ? args.splice(m, 2)[1] : null, [branch] = args;
  if (args.length !== 1 || branch.startsWith('-') || (m >= 0 && !message)) stop(2, 'node scripts/merge.mjs <branch> [-m <message>]');
  const top = git('rev-parse', '--show-toplevel');
  if (!top.ok) stop(2, top.err);
  process.chdir(top.out);
  if (git('rev-parse', '-q', '--verify', 'MERGE_HEAD').ok) stop(2, 'A merge is open already. Finish it, or: git merge --abort');
  const dirty = git('status', '--porcelain');
  if (!dirty.ok || dirty.out) stop(2, 'The tree is not clean (files git does not know count too):', dirty.out || dirty.err);
  if (!git('rev-parse', '-q', '--verify', `${branch}^{commit}`).ok) stop(2, `No such branch: ${branch}`);
  const was = git('rev-parse', 'HEAD').out;

  // A remembered resolution would be a guess, and the settling needs the common text.
  const merge = git('-c', 'rerere.enabled=false', '-c', 'merge.conflictStyle=diff3', 'merge', '--no-commit', '--no-ff', '--no-squash', branch);
  if (!git('rev-parse', '-q', '--verify', 'MERGE_HEAD').ok) stop(merge.ok ? 0 : 2, merge.out, merge.err);

  const files = new Map();
  for (const l of git('ls-files', '-u', '-z').raw.toString().split('\0').filter(Boolean)) {
    const [, mode, id, stage, file] = /^(\d+) (\w+) (\d)\t([^]*)$/.exec(l);
    files.set(file, { ...files.get(file), [stage]: { mode, id } });
  }
  const utf8 = (raw) => { const s = raw.toString(); return Buffer.from(s).equals(raw) ? s : null; };
  let left = 0;
  const say = (word, file, line, what) => console.log(`${word}  ${file}:${line}  ${what}`);
  for (const [file, at] of files) {
    let r;
    if (!at[1] || !at[2] || !at[3]) r = { refused: [{ line: 1, why: at[2] && at[3] ? 'both added this file' : at[2] || at[3] ? 'one side deleted or renamed it, the other changed it' : 'renamed or deleted by both' }] };
    else if (!file.endsWith('.rs') || [at[1], at[2], at[3]].some((s) => !s.mode.startsWith('100'))) {
      const text = fs.existsSync(file) && fs.statSync(file).isFile() ? fs.readFileSync(file, 'utf8') : '';
      r = refuseAll(text, 'not Rust text: left to git');
    } else {
      const raw = fs.readFileSync(file), text = utf8(raw), sides = [2, 1, 3].map((s) => utf8(git('cat-file', 'blob', at[s].id).raw));
      r = text === null || sides.includes(null) ? refuseAll(raw.toString(), 'not text') : settleFile(text, sides);
      if (r.text !== text) fs.writeFileSync(file, r.text);
    }
    for (const s of r.settled ?? []) say('settled', file, s.line, s.how);
    for (const s of r.refused) say('REFUSED', file, s.line, s.why);
    left += r.refused.length;
    if (!r.refused.length && !git('add', '--', file).ok) stop(1, `git would not take ${file}. Undo: git merge --abort`);
  }
  // Where git saw no conflict, the two may still have written one name.
  const base = git('merge-base', was, 'MERGE_HEAD').out, changed = (side) => git('diff', '--name-only', '-z', '--diff-filter=M', base, side).raw.toString().split('\0');
  const theirs = new Set(changed('MERGE_HEAD'));
  for (const file of changed(was).filter((f) => f.endsWith('.rs') && theirs.has(f) && !files.has(f) && fs.existsSync(f))) {
    try {
      const [ours, their] = [was, 'MERGE_HEAD'].map((s) => git('cat-file', 'blob', `${s}:${file}`).raw.toString());
      for (const { name, line } of twice(fs.readFileSync(file, 'utf8'), ours, their)) { left += 1; say('REFUSED', file, line, `both added \`${name}\`, and git saw no conflict in it`); }
    } catch (e) { if (!(e instanceof Unsettled)) throw e; left += 1; say('REFUSED', file, 1, `merged by git, but not to be read: ${e.message}`); }
  }
  for (const { name, file, other } of acrossFiles((side) => {
    const names = new Map();
    for (const f of git('diff', '--name-only', '-z', '--no-renames', base, side).raw.toString().split('\0')) {
      const crate = /^(.*?)src\/.*\.rs$/.exec(f)?.[1];
      if (crate === undefined) continue;
      const at = (rev) => { const r = git('cat-file', 'blob', `${rev}:${f}`); return r.ok ? methods(r.raw.toString()) : []; };
      names.set(f, { crate, now: at(side), was: at(base) });
    }
    return names;
  }, was)) {
    const line = fs.existsSync(file) ? fs.readFileSync(file, 'utf8').split('\n').findIndex((l) => new RegExp(`\\bfn ${name.split(' ').at(-1)}\\b`, 'u').test(l)) + 1 : 1;
    left += 1; say('REFUSED', file, line || 1, `both added \`${name}\`, the other in ${other}`);
  }
  if (left) stop(1, `${left} left to settle by hand, at the lines named. Nothing is committed.`, 'Then: git add those files, and git commit. Undo it all: git merge --abort');
  const done = git('commit', '-q', '-m', message ?? `Merge ${branch}`);
  if (!done.ok) stop(1, 'Settled, but git did not commit:', done.out, done.err, 'Undo: git merge --abort');
  console.log(`Merged as ${git('rev-parse', '--short', 'HEAD').out}. Not compiled. What was settled: git show --cc. Undo: git reset --keep ${was.slice(0, 12)}`);
  // What is merged into main goes online with the next push, and the title page says which version it is.
  if (git('branch', '--show-current').out === 'main') {
    try { raise(git('rev-parse', '--show-toplevel').out); } catch (e) { console.log(`The version is not raised: ${e.message}. Then: npm run version:next`); }
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
