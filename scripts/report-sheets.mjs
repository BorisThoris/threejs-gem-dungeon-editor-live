// Turns a folder of pictures, each with a sentence in a `.txt` of the same name, into sheets to read on a phone: three to a
// sheet, newest first, and only what no sheet has shown yet (a picture taken again counts as new).
//
//   node scripts/report-sheets.mjs <folder> [--all] [--peek] [--team NAME] [--per 3]
//
// Sheets go to <folder>/sheets/, and their paths are printed, the newest first. What was shown is kept in sheets/shown.json.
// --peek leaves that as it was; --all shows everything again. Needs ImageMagick (`convert`).
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

const args = process.argv.slice(2);
const has = (k) => args.includes(k);
const get = (k, or) => (has(k) ? args[args.indexOf(k) + 1] : or);
const dir = args[0];
if (!dir || dir.startsWith('--') || !existsSync(dir)) { console.error('report-sheets.mjs <folder> [--all] [--peek] [--team NAME] [--per 3]'); process.exit(2); }
const per = Math.max(1, Number(get('--per', 3)) || 3);
const out = path.join(dir, 'sheets');
const ledger = path.join(out, 'shown.json');
const shown = existsSync(ledger) ? JSON.parse(readFileSync(ledger, 'utf8')) : {};

const WIDE = 1080, EDGE = 32, PAPER = '#15131a';
const im = (list) => {
    const r = spawnSync('convert', list, { encoding: 'utf8', env: { MAGICK_THREAD_LIMIT: '2', ...process.env } });
    if (r.error) throw new Error(`ImageMagick is needed: ${r.error.message}`);
    if (r.status !== 0) throw new Error(r.stderr.trim());
};

const items = [], waiting = [];
for (const f of readdirSync(dir).filter((f) => /\.(png|jpe?g)$/i.test(f))) {
    const at = path.join(dir, f), name = f.replace(/\.\w+$/, ''), [team] = name.split('-');
    if (has('--team') && team !== get('--team')) continue;
    const words = path.join(dir, `${name}.txt`);
    const text = existsSync(words) ? readFileSync(words, 'utf8').replace(/^\uFEFF/, '').replace(/\s+/g, ' ').trim() : '';
    if (!text) { waiting.push(`${f}: no sentence yet`); continue; }
    const key = createHash('sha256').update(readFileSync(at)).digest('hex').slice(0, 16);
    if (!has('--all') && shown[f] === key) continue;
    items.push({ f, at, text, key, team, title: name.replace(/^[^-]+-(\d+-)?/, '').replaceAll('-', ' '), when: statSync(at).mtimeMs });
}
items.sort((a, b) => b.when - a.when || a.f.localeCompare(b.f));

const tmp = mkdtempSync(path.join(tmpdir(), 'report-sheets-'));
const made = [];
try {
    // A percent sign or a backslash would be an order to ImageMagick, and so would an at sign at the start: hence the space.
    const words = (text, size, colour, to) => {
        const plain = text.replaceAll('\\', '\\\\').replaceAll('%', '%%').replace(/^@/, ' @');
        im(['-background', PAPER, '-fill', colour, '-font', 'DejaVu-Sans', '-pointsize', String(size), '-size', `${WIDE - 2 * EDGE}x`, `caption:${plain}`, '-bordercolor', PAPER, '-border', `${EDGE}x10`, to]);
    };
    const good = [];
    for (const [k, i] of items.entries()) {
        const [head, pic, foot, card] = ['h', 'p', 'f', 'c'].map((n) => path.join(tmp, `${n}${k}.png`));
        const clock = new Date(i.when).toTimeString().slice(0, 5);
        try { im([i.at, '-background', PAPER, '-alpha', 'remove', '-resize', `${WIDE}x1000`, '-gravity', 'center', '-extent', `${WIDE}x0`, '+repage', pic]); }
        catch (e) { waiting.push(`${i.f}: cannot be read (${e.message.split('\n')[0]})`); continue; }
        words(`${i.team}: ${i.title}  (${clock})`, 38, '#5ff0dc', head);
        words(i.text, 34, '#f0ece4', foot);
        im([head, pic, foot, '-append', '-bordercolor', PAPER, '-border', '0x16', '+repage', card]);
        good.push({ ...i, card });
    }
    if (good.length) mkdirSync(out, { recursive: true });
    const stamp = new Date().toISOString().replace(/\D/g, '').slice(2, 14);
    for (let n = 0; n < good.length; n += per) {
        const some = good.slice(n, n + per);
        const to = path.join(out, `${stamp}-${String(n / per + 1).padStart(2, '0')}.jpg`);
        im([...some.map((g) => g.card), '-append', '-quality', '90', to]);
        made.push({ to, some });
        for (const g of some) shown[g.f] = g.key;
    }
    if (made.length && !has('--peek')) { writeFileSync(`${ledger}.new`, JSON.stringify(shown, null, 1)); renameSync(`${ledger}.new`, ledger); }
} finally { rmSync(tmp, { recursive: true, force: true }); }

for (const m of made) console.log(`${m.to}   ${m.some.map((g) => g.f).join(', ')}`);
if (!made.length) console.log('Nothing new.');
for (const w of waiting) console.error(`left out: ${w}`);
