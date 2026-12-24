import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { newerThanDist } from './fresh-dist.mjs';

test('a build is old as soon as something it is made from is newer', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'fresh-dist-'));
  const put = (name, at) => { const f = path.join(root, name); fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, ''); fs.utimesSync(f, at, at); };
  try {
    put('crates/render/src/shaders/ui.wgsl', 100);
    assert.match(newerThanDist(root), /no dist/);
    put('dist/index.html', 200);
    assert.equal(newerThanDist(root), null);
    put('crates/core/tests/lab.rs', 300);
    assert.equal(newerThanDist(root), null, 'a test is in no build');
    put('crates/render/src/shaders/ui.wgsl', 300);
    assert.equal(newerThanDist(root), path.join('crates', 'render', 'src', 'shaders', 'ui.wgsl'));
    // A copy that has only the build and the scripts, as the one for Windows, has nothing to compare.
    fs.rmSync(path.join(root, 'crates'), { recursive: true });
    assert.equal(newerThanDist(root), null);
  } finally { fs.rmSync(root, { recursive: true, force: true }); }
});
