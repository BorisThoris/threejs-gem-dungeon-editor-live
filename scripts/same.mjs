#!/usr/bin/env node
// Is a run the same in the browser? Plays tapes in the rules built as WebAssembly, in Node, and says where they part.
//   node scripts/same.mjs check      builds them, and plays the tapes that crates/core/tests/same.rs keeps: the test that goes with that one
//   node scripts/same.mjs play <tape>...      node scripts/same.mjs steps <tape> <from> <to>      node scripts/same.mjs sums
//   node scripts/same.mjs page <folder> <tape>...      a page that does all of it in whatever browser opens it, a phone's too. Serve the
//     folder; it is through when its title says "the same" or "PARTS", and has its answers in <pre id="said">, `sums` and `lab` among them.
// --wasm <file> takes another build. It ends with 1 if any tape parts. The same words work for the program built for a desk:
// crates/core/examples/same.rs, which also records tapes.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
let args = process.argv.slice(2);
if (args[0] === 'check') {
  const built = spawnSync('cargo', ['build', '--profile', 'web', '--target', 'wasm32-unknown-unknown', '-p', 'gem_core', '--example', 'same'], { cwd: root, stdio: 'inherit' });
  if (built.status !== 0) process.exit(built.status ?? 1);
  args = ['play', ...['same.tape', 'same-land.tape'].map((t) => path.join(root, 'crates/core/tests', t))];
}
const at = args.indexOf('--wasm');
const file = at < 0 ? path.join(root, 'target/wasm32-unknown-unknown/web/examples/same.wasm') : args.splice(at, 2)[1];
const program = new WebAssembly.Module(fs.readFileSync(file));

/** Each question gets a copy of its own, so that nothing is left over from the one before. */
function ask(words, tape) {
  const { exports: e } = new WebAssembly.Instance(program, {});
  const text = Buffer.from(words.join('\n') + '\n\n' + (tape ? `${path.basename(tape)}\n${fs.readFileSync(tape, 'utf8')}` : ''));
  const from = e.room(text.length);
  new Uint8Array(e.memory.buffer).set(text, from);
  const to = e.asked(from, text.length);
  const n = new DataView(e.memory.buffer).getUint32(to, true);
  return Buffer.from(e.memory.buffer, to + 4, n).toString('utf8');
}
if (args[0] === 'page') {
  const [, to, ...tapes] = args;
  if (!tapes.length) throw new Error('page <folder> <tape>...');
  fs.mkdirSync(to, { recursive: true });
  fs.copyFileSync(file, path.join(to, 'same.wasm'));
  for (const t of tapes) fs.copyFileSync(t, path.join(to, path.basename(t)));
  // What this machine says to the questions that no tape carries its own answer to.
  const here = Object.fromEntries([['sums'], ['floors', '30'], ['lab']].map((q) => [q.join(' '), ask(q)]));
  fs.writeFileSync(path.join(to, 'index.html'), `<!doctype html><meta charset="utf-8"><title>playing</title><pre id="said"></pre><script type="module">
const tapes = ${JSON.stringify(tapes.map((t) => path.basename(t)))}, here = ${JSON.stringify(here).replaceAll('<', '\\u003c')};
const pre = document.getElementById('said'), say = (s) => { pre.textContent += s; };
const program = await WebAssembly.compile(await (await fetch('same.wasm')).arrayBuffer());
async function ask(words, name) {
  const { exports: e } = await WebAssembly.instantiate(program, {});
  const text = new TextEncoder().encode(words.join('\\n') + '\\n\\n' + (name ? name + '\\n' + await (await fetch(name)).text() : ''));
  const from = e.room(text.length);
  new Uint8Array(e.memory.buffer).set(text, from);
  const to = e.asked(from, text.length);
  return new TextDecoder().decode(new Uint8Array(e.memory.buffer, to + 4, new DataView(e.memory.buffer).getUint32(to, true)));
}
let wrong = 0;
say(navigator.userAgent + '\\n');
for (const [q, was] of Object.entries(here)) {
  const now = (await ask(q.split(' '))).split('\\n'), other = was.split('\\n').map((l, k) => [l, now[k]]).filter(([a, b]) => a !== b);
  // The machine's own functions may differ: that is why nobody asks them.
  const ours = other.filter(([l]) => q !== 'sums' || /^(sine|cosine|tangent|arc|hypotenuse|exponential|logarithm|power_of|cube_root|raised|larger|smaller|stable|sqrt|rem_|fract|round|floor|a \\*|f64|to i32)/.test(l));
  wrong += ours.length;
  say(q + ': ' + (ours.length ? 'PARTS\\n' + ours.map((p) => p.join('\\n  here ')).join('\\n') : 'the same') + '\\n');
}
for (const t of tapes) { const s = await ask(['play'], t); if (!s.includes(': the same')) wrong++; say(s); await new Promise((r) => setTimeout(r)); }
document.title = wrong ? 'PARTS ' + wrong : 'the same';
</script>
`);
  console.log(`${to}: index.html, same.wasm and ${tapes.length} tapes`);
  process.exit();
}
const say = (s) => { process.stdout.write(s); if (/: (?!the same)/.test(s) && args[0] === 'play') process.exitCode = 1; };
if (args[0] === 'play') { if (args.length < 2) throw new Error('no tapes'); for (const f of args.slice(1)) say(ask(['play'], f)); }
else say(ask(args, args[0] === 'steps' ? args[1] : null));
