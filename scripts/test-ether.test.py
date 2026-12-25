"""Small routing tests. No game build or queue needed."""
import contextlib
import io
import os
from pathlib import Path
import runpy
import sys
import unittest

plan = runpy.run_path(str(Path(__file__).with_name('test-ether.py')))


class Selection(unittest.TestCase):
    def test_exact_run_requires_a_real_pass(self):
        def run(output, code=0):
            with contextlib.redirect_stdout(io.StringIO()):
                return plan['execute']([sys.executable, '-c', f'print({output!r}); exit({code})'],
                                   dict(os.environ, ETHER_EXACT='save check_save'))
        self.assertEqual(run('test another ... ok'), 3)
        self.assertEqual(run('test check_save ... ok\n[asked] not asked: check_save'), 3)
        self.assertEqual(run('test check_save ... ok', 101), 101)
        self.assertEqual(run('test check_save ... ok'), 0)

    def test_changed_files(self):
        files = ['crates/new/src/bridge/detail.rs', 'crates/new/tests/bridge.rs', 'crates/new/src/unknown.rs']
        packages = {'crates/new': ('gem_new', {'crates/new/tests/bridge.rs': 'bridge'})}
        self.assertEqual(plan['affected'](files, packages), ([('gem_new', 'bridge')], ['gem_new'], [files[-1]]))
        self.assertEqual(plan['affected'](['docs/game.md'], {}), ([], [], []))
        self.assertEqual(plan['affected'](['crates/core/tests/same.tape', 'crates/core/tests/same-land.tape'], {}),
                         ([('gem_core', 'same')], [], []))
        self.assertEqual(plan['affected'](['Cargo.lock'], {}), ([], [], ['Cargo.lock']))

    def test_exact_failure_replay(self):
        red = '[suite] red so far: core/save, 7 s\ntest a::b ... FAILED\n'
        self.assertEqual(plan['failures'](red + red), [('save', 'a::b')])
        for bad in ['', red.splitlines()[0], red.replace('core/', 'ui/')]:
            with self.assertRaises(ValueError):
                plan['failures'](bad)

    def test_suite_levels(self):
        source = Path('scripts/suite.mjs').read_text()
        self.assertEqual(plan['suite']('group', source)[-1], '--quick')
        self.assertEqual(plan['suite']('release', source)[-1], '--full')
        with self.assertRaises(ValueError):
            plan['suite']('group', 'legacy')

    def test_smoke_cases_exist(self):
        for target, name in plan['SMOKE'].items():
            self.assertIn('fn ' + name + '(', Path(f'crates/core/tests/{target}.rs').read_text())


if __name__ == '__main__':
    unittest.main()
