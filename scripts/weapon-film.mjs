// The same blow by every weapon, side by side: films each once in the lab and lays them out in one slow film and one sheet of frames.
//
//   node scripts/weapon-film.mjs OUT [--weapons Knife,Sword,Axe,Maul] [--on guard|clad|gob|slime|golem|pair|crate|barrel|pillar|door|wall] [--blow light|charged|special|throw|kick]
//                                [--capture PATH] [--slow 5] [--from 28] [--every 4] [--from-here] [--as-filmed]
//
// `--as-filmed` lays out again what is there. In the VM; needs the capture example, gpuq, ffmpeg. `--from-here` reads shaders from this checkout, for a capture built with `--features look`.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const args = process.argv.slice(2);
const get = (k, or) => (args.includes(k) ? args[args.indexOf(k) + 1] : or);
const out = args[0];
if (!out || out.startsWith('--')) { console.error('weapon-film.mjs OUT [--weapons A,B] [--on guard] [--blow light]'); process.exit(2); }
const weapons = get('--weapons', 'Knife,Sword,Axe,Maul,Greatsword,Flail,Spear,Bill,Pick,Staff').split(',');
const [on, blow, slow] = [get('--on', 'guard'), get('--blow', 'light'), Number(get('--slow', 5))];
const program = get('--capture', 'target/release/examples/capture');
if (!existsSync(program)) { console.error(`${program} is not built: scripts/ether-build exec cargo build --release -p gem_dungeon --example capture`); process.exit(2); }

const FAR = { Knife: 0.95, Maul: 1.25, Pick: 1.25, Spear: 1.9, Bill: 1.7, Flail: 1.5, Staff: 1.5 };
const near = (w) => (blow === 'throw' ? 2.6 : FAR[w] ?? 1.35);
// The guard at 9.5 6; the thing or beast there instead. A door and a wall are real places of their own, faced from as near.
const PLACES = { door: ['door 3 Timber', 47.0, 17.5, 45.5, 17.5], wall: ['walls Stone 1', 5.9, 8.5, 7, 8.5] };
const stands = {
    guard: 'guard 9.5 6', clad: 'guard 9.5 6 clad', gob: 'beast Gob 9.5 6', slime: 'beast Slime 9.5 6', golem: 'beast Golem 9.5 6',
    pair: 'beast Gob 9.5 6; guard 9.5 5.2', crate: 'thing Crate 9.5 6', barrel: 'thing Barrel 9.5 6', pillar: 'pillar 9.5 6',
    door: 'wait 0', wall: 'wait 0',
}[on];
const strikes = {
    light: 'click; free; wait 1.2',
    charged: 'charge 0.5; free; wait 1.4',
    special: 'heavy 0.02; free; wait 1.8',
    kick: 'free; kick; wait 1.2',
    throw: 'free; throw-arm; wait 1.4',
}[blow];
if (!stands || !strikes) { console.error(`nothing staged for ${on} and ${blow}`); process.exit(2); }

const run = (cmd, list, opt = {}) => {
    const env = { ...process.env, MAGICK_THREAD_LIMIT: '2' };
    for (const k of ['DISPLAY', 'WAYLAND_DISPLAY', 'PULSE_SERVER']) delete env[k];
    return spawnSync(cmd, list, { encoding: 'utf8', env, ...opt });
};
mkdirSync(out, { recursive: true });
writeFileSync(path.join(out, 'SAFE_TO_DELETE'), `${new Date().toLocaleDateString('sv')} gem-dungeon weapon-film ${on} ${blow} keep-until=none\n`);
const made = [];
for (const w of weapons) {
    const name = `${w}-${on}-${blow}`.toLowerCase(), low = ['gob', 'slime', 'pair', 'crate', 'barrel'].includes(on) ? -0.4 : -0.08;
    const place = PLACES[on] ? `${PLACES[on][0]}; wait 7; at ${PLACES[on][1]} ${PLACES[on][2]}; to ${PLACES[on][3]} ${PLACES[on][4]}` : `clear; wait 7; at 9.5 ${(6 + near(w)).toFixed(2)}; to 9.5 6`;
    const words = `${place}; pitch ${low}; hearts 9; ${on === 'throw' ? '' : `wield ${w}; wait 1.6;`} ${stands}; hold awake; wait 2.4; roll ${name}; ${strikes}`;
    const had = path.join(out, `${name}.mp4`);
    if (args.includes('--as-filmed') && existsSync(had)) { made.push([w, had]); continue; }
    const r = run('gpuq', ['timeout', '200', 'gpu-vulkan', program, 'lab', out, '--no-hud', ...(args.includes('--from-here') ? ['--from', '.'] : []), '--do', words]);
    const film = path.join(out, `${name}.mp4`);
    if (r.status !== 0 || !existsSync(film)) { console.error(`${w}: ${(r.stderr + r.stdout).split('\n').filter((l) => /panic|no such|cannot|must|expect/.test(l)).slice(0, 2).join(' ') || `left with ${r.status}`}`); continue; }
    made.push([w, film]);
}
if (!made.length) process.exit(1);

const across = made.length <= 5 ? made.length : made.length === 6 ? 3 : 5, rows = Math.ceil(made.length / across);
const files = made.flatMap(([, f]) => ['-i', f]);
const cells = made.map(([w], i) => `[${i}]setpts=${slow}*PTS,scale=480:-2,drawtext=text='${w}':x=8:y=8:fontsize=24:fontcolor=white:box=1:boxcolor=black@0.6[v${i}]`);
const spots = made.map((_, i) => `${(i % across) * 480}_${Math.floor(i / across) * 270}`).join('|');
const joined = made.length === 1 ? '[v0]null' : `${made.map((_, i) => `[v${i}]`).join('')}xstack=inputs=${made.length}:layout=${spots}:fill=black`;
const film = path.join(out, `all-${on}-${blow}.mp4`), sheet = path.join(out, `all-${on}-${blow}.png`);
const a = run('gpuq', ['ffmpeg', '-v', 'error', '-y', ...files, '-filter_complex', `${cells.join(';')};${joined}`, '-r', '30', '-c:v', 'h264_nvenc', '-cq', '26', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', film]);
if (a.status !== 0) console.error(a.stderr);
// One row for each weapon, twelve frames evenly from the start to where the slowest of them has landed.
// The longest wind-ups are passed over, so that the blow is in the row.
const from = Number(get('--from', { charged: 28, special: 10 }[blow] ?? 0)), every = Number(get('--every', { charged: 4, special: 5 }[blow] ?? 3));
const strips = made.map(([w, f], i) => { const p = path.join(out, `.strip${i}.png`); run('ffmpeg', ['-v', 'error', '-y', '-i', f, '-vf', `select='gte(n,${from})*not(mod(n-${from},${every}))',scale=320:-2,drawtext=text='${w} %{n}':x=5:y=5:fontsize=18:fontcolor=white:box=1:boxcolor=black@0.6,tile=12x1`, '-fps_mode', 'passthrough', '-frames:v', '1', p]); return p; });
run('convert', [...strips, '-append', sheet]);
run('rm', ['-f', ...strips]);
console.log(`${film}\n${sheet}\n${made.length} of ${weapons.length} filmed, ${rows} by ${across}`);
