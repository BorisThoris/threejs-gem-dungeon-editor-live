import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { crc32, deflateSync } from 'node:zlib';
import { compare } from './picture-diff.mjs';

const W = 160, H = 90;
/** A picture with something on every pixel, and `paint(x, y)` over it where that gives a colour. */
function picture(paint = () => null, w = W, h = H) {
    const px = Buffer.alloc(w * h * 4);
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px.set([...(paint(x, y) ?? [40 + x % 60, 50 + y % 50, 70]), 255], (y * w + x) * 4);
    return { w, h, px };
}
/** Written here and not by ImageMagick, so that every pixel is known. */
function png({ w, h, px }, level = 6) {
    const chunk = (kind, data) => {
        const body = Buffer.concat([Buffer.from(kind), data]), size = Buffer.alloc(4), sum = Buffer.alloc(4);
        size.writeUInt32BE(data.length); sum.writeUInt32BE(crc32(body));
        return Buffer.concat([size, body, sum]);
    };
    const head = Buffer.alloc(13), rows = [];
    head.writeUInt32BE(w, 0); head.writeUInt32BE(h, 4); head.set([8, 6], 8);
    for (let y = 0; y < h; y++) rows.push(Buffer.from([0]), px.subarray(y * w * 4, (y + 1) * w * 4));
    return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', deflateSync(Buffer.concat(rows), { level })), chunk('IEND', Buffer.alloc(0))]);
}
const inside = (x, y, bx, by, n) => x >= bx && x < bx + n && y >= by && y < by + n;

/** Two folders with these files in them, compared. */
async function run(t, before, after, options) {
    const at = mkdtempSync(path.join(tmpdir(), 'picture-diff-test-'));
    t.after(() => rmSync(at, { recursive: true, force: true }));
    const dirs = ['before', 'after', 'out'].map((d) => path.join(at, d));
    for (const [k, files] of [before, after].entries()) { mkdirSync(dirs[k]); for (const [name, what] of Object.entries(files)) writeFileSync(path.join(dirs[k], name), what); }
    const report = await compare(...dirs, options);
    assert.deepEqual(JSON.parse(readFileSync(path.join(dirs[2], 'report.json'), 'utf8')), JSON.parse(JSON.stringify(report)));
    return { report, dirs, of: (name) => report.pictures.find((i) => i.name === name) };
}

test('one pixel off by one is found, with its place', async (t) => {
    const { report, of } = await run(t, { 'a.png': png(picture()) }, { 'a.png': png(picture((x, y) => (x === 101 && y === 57 ? [40 + 101 % 60, 50 + 57 % 50, 71] : null))) });
    const a = of('a.png');
    assert.equal(report.differ, 1);
    assert.equal(a.word, 'faint');
    assert.deepEqual([a.pixels, a.largest, a.mean, a.patches], [1, 1, 1, 1]);
    assert.deepEqual(a.box, { x: 101, y: 57, w: 1, h: 1 });
    assert.match(report.text[0], /faint: 1 pixel .*1x1 at 101,57/);
});

test('a patch that moved is two patches, and a change everywhere is wide and comes first', async (t) => {
    const red = (bx, by) => picture((x, y) => (inside(x, y, bx, by, 10) ? [250, 20, 20] : null));
    const { report, of } = await run(t, { 'moved.png': png(red(20, 20)), 'z.png': png(picture()) }, { 'moved.png': png(red(100, 60)), 'z.png': png(picture((x, y) => [90 + x % 60, 50 + y % 50, 70])) });
    const m = of('moved.png');
    assert.equal(m.word, 'local');
    assert.deepEqual([m.pixels, m.patches], [200, 2]);
    assert.deepEqual(m.box, { x: 20, y: 20, w: 90, h: 50 });
    assert.deepEqual(m.biggest.map((p) => p.box).sort((a, b) => a.x - b.x), [{ x: 20, y: 20, w: 10, h: 10 }, { x: 100, y: 60, w: 10, h: 10 }]);
    assert.equal(of('z.png').word, 'wide');
    assert.deepEqual(report.pictures.map((i) => i.name), ['z.png', 'moved.png']);
});

test('the same picture packed another way is the same', async (t) => {
    const [a, b] = [png(picture(), 0), png(picture(), 9)];
    assert.ok(!a.equals(b));
    const { report } = await run(t, { 'a.png': a, 'b.png': a }, { 'a.png': b, 'b.png': a });
    assert.deepEqual([report.differ, report.same], [0, 2]);
});

test('missing on a side, another size and files that cannot be read all differ and come first', async (t) => {
    const good = png(picture()), half = good.subarray(0, good.length / 2), spoilt = Buffer.from(good);
    spoilt[Math.floor(good.length / 2)] ^= 255;
    const { report, of } = await run(t,
        { 'gone.png': good, 'size.png': good, 'half.png': good, 'spoilt.png': good, 'twins.png': half, 'empty.png': good, 'ok.png': good },
        { 'new.png': good, 'size.png': png(picture(undefined, H, W)), 'half.png': half, 'spoilt.png': spoilt, 'twins.png': half, 'empty.png': '', 'ok.png': good });
    assert.deepEqual([report.differ, report.same], [7, 1]);
    assert.deepEqual([of('gone.png').missing, of('new.png').missing], ['after', 'before']);
    assert.deepEqual(of('size.png').sizes, ['160x90', '90x160']);
    for (const name of ['half.png', 'spoilt.png', 'twins.png', 'empty.png']) assert.equal(of(name).word, 'unreadable', name);
    assert.deepEqual(of('half.png').unreadable, ['after: cut off before its end']);
});

test('sums tell whether the rules went another way', async (t) => {
    const [a, b] = [png(picture()), png(picture((x, y) => (inside(x, y, 8, 8, 9) ? [250, 20, 20] : null)))];
    const sums = 'creatures 11\ndice 22\nfloor 33\n';
    const { report, of } = await run(t,
        { 'rules.png': a, 'rules.txt': sums, 'drawn.png': a, 'drawn.txt': sums, 'both.png': a, 'both.txt': sums, 'none.png': a, 'none.txt': sums, 'words.png': a, 'words.txt': 'A wet floor.', 'still.png': a, 'still.txt': sums },
        { 'rules.png': a, 'rules.txt': 'creatures 12\ndice 23\nfloor 33\n', 'drawn.png': b, 'drawn.txt': sums, 'both.png': b, 'both.txt': 'creatures 11\ndice 22\nwater 5\n', 'none.png': b, 'words.png': b, 'words.txt': 'A dry floor.', 'still.png': a, 'still.txt': sums });
    const line = (name) => report.text.find((l) => l.startsWith(name));
    assert.equal(of('rules.png').word, 'rules');
    assert.match(line('rules.png'), /the picture is the same; the rules went another way, in: creatures, dice$/);
    assert.match(line('both.png'), /local: .*the rules went another way, in: floor, water$/);
    assert.match(line('drawn.png'), /only the drawing differs$/);
    for (const name of ['none.png', 'words.png']) assert.doesNotMatch(line(name), /rules|drawing/);
    assert.deepEqual([report.differ, report.same, report.pictures.at(-1).name], [5, 1, 'still.png']);
});

test('names with odd letters', async (t) => {
    const names = ['@a.png', '100%d [0] \\n.png', "it's ünï 龍: x.png", '-size.png', 'a*?.png', 'B.PNG', 'two\nlines.png'];
    const all = (what) => Object.fromEntries(names.map((n) => [n, what]));
    const { report } = await run(t, all(png(picture())), all(png(picture((x, y) => (inside(x, y, 30, 30, 5) ? [250, 20, 20] : null)))));
    assert.deepEqual(report.pictures.map((i) => [i.word, i.pixels]), names.map(() => ['local', 25]));
    assert.ok(report.text.every((l) => !l.includes('\n')));
});

/** A JPEG as rows of RGB, and a look for a colour near this one in a part of it. */
function sheet(at) {
    const go = (...list) => spawnSync('convert', ['jpg:-', ...list], { input: readFileSync(at), maxBuffer: 1 << 26 }).stdout;
    const [w, h] = go('-format', '%w %h', 'info:-').toString().split(' ').map(Number), px = go('-depth', '8', 'rgb:-');
    return { w, h, has(colour, x0, x1, near = 40) {
        for (let y = 0; y < h; y++) for (let x = x0; x < x1; x++) if (colour.every((c, k) => Math.abs(c - px[(y * w + x) * 3 + k]) < near)) return true;
        return false;
    } };
}

test('sheets of what differs: none too large, a single faint pixel glows, and old ones go', async (t) => {
    const big = (paint) => png(picture(paint, 1280, 720)), good = big(), before = {}, after = {};
    for (const n of ['a', 'b', 'c', 'd', 'e']) { before[`${n}.png`] = good; after[`${n}.png`] = big((x, y) => (x === 700 && y === 333 ? [40 + 700 % 60, 50 + 333 % 50, 71] : null)); }
    Object.assign(before, { 'same.png': good, '@%w [0]\\n 龍.png': good, 'tall.png': png(picture(undefined, 390, 844)), 'size.png': good, 'broken.png': 'no', 'rules.png': good, 'rules.txt': 'dice 1' });
    Object.assign(after, { 'same.png': good, 'tall.png': png(picture((x) => [x % 250, 9, 9], 390, 844)), 'size.png': png(picture()), 'broken.png': 'no', 'rules.png': good, 'rules.txt': 'dice 2' });
    const { report, dirs, of } = await run(t, before, after);
    assert.ok(report.sheets.length > 1);
    for (const s of report.sheets) { const { w, h } = sheet(s); assert.ok(w <= 2000 && h <= 2000, `${w}x${h}`); }
    for (const i of report.pictures) assert.equal(Boolean(i.sheet), !['same', 'rules'].includes(i.word), i.name);
    assert.deepEqual(report.sheets.map((s) => path.basename(s)), [...new Set(report.pictures.flatMap((i) => i.sheet ?? []))], 'the most changed first');
    // The last sheet holds nothing but faint pictures: the glow of one pixel off by one, in the third column only.
    const last = report.pictures.filter((i) => i.sheet === path.basename(report.sheets.at(-1)));
    assert.ok(last.every((i) => i.word === 'faint' && i.largest === 1));
    const s = sheet(report.sheets.at(-1));
    assert.deepEqual([s.has([255, 240, 130], 16, 1324), s.has([255, 240, 130], 1336, 1984)], [false, true]);
    assert.equal(of('e.png').seen, undefined);
    const again = await compare(dirs[0], dirs[0], dirs[2]);
    assert.equal(again.differ, 1, 'a file that is no picture differs even from itself');
    assert.deepEqual(readdirSync(dirs[2]).sort(), ['report.json', 'sheet-01.jpg']);
});

test('the command gives 0 for the same, 1 for a difference, 2 when it could not be done', async (t) => {
    const { dirs: [before, after, out] } = await run(t, { 'a.png': png(picture()) }, { 'a.png': png(picture()) });
    const go = (...list) => spawnSync(process.execPath, [fileURLToPath(new URL('./picture-diff.mjs', import.meta.url)), ...list], { encoding: 'utf8' });
    assert.deepEqual([go(before, after, out).status, go(before, after, out).stdout], [0, 'All 1 are the same.\n']);
    writeFileSync(path.join(after, 'b.png'), png(picture()));
    assert.equal(go(before, after, out).status, 1);
    assert.ok(existsSync(path.join(out, 'report.json')));
    assert.equal(go(before, path.join(after, 'nowhere'), out).status, 2);
    assert.ok(!existsSync(path.join(out, 'report.json')), 'an old report does not stay behind');
    assert.equal(go(before, after, before).status, 2);
    assert.equal(go(out, out, path.join(before, 'x')).status, 2, 'nothing to compare is not "all the same"');
    assert.equal(go(before, after).status, 2);
});
