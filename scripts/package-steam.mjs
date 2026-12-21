#!/usr/bin/env node
// Lays out what Steam uploads: release/<platform>/ with the executable, the Steam library beside it, and the licences.
// Build first: cargo build -p gem_dungeon --profile ship [--features steam]
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const [name, exe, as, lib] = { win32: ['windows', 'gem_dungeon.exe', 'Gem Dungeon.exe', 'steam_api64.dll'], linux: ['linux', 'gem_dungeon', 'gem-dungeon', 'libsteam_api.so'], darwin: ['macos', 'gem_dungeon', 'gem-dungeon', 'libsteam_api.dylib'] }[process.platform];
const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 }));
const built = path.join(meta.target_directory, 'ship');
const out = path.join(root, 'release', name);
if (!fs.existsSync(path.join(built, exe))) throw new Error('nothing built: cargo build -p gem_dungeon --profile ship');
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(out, { recursive: true });
fs.copyFileSync(path.join(built, exe), path.join(out, as));

const find = (dir, depth = 5) => { for (const e of fs.readdirSync(dir, { withFileTypes: true })) { const p = path.join(dir, e.name); if (e.isFile() && e.name === lib) return p; if (e.isDirectory() && depth) { const f = find(p, depth - 1); if (f) return f; } } return null; };
const steam = find(path.join(built, 'build'));
if (steam) fs.copyFileSync(steam, path.join(out, lib));
else console.warn('[steam] built without --features steam: no achievements, no overlay library');

const used = meta.packages.filter((p) => p.source).map((p) => `${p.name} ${p.version}  ${p.license ?? 'see its repository'}  ${p.repository ?? ''}`).sort();
fs.writeFileSync(path.join(out, 'licences.txt'), `Gem Dungeon is built with these open source packages:\n\n${used.join('\n')}\n`);
for (const f of fs.readdirSync(out)) console.log(`[steam] ${name}/${f}  ${(fs.statSync(path.join(out, f)).size / 1048576).toFixed(1)} MB`);
