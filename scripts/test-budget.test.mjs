import test from 'node:test';
import { begin } from './suite.mjs';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { audit, auditWorkspace, budget, side, workers } from './test-budget.mjs';

test('a malformed or oversized allowance cannot fan out into more programs', () => {
  for (const full of [true, false]) for (const n of [undefined, 'NaN', '0', '-1', '1', '2', '3', '5', '12', '9999']) {
    const { threads, wide, each } = budget(n, full);
    assert.ok(wide >= 1 && each >= 1 && wide * each <= threads && threads <= (full ? 8 : 4));
  }
});

test('only a full suite of the merge lane runs more programs, and never more than five', () => {
  assert.equal(side(1, true, '5', 'merge'), 5);
  assert.equal(side(1, true, '3', 'merge'), 3);
  assert.equal(side(1, true, '99', 'merge'), 5);
  for (const asked of [undefined, '', 'NaN', '0', '-1', '2.5']) assert.equal(side(2, true, asked, 'merge'), 2);
  assert.equal(side(2, false, '5', 'merge'), 2);
  for (const lane of [undefined, 'traps1']) assert.equal(side(1, true, '5', lane), 1);
});

test('one program spends its allowance either on cases or inside a case', () => {
  for (const [text, want] of [['ordinary()', ['2', '1']], ['gem_asked::map(0..4, f)', ['1', '2']], ['std::thread::spawn(f)', ['1', '1']]]) {
    assert.deepEqual(Object.values(workers(text, 2)), want);
  }
});

test('a new independent pool is caught even in an old file', () => {
  const pool = 'std::thread::scope(|s| s.spawn(f));';
  assert.equal(audit('other/tests/test.rs', pool).length, 1);
  assert.equal(audit('core/tests/yard.rs', pool + pool).length, 1);
  assert.deepEqual(audit('core/tests/new.rs', '// ' + pool), []);
  assert.deepEqual(auditWorkspace(fileURLToPath(new URL('../', import.meta.url))), []);
});

test('an over-budget binary fails even if the harness never prints a summary', async () => {
  const result = await begin({ file: process.execPath, dir: process.cwd() }, ['-e', 'setInterval(() => {}, 1000)'], {}, 60);
  assert.equal(result.code, 124);
  assert.match(result.said, /TIMEOUT/);
});
