// Load one native module per folder. CUDA requires explicit GPU admission.
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';
import { compare, offs } from './picture-diff.mjs';

const args = process.argv.slice(2);
const cpu = args[0] === '--simd';
if (cpu) args.shift();
if (args.length && args.length !== 3) throw new Error('npm run test:pixels -- before after output');
if (!cpu && !process.env.ETHER_PIXELS_ADMITTED) throw new Error('use npm run test:pixels for GPU admission');
const include = path.resolve(process.execPath, '../../include/node');
const dir = 'target/ether-pixels';
fs.mkdirSync(dir, { recursive: true });
const so = path.resolve(dir, cpu ? 'simd.node' : 'pixels.node');
if (!fs.existsSync(so) || fs.statSync(so).mtimeMs < fs.statSync('scripts/pixels.cc').mtimeMs) {
    const tmp = so + '.' + process.pid;
    try {
        execFileSync('g++', ['-std=c++17', '-O3', '-Wall', '-Wextra', '-shared', '-fPIC', '-I'+include,
            'scripts/pixels.cc', ...(cpu ? ['-DSIMD_ONLY'] : ['-L/usr/lib/wsl/lib', '-l:libcuda.so.1']), '-o', tmp], { stdio: 'inherit' });
        fs.renameSync(tmp, so);
    } finally { fs.rmSync(tmp, { force: true }); }
}
const start = performance.now();
const { cuda, reference } = createRequire(import.meta.url)(so);
const gpu = (a, b) => cuda(a.px, b.px);
const simd = (a, b) => reference(a.px, b.px);
function sample(n) {
    const a = { w: n, h: 1, px: Buffer.alloc(n * 4) };
    for (let i = 0; i < a.px.length; i++) a.px[i] = (i * 47 + (i >>> 5)) & 255;
    const b = { ...a, px: Buffer.from(a.px) };
    for (let i = 0; i < b.px.length; i += 13) b.px[i] ^= (i % 255) + 1;
    b.px[b.px.length - 1] ^= 255;
    return [a, b];
}
function verify(n) {
    const [a, b] = sample(n);
    const expected = Buffer.from(offs(a, b));
    assert.deepEqual(simd(a, b), expected);
    assert.ok(simd(a, a).every(x => x === 0));
    if (cpu) return;
    assert.deepEqual(gpu(a, b), expected);
    assert.ok(gpu(a, a).every(x => x === 0));
}
for (const n of [1, 3, 5, 127, 128, 129, 1025]) verify(n);
console.log(cpu ? 'SIMD' : 'CUDA and SIMD', 'verified against RGBA reference. Startup and small checks', Math.round(performance.now()-start), 'ms');
if (!args.length) {
    verify((1 << 22) + 3);
    for (const n of [640*360, 16*640*360]) {
        const pair = sample(n);
        for (const f of cpu ? [offs, simd] : [offs, simd, gpu]) {
            const pass = () => {
                const times = [];
                for (let i = 0; i < 5; i++) {
                    const from = performance.now();
                    f(...pair);
                    times.push(performance.now()-from);
                }
                return times.sort((a,b) => a-b)[2].toFixed(3);
            };
            console.log(n, f.name, pass(), pass(), 'ms including transfers');
        }
    }
} else {
    const report = await compare(...args, { jobs: 1, differences: cpu ? simd : gpu });
    for (const line of [...report.text, ...report.sheets]) console.log(line);
    process.exitCode = report.differ ? 1 : 0;
}
