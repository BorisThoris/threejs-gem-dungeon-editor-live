#!/usr/bin/env node
// Builds one platform and lays out what Steam uploads, in release/<platform>/: the game, Steam's library, the licences. Then looks at it, and
// makes a zip of it.
//   node scripts/package-steam.mjs windows    on Windows, or on Linux with the libraries that $MSVC64 names (vc, ucrt, um)
//   node scripts/package-steam.mjs linux      on Linux
//   node scripts/package-steam.mjs macos      only on a Mac; $SIGN_AS is the Developer ID, $NOTARY a stored notarytool profile
// --built takes what has been built already, --plain leaves Steam out.
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const words = process.argv.slice(2);
const here = { win32: 'windows', linux: 'linux', darwin: 'macos' }[process.platform];
const name = words.find((w) => !w.startsWith('--')) ?? here;
const [built, plain] = ['--built', '--plain'].map((w) => words.includes(w));
const KINDS = {
    windows: { targets: ['x86_64-pc-windows-msvc'], exe: 'gem_dungeon.exe', as: 'Gem Dungeon.exe', lib: 'win64/steam_api64.dll' },
    linux: { targets: ['x86_64-unknown-linux-gnu'], exe: 'gem_dungeon', as: 'gem-dungeon', lib: 'linux64/libsteam_api.so' },
    macos: { targets: ['aarch64-apple-darwin', 'x86_64-apple-darwin'], exe: 'gem_dungeon', as: 'gem-dungeon', lib: 'osx/libsteam_api.dylib' },
};
const kind = KINDS[name];
if (!kind) throw new Error(`windows, linux or macos, not ${name}`);
if (name !== here && !(name === 'windows' && here === 'linux')) throw new Error(`${name} is built on ${name}: Apple's libraries and its signature exist only on a Mac`);
const run = (cmd, args, more = {}) => execFileSync(cmd, args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28, ...more });

// ------------------------------------------------------------------ building
const env = { ...process.env };
if (name === 'windows') {
    // With its own C library in it, the game asks nobody to install Microsoft's.
    const flags = ['-C', 'target-feature=+crt-static', '-C', 'link-arg=/IGNORE:4099'];
    if (here !== 'windows') {
        const libs = process.env.MSVC64 ?? path.join(os.homedir(), 'msvc64');
        for (const d of ['vc', 'ucrt', 'um']) { if (!fs.existsSync(path.join(libs, d))) throw new Error(`no ${d} in ${libs}: the 64-bit libraries of MSVC and the Windows SDK belong there`); flags.push('-L', `native=${path.join(libs, d)}`); }
        env.CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = 'rust-lld';
    }
    env.CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = flags.join(' ');
}
if (!built) for (const t of kind.targets) run('cargo', ['build', '-p', 'gem_dungeon', '--profile', 'ship', '--target', t, ...(plain ? [] : ['--features', 'steam'])], { env, stdio: 'inherit' });
const meta = JSON.parse(run('cargo', ['metadata', '--format-version', '1', '--filter-platform', kind.targets[0], ...(plain ? [] : ['--features', 'gem_dungeon/steam'])]));
const made = kind.targets.map((t) => path.join(meta.target_directory, t, 'ship', kind.exe));
for (const m of made) if (!fs.existsSync(m)) throw new Error(`nothing built: ${m}`);

// ------------------------------------------------------------------ laying it out
const out = path.join(root, 'release', name);
fs.rmSync(out, { recursive: true, force: true });
const app = path.join(out, 'Gem Dungeon.app', 'Contents');
const bin = name === 'macos' ? path.join(app, 'MacOS') : out;
fs.mkdirSync(bin, { recursive: true });
const exe = path.join(bin, kind.as);
if (made.length > 1) run('lipo', ['-create', '-output', exe, ...made]);
else fs.copyFileSync(made[0], exe);
if (name !== 'windows') fs.chmodSync(exe, 0o755);
const lib = path.join(bin, path.basename(kind.lib));
if (!plain) {
    const sys = meta.packages.find((p) => p.name === 'steamworks-sys');
    fs.copyFileSync(path.join(path.dirname(sys.manifest_path), 'lib/steam/redistributable_bin', kind.lib), lib);
}
const { version } = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'));
if (name === 'macos') {
    fs.mkdirSync(path.join(app, 'Resources'));
    // An icon of theirs is a few pictures behind a short word each; one of 512 is enough to make the others from.
    const png = fs.readFileSync(path.join(root, 'build/icon.png'));
    const head = (word, n) => { const b = Buffer.alloc(8); b.write(word, 'latin1'); b.writeUInt32BE(n + 8, 4); return b; };
    fs.writeFileSync(path.join(app, 'Resources/icon.icns'), Buffer.concat([head('icns', png.length + 8), head('ic09', png.length), png]));
    fs.writeFileSync(path.join(app, 'Info.plist'), fs.readFileSync(path.join(root, 'steam/Info.plist'), 'utf8').replaceAll('VERSION', version));
    const sign = process.env.SIGN_AS;
    if (sign) {
        const bundle = path.dirname(app);
        run('codesign', ['--force', '--timestamp', '--options', 'runtime', '--sign', sign, lib], { stdio: 'inherit' });
        run('codesign', ['--force', '--timestamp', '--options', 'runtime', '--entitlements', path.join(root, 'steam/macos.entitlements'), '--sign', sign, bundle], { stdio: 'inherit' });
        if (process.env.NOTARY) {
            const zip = path.join(out, 'notary.zip');
            run('ditto', ['-c', '-k', '--keepParent', bundle, zip], { stdio: 'inherit' });
            run('xcrun', ['notarytool', 'submit', zip, '--keychain-profile', process.env.NOTARY, '--wait'], { stdio: 'inherit' });
            fs.rmSync(zip);
            run('xcrun', ['stapler', 'staple', bundle], { stdio: 'inherit' });
        }
    }
    if (!sign || !process.env.NOTARY) console.warn('[steam] not signed and notarized: Steam does not take it for a new game, and no other Mac starts it');
}

// ------------------------------------------------------------------ whose work is in it
const used = new Set(meta.resolve.nodes.map((n) => n.id));
const texts = new Map();
const list = meta.packages.filter((p) => p.source && used.has(p.id)).sort((a, b) => (a.name < b.name ? -1 : 1)).map((p) => {
    const dir = path.dirname(p.manifest_path);
    for (const f of fs.readdirSync(dir).filter((f) => /^(licen[cs]e|copying|notice|unlicense)/i.test(f) && fs.statSync(path.join(dir, f)).isFile())) {
        const text = fs.readFileSync(path.join(dir, f), 'utf8').replaceAll('\r', '').trim();
        if (text) texts.set(text, [...(texts.get(text) ?? []), p.name]);
    }
    return `${p.name} ${p.version}  ${p.license ?? 'see its repository'}  ${p.repository ?? ''}`;
});
fs.writeFileSync(path.join(out, 'licences.txt'), `Gem Dungeon is built with these open source packages:\n\n${list.join('\n')}\n${[...texts].map(([text, of]) => `\n${'-'.repeat(80)}\n${[...new Set(of)].join(', ')}\n\n${text}\n`).join('')}`);

// ------------------------------------------------------------------ looking at it
const wrong = [];
const all = fs.readdirSync(out, { recursive: true }).map(String);
for (const f of all) if (/steam_appid\.txt$|\.pdb$|\.d$/.test(f)) wrong.push(`${f} must not ship`);
if (name === 'linux') {
    const needs = [...run('readelf', ['-dW', exe]).matchAll(/NEEDED.*\[(.+)\]/g)].map((m) => m[1]);
    const path_ = run('readelf', ['-dW', exe]).match(/(?:RUNPATH|RPATH).*\[(.+)\]/)?.[1];
    if (!plain && path_ !== '$ORIGIN') wrong.push(`it looks for Steam's library in ${path_}, not beside itself`);
    if (!plain && !run('ldd', [exe], { cwd: '/', env: { PATH: process.env.PATH } }).includes(`libsteam_api.so => ${lib}`)) wrong.push('it does not find the library that lies beside it');
    const known = /^(libsteam_api|libasound|libudev|libgcc_s|libm|libc|ld-linux-x86-64|libpthread|libdl|librt)\.so/;
    for (const n of needs) if (!known.test(n)) wrong.push(`it wants ${n}, which a player may not have`);
    // What is marked weak it can do without.
    const glibc = [...run('readelf', ['-VW', exe]).matchAll(/Name: GLIBC_(\d+)\.(\d+)\S*\s+Flags: none/g)].map((m) => m[1] * 100 + +m[2]).reduce((a, b) => Math.max(a, b), 0);
    console.log(`[steam] needs glibc ${Math.floor(glibc / 100)}.${glibc % 100}${glibc > 231 ? ': too new for the runtime 3.0 (sniper, 2.31), so choose 4.0 in Steamworks' : ''}`);
}
if (name === 'windows') {
    const tool = ['objdump', 'x86_64-w64-mingw32-objdump'].find((t) => spawnSync(t, ['--version']).status === 0);
    if (!tool) console.warn('[steam] no objdump here: what it wants from Windows was not looked at');
    else {
        const said = run(tool, ['-p', exe]);
        const needs = [...said.matchAll(/DLL Name: (.+)/g)].map((m) => m[1].trim().toLowerCase());
        console.log(`[steam] asks for ${needs.join(', ')}`);
        for (const n of needs) if (/^(vcruntime|msvcp|libgcc|libstdc|libwinpthread)/.test(n)) wrong.push(`it wants ${n}, which a player may not have`);
        if (!plain && !needs.includes('steam_api64.dll')) wrong.push('Steam is not in it');
        if (!/Subsystem\s+0*2\b/.test(said)) wrong.push('it opens a console window');
        if (!said.includes('Resource Directory [.rsrc]') || /^Entry 2 0+ 0+ Resource/m.test(said)) wrong.push('it has no icon');
    }
}
// It is begun once, without a window and without Steam: as a referee, who is given a tape that is none.
const tried = name === here ? spawnSync(exe, ['--referee', '1', '1'], { input: 'no tape', encoding: 'utf8', timeout: 60000, cwd: os.tmpdir() }) : null;
if (tried && tried.stdout.trim() !== 'wrong') wrong.push(`it does not start: ${tried.error ?? tried.stderr}`);
for (const f of all) { const s = fs.statSync(path.join(out, f)); if (s.isFile()) console.log(`[steam] ${name}/${f}  ${(s.size / 1048576).toFixed(1)} MB`); }
// The same as one file, for the page in the browser that takes builds: what is in it lies at the top, and Linux is told what may be started.
if (!wrong.length && name !== 'macos') {
    const zip = path.join(root, 'release', `gem-dungeon-${name}.zip`);
    run('python3', ['-c', `
import os, sys, zipfile
out, to, exe = sys.argv[1:]
with zipfile.ZipFile(to, 'w', zipfile.ZIP_DEFLATED) as z:
    for f in sorted(os.listdir(out)):
        i = zipfile.ZipInfo.from_file(os.path.join(out, f), f)
        i.create_system, i.compress_type, i.external_attr = 3, zipfile.ZIP_DEFLATED, (0o100755 if f == exe else 0o100644) << 16
        with open(os.path.join(out, f), 'rb') as r: z.writestr(i, r.read())
`, out, zip, kind.as]);
    console.log(`[steam] ${path.relative(root, zip)}  ${(fs.statSync(zip).size / 1048576).toFixed(1)} MB`);
}
for (const w of wrong) console.error(`[steam] WRONG: ${w}`);
console.log(`[steam] ${name} ${version}: ${wrong.length ? 'not fit to upload' : `looked at${tried ? ' and begun once' : ', not begun: that takes ' + name}`}`);
process.exitCode = wrong.length ? 1 : 0;
