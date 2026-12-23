import assert from 'node:assert/strict';
import fs from 'node:fs';
import { test } from 'node:test';
import { each, read, write } from './eyes.mjs';

test('a list of scenes is the same after it is written and read', () => {
  const list = read(fs.readFileSync(new URL('./scenes.txt', import.meta.url), 'utf8'));
  assert.ok(list.length > 15);
  assert.deepEqual(read(write(list)), list);
});

test('no picture is written over by another scene', () => {
  const list = read(fs.readFileSync(new URL('./scenes.txt', import.meta.url), 'utf8')).concat(each('creature Rat 0.4 0.3\nstuff Oil lamp_oil\nroom nest\n'));
  const pictures = list.flatMap((s) => (s.kind === 'shot' ? [s.name] : [...s.script.matchAll(/\bshot (\S+?)(?=;|\s)/g)].map((m) => m[1])));
  assert.equal(new Set(pictures).size, pictures.length);
  for (const s of list) assert.ok(s.kind === 'shot' || s.script.includes('shot '), `${s.name} makes no picture`);
});

test('every creature is stood back from by its size', () => {
  const [small, big] = each('creature Rat 0.4 0.3\ncreature Crown 3.4 2.6\n').map((s) => Number(/at 9\.5 (\S+);/.exec(s.script)[1]));
  assert.ok(small < big && small >= 6 && big <= 9.5);
});
