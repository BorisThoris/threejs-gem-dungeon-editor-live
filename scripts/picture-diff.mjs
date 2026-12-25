// Compares two folders of pictures of the same names, before a change and after it, and says what differs, the most changed first.
//
//   node scripts/picture-diff.mjs <before> <after> <out>
//
// Exit code 0: all are the same. 1: something differs. 2: it could not be done. All the numbers go to <out>/report.json, and what
// differs is drawn on <out>/sheet-01.jpg and on: before, after and the difference, and under them the biggest small patches enlarged.
// A `<name>.txt` beside a picture may hold sums of parts of the game's world at that moment, as lines of `key value`. When both
// sides have one, it is told whether the rules went another way or only the drawing differs.
// Needs ImageMagick (`convert`), which only reads and writes pictures; the comparing is done here.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/** How the words are decided, all of it here. Nothing is ever let off: one pixel off by one makes a picture differ, and these
 * only choose the word and the order. How far a pixel is off is the largest of its four channels' differences, 1 to 255.
 *   same   every pixel is the same (the files may be packed differently)
 *   faint  no pixel is off by more than `faint`: nobody would see it
 *   wide   pixels off by more than that lie in at least `wide` of the picture's cells (it is cut into `cells`)
 *   local  they lie in fewer
 * The rest are differences too, and come first: `missing` (on one side only), `unreadable`, `size` (another width or height).
 * `rules`: the pictures are the same, but the sums beside them are not. It comes last, and counts as a difference.
 * Within a word the order is by how far all pixels are off, added up and shared over the picture; then by name. */
export const RULES = { faint: 4, wide: 0.25, cells: [16, 9], order: ['missing', 'unreadable', 'size', 'wide', 'local', 'faint', 'rules', 'same'] };

/** Pixels in the same or in touching blocks of this size are one patch: up to 4 apart always, 8 apart never. */
const BLOCK = 4;
/** How many patches are written down of each picture. All are counted. */
const PATCHES = 8;

class Unreadable extends Error {}

/** ImageMagick with bytes in and bytes out. No file name is ever given to it as it is: `%`, `[`, `:` and `@` are orders to it. */
function im(list, input) {
    return new Promise((good, bad) => {
        const p = spawn('convert', list, { stdio: ['pipe', 'pipe', 'pipe'], env: { ...process.env, MAGICK_THREAD_LIMIT: '1' }, windowsHide: true });
        const out = [], err = [];
        p.stdout.on('data', (b) => out.push(b));
        p.stderr.on('data', (b) => err.push(b));
        p.stdin.on('error', () => {}); // It stopped reading: its exit code says why.
        p.on('error', (e) => bad(new Error(`ImageMagick is needed: ${e.message}`)));
        p.on('close', (code) => {
            const said = Buffer.concat(err).toString().trim();
            // A warning counts: a picture cut off halfway is read with no more than that.
            if (code !== 0 || said) bad(new Unreadable(said.split('\n')[0].replace(/^convert\S*: | [`@].*/g, '') || `convert ended with ${code}`)); else good(Buffer.concat(out));
        });
        p.stdin.end(input);
    });
}

const SIGN = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
/** Width and height as a PNG's head gives them. Also looks whether its end is there, so that a broken file is told from a whole one undecoded. */
function head(bytes) {
    if (bytes.length < 45 || !bytes.subarray(0, 8).equals(SIGN)) throw new Unreadable(bytes.length ? 'not a PNG' : 'an empty file');
    if (bytes.toString('latin1', bytes.length - 8, bytes.length - 4) !== 'IEND') throw new Unreadable('cut off before its end');
    return { w: bytes.readUInt32BE(16), h: bytes.readUInt32BE(20), depth: bytes[24] };
}

async function decode(bytes) {
    const { w, h, depth } = head(bytes);
    // Reading it with 8 would drop differences unsaid.
    if (depth > 8) throw new Unreadable(`${depth} bits a channel, and only 8 are compared`);
    let px = await im(['png:-', '-depth', '8', 'rgba:-'], bytes);
    if (px.length !== w * h * 4) throw new Unreadable(`${px.length} bytes of pixels for ${w}x${h}`);
    if (px.byteOffset % 4) px = Buffer.from(new Uint8Array(px).buffer);
    return { w, h, px };
}

/** How far each pixel is off, 0 to 255. */
export function offs(a, b) {
    const n = a.w * a.h, off = new Uint8Array(n), p = a.px, q = b.px;
    const pw = new Uint32Array(p.buffer, p.byteOffset, n), qw = new Uint32Array(q.buffer, q.byteOffset, n);
    for (let i = 0; i < n; i++) {
        if (pw[i] === qw[i]) continue;
        const k = i * 4;
        off[i] = Math.max(Math.abs(p[k] - q[k]), Math.abs(p[k + 1] - q[k + 1]), Math.abs(p[k + 2] - q[k + 2]), Math.abs(p[k + 3] - q[k + 3]));
    }
    return off;
}

/** The pixels off by more than `over`: how many, how far, the box around them, and the patches they fall into, the biggest first. */
function gather(off, w, h, over) {
    const bw = Math.ceil(w / BLOCK), bh = Math.ceil(h / BLOCK);
    const blocks = Array(bw * bh);
    const add = (t, s) => {
        t.pixels += s.pixels; t.sum += s.sum; t.largest = Math.max(t.largest, s.largest);
        t.x0 = Math.min(t.x0, s.x0); t.y0 = Math.min(t.y0, s.y0); t.x1 = Math.max(t.x1, s.x1); t.y1 = Math.max(t.y1, s.y1);
    };
    const none = () => ({ pixels: 0, sum: 0, largest: 0, x0: w, y0: h, x1: -1, y1: -1 });
    for (let y = 0, i = 0; y < h; y++) for (let x = 0; x < w; x++, i++) {
        const d = off[i];
        if (d <= over) continue;
        add(blocks[Math.floor(y / BLOCK) * bw + Math.floor(x / BLOCK)] ??= none(), { pixels: 1, sum: d, largest: d, x0: x, y0: y, x1: x, y1: y });
    }
    const all = none(), patches = [], done = new Uint8Array(bw * bh);
    for (let s = 0; s < blocks.length; s++) {
        if (!blocks[s] || done[s]) continue;
        const patch = none(), todo = [s];
        done[s] = 1;
        while (todo.length) {
            const at = todo.pop(), x = at % bw, y = (at - x) / bw;
            add(patch, blocks[at]);
            for (let v = Math.max(0, y - 1); v <= Math.min(bh - 1, y + 1); v++) for (let u = Math.max(0, x - 1); u <= Math.min(bw - 1, x + 1); u++) {
                const to = v * bw + u;
                if (blocks[to] && !done[to]) { done[to] = 1; todo.push(to); }
            }
        }
        add(all, patch);
        patches.push(patch);
    }
    patches.sort((a, b) => b.sum - a.sum || a.y0 - b.y0 || a.x0 - b.x0);
    const told = (t) => ({ pixels: t.pixels, largest: t.largest, mean: round(t.sum / t.pixels), box: { x: t.x0, y: t.y0, w: t.x1 - t.x0 + 1, h: t.y1 - t.y0 + 1 } });
    return { ...(all.pixels ? told(all) : { pixels: 0 }), sum: all.sum, patches: patches.length, biggest: patches.slice(0, PATCHES).map(told) };
}
const round = (v) => Number(v.toPrecision(4));

/** In what share of the picture's cells a pixel is off by more than nobody would see. */
function spread(off, w, h) {
    const [across, down] = RULES.cells, hit = new Set();
    for (let y = 0, i = 0; y < h; y++) for (let x = 0; x < w; x++, i++) if (off[i] > RULES.faint) hit.add(Math.floor(y * down / h) * across + Math.floor(x * across / w));
    return hit.size / (Math.min(across, w) * Math.min(down, h));
}

/** The sums beside a picture, or null when there is no such file or it is something else, such as a sentence. */
function sums(at) {
    let text;
    try { text = readFileSync(at, 'utf8'); } catch (e) { if (e.code === 'ENOENT') return null; throw e; }
    const lines = text.replace(/^\uFEFF/, '').split(/\r?\n/).filter((l) => l.trim()).map((l) => l.trim().split(/\s+/));
    if (!lines.length || lines.some((l) => l.length !== 2)) return null;
    const all = new Map();
    for (const [k, v] of lines) all.set(k, all.has(k) ? `${all.get(k)} ${v}` : v);
    return all;
}

/** Every key whose sum is not the same on both sides, or null when a side has no sums. */
function parted(before, after) {
    if (!before || !after) return null;
    return [...new Set([...before.keys(), ...after.keys()])].filter((k) => before.get(k) !== after.get(k));
}

const read = (at) => { try { return { bytes: readFileSync(at) }; } catch (e) { return e.code === 'ENOENT' ? { missing: true } : { bad: e.code ?? e.message }; } };

/** One picture of both folders: what is said of it, and the pictures themselves for whoever draws them. */
async function pair(name, dirs, differences) {
    const files = dirs.map((d) => read(path.join(d, name)));
    const item = { name, word: 'same' }, sides = ['before', 'after'];
    const beside = dirs.map((d) => sums(path.join(d, name.replace(/\.png$/i, '.txt'))));
    const rules = parted(...beside);
    if (rules) item.rules = rules;
    const pics = [null, null], bad = [];
    const one = files.findIndex((f) => f.missing);
    // The same to the byte is not decoded, only looked at from outside: two halves of a file are not a picture that stayed as it was.
    const twin = files.every((f) => f.bytes) && files[0].bytes.equals(files[1].bytes);
    for (const [k, f] of files.entries()) {
        if (f.missing) continue;
        try {
            if (f.bad) throw new Unreadable(f.bad);
            if (twin) head(f.bytes); else pics[k] = await decode(f.bytes);
        } catch (e) { if (!(e instanceof Unreadable)) throw e; bad.push(`${sides[k]}: ${e.message}`); }
    }
    if (bad.length) item.unreadable = bad;
    if (one >= 0) { item.word = 'missing'; item.missing = sides[one]; return { item, pics }; }
    if (bad.length) { item.word = 'unreadable'; return { item, pics }; }
    let off;
    if (!twin) {
        const [a, b] = pics;
        if (a.w !== b.w || a.h !== b.h) { item.word = 'size'; item.sizes = pics.map((p) => `${p.w}x${p.h}`); return { item, pics }; }
        off = differences(a, b);
        if (!(off instanceof Uint8Array) || off.length !== a.w * a.h) throw new Error("invalid pixel comparison");
        const { sum, ...all } = gather(off, a.w, a.h, 0);
        if (all.pixels) {
            const cells = spread(off, a.w, a.h);
            item.word = all.largest <= RULES.faint ? 'faint' : cells >= RULES.wide ? 'wide' : 'local';
            Object.assign(item, { size: `${a.w}x${a.h}`, share: all.pixels / (a.w * a.h), amount: sum / (a.w * a.h), cells: round(cells) }, all);
            // What can be seen, apart from a faint veil over the rest that would make one patch of everything.
            if (item.word !== 'faint') { const { sum: _, ...seen } = gather(off, a.w, a.h, RULES.faint); item.seen = seen; }
        }
    }
    if (item.word === 'same' && rules?.length) item.word = 'rules';
    return { item, pics, off };
}

const count = (n, one) => `${n} ${one}${n === 1 ? '' : one.endsWith('tch') ? 'es' : 's'}`;
/** A share of a picture. One pixel is never "0%", and all but one never "100%". */
const percent = (v) => (v < 0.0001 ? 'under 0.01%' : v < 1 && v > 0.999 ? 'over 99.9%' : `${Number((v * 100).toPrecision(v < 0.1 ? 2 : 3))}%`);
const box = (b) => `${b.w}x${b.h} at ${b.x},${b.y}`;

/** What is said of one picture, without its name. */
export function told(i) {
    const said = [];
    if (i.word === 'missing') said.push(`missing: no picture ${i.missing}`);
    if (i.unreadable) said.push(`cannot be read, ${i.unreadable.join('; ')}`);
    if (i.word === 'size') said.push(`another size: ${i.sizes.join(' before, ')} after`);
    if (i.pixels) {
        said.push(`${i.word}: ${count(i.pixels, 'pixel')} (${percent(i.share)}), off by ${i.largest} at most and ${i.mean} on average, in ${count(i.patches, 'patch')}, box ${box(i.box)}`);
        if (i.patches > 1) said.push(`biggest patch ${box(i.biggest[0].box)}`);
        if (i.seen && i.seen.pixels < i.pixels) said.push(`off by more than ${RULES.faint}: ${count(i.seen.pixels, 'pixel')}, most of it ${box(i.seen.biggest[0].box)}`);
    }
    if (i.word === 'rules') said.push('the picture is the same');
    if (i.rules?.length) said.push(`the rules went another way, in: ${i.rules.join(', ')}`);
    else if (i.rules && i.pixels) said.push('only the drawing differs');
    return said.join('; ');
}

/** A sheet is at most 2000 a side, so that it can be looked at whole. Panels stand three to a row, enlarged patches two to a panel. */
const SIDE = 2000, EDGE = 16, GAP = 12, PANEL = [648, 640], CUT = [318, 240], LABEL = 30;
const PAPER = [21, 19, 26], EMPTY = [44, 40, 54], BOX = [95, 240, 220], WINDOW = [240, 236, 228];
const NAME = { size: 28, step: 36, colour: '#5ff0dc' }, WORDS = { size: 20, step: 28, colour: '#f0ece4' };

/** A picture of `h` rows as wide as a sheet, on which other pictures (three bytes a pixel) are put. */
function canvas(h) {
    const px = Buffer.alloc(SIDE * h * 3);
    const fill = (x, y, w, tall, colour) => { for (let v = Math.max(0, y); v < Math.min(h, y + tall); v++) for (let u = Math.max(0, x); u < Math.min(SIDE, x + w); u++) { const o = (v * SIDE + u) * 3; px[o] = colour[0]; px[o + 1] = colour[1]; px[o + 2] = colour[2]; } };
    fill(0, 0, SIDE, h, PAPER);
    return {
        px, h, fill,
        put(pic, x, y) { for (let v = 0; v < pic.h; v++) pic.px.copy(px, ((y + v) * SIDE + x) * 3, v * pic.w * 3, (v + 1) * pic.w * 3); },
        /** A frame around a box of a picture that is drawn `scale` times as large within `at`. Never too small to see, and kept inside. */
        frame(at, b, scale, thick, colour) {
            const near = (lo, len, from, size) => {
                const mid = from + (lo + len / 2) * scale, half = Math.max(7, len * scale / 2 + thick + 2);
                const a = Math.max(from, Math.round(mid - half)), z = Math.min(from + size, Math.round(mid + half));
                return [a, z - a];
            };
            const [x, w] = near(b.x, b.w, at.x, at.w), [y, t] = near(b.y, b.h, at.y, at.h);
            fill(x, y, w, thick, colour); fill(x, y + t - thick, w, thick, colour); fill(x, y, thick, t, colour); fill(x + w - thick, y, thick, t, colour);
        },
    };
}

/** Which source pixels lie under each of `to` drawn ones, from `at[k]` up to `at[k + 1]` in `src`, and how much of each. Enlarging by a
 * whole number gives hard pixels. */
function under(from, to) {
    const at = new Int32Array(to + 1), src = [], part = [];
    for (let k = 0; k < to; k++) {
        const lo = k * from / to, hi = (k + 1) * from / to;
        for (let s = Math.floor(lo + 1e-9); s < hi - 1e-9; s++) { src.push(s); part.push(Math.min(hi, s + 1) - Math.max(lo, s)); }
        at[k + 1] = src.length;
    }
    return { at, src: Int32Array.from(src), part: Float64Array.from(part) };
}

/** The window `b` of a picture, `w` by `h` large. With `off`, the difference instead: what is off glows over a dim grey picture, never
 * weaker than can be seen and never averaged away when the picture is made smaller. */
function draw(pic, b, w, h, off, largest) {
    const px = Buffer.alloc(w * h * 3), across = under(b.w, w), down = under(b.h, h), from = pic.px;
    for (let y = 0, o = 0; y < h; y++) for (let x = 0; x < w; x++, o += 3) {
        let red = 0, green = 0, blue = 0, all = 0, far = 0;
        for (let v = down.at[y]; v < down.at[y + 1]; v++) for (let u = across.at[x]; u < across.at[x + 1]; u++) {
            const i = (b.y + down.src[v]) * pic.w + b.x + across.src[u], k = i * 4, part = down.part[v] * across.part[u];
            red += from[k] * part; green += from[k + 1] * part; blue += from[k + 2] * part; all += part;
            if (off && off[i] > far) far = off[i];
        }
        if (far) { const t = far / largest; px[o] = 215 + 40 * t; px[o + 1] = 70 + 170 * t; px[o + 2] = 30 + 100 * t; } else if (off) px[o] = px[o + 1] = px[o + 2] = (red * 0.3 + green * 0.59 + blue * 0.11) / all * 0.35;
        else { px[o] = Math.round(red / all); px[o + 1] = Math.round(green / all); px[o + 2] = Math.round(blue / all); }
    }
    return { w, h, px };
}

/** Windows around the biggest patches that are small enough to enlarge, two at most: first of what can be seen, then of everything. Each with the
 * whole number it is enlarged by. */
function cuts(item, pic, shown) {
    const list = [], [first, ...rest] = (item.seen ?? item).biggest;
    for (const { box: b } of [first, item.biggest[0], ...rest]) {
        const scale = Math.min(12, Math.floor(Math.min(CUT[0] / (b.w + 8), CUT[1] / (b.h + 8))));
        if (scale < 1 || scale < shown * 1.5) continue;
        const w = Math.min(pic.w, Math.floor(CUT[0] / scale)), h = Math.min(pic.h, Math.floor(CUT[1] / scale));
        const at = (lo, len, size, all) => Math.max(0, Math.min(all - size, Math.round(lo + len / 2 - size / 2)));
        const c = { x: at(b.x, b.w, w, pic.w), y: at(b.y, b.h, h, pic.h), w, h, scale };
        if (list.some((o) => b.x >= o.x && b.y >= o.y && b.x + b.w <= o.x + o.w && b.y + b.h <= o.y + o.h)) continue;
        list.push(c);
        if (list.length === 2) break;
    }
    return list;
}

/** Text in lines of at most `most` letters, broken at spaces where it can be. Letters of the far east are twice as wide. */
function wrap(text, most) {
    const lines = [''];
    const wide = (s) => [...s].reduce((n, c) => n + (c.codePointAt(0) > 0x2e7f ? 2 : 1), 0);
    for (const word of text.split(/(?<= )/)) {
        if (wide(lines.at(-1) + word.trimEnd()) > most && lines.at(-1)) lines.push('');
        for (const c of word) { if (wide(lines.at(-1) + c) > most && c !== ' ') lines.push(''); lines[lines.length - 1] += c; }
    }
    return lines.length > 6 ? [...lines.slice(0, 5), '...'] : lines;
}

/** One picture's part of a sheet, as plain pixels, and its height. */
async function card({ item, pics, off }) {
    const words = [];
    let y = EDGE;
    for (const [text, how, most] of [[plain(item.name), NAME, 116], [told(item), WORDS, 162]]) for (const line of wrap(text, most)) { words.push([line, how, EDGE, y + how.size]); y += how.step; }
    const shapes = pics.map((p) => {
        if (!p) return null;
        const s = Math.min(PANEL[0] / p.w, PANEL[1] / p.h), scale = s >= 1 ? Math.floor(s) : s;
        return { scale, w: Math.max(1, Math.round(p.w * scale)), h: Math.max(1, Math.round(p.h * scale)) };
    });
    const tall = Math.max(...shapes.map((s) => s?.h ?? 0)) || 120;
    const small = item.pixels ? cuts(item, pics[1], shapes[1].scale) : [];
    const low = Math.max(0, ...small.map((c) => c.h * c.scale));
    const top = y + LABEL, below = top + tall + LABEL;
    const c = canvas(small.length ? below + low + EDGE : top + tall + EDGE);
    const left = (k) => EDGE + k * (PANEL[0] + GAP);
    const label = (text, x, at) => words.push([text, WORDS, x, at - 8]);
    for (const [k, side] of ['before', 'after', 'difference'].entries()) {
        const x = left(k), last = k === 2, from = last ? 1 : k;
        if (last && !item.pixels) break;
        label(side, x, top);
        if (!pics[from]) { c.fill(x, top, PANEL[0], tall, EMPTY); label(item.missing === side ? 'no picture' : 'cannot be read', x + GAP, top + 44); continue; }
        const { w, h, scale } = shapes[from], whole = { x: 0, y: 0, w: pics[from].w, h: pics[from].h }, seen = last ? off : undefined;
        c.put(draw(pics[from], whole, w, h, seen, item.largest), x, top);
        if (last) { for (const s of small) c.frame({ x, y: top, w, h }, s, scale, 1, WINDOW); c.frame({ x, y: top, w, h }, item.box, scale, 2, BOX); }
        for (const [n, s] of small.entries()) {
            const u = x + n * (CUT[0] + GAP);
            c.put(draw(pics[from], s, s.w * s.scale, s.h * s.scale, seen, item.largest), u, below);
            label(`${s.scale}x, at ${s.x},${s.y}`, u, below);
        }
    }
    // A percent sign or a backslash would be an order to ImageMagick, and so would an at sign at the start: hence the space.
    const safe = (text) => text.replaceAll('\\', '\\\\').replaceAll('%', '%%').replace(/^@/, ' @');
    const write = words.flatMap(([text, how, x, at]) => ['-fill', how.colour, '-pointsize', String(how.size), '-annotate', `+${x}+${at}`, safe(text)]);
    return { h: c.h, px: await im(['-size', `${SIDE}x${c.h}`, '-depth', '8', 'rgb:-', '-font', 'DejaVu-Sans-Mono', ...write, '-depth', '8', 'rgb:-'], c.px) };
}

/** Does `work` on every item, `jobs` at a time, and gives the results in the items' order. The first failure stops the rest. */
async function pool(items, jobs, work) {
    const done = Array(items.length);
    let next = 0, stop = false;
    await Promise.all(Array.from({ length: Math.min(jobs, items.length) }, async () => {
        while (next < items.length && !stop) {
            const k = next++;
            try { done[k] = await work(items[k], k); } catch (e) { stop = true; throw e; }
        }
    }));
    return done;
}

const pngs = (dir) => readdirSync(dir).filter((f) => /\.png$/i.test(f));
/** A name on one line: a file may be called anything. */
const plain = (name) => name.replace(/\p{C}/gu, '?');

/** Compares the pictures in `before` and `after` and writes `report.json` and the sheets into `out`. Prints nothing. Gives the report: `differ` and
 * `same` (how many), `pictures` (the most changed first, the same ones last) and `text` (lines for a terminal) and `sheets`
 * (their paths; each picture has the name of its own in `sheet`). What cannot be done at all is thrown; a picture that cannot be read
 * is a difference. Options: `jobs`, how many pictures at a time (4); `sheets: false` draws none. */
export async function compare(before, after, out, { jobs = 4, sheets: drawn = true, differences = offs } = {}) {
    const dirs = [before, after];
    mkdirSync(out, { recursive: true });
    if (dirs.some((d) => existsSync(d) && realpathSync(d) === realpathSync(out))) throw new Error('<out> must be a folder of its own');
    // What an earlier run left here must not be taken for this one's, least of all when this one cannot be done.
    for (const f of readdirSync(out)) if (/^(report\.json|sheet-\d+\.jpg)$/.test(f)) rmSync(path.join(out, f));
    const names = [...new Set(dirs.flatMap(pngs))].sort();
    if (!names.length) throw new Error(`no pictures (*.png) in ${before} nor in ${after}`);
    // The parts of the sheets wait on the disk: their order is known only when all are compared.
    const tmp = mkdtempSync(path.join(tmpdir(), 'picture-diff-')), cards = new Map(), sheets = [];
    try {
        const pictures = await pool(names, jobs, async (name, k) => {
            const both = await pair(name, dirs, differences), { item } = both;
            if (drawn && item.word !== 'same' && item.word !== 'rules') {
                const { h, px } = await card(both), at = path.join(tmp, String(k));
                writeFileSync(at, px);
                cards.set(item, { h, at });
            }
            return item;
        });
        const rank = (i) => RULES.order.indexOf(i.word);
        pictures.sort((a, b) => rank(a) - rank(b) || (b.amount ?? 0) - (a.amount ?? 0) || (a.name < b.name ? -1 : 1));
        const pages = [];
        for (const i of pictures.filter((i) => cards.has(i))) {
            const { h } = cards.get(i);
            if (!pages.length || pages.at(-1).h + h > SIDE) pages.push({ h: 0, items: [] });
            pages.at(-1).h += h;
            pages.at(-1).items.push(i);
        }
        await pool(pages, jobs, async ({ h, items }, k) => {
            const name = `sheet-${String(k + 1).padStart(2, '0')}.jpg`;
            const px = Buffer.concat(items.map((i) => readFileSync(cards.get(i).at)));
            writeFileSync(path.join(out, name), await im(['-size', `${SIDE}x${h}`, '-depth', '8', 'rgb:-', '-sampling-factor', '4:4:4', '-quality', '90', 'jpg:-'], px));
            sheets[k] = path.resolve(out, name);
            for (const i of items) i.sheet = name;
        });
        const differ = pictures.filter((i) => i.word !== 'same').length, same = pictures.length - differ;
        const text = pictures.slice(0, differ).map((i) => `${plain(i.name)}: ${told(i)}`);
        text.push(differ ? `${differ} of ${pictures.length} differ, ${same} the same.` : `All ${same} are the same.`);
        const report = { before: path.resolve(before), after: path.resolve(after), differ, same, words: RULES, text, sheets, pictures };
        writeFileSync(path.join(out, 'report.json'), JSON.stringify(report, null, 1));
        return report;
    } finally { rmSync(tmp, { recursive: true, force: true }); }
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
    const [before, after, out, ...more] = process.argv.slice(2);
    if (!out || more.length) { console.error('picture-diff.mjs <before> <after> <out>'); process.exit(2); }
    try {
        const report = await compare(before, after, out);
        for (const line of [...report.text, ...report.sheets]) console.log(line);
        process.exitCode = report.differ ? 1 : 0;
    } catch (e) { console.error(`could not be done: ${e.message}`); process.exitCode = 2; }
}
