// Everything that is asked of the weapons, in one go: measures it in the real rules, judges it, and lays it out on one page.
//
//   npm run rig                                  measure, judge, write the page (about a minute once it is built)
//   npm run rig -- --keep before                 the same, and keep it under that name to compare with
//   npm run rig -- --against before              also say what is no longer the same; ends with 1 if something that held no longer does
//   npm run rig -- --only collisions             a part by itself, in seconds: hits, world, collisions, cuts, handling, elements (more than one with commas)
//   npm run rig -- --film [--weapons Sword,Axe]  also film a blow at a guard and at a slime, on the 3090
//   npm run rig -- --play [ROOM]                 how to walk into the lab yourself, and what to say to it
//   --no-build takes the programs as they are; --out DIR puts the page there
//
// A line is `yes`, `no`, or `not yet`: what is wanted and was never built. `not yet` is no fault, and turns by itself when the game does it.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const args = process.argv.slice(2);
const has = (k) => args.includes(k), get = (k, or) => (has(k) && args[args.indexOf(k) + 1] && !args[args.indexOf(k) + 1].startsWith('--') ? args[args.indexOf(k) + 1] : or);
const ROOT = path.resolve(import.meta.dirname, '..');
process.chdir(ROOT);

if (has('--play')) {
    console.log(`In a browser:  npm run dev, then open http://localhost:4116/?lab=5
In a window:   cargo run -p gem_dungeon --release -- --lab 5          (on Windows; the VM has no screen)
A made room:   ?lab=5&lab-room=${get('--play', 'smithy')}

The workbench opens with it: creatures, stuffs to pour and things to set down are on its pages, and Why says which rule did what.
What to try, in this order:
  1  Stand two and a half tiles from a guard and swing the sword: it should strike. At three it should not.
  2  Take a broken sword off the floor and swing it: it strikes only where the stub goes.
  3  Pour oil under a guard in plate and strike the plate with iron. A spark should light it.
  4  Cut a slime through the middle. It should part where the blade went, and both halves should go on.
  5  Charge the maul at a wall, then the knife. The maul should do more.`);
    process.exit(0);
}

const KEPT = '/mnt/d/agent-work/gem-dungeon/weapon-rig';
const out = path.resolve(get('--out', path.join(KEPT, get('--keep', 'now'))));
mkdirSync(out, { recursive: true });
writeFileSync(path.join(out, 'SAFE_TO_DELETE'), `${new Date().toLocaleDateString('sv')} gem-dungeon weapon-rig measurements and page keep-until=none\n`);
const bin = (n) => path.join('target/release/examples', n);
if (!has('--no-build')) {
    const b = spawnSync('scripts/ether-build', ['exec', 'cargo', 'build', '--release', '-p', 'gem_core', '--example', 'rig', '--example', 'swings', '--example', 'weapons', '--example', 'reacts'], { stdio: 'inherit' });
    if (b.status !== 0) { console.error('The programs did not build, so nothing was measured.'); process.exit(b.status ?? 2); }
}
for (const n of ['rig', 'swings', 'weapons', 'reacts']) if (!existsSync(bin(n))) { console.error(`${bin(n)} is not built.`); process.exit(2); }

const run = (name, list) => new Promise((done) => {
    const p = spawn(bin(name), list), text = [], wrong = [];
    p.stdout.on('data', (d) => text.push(d)); p.stderr.on('data', (d) => wrong.push(d));
    p.on('close', (code) => { if (code !== 0) { console.error(`${name} ${list.join(' ')} left with ${code}\n${Buffer.concat(wrong)}`); process.exit(2); } done(Buffer.concat(text).toString()); });
});
const table = (text) => { if (!text) return []; const [head, ...rows] = text.trim().split('\n').filter((l) => l.includes('\t')).map((l) => l.split('\t')); return rows.map((r) => Object.fromEntries(head.map((h, i) => [h, r[i]]))); };
const file = (n) => path.join(out, n);
const MELEE = ['Knife', 'Sword', 'Axe', 'Maul', 'Greatsword', 'Flail', 'Spear', 'Bill', 'Pick', 'Staff'];

const t0 = Date.now();
const PARTS = ['hits', 'world', 'collisions', 'cuts', 'handling', 'elements'], only = get('--only', PARTS.join(',')).split(','), wants = (p) => only.includes(p);
for (const p of only) if (!PARTS.includes(p)) { console.error(`No part is called ${p}: ${PARTS.join(', ')}`); process.exit(2); }
// `swings` and `weapons` share out their own work; the small ones go beside them.
const [swings, hold, meet, cut, blows, wall, laws, played] = await Promise.all([
    wants('hits') ? run('swings', ['--blow', 'light,charged,special', '--map', '--weapon', MELEE.join(','), '--out', file('swings.tsv')]) : '',
    wants('handling') ? run('rig', ['hold']) : '', wants('collisions') ? run('rig', ['meet']) : '', wants('cuts') ? run('rig', ['cut']) : '',
    wants('world') ? run('weapons', ['--out', file('blows.tsv')]).then(() => readFileSync(file('blows.tsv'), 'utf8')) : '',
    wants('world') ? run('weapons', ['--on', 'wall', '--weapon', 'Maul,Knife', '--blow', 'charged', '--out', file('wall.tsv')]).then(() => readFileSync(file('wall.tsv'), 'utf8')) : '',
    wants('elements') ? run('reacts', ['compare']) : '', wants('elements') ? run('reacts', []) : '',
]);
for (const [n, t] of [['hold', hold], ['meet', meet], ['cut', cut], ['elements', played]]) writeFileSync(file(`${n}.tsv`), t);
const S = table(swings.split('\n\n')[0]), H = table(hold), M = table(meet), C = table(cut);
const B = [...table(blows), ...table(wall)];

// ---------------------------------------------------------------- what is asked
const num = (v) => (v === undefined || v === '-' ? NaN : Number(v));
const b = (weapon, blow, on) => B.find((r) => r.weapon === weapon && r.blow === blow && r.on === on) ?? {};
const m = (edge, on) => M.find((r) => r.edge === edge && r.on === on && r.pommel === '0') ?? {};
const maps = Object.fromEntries(swings.split('\n\n').slice(1).map((t) => { const [h, ...r] = t.trim().split('\n'); const [w, k] = h.split(' '); return [`${w} ${k}`, r]; }));
const reach = (w, k) => Math.max(0, ...(maps[`${w} ${k}`] ?? []).filter((l) => l.slice(4).includes('#')).map((l) => Number(l.slice(0, 3))));
const inReach = (w) => S.filter((r) => r.weapon === w).reduce((a, r) => a + num(r['missed over, in reach']), 0) / S.filter((r) => r.weapon === w).reduce((a, r) => a + num(r.cases), 0);
const pct = (v) => `${(100 * v).toFixed(1)}%`;

// [part, what is wanted, whether it is, what was measured, whether it was ever built]
const asked = [];
const ask = (part, id, wanted, is, measured, built = true) => asked.push({ part, id, wanted, is: is ? 'yes' : built ? 'no' : 'not yet', measured });

if (wants('hits')) for (const [w, least] of [['Sword', 2.4], ['Axe', 2.2], ['Flail', 2.4]]) ask('Hits', `reach-${w}`, `The light ${w.toLowerCase()} strikes a guard as far off as its arm brings it: ${least} tiles`, reach(w, 'light') >= least, `strikes to ${reach(w, 'light')} tiles`);
if (wants('hits')) for (const w of MELEE) ask('Hits', `seen-${w}`, `The ${w.toLowerCase()} strikes whoever it is seen to go over within its reach`, inReach(w) <= 0.03, `${pct(inReach(w))} of blows go over a body in reach and miss; 3% is allowed`);

if (wants('world')) {
ask('The world', 'maul-wall', 'A charged maul does more to a wall than a charged knife', num(b('Maul', 'charged', 'wall').grains) > 1.5 * num(b('Knife', 'charged', 'wall').grains), `maul ${b('Maul', 'charged', 'wall').grains}, knife ${b('Knife', 'charged', 'wall').grains} grains of stone`);
ask('The world', 'maul-shove', 'A charged maul sends a guard in plate further than a boot does', num(b('Maul', 'charged', 'clad').shoved) > num(B.find((r) => r.blow === 'kick' && r.on === 'clad')?.shoved), `maul ${b('Maul', 'charged', 'clad').shoved}, kick ${B.find((r) => r.blow === 'kick' && r.on === 'clad')?.shoved} tiles`);
{ const t = B.filter((r) => r.blow === 'throw' && r.on === 'guard' && MELEE.includes(r.weapon)), hit = t.filter((r) => num(r.harm) > 0); ask('The world', 'throws', 'Every weapon that is thrown at a guard hurts them', hit.length === t.length && t.length > 0, `${hit.length} of ${t.length} do`, false); }
}

const lit = (r) => (r.lit === '1' ? 'the oil caught' : r.lit === '0' ? 'nothing caught in three blows' : 'it cannot be bound as an edge yet');
if (wants('collisions')) {
{ const c = M.find((r) => r.pommel === '1' && r.on === 'iron') ?? {}; ask('Collisions', 'staging', 'The oil here can catch: with the Flint Pommel it does', c.lit === '1', lit(c)); }
ask('Collisions', 'iron-iron', 'Iron on iron plate strikes a spark that lights spilt oil', m('Iron', 'iron').lit === '1', lit(m('Iron', 'iron')), false);
ask('Collisions', 'flint-iron', 'Flint on iron plate strikes a spark that lights spilt oil', m('Flint', 'iron').lit === '1', lit(m('Flint', 'iron')), false);
for (const e of ['Bone', 'Wood']) ask('Collisions', `cold-${e}`, `${e} on iron plate lights nothing`, m(e, 'iron').lit === '0', lit(m(e, 'iron')));
ask('Collisions', 'cold-Gold', 'Gold on iron plate lights nothing', m('Gold', 'iron').lit === '0', lit(m('Gold', 'iron')), false);
ask('Collisions', 'iron-stone', 'Iron on plain stone lights no oil', m('Iron', 'stone').lit === '0', lit(m('Iron', 'stone')));
}

const cutOf = (who, w, aside) => { const r = C.find((r) => r.creature === who && r.blow === w && num(r.aside) === aside) ?? {}; return { n: num(r['alive after']), each: (r['share of each'] ?? '').split(' ').map(Number), text: r['share of each'] }; };
if (wants('cuts')) for (const w of ['Sword', 'Axe']) {
    const [mid, side] = [cutOf('Slime', w, 0), cutOf('Slime', w, 0.25)];
    // Halves that come out alike wherever it was cut were not cut: they were kept ready.
    ask('Cut creatures', `parts-${w}`, `A strong ${w.toLowerCase()} cut parts a slime where the blade went`, mid.n >= 2 && side.n >= 2 && Math.abs(mid.each[1] - side.each[1]) > 0.05, `alive after a cut through the middle: ${mid.text}; after one beside it: ${side.text} (shares of the whole)`, false);
}
if (wants('cuts')) { const c = cutOf('Slime', 'Maul', 0); ask('Cut creatures', 'blunt', 'A maul does not part a slime', c.n < 2, `alive after it: ${c.text}`, false); }

if (wants('handling')) { const right = H.filter((r) => { const c = r['called'].toLowerCase(); return c.endsWith(r.weapon.toLowerCase()); }).length; ask('Handling', 'names', 'What lies on the floor is called what it is, by its grains alone', right === H.length, `${right} of ${H.length}: ${H.map((r) => `${r.weapon} is "${r['called'].replace(/^An? /, '')}"`).join(', ')}`, false); }
if (wants('elements')) {
    const [{ rows, same, new: more }] = table(laws), live = table(played).filter((r) => r['not the same'] === '1').length, staged = table(played).filter((r) => /^[01]$/.test(r['not the same'])).length;
    ask('Elements', 'same', 'Numbers alone give every reaction that is written by hand', same === rows, `${same} of ${rows}, and ${more} that nobody wrote`);
    ask('Elements', 'played', 'The real rules play a new reaction with no new code', live > 0, `${live} of the ${staged} that can be poured or lit do something they did not`);
    ask('Elements', 'table', 'The game works its reactions out from numbers', false, 'it reads the written table; the laws are an example beside it', false);
}
for (const r of H.filter((r) => r['called'])) { const by = num(r['windup by grains']), is = num(r['windup given']); ask('Handling', `windup-${r.weapon}`, `The ${r.weapon.toLowerCase()} is as slow as its own grains make it, within a third`, Math.abs(by / is - 1) <= 1 / 3, `${by.toFixed(2)} s by its grains, ${is.toFixed(2)} s given`, false); }

// ---------------------------------------------------------------- against what was kept
const board = file('board.json');
const old = has('--against') ? (() => { const p = path.join(path.isAbsolute(get('--against', '')) ? get('--against') : path.join(KEPT, get('--against', 'before')), 'board.json'); if (!existsSync(p)) { console.error(`Nothing was kept as ${p}.`); process.exit(2); } return JSON.parse(readFileSync(p, 'utf8')); })() : null;
const was = new Map((old ?? []).map((a) => [a.id, a]));
const lost = asked.filter((a) => was.get(a.id)?.is === 'yes' && a.is !== 'yes');
writeFileSync(board, JSON.stringify(asked, null, 1));

// ---------------------------------------------------------------- films
const films = [];
if (has('--film')) {
    const capture = 'target/release/examples/capture';
    if (!existsSync(capture)) spawnSync('scripts/ether-build', ['exec', 'cargo', 'build', '--release', '-p', 'gem_dungeon', '--example', 'capture'], { stdio: 'inherit' });
    for (const on of ['guard', 'slime']) {
        const f = spawnSync('node', ['scripts/weapon-film.mjs', file('films'), '--on', on, '--weapons', get('--weapons', 'Sword,Axe,Maul,Knife')], { encoding: 'utf8' });
        if (f.status === 0) films.push([on, `films/all-${on}-light.mp4`]); else console.error(`No film of the ${on}: ${f.stderr.trim().split('\n').pop()}`);
    }
}

// ---------------------------------------------------------------- the page
const esc = (s) => String(s).replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);
const rows = (list) => (list.length ? `<div class="wide"><table><tr>${Object.keys(list[0]).map((h) => `<th>${esc(h)}</th>`).join('')}</tr>${list.map((r) => `<tr>${Object.values(r).map((v) => `<td>${esc(v ?? '')}</td>`).join('')}</tr>`).join('')}</table></div>` : '');
const drawn = (lines) => `<div class="map">${lines.map((l) => `<div><b>${l.slice(0, 3)}</b>${[...l.slice(4)].map((c) => `<i class="${{ '#': 'h', X: 'x', o: 'o' }[c] ?? 'c'}"></i>`).join('')}</div>`).join('')}</div>`;
const parts = [...new Set(asked.map((a) => a.part))];
const count = (k) => asked.filter((a) => a.is === k).length;
writeFileSync(file('index.html'), `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Weapon rig</title><style>
:root{color-scheme:light dark;--ink:light-dark(#1d2420,#e6e9e2);--back:light-dark(#f5f6f1,#141815);--line:light-dark(#cfd4c9,#343b35);--yes:light-dark(#1f7a4d,#5fc48f);--no:light-dark(#b3361f,#f0846c);--wait:light-dark(#7a6a1f,#d6bf5e)}
body{font:16px/1.5 system-ui,sans-serif;color:var(--ink);background:var(--back);margin:0 auto;max-width:1080px;padding:24px 16px 64px}h1{margin:0}h2{margin:40px 0 8px}
.board{display:grid;gap:0}.board>div{display:grid;grid-template-columns:5.5em 1fr 1fr;gap:12px;padding:8px 0;border-top:1px solid var(--line)}.board b.yes{color:var(--yes)}.board b.no{color:var(--no)}.board b.not{color:var(--wait)}.board span+span{opacity:.75}
.wide{overflow-x:auto}table{border-collapse:collapse;font-size:14px;font-variant-numeric:tabular-nums}th,td{text-align:left;padding:4px 12px 4px 0;border-top:1px solid var(--line);white-space:nowrap}
.maps{display:grid;grid-template-columns:repeat(auto-fill,minmax(210px,1fr));gap:20px}.map div{display:flex;gap:2px;align-items:center;height:13px}.map b{font:11px system-ui;width:24px;font-variant-numeric:tabular-nums}.map i{width:13px;height:11px;background:var(--line);opacity:.4}.map i.h{background:var(--yes);opacity:1}.map i.x{background:var(--no);opacity:1}.map i.o{background:var(--wait);opacity:.8}
video{width:100%}@media(max-width:600px){.board>div{grid-template-columns:4.5em 1fr}.board span+span{grid-column:2}}</style>
<h1>Weapon rig</h1><p>${count('yes')} hold, ${count('no')} do not, ${count('not yet')} are wanted and not built yet. Measured in the real rules in ${((Date.now() - t0) / 1000).toFixed(0)} seconds.${old ? ` Against ${esc(get('--against', 'before'))}: ${lost.length ? `${lost.length} no longer hold` : 'nothing was lost'}.` : ''}</p>
${parts.map((p) => `<h2>${p}</h2><div class="board">${asked.filter((a) => a.part === p).map((a) => { const o = was.get(a.id); return `<div><b class="${a.is.split(' ')[0]}">${a.is}</b><span>${esc(a.wanted)}</span><span>${esc(a.measured)}${o && o.measured !== a.measured ? `<br>before: ${esc(o.is)}, ${esc(o.measured)}` : ''}</span></div>`; }).join('')}</div>`).join('')}
${films.map(([on, f]) => `<h2>A light blow at a ${on}, five times slower</h2><video src="${f}" controls muted loop playsinline></video>`).join('')}
${wants('hits') ? `<h2>Where each blow lands on a guard</h2><p>Down: how many tiles off they stand. Across: how far they are to the left or right of where you look. Green is struck, red is drawn into the body and not struck, yellow is only seen over it.</p>
<div class="maps">${Object.entries(maps).map(([n, l]) => `<div><strong>${n}</strong>${drawn(l)}</div>`).join('')}</div>` : ''}
${H.length ? `<h2>How each weapon handles by its own grains</h2><p>Weight and swing weight are in swords.</p>${rows(H)}` : ''}
${M.length ? `<h2>What an edge does over spilt oil, three light blows</h2>${rows(M)}` : ''}
${C.length ? `<h2>A strong blow at a slime, through the middle and a quarter tile beside it</h2><p>Shares are of all the grains the slime had.</p>${rows(C)}` : ''}</html>`);

for (const p of parts) { console.log(`\n${p}`); for (const a of asked.filter((a) => a.part === p)) console.log(`  ${a.is.padEnd(8)}${a.wanted}  (${a.measured})`); }
console.log(`\n${count('yes')} hold, ${count('no')} do not, ${count('not yet')} not built yet. ${file('index.html')}`);
if (old) { for (const a of asked) { const o = was.get(a.id); if (o && o.is !== a.is) console.log(`  ${a.wanted}: ${o.is} -> ${a.is}`); } if (lost.length) process.exit(1); }
