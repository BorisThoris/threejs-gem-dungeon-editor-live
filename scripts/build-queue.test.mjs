import assert from 'node:assert/strict';
import { test } from 'node:test';
import path from 'node:path';
import { queue } from './build-queue.mjs';

test('respect an explicit runner and never take another slot from inside the queue', () => {
  const home = path.resolve('fixture');
  const dir = path.join(home, 'repos/gem-dungeon-wt');
  const env = { GEM_RUN: 'my-runner -x' };
  assert.equal(queue({}, home), '');
  assert.equal(queue(env, home), 'my-runner -x');
  assert.equal(queue({ ...env, CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER: path.join(dir, 'run-test') }, home), '');
  assert.equal(queue({ ...env, PATH: path.join(dir, '.queued') + path.delimiter + '/bin' }, home), '');
});

test('the local checker guards Cargo but hands whole suites to the existing scheduler', async () => {
  const { existsSync } = await import('node:fs');
  const { homedir } = await import('node:os');
  const home = homedir();
  const gate = path.join(home, 'repos/gem-dungeon-wt/heavy');
  assert.equal(queue({}, home), existsSync(gate) ? 'scripts/ether-build exec' : '');
  assert.equal(queue({}, home, true), existsSync(gate) ? gate : '');
});
