#!/usr/bin/env node
// Makes the Steam packages of a released commit, both platforms, looked at and tried, for somebody to upload by hand.
//   node scripts/release-steam.mjs <commit> [--to FOLDER] [--no-try] [--dry]
// What lies in this checkout is not in them: the commit is laid out beside it and built there, by its own scripts/package-steam.mjs.
// In FOLDER, which is <date>-steam-packages where big output goes, come gem-dungeon-<version>-<platform>.zip and SHA256SUMS. A zip that is
// there is never written over: what has been uploaded under a version stays what it was.
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const words = process.argv.slice(2);
const after = (w) => { const i = words.indexOf(w); return i < 0 ? null : words.splice(i, 2)[1] ?? ''; };
const given = after('--to');
const [noTry, dry] = ['--no-try', '--dry'].map((w) => words.includes(w));
const [asked] = words.filter((w) => !w.startsWith('--'));
if (!asked || given === '') { console.error('node scripts/release-steam.mjs <commit> [--to FOLDER] [--no-try] [--dry]'); process.exit(2); }
const git = (...a) => execFileSync('git', a, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }).trim();
const day = new Date(Date.now() - new Date().getTimezoneOffset() * 60000).toISOString().slice(0, 10);
const sum = (f) => createHash('sha256').update(fs.readFileSync(f)).digest('hex');
const say = (t) => console.log(`[steam] ${t}`);

const commit = git('rev-parse', '--verify', `${asked}^{commit}`);
const has = (f, what) => { try { return git('show', `${commit}:${f}`).includes(what); } catch { return false; } };
if (!has('crates/game/src/platform/steam.rs', 'impl Platform for Steam')) throw new Error(`${asked} is from before Steam came into the game: there is nothing in it to make a package of`);
const version = JSON.parse(git('show', `${commit}:package.json`)).version;
const to = given ? path.resolve(given) : `/mnt/d/agent-work/gem-dungeon/${day}-steam-packages`;
const zips = ['windows', 'linux'].map((p) => ({ p, zip: path.join(to, `gem-dungeon-${version}-${p}.zip`) }));
for (const { zip } of zips) if (fs.existsSync(zip)) throw new Error(`${zip} is there already. A new build is a new version in package.json; if that one was never uploaded, take it away first`);
say(`${version} from ${commit.slice(0, 9)} "${git('log', '-1', '--format=%s', commit)}", to ${to}`);
if (dry) process.exit(0);

// ------------------------------------------------------------------ the commit, and nothing else
const at = path.join(root, 'target/steam');
const src = path.join(at, 'src');
fs.rmSync(src, { recursive: true, force: true });
fs.mkdirSync(src, { recursive: true });
const tar = path.join(at, 'src.tar');
git('archive', '--format=tar', '-o', tar, commit);
// Every file is as old as this moment: with the commit's own hour cargo would take what the last version left for new enough.
execFileSync('tar', ['-xmf', tar, '-C', src]);
fs.rmSync(tar);

// ------------------------------------------------------------------ building, and looking at it
const env = { ...process.env, CARGO_TARGET_DIR: path.join(at, 'out') };
for (const { p } of zips) {
    const r = spawnSync(process.execPath, ['scripts/package-steam.mjs', p], { cwd: src, env, stdio: 'inherit' });
    if (r.status !== 0) { console.error(`[steam] ${p} is not fit to upload. Nothing was written to ${to}`); process.exit(1); }
}

// ------------------------------------------------------------------ Windows, where nobody sees or hears it
const tried = noTry ? 'the Windows game was not started' : onWindows();
function onWindows() {
    const station = 'D:\\gha-runners\\headless-tools\\Start-IsolatedProcess.ps1';
    const shell = '/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe';
    const guard = '/mnt/d/agent-work/gpu-guard/status';
    const why = [shell, '/mnt/d/gha-runners/headless-tools/Start-IsolatedProcess.ps1', guard].find((f) => !fs.existsSync(f));
    if (why) return `the Windows game was not started: no ${why} here`;
    const card = Object.fromEntries(fs.readFileSync(guard, 'utf8').trim().split(/\s+/).map((w) => w.split('=')));
    if (Date.now() / 1000 - card.epoch > 60) return 'the Windows game was not started: nobody says how full the graphics card is';
    if (card.free - card.reserve < 1500) return `the Windows game was not started: the graphics card has ${card.free} MB left`;
    const bench = `/mnt/d/agent-work/gem-dungeon/${day}-steam-try`;
    fs.rmSync(bench, { recursive: true, force: true });
    fs.mkdirSync(bench, { recursive: true });
    fs.writeFileSync(path.join(bench, 'SAFE_TO_DELETE'), `${day} gem-dungeon release-steam.mjs: a Windows package tried out keep-until=none\n`);
    fs.cpSync(path.join(src, 'release/windows'), path.join(bench, 'game'), { recursive: true });
    fs.copyFileSync(path.join(src, 'scripts/try-steam-package.ps1'), path.join(bench, 'try.ps1'));
    const win = execFileSync('wslpath', ['-w', bench], { encoding: 'utf8' }).trim();
    const args = `-NoProfile -NonInteractive -ExecutionPolicy Bypass -File ${win}\\try.ps1 -Game ${win}\\game -Out ${win}`;
    spawnSync(shell, ['-NoProfile', '-NonInteractive', '-WindowStyle', 'Hidden', '-Command', `& '${station}' -FilePath 'C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe' -ArgumentString '${args}' -WorkingDirectory '${win}'; exit $LASTEXITCODE`], { stdio: 'inherit', timeout: 420000 });
    const log = path.join(bench, 'result.txt');
    const said = fs.existsSync(log) ? fs.readFileSync(log, 'utf8') : '';
    console.log(said.trim());
    const good = !said.includes('STOPPED') && /title: stands.*Steam's library in it: 1/.test(said) && ['--dungeon', '--yard'].every((w) => said.includes(`bot ${w}: code 0`)) && (said.match(/autoplay: \d+ frames.*RTX 3090/g) ?? []).length >= 2;
    if (!good) { console.error(`[steam] the Windows game does not play as it should, see ${log}. Nothing was written to ${to}`); process.exit(1); }
    fs.rmSync(bench, { recursive: true, force: true });
    return 'the Windows game stood at its title and was played by the bot, below and above, on the RTX 3090, without a Steam client';
}

// ------------------------------------------------------------------ where it is fetched from
fs.mkdirSync(to, { recursive: true });
for (const { p, zip } of zips) {
    const made = path.join(src, 'release', `gem-dungeon-${p}.zip`);
    fs.copyFileSync(made, zip, fs.constants.COPYFILE_EXCL);
    if (sum(zip) !== sum(made)) { fs.rmSync(zip); throw new Error(`${zip} did not arrive as it was made`); }
}
const all = fs.readdirSync(to).filter((f) => f.endsWith('.zip')).sort();
fs.writeFileSync(path.join(to, 'SHA256SUMS'), all.map((f) => `${sum(path.join(to, f))}  ${f}\n`).join(''));
fs.appendFileSync(path.join(to, 'KEEP'), `${day} gem-dungeon ${version} from ${commit}: what is uploaded to Steam by hand; ${tried}\n`);
fs.rmSync(src, { recursive: true, force: true });
say(tried);
for (const { zip } of zips) say(`${zip}  ${(fs.statSync(zip).size / 1048576).toFixed(1)} MB`);
