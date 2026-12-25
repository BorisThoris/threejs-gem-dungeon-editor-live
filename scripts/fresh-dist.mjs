/** Which source is newer than the build in dist/, if any. An old build plays as well as ever, and says nothing of the code beside it. */
import fs from 'node:fs';
import path from 'node:path';

const SOURCES = ['crates', 'public', 'index.html', 'Cargo.toml', 'Cargo.lock'];

export function newerThanDist(root, dist = 'dist') {
  const page = path.join(root, dist, 'index.html');
  if (!fs.existsSync(page)) return 'everything: there is no dist/';
  const built = fs.statSync(page).mtimeMs;
  const look = (at) => {
    if (!fs.existsSync(at)) return null;
    const s = fs.statSync(at);
    if (!s.isDirectory()) return s.mtimeMs > built ? path.relative(root, at) : null;
    // Tests, examples and tools are in no web build.
    for (const name of fs.readdirSync(at)) { if (!['tests', 'examples', 'bin'].includes(name)) { const n = look(path.join(at, name)); if (n) return n; } }
    return null;
  };
  for (const s of SOURCES) { const n = look(path.join(root, s)); if (n) return n; }
  return null;
}

/** Ends the program if dist/ is older than its source, unless it was asked for as it is. */
export function mustBeFresh(root) {
  const n = process.argv.includes('--as-built') ? null : newerThanDist(root);
  if (!n) return;
  console.error(`dist/ is older than ${n}. Build it first (node scripts/build-web.mjs), or say --as-built to look at the old one.`);
  process.exit(2);
}
